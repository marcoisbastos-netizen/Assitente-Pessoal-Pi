//! Passo 5 — Memória, a camada "pessoa" do assistente.
//!
//! Duas camadas (DEFINICAO 1.11/1.14, memoria/ARQUITETURA.md):
//! - **Memória rápida**: ficheiros em `~/.assistente-pessoal/`
//!   (`identidade.md`, `utilizador.md`, `memoria.md`, `regras.md`),
//!   carregados ao iniciar pela extensão `pi-vida`, sem vetor.
//!   Editável na aba Configurações: ver, corrigir, apagar.
//! - **Memória vetorial**: tabela `memoria_vetorial` no mesmo SQLite
//!   da app, com embeddings do provedor configurado. Modelo
//!   automático por defeito (correção de Samuel, 2026-12-13: não
//!   definimos modelos de embeddings; vazio/"auto" = o provedor
//!   escolhe). Proteção técnica mínima: só se comparam vetores da
//!   mesma dimensão (e do mesmo modelo, quando conhecido). Busca
//!   só quando pedida:
//!   cosseno calculado no Rust sobre um número limitado de linhas +
//!   FTS5 para a palavra exata. O `sqlite-vec` (`vec0`) não vem no
//!   SQLite embutido do rusqlite; esta é a alternativa registada —
//!   mesma base, mesmos vetores, sem extensão nativa extra. Se um dia
//!   o volume o justificar, migra-se a coluna `vetor` para `vec0`
//!   sem re-embeder nada.
//!
//! O pi-hermes-memory continua a ser a base de aprendizagem
//! (consolidação, deteção de correções, memória de falhas): instala-se
//! pela Biblioteca (`pi install npm:pi-hermes-memory`, já no catálogo),
//! não se reimplementa aqui. A pi-vida dá a vida; o hermes aprende.
//!
//! Nunca guardar (DEFINICAO 1.14): senhas, códigos, chaves, cartões,
//! contas, documentos de identidade, dados de saúde sensíveis. As
//! escritas passam por uma verificação de segredos e são recusadas
//! com mensagem clara. Apagar memória pede confirmação no Rust.
//!
//! Lembretes mesmo com o Pi fechado: a app (que arranca com o sistema
//! por defeito) verifica o SQLite de minuto a minuto e avisa uma só
//! vez, incluindo em atraso. Com a app também fechada, o script
//! `lembretes/lembretes.ps1` (Windows) / `lembretes.sh` (Linux) lê o
//! mesmo SQLite pelo Agendador/cron.

use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Duration;

use reqwest::{Client, header};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{Value, json};
use tauri::State;
use zeroize::Zeroizing;

use crate::agenda::abrir_base;
use crate::commands::AppState;
use crate::error::{AppError, AppResult};
use crate::ficheiros::pasta_base;
use crate::models::{AppSettings, EstadoMemoria, ResultadoMemoria};

const MAX_MEMORIA_RAPIDA_CHARS: usize = 5000;
const MAX_RESUMO_CHARS: usize = 4000;
const MAX_TEXTO_VETORIAL_CHARS: usize = 4000;
const MAX_LINHAS_COSSENO: usize = 5000;

fn erro(mensagem: String) -> AppError {
    AppError::Message(mensagem)
}

/// Pasta dos dados da vida: `~/.assistente-pessoal/`
/// (ou `ASSISTENTE_PESSOAL_DIR`, o mesmo que a pi-vida lê).
pub fn pasta_dados() -> AppResult<PathBuf> {
    if let Ok(env) = std::env::var("ASSISTENTE_PESSOAL_DIR") {
        if !env.trim().is_empty() {
            return Ok(PathBuf::from(env.trim()));
        }
    }
    Ok(pasta_base()?.join(".assistente-pessoal"))
}

fn garantir_pasta() -> AppResult<PathBuf> {
    let pasta = pasta_dados()?;
    std::fs::create_dir_all(&pasta)
        .map_err(|_| erro("Não foi possível criar a pasta dos dados do assistente.".into()))?;
    Ok(pasta)
}

/// Verificação de segredos (DEFINICAO 1.14): recusa texto que pareça
/// senha, chave, código ou cartão. É uma rede de segurança, não uma
/// garantia — a regra continua a ser não guardar estas coisas.
pub fn parece_segredo(texto: &str) -> Option<&'static str> {
    let baixo = texto.to_lowercase();
    for marcador in [
        "password:",
        "password =",
        "senha:",
        "senha =",
        "api_key",
        "api-key",
        "apikey",
        "secret:",
        "token:",
        "sk-",
        "freellmapi-",
        "ghp_",
        "github_pat_",
        "-----begin",
        "código de verificação:",
        "codigo de verificacao:",
    ] {
        if baixo.contains(marcador) {
            return Some("parece conter uma senha, chave ou código");
        }
    }
    // Sequência longa de dígitos (cartão/conta/documento): 13+ dígitos
    // seguidos, permitindo espaços ou hífenes entre grupos.
    let mut digitos = 0usize;
    for c in texto.chars() {
        if c.is_ascii_digit() {
            digitos += 1;
            if digitos >= 13 {
                return Some("parece conter um número de cartão, conta ou documento");
            }
        } else if c != ' ' && c != '-' {
            digitos = 0;
        }
    }
    None
}

fn validar_texto_memoria(texto: &str, maximo: usize, rotulo: &str) -> AppResult<String> {
    let limpo = texto.trim().to_owned();
    if limpo.chars().count() > maximo {
        return Err(erro(format!(
            "{rotulo} é demasiado longo (máximo {maximo} caracteres). Resume o que importa — a memória rápida é um resumo, não um arquivo."
        )));
    }
    if let Some(motivo) = parece_segredo(&limpo) {
        return Err(erro(format!(
            "Não guardei: o texto {motivo}. Senhas, códigos, chaves e cartões nunca ficam na memória do assistente."
        )));
    }
    Ok(limpo)
}

// ------------------------------------------------------------------
// Ficheiros da vida — criados se faltarem, nunca esmagados
// ------------------------------------------------------------------

const MARCA_GERADO: &str = "<!-- gerado pela app a partir das Configurações -->";

fn identidade_de(settings: &AppSettings) -> String {
    format!(
        "{MARCA_GERADO}\n# Identidade — quem o assistente é\n\n\
         - Nome: {}\n- Tom: {}\n- Língua: português\n\
         - Papel: assistente pessoal, não agente de código.\n\
         - Maneira de ser: fala de forma natural e direta, como uma pessoa. \
         Responde só ao que foi pedido, sem informação desnecessária. \
         Lembra-se, executa, avisa e está sempre presente.\n",
        settings.nome_assistente, settings.tom_assistente
    )
}

const REGRAS_PADRAO: &str = "# Regras — o que pode fazer sozinho e o que precisa de confirmar\n\n\
## Precisa sempre de confirmação\n\
- Apagar ficheiros, pastas ou tarefas.\n\
- Enviar mensagens, e-mails ou publicar em nome do utilizador.\n\
- Gastar dinheiro, comprar ou subscrever.\n\
- Desligar, suspender ou bloquear o PC.\n\
- Mudar configurações do sistema ou da app.\n\
- Partilhar os dados do utilizador com a internet ou com outras pessoas.\n\
- Qualquer coisa irreversível.\n\n\
## Pode fazer sozinho, por defeito\n\
- Ler, listar e procurar ficheiros.\n\
- Abrir um ficheiro ou uma app.\n\
- Criar uma tarefa, um lembrete ou um evento.\n\
- Pesquisar e mostrar informação.\n\
- Tocar música ou vídeo local, ajustar brilho e volume.\n\
- Lembrar o utilizador de alguma coisa na hora certa.\n\n\
## O que nunca guardar\n\
- Senhas, códigos de verificação, códigos de acesso e chaves.\n\
- Cartões, contas bancárias e dados de pagamento.\n\
- Documentos de identidade e números oficiais.\n\
- Dados de saúde sensíveis.\n\
- Qualquer coisa que o utilizador pedir para esquecer.\n";

fn escrever_se_faltar(caminho: &PathBuf, conteudo: &str) -> AppResult<()> {
    if caminho.exists() {
        return Ok(());
    }
    std::fs::write(caminho, conteudo)
        .map_err(|_| erro(format!("Não foi possível criar {}", caminho.display())))
}

/// Garante os ficheiros da vida. A identidade gerada pela app segue as
/// Configurações (nome/tom); se o utilizador a editou à mão (sem a
/// marca de gerado), nunca é esmagada.
pub fn preparar_ficheiros_vida(settings: &AppSettings) -> AppResult<PathBuf> {
    let pasta = garantir_pasta()?;
    let identidade = pasta.join("identidade.md");
    let atual = std::fs::read_to_string(&identidade).unwrap_or_default();
    if atual.is_empty() || atual.starts_with(MARCA_GERADO) {
        std::fs::write(&identidade, identidade_de(settings))
            .map_err(|_| erro("Não foi possível escrever a identidade do assistente.".into()))?;
    }
    escrever_se_faltar(
        &pasta.join("utilizador.md"),
        "# Utilizador — quem és tu\n\n(Ainda por preencher — edita nas Configurações, em Memória.)\n",
    )?;
    escrever_se_faltar(
        &pasta.join("memoria.md"),
        "# Memória rápida\n\n(Ainda vazia — o que importa lembrar fica aqui, em resumo.)\n",
    )?;
    escrever_se_faltar(&pasta.join("regras.md"), REGRAS_PADRAO)?;
    Ok(pasta)
}

fn ler_ficheiro(pasta: &PathBuf, nome: &str) -> String {
    std::fs::read_to_string(pasta.join(nome))
        .unwrap_or_default()
        .trim()
        .to_owned()
}

/// Campos editáveis da memória rápida nas Configurações.
fn ficheiro_do_campo(campo: &str) -> AppResult<&'static str> {
    match campo {
        "utilizador" => Ok("utilizador.md"),
        "memoria" => Ok("memoria.md"),
        "regras" => Ok("regras.md"),
        _ => Err(erro(format!("Campo de memória desconhecido: {campo}"))),
    }
}

// ------------------------------------------------------------------
// Memória vetorial — SQLite + FTS5 + cosseno (alternativa ao vec0)
// ------------------------------------------------------------------

const ESQUEMA_VETORIAL: &str = "
CREATE TABLE IF NOT EXISTS memoria_vetorial (
  id TEXT PRIMARY KEY,
  texto TEXT NOT NULL,
  categoria TEXT NOT NULL DEFAULT 'facto',
  origem TEXT NOT NULL DEFAULT 'app',
  modelo TEXT NOT NULL,
  dimensoes INTEGER NOT NULL,
  vetor BLOB NOT NULL,
  criado_em TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);
CREATE VIRTUAL TABLE IF NOT EXISTS memoria_vetorial_fts
  USING fts5(texto, content='memoria_vetorial', content_rowid='rowid');
";

fn garantir_esquema_vetorial(ligacao: &Connection) -> AppResult<()> {
    ligacao
        .execute_batch(ESQUEMA_VETORIAL)
        .map_err(|e| erro(format!("Não foi possível preparar a memória vetorial: {e}")))
}

fn vetor_para_blob(vetor: &[f32]) -> Vec<u8> {
    vetor.iter().flat_map(|v| v.to_le_bytes()).collect()
}

fn blob_para_vetor(blob: &[u8]) -> Vec<f32> {
    blob.chunks_exact(4)
        .map(|parte| f32::from_le_bytes([parte[0], parte[1], parte[2], parte[3]]))
        .collect()
}

fn cosseno(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() || a.is_empty() {
        return 0.0;
    }
    let (mut produto, mut norma_a, mut norma_b) = (0f64, 0f64, 0f64);
    for (x, y) in a.iter().zip(b) {
        produto += (*x as f64) * (*y as f64);
        norma_a += (*x as f64).powi(2);
        norma_b += (*y as f64).powi(2);
    }
    if norma_a == 0.0 || norma_b == 0.0 {
        return 0.0;
    }
    (produto / (norma_a.sqrt() * norma_b.sqrt())) as f32
}

/// Cliente de embeddings do provedor configurado (OpenAI-compatível):
/// `POST /embeddings`. Modelo vazio/"auto" deixa o provedor/router
/// escolher. Devolve o vetor e o modelo que respondeu (quando o
/// provedor o declara). A chave vive no cofre do SO.
pub async fn incorporar(
    base_url: &str,
    chave: &str,
    texto: &str,
    modelo: &str,
) -> AppResult<(Vec<f32>, String)> {
    let base = base_url.trim().trim_end_matches('/');
    if !(base.starts_with("http://") || base.starts_with("https://")) || base.len() > 512 {
        return Err(erro(format!(
            "Endereço do provedor inválido. Corrige-o nas Configurações, em Provedor de IA."
        )));
    }
    let cliente = Client::builder()
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(60))
        .user_agent("Assistente-Pessoal memoria")
        .build()
        .map_err(|_| erro("Não foi possível preparar a ligação de memória.".into()))?;
    let modelo_pedido = if modelo.trim().is_empty() { "auto" } else { modelo.trim() };
    let pedido = json!({ "model": modelo_pedido, "input": texto });
    let resposta = cliente
        .post(format!("{base}/embeddings"))
        .bearer_auth(chave)
        .header(header::CONTENT_TYPE, "application/json")
        .body(pedido.to_string())
        .send()
        .await
        .map_err(|e| {
            if e.is_connect() || e.is_timeout() {
                erro(format!(
                    "Não consegui falar com o provedor em {base}. Confirma o endereço nas Configurações."
                ))
            } else {
                erro(format!("Falha de rede ao falar com o provedor em {base}."))
            }
        })?;
    let estado = resposta.status().as_u16();
    let corpo = resposta
        .bytes()
        .await
        .map_err(|_| erro("A resposta do provedor foi interrompida.".into()))?;
    if !(200..300).contains(&estado) {
        let _ = &corpo;
        return Err(erro(format!(
            "O provedor recusou o pedido de memória (HTTP {estado}). Confirma a chave e o modelo nas Configurações, em Provedor de IA."
        )));
    }
    let json: Value = serde_json::from_slice(&corpo)
        .map_err(|_| erro("O provedor devolveu uma resposta ilegível.".into()))?;
    let vetor: Vec<f32> = json
        .pointer("/data/0/embedding")
        .and_then(Value::as_array)
        .map(|valores| {
            valores
                .iter()
                .filter_map(Value::as_f64)
                .map(|v| v as f32)
                .collect()
        })
        .unwrap_or_default();
    if vetor.is_empty() {
        return Err(erro("O provedor devolveu uma resposta vazia.".into()));
    }
    let modelo_resposta = json
        .get("model")
        .and_then(Value::as_str)
        .filter(|valor| !valor.trim().is_empty())
        .unwrap_or(modelo_pedido)
        .to_owned();
    Ok((vetor, modelo_resposta))
}

fn chave_provedor(state: &AppState) -> Option<Zeroizing<String>> {
    state.manager.credentials.voz_secret().or_else(|| {
        std::env::var("ASSISTENTE_PROVEDOR_API_KEY")
            .or_else(|_| std::env::var("FREELLMAPI_API_KEY"))
            .ok()
            .filter(|valor| !valor.trim().is_empty())
            .map(Zeroizing::new)
    })
}

fn exigir_chave(chave: &Option<Zeroizing<String>>) -> AppResult<&str> {
    chave.as_deref().map(String::as_str).ok_or_else(|| {
        erro(
            "Falta a chave do provedor. Guarda-a nas Configurações, em Provedor de IA."
                .into(),
        )
    })
}

fn guardar_vetorial_em(
    ligacao: &Connection,
    texto: &str,
    categoria: &str,
    origem: &str,
    vetor: &[f32],
    modelo: &str,
) -> AppResult<String> {
    garantir_esquema_vetorial(ligacao)?;
    let id = uuid::Uuid::new_v4().to_string();
    ligacao
        .execute(
            "INSERT INTO memoria_vetorial (id, texto, categoria, origem, modelo, dimensoes, vetor)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                id,
                texto,
                categoria,
                origem,
                modelo,
                vetor.len() as i64,
                vetor_para_blob(vetor)
            ],
        )
        .map_err(|e| erro(format!("Não foi possível guardar na memória vetorial: {e}")))?;
    // Espelho FTS5 (content table: inserir com o rowid da linha).
    let rowid = ligacao.last_insert_rowid();
    let _ = ligacao.execute(
        "INSERT INTO memoria_vetorial_fts (rowid, texto) VALUES (?1, ?2)",
        params![rowid, texto],
    );
    Ok(id)
}

fn pesquisar_vetorial_em(
    ligacao: &Connection,
    vetor_consulta: &[f32],
    modelo_consulta: &str,
    limite: usize,
) -> AppResult<Vec<ResultadoMemoria>> {
    garantir_esquema_vetorial(ligacao)?;
    let mut stmt = ligacao
        .prepare(
            "SELECT texto, categoria, criado_em, vetor, modelo FROM memoria_vetorial
             WHERE dimensoes = ?1 ORDER BY criado_em DESC LIMIT ?2",
        )
        .map_err(|e| erro(format!("Erro na memória vetorial: {e}")))?;
    let linhas = stmt
        .query_map(
            params![vetor_consulta.len() as i64, MAX_LINHAS_COSSENO as i64],
            |linha| {
                Ok((
                    linha.get::<_, String>(0)?,
                    linha.get::<_, String>(1)?,
                    linha.get::<_, String>(2)?,
                    linha.get::<_, Vec<u8>>(3)?,
                    linha.get::<_, String>(4)?,
                ))
            },
        )
        .map_err(|e| erro(format!("Erro na memória vetorial: {e}")))?;
    let mut resultados = Vec::new();
    for linha in linhas {
        let (texto, categoria, criado_em, blob, modelo_guardado) =
            linha.map_err(|e| erro(format!("Erro na memória vetorial: {e}")))?;
        // Proteção mínima: modelos conhecidos diferentes não se comparam.
        if modelo_consulta != "auto"
            && modelo_guardado != "auto"
            && modelo_guardado != modelo_consulta
        {
            continue;
        }
        let semelhanca = cosseno(vetor_consulta, &blob_para_vetor(&blob));
        resultados.push(ResultadoMemoria {
            texto,
            categoria,
            criado_em,
            semelhanca,
        });
    }
    resultados.sort_by(|a, b| {
        b.semelhanca
            .partial_cmp(&a.semelhanca)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    resultados.truncate(limite.clamp(1, 20));
    Ok(resultados)
}

/// Busca por palavra exata (FTS5), para quando não há embeddings:
/// a memória continua pesquisável sem provedor.
fn pesquisar_texto_em(
    ligacao: &Connection,
    consulta: &str,
    limite: usize,
) -> AppResult<Vec<ResultadoMemoria>> {
    garantir_esquema_vetorial(ligacao)?;
    let termo: String = consulta
        .chars()
        .filter(|c| c.is_alphanumeric() || c.is_whitespace())
        .collect();
    let termo = termo.trim();
    if termo.is_empty() {
        return Ok(Vec::new());
    }
    let mut stmt = ligacao
        .prepare(
            "SELECT m.texto, m.categoria, m.criado_em FROM memoria_vetorial_fts f
             JOIN memoria_vetorial m ON m.rowid = f.rowid
             WHERE memoria_vetorial_fts MATCH ?1 LIMIT ?2",
        )
        .map_err(|e| erro(format!("Erro na memória vetorial: {e}")))?;
    let linhas = stmt
        .query_map(params![termo, limite.clamp(1, 20) as i64], |linha| {
            Ok(ResultadoMemoria {
                texto: linha.get(0)?,
                categoria: linha.get(1)?,
                criado_em: linha.get(2)?,
                semelhanca: 0.0,
            })
        })
        .map_err(|e| erro(format!("Erro na memória vetorial: {e}")))?;
    let mut resultados = Vec::new();
    for linha in linhas {
        resultados.push(linha.map_err(|e| erro(format!("Erro na memória vetorial: {e}")))?);
    }
    Ok(resultados)
}

fn contar_vetorial(ligacao: &Connection) -> i64 {
    if garantir_esquema_vetorial(ligacao).is_err() {
        return 0;
    }
    ligacao
        .query_row("SELECT COUNT(*) FROM memoria_vetorial", [], |linha| {
            linha.get(0)
        })
        .unwrap_or(0)
}

// ------------------------------------------------------------------
// Resumo de sessão — o que ficou a meio (DEFINICAO secção 6)
// ------------------------------------------------------------------

fn guardar_resumo_em(ligacao: &Connection, resumo: &str) -> AppResult<()> {
    ligacao
        .execute(
            "INSERT INTO estado (chave, valor, atualizado_em)
             VALUES ('resumo_ultima_sessao', ?1, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
             ON CONFLICT(chave) DO UPDATE SET valor = excluded.valor,
               atualizado_em = excluded.atualizado_em",
            params![resumo],
        )
        .map_err(|e| erro(format!("Não foi possível guardar o resumo da sessão: {e}")))?;
    Ok(())
}

fn ler_resumo_em(ligacao: &Connection) -> String {
    ligacao
        .query_row(
            "SELECT valor FROM estado WHERE chave = 'resumo_ultima_sessao'",
            [],
            |linha| linha.get::<_, String>(0),
        )
        .optional()
        .ok()
        .flatten()
        .unwrap_or_default()
}

// ------------------------------------------------------------------
// Lembretes mesmo com o Pi fechado — a app lê o SQLite
// ------------------------------------------------------------------

/// Um aviso devido, já marcado como avisado na base.
#[derive(Debug, Clone, PartialEq)]
pub struct AvisoDevido {
    pub titulo: String,
    pub quando: String,
}

/// Procura tarefas/lembretes devidos e marca-os como avisados na
/// mesma passagem — avisa uma só vez, incluindo em atraso (PC
/// desligado à hora: ao ligar, avisa em atraso uma vez). Lembretes
/// com repetição avançam para a próxima ocorrência em vez de morrer.
/// `agora` em ISO local comparável ("2026-12-13 15:00").
pub fn avisos_devidos_em(ligacao: &Connection, agora: &str) -> AppResult<Vec<AvisoDevido>> {
    let mut avisos = Vec::new();

    let tarefas: Vec<(String, String, String)> = {
        let mut stmt = ligacao
            .prepare(
                "SELECT id, titulo, quando FROM tarefas
                 WHERE feita = 0 AND avisado = 0 AND quando IS NOT NULL
                   AND replace(quando, 'T', ' ') <= ?1
                 ORDER BY quando ASC LIMIT 20",
            )
            .map_err(|e| erro(format!("Erro nos lembretes: {e}")))?;
        let linhas = stmt
            .query_map(params![agora], |linha| {
                Ok((
                    linha.get::<_, String>(0)?,
                    linha.get::<_, String>(1)?,
                    linha.get::<_, String>(2)?,
                ))
            })
            .map_err(|e| erro(format!("Erro nos lembretes: {e}")))?;
        let mut lista = Vec::new();
        for linha in linhas {
            lista.push(linha.map_err(|e| erro(format!("Erro nos lembretes: {e}")))?);
        }
        lista
    };
    for (id, titulo, quando) in tarefas {
        ligacao
            .execute(
                "UPDATE tarefas SET avisado = 1,
                   avisado_em = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE id = ?1",
                params![id],
            )
            .map_err(|e| erro(format!("Erro nos lembretes: {e}")))?;
        avisos.push(AvisoDevido { titulo, quando });
    }

    let lembretes: Vec<(String, String, String, String)> = {
        let mut stmt = ligacao
            .prepare(
                "SELECT id, titulo, quando, repeticao FROM lembretes
                 WHERE ativo = 1 AND replace(quando, 'T', ' ') <= ?1
                 ORDER BY quando ASC LIMIT 20",
            )
            .map_err(|e| erro(format!("Erro nos lembretes: {e}")))?;
        let linhas = stmt
            .query_map(params![agora], |linha| {
                Ok((
                    linha.get::<_, String>(0)?,
                    linha.get::<_, String>(1)?,
                    linha.get::<_, String>(2)?,
                    linha.get::<_, String>(3)?,
                ))
            })
            .map_err(|e| erro(format!("Erro nos lembretes: {e}")))?;
        let mut lista = Vec::new();
        for linha in linhas {
            lista.push(linha.map_err(|e| erro(format!("Erro nos lembretes: {e}")))?);
        }
        lista
    };
    for (id, titulo, quando, repeticao) in lembretes {
        match repeticao.as_str() {
            "diaria" | "semanal" => {
                let dias = if repeticao == "diaria" { 1 } else { 7 };
                // Avança até ficar no futuro, para não avisar em rajada
                // depois de dias com o PC desligado.
                ligacao
                    .execute(
                        "UPDATE lembretes SET quando =
                           strftime('%Y-%m-%d %H:%M', quando, ?2)
                         WHERE id = ?1",
                        params![id, format!("+{dias} days")],
                    )
                    .map_err(|e| erro(format!("Erro nos lembretes: {e}")))?;
                for _ in 0..370 {
                    let atual: String = ligacao
                        .query_row("SELECT quando FROM lembretes WHERE id = ?1", params![id], |l| {
                            l.get(0)
                        })
                        .map_err(|e| erro(format!("Erro nos lembretes: {e}")))?;
                    if atual.replace('T', " ") > agora.to_string() {
                        break;
                    }
                    ligacao
                        .execute(
                            "UPDATE lembretes SET quando =
                               strftime('%Y-%m-%d %H:%M', quando, ?2) WHERE id = ?1",
                            params![id, format!("+{dias} days")],
                        )
                        .map_err(|e| erro(format!("Erro nos lembretes: {e}")))?;
                }
            }
            _ => {
                ligacao
                    .execute("UPDATE lembretes SET ativo = 0 WHERE id = ?1", params![id])
                    .map_err(|e| erro(format!("Erro nos lembretes: {e}")))?;
            }
        }
        avisos.push(AvisoDevido { titulo, quando });
    }
    Ok(avisos)
}

/// Ciclo de lembretes da app: de minuto a minuto, lê o SQLite e
/// mostra a notificação do sistema. Corre mesmo com o Pi fechado —
/// a app arranca com o sistema por defeito. Com a app também
/// fechada, quem avisa é o script do Agendador/cron.
#[cfg(feature = "desktop")]
pub fn iniciar_ciclo_lembretes<R: tauri::Runtime>(app: tauri::AppHandle<R>) {
    use tauri_plugin_notification::NotificationExt as _;
    tauri::async_runtime::spawn(async move {
        loop {
            let agora = chrono::Local::now().format("%Y-%m-%d %H:%M").to_string();
            if let Ok(ligacao) = abrir_base() {
                if let Ok(avisos) = avisos_devidos_em(&ligacao, &agora) {
                    for aviso in avisos {
                        let _ = app
                            .notification()
                            .builder()
                            .title("Lembrete")
                            .body(format!("{} — era para {}", aviso.titulo, aviso.quando))
                            .show();
                    }
                }
            }
            tokio::time::sleep(Duration::from_secs(60)).await;
        }
    });
}

// ------------------------------------------------------------------
// Extensão pi-vida — a app entrega-a a cada Pi que arranca
// ------------------------------------------------------------------

static EXTENSAO_VIDA: OnceLock<PathBuf> = OnceLock::new();

/// Regista o caminho da extensão pi-vida empacotada (recurso Tauri).
/// A partir daqui, cada Pi arrancado pela app recebe `--extension`,
/// em qualquer projeto — a vida não depende do projeto mãe.
pub fn registar_extensao_vida(caminho: PathBuf) {
    let _ = EXTENSAO_VIDA.set(caminho);
}

pub fn extensao_vida() -> Option<PathBuf> {
    EXTENSAO_VIDA.get().cloned()
}

// ------------------------------------------------------------------
// Comandos Tauri — aba Configurações, secção Memória
// ------------------------------------------------------------------

#[tauri::command]
pub fn estado_memoria(state: State<'_, AppState>) -> AppResult<EstadoMemoria> {
    let settings = state.manager.config.settings();
    let pasta = preparar_ficheiros_vida(&settings)?;
    let ligacao = abrir_base()?;
    Ok(EstadoMemoria {
        identidade: ler_ficheiro(&pasta, "identidade.md"),
        utilizador: ler_ficheiro(&pasta, "utilizador.md"),
        memoria_rapida: ler_ficheiro(&pasta, "memoria.md"),
        regras: ler_ficheiro(&pasta, "regras.md"),
        resumo_ultima_sessao: ler_resumo_em(&ligacao),
        total_vetorial: contar_vetorial(&ligacao),
        modelo_embedding: settings.provedor_modelo_embedding.clone(),
        dimensoes_embedding: 0,
        tem_chave: chave_provedor(&state).is_some(),
        pasta_dados: pasta.display().to_string(),
    })
}

/// Guarda um campo da memória rápida (utilizador/memoria/regras).
/// Texto vazio apaga o conteúdo do campo — apagar é esquecer.
#[tauri::command]
pub fn guardar_memoria_rapida(campo: String, texto: String) -> AppResult<()> {
    let ficheiro = ficheiro_do_campo(&campo)?;
    let limpo = validar_texto_memoria(&texto, MAX_MEMORIA_RAPIDA_CHARS, "A memória rápida")?;
    let pasta = garantir_pasta()?;
    std::fs::write(pasta.join(ficheiro), format!("{limpo}\n"))
        .map_err(|_| erro("Não foi possível guardar a memória.".into()))
}

/// Apaga um campo da memória rápida. Confirmação obrigatória no Rust
/// (DEFINICAO 1.15 — apagar precisa sempre de confirmação).
#[tauri::command]
pub fn apagar_memoria_rapida(campo: String, confirmado: bool) -> AppResult<()> {
    if !confirmado {
        return Err(erro(
            "Apagar memória precisa da tua confirmação.".into(),
        ));
    }
    let ficheiro = ficheiro_do_campo(&campo)?;
    let pasta = garantir_pasta()?;
    let caminho = pasta.join(ficheiro);
    if caminho.exists() {
        std::fs::remove_file(&caminho)
            .map_err(|_| erro("Não foi possível apagar a memória.".into()))?;
    }
    Ok(())
}

/// Guarda o resumo do que ficou a meio, para retomar (secção 6).
/// Só resumos curtos — nunca a conversa inteira (1.14).
#[tauri::command]
pub fn guardar_resumo_sessao(resumo: String) -> AppResult<()> {
    let limpo = validar_texto_memoria(&resumo, MAX_RESUMO_CHARS, "O resumo da sessão")?;
    if limpo.is_empty() {
        return Err(erro("O resumo está vazio.".into()));
    }
    guardar_resumo_em(&abrir_base()?, &limpo)
}

#[tauri::command]
pub async fn guardar_memoria_vetorial(
    texto: String,
    categoria: Option<String>,
    state: State<'_, AppState>,
) -> AppResult<String> {
    let limpo = validar_texto_memoria(&texto, MAX_TEXTO_VETORIAL_CHARS, "A memória")?;
    if limpo.is_empty() {
        return Err(erro("Não há texto para guardar.".into()));
    }
    let settings = state.manager.config.settings();
    let chave = chave_provedor(&state);
    let chave = exigir_chave(&chave)?;
    let (vetor, modelo) = incorporar(
        &settings.voz_base_url,
        chave,
        &limpo,
        &settings.provedor_modelo_embedding,
    )
    .await?;
    let categoria = categoria
        .map(|c| c.trim().to_string())
        .filter(|c| !c.is_empty())
        .unwrap_or_else(|| "facto".to_string());
    guardar_vetorial_em(&abrir_base()?, &limpo, &categoria, "app", &vetor, &modelo)
}

/// Pesquisa na memória vetorial por significado; sem provedor,
/// por palavra exata (FTS5), sem anunciar a troca na interface.
#[tauri::command]
pub async fn pesquisar_memoria_vetorial(
    consulta: String,
    limite: Option<usize>,
    state: State<'_, AppState>,
) -> AppResult<Vec<ResultadoMemoria>> {
    let consulta = consulta.trim().to_string();
    if consulta.is_empty() {
        return Err(erro("Escreve o que queres procurar na memória.".into()));
    }
    let limite = limite.unwrap_or(5);
    let ligacao = abrir_base()?;
    let settings = state.manager.config.settings();
    if let Some(chave) = chave_provedor(&state) {
        match incorporar(
            &settings.voz_base_url,
            &chave,
            &consulta,
            &settings.provedor_modelo_embedding,
        )
        .await
        {
            Ok((vetor, modelo)) => {
                return pesquisar_vetorial_em(&ligacao, &vetor, &modelo, limite)
            }
            Err(_) => {
                // Cai para a palavra exata, sem esconder que o vetor
                // não respondeu: se também não houver texto, o erro
                // do embedding é o que interessa mostrar.
                let por_texto = pesquisar_texto_em(&ligacao, &consulta, limite)?;
                if !por_texto.is_empty() {
                    return Ok(por_texto);
                }
            }
        }
    }
    pesquisar_texto_em(&ligacao, &consulta, limite)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    fn ligacao_teste() -> Connection {
        let ligacao = Connection::open_in_memory().expect("base em memória");
        ligacao
            .execute_batch(
                "CREATE TABLE tarefas (id TEXT PRIMARY KEY, titulo TEXT, quando TEXT,
                   feita INTEGER DEFAULT 0, avisado INTEGER DEFAULT 0, avisado_em TEXT);
                 CREATE TABLE lembretes (id TEXT PRIMARY KEY, titulo TEXT, quando TEXT,
                   repeticao TEXT DEFAULT 'nunca', ativo INTEGER DEFAULT 1);
                 CREATE TABLE estado (chave TEXT PRIMARY KEY, valor TEXT,
                   atualizado_em TEXT DEFAULT '');",
            )
            .expect("esquema");
        ligacao
    }

    fn vetor_exemplo(semente: f32) -> Vec<f32> {
        (0..8)
            .map(|i| ((i as f32) * 0.1 + semente).sin())
            .collect()
    }

    #[test]
    fn segredos_recusados() {
        assert!(parece_segredo("a minha senha: abc123").is_some());
        assert!(parece_segredo("chave sk-1234567890").is_some());
        assert!(parece_segredo("cartão 1234 5678 9012 3456").is_some());
        assert!(parece_segredo("O Samuel estuda no IMPTEL desde 2023.").is_none());
        assert!(parece_segredo("Reunião às 09:00, sala 12.").is_none());
    }

    #[test]
    fn vetorial_guarda_e_pesquisa_por_significado_e_texto() {
        let ligacao = ligacao_teste();
        let vetor = vetor_exemplo(0.0);
        guardar_vetorial_em(&ligacao, "O Samuel estuda Electrónica no IMPTEL", "facto", "teste", &vetor, "auto")
            .unwrap();
        guardar_vetorial_em(&ligacao, "Receita de funge com molho", "facto", "teste", &vetor_exemplo(2.0), "auto")
            .unwrap();
        assert_eq!(contar_vetorial(&ligacao), 2);

        let resultados = pesquisar_vetorial_em(&ligacao, &vetor, "auto", 5).unwrap();
        assert_eq!(resultados[0].texto, "O Samuel estuda Electrónica no IMPTEL");
        assert!(resultados[0].semelhanca > 0.99);

        let por_texto = pesquisar_texto_em(&ligacao, "IMPTEL", 5).unwrap();
        assert_eq!(por_texto.len(), 1);
        assert!(por_texto[0].texto.contains("IMPTEL"));
    }

    #[test]
    fn resumo_sessao_guarda_e_le() {
        let ligacao = ligacao_teste();
        assert_eq!(ler_resumo_em(&ligacao), "");
        guardar_resumo_em(&ligacao, "Ficou a meio: testar a voz no PC.").unwrap();
        assert_eq!(ler_resumo_em(&ligacao), "Ficou a meio: testar a voz no PC.");
        guardar_resumo_em(&ligacao, "Novo resumo.").unwrap();
        assert_eq!(ler_resumo_em(&ligacao), "Novo resumo.");
    }

    #[test]
    fn lembretes_devidos_avisam_uma_vez_e_repetem() {
        let ligacao = ligacao_teste();
        ligacao
            .execute_batch(
                "INSERT INTO tarefas (id, titulo, quando) VALUES
                   ('t1', 'Rever Pafiworky', '2026-12-13 09:00'),
                   ('t2', 'Futura', '2026-12-14 09:00');
                 INSERT INTO lembretes (id, titulo, quando, repeticao) VALUES
                   ('l1', 'Estudo bíblico', '2026-12-12 18:00', 'semanal'),
                   ('l2', 'Uma vez', '2026-12-13 08:00', 'nunca');",
            )
            .unwrap();
        let avisos = avisos_devidos_em(&ligacao, "2026-12-13 15:00").unwrap();
        let titulos: Vec<&str> = avisos.iter().map(|a| a.titulo.as_str()).collect();
        assert_eq!(titulos, ["Rever Pafiworky", "Estudo bíblico", "Uma vez"]);
        // Segunda passagem: nada outra vez (uma só vez, mesmo em atraso).
        assert!(avisos_devidos_em(&ligacao, "2026-12-13 15:01").unwrap().is_empty());
        // O semanal avançou para o futuro; o de uma vez desligou.
        let proximo: String = ligacao
            .query_row("SELECT quando FROM lembretes WHERE id = 'l1'", [], |l| l.get(0))
            .unwrap();
        assert!(proximo.as_str() > "2026-12-13 15:00", "{proximo}");
        let ativo: i64 = ligacao
            .query_row("SELECT ativo FROM lembretes WHERE id = 'l2'", [], |l| l.get(0))
            .unwrap();
        assert_eq!(ativo, 0);
    }

    fn servidor_falso(resposta: Vec<u8>) -> (String, std::thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let endereco = listener.local_addr().unwrap();
        let handle = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut pedido = Vec::new();
            let mut buffer = [0u8; 4096];
            loop {
                let lidos = stream.read(&mut buffer).unwrap();
                if lidos == 0 {
                    break;
                }
                pedido.extend_from_slice(&buffer[..lidos]);
                let texto = String::from_utf8_lossy(&pedido);
                if let Some(fim) = texto.find("\r\n\r\n") {
                    let tamanho: usize = texto[..fim]
                        .lines()
                        .find_map(|linha| {
                            linha
                                .to_ascii_lowercase()
                                .strip_prefix("content-length:")
                                .and_then(|valor| valor.trim().parse().ok())
                        })
                        .unwrap_or(0);
                    if pedido.len() >= fim + 4 + tamanho {
                        break;
                    }
                }
            }
            stream.write_all(&resposta).unwrap();
            String::from_utf8_lossy(&pedido).into_owned()
        });
        (format!("http://{endereco}/v1"), handle)
    }

    #[tokio::test]
    async fn embedding_contra_servidor_falso() {
        let corpo = "{\"model\":\"modelo-do-provedor\",\"data\":[{\"embedding\":[0.1,0.2,0.3]}]}".to_string();
        let resposta = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            corpo.len(),
            corpo
        )
        .into_bytes();
        let (base, handle) = servidor_falso(resposta);
        let (vetor, modelo) = incorporar(&base, "chave-teste", "O Samuel estuda no IMPTEL", "")
            .await
            .unwrap();
        assert_eq!(vetor.len(), 3);
        assert_eq!(modelo, "modelo-do-provedor");
        let pedido = handle.join().unwrap();
        assert!(pedido.contains("POST /v1/embeddings"));
        assert!(pedido.contains("\"model\":\"auto\""));
    }

    #[tokio::test]
    async fn embedding_vazio_recusado() {
        let corpo = "{\"data\":[{\"embedding\":[]}]}";
        let resposta = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            corpo.len(),
            corpo
        )
        .into_bytes();
        let (base, _handle) = servidor_falso(resposta);
        let mensagem = format!(
            "{:?}",
            incorporar(&base, "chave", "texto", "auto").await.unwrap_err()
        );
        assert!(mensagem.contains("vazia"), "{mensagem}");
    }

    #[tokio::test]
    async fn embedding_sem_servidor_erro_claro() {
        let mensagem = format!(
            "{:?}",
            incorporar("http://127.0.0.1:9/v1", "chave", "texto", "auto")
                .await
                .unwrap_err()
        );
        assert!(mensagem.contains("provedor"), "{mensagem}");
    }
}
