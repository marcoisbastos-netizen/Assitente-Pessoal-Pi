//! Biblioteca-loja (correção de Samuel, 2026-12-13): repositório de
//! funções, skills e plugins para baixar e usar no Pi, simples como
//! instalar uma app numa loja. Fontes reais verificadas:
//! - Packages do Pi (pi.dev/packages): extensões/skills publicadas
//!   no npm; instalam-se com `pi install npm:<pacote>`. A pesquisa
//!   usa a API pública do registo npm (sem chave).
//! - Skills (skills.sh, diretório da Vercel): cada skill é uma pasta
//!   com SKILL.md num repositório GitHub; instala-se com
//!   `npx skills add <owner/repo> --skill <nome>`.
//! - Coleções GitHub já usadas: emilkowalski/skills e
//!   ConardLi/garden-skills (SKILL.md em raw.githubusercontent.com).
//!
//! Instalação sem terminal para o utilizador: a app busca o ficheiro
//! de instruções (SKILL.md/README) e entrega-o ao Pi pelo chat, com
//! o pedido para ele instalar e confirmar. Confirmação do utilizador
//! antes de instalar (DEFINICAO 1.15) é feita na interface.

use std::time::Duration;

use serde_json::Value;
use tauri::State;

use crate::agenda::abrir_base;
use crate::commands::AppState;
use crate::error::{AppError, AppResult};
use crate::models::{InstalacaoBiblioteca, ItemLoja};

const LIMITE_INSTRUCOES: usize = 200 * 1024;
const LIMITE_PESQUISA: usize = 2 * 1024 * 1024;

/// Catálogo inicial curado, só itens reais das fontes acima.
fn catalogo() -> Vec<ItemLoja> {
    let skill = |id: &str, nome: &str, descricao: &str, repo: &str, pasta: &str| ItemLoja {
        id: id.into(),
        nome: nome.into(),
        descricao: descricao.into(),
        fonte: "Skills · GitHub".into(),
        tipo: "skill".into(),
        instrucoes_url: format!(
            "https://raw.githubusercontent.com/{repo}/main/skills/{pasta}/SKILL.md"
        ),
        comando: format!("npx skills add {repo} --skill {pasta} -y"),
        pagina_url: format!("https://github.com/{repo}"),
        nota: String::new(),
        confirmacao_reforcada: false,
    };
    vec![
        ItemLoja {
            id: "npm:pi-code".into(),
            nome: "pi-code".into(),
            descricao: "Dá ao Pi a experiência do Claude Code: skills, comandos, hooks, MCP, subagentes, memória e objetivos.".into(),
            fonte: "Packages do Pi · npm".into(),
            tipo: "plugin".into(),
            instrucoes_url: "https://registry.npmjs.org/pi-code/latest".into(),
            comando: "pi install npm:pi-code".into(),
            pagina_url: "https://pi.dev/packages?name=pi-code".into(),
            nota: String::new(),
            confirmacao_reforcada: false,
        },
        ItemLoja {
            id: "npm:pi-hermes-memory".into(),
            nome: "pi-hermes-memory".into(),
            descricao: "Memória persistente para o Pi: lembra factos, correções e falhas entre sessões.".into(),
            fonte: "Packages do Pi · npm".into(),
            tipo: "plugin".into(),
            instrucoes_url: "https://registry.npmjs.org/pi-hermes-memory/latest".into(),
            comando: "pi install npm:pi-hermes-memory".into(),
            pagina_url: "https://pi.dev/packages?name=pi-hermes-memory".into(),
            nota: String::new(),
            confirmacao_reforcada: false,
        },
        // Recomendados da avaliação de 2026-12-13
        // (AVALIACAO-PROJETOS-2026-12-13.md), aprovados por Samuel.
        ItemLoja {
            id: "skill:task-observer".into(),
            nome: "Task Observer".into(),
            descricao: "Observa correções e trabalho repetido e propõe melhorias às skills. Nada muda sem aprovares.".into(),
            fonte: "Skills · GitHub".into(),
            tipo: "skill".into(),
            instrucoes_url: "https://raw.githubusercontent.com/rebelytics/one-skill-to-rule-them-all/main/skills/task-observer/SKILL.md".into(),
            comando: "npx skills add rebelytics/one-skill-to-rule-them-all --skill task-observer -y".into(),
            pagina_url: "https://github.com/rebelytics/one-skill-to-rule-them-all".into(),
            nota: "Licença CC BY 4.0.".into(),
            confirmacao_reforcada: false,
        },
        ItemLoja {
            id: "github:openartifactsai/open-artifacts".into(),
            nome: "Open Artifacts".into(),
            descricao: "Slides, documentos e quadros editáveis em ficheiros locais, criados pelo assistente.".into(),
            fonte: "GitHub · openartifactsai/open-artifacts".into(),
            tipo: "plugin".into(),
            instrucoes_url: "https://raw.githubusercontent.com/openartifactsai/open-artifacts/main/README.md".into(),
            comando: "Instalar o plugin Open Artifacts para o Pi seguindo o README (Quick start) e confirmar que abre.".into(),
            pagina_url: "https://github.com/openartifactsai/open-artifacts".into(),
            nota: "Licença Apache-2.0. Precisa de Node.js recente.".into(),
            confirmacao_reforcada: false,
        },
        ItemLoja {
            id: "ferramenta:skill-anything".into(),
            nome: "Skill Anything".into(),
            descricao: "Transforma PDF, vídeo ou áudio em pacote de estudo: notas, quiz e flashcards.".into(),
            fonte: "GitHub · SYuan03/Skill-Anything".into(),
            tipo: "ferramenta".into(),
            instrucoes_url: "https://raw.githubusercontent.com/SYuan03/Skill-Anything/main/README.md".into(),
            comando: "pip install \"skill-anything[all]\"".into(),
            pagina_url: "https://github.com/SYuan03/Skill-Anything".into(),
            nota: "Licença MIT. Precisa de Python e de um modelo para gerar o pacote.".into(),
            confirmacao_reforcada: false,
        },
        ItemLoja {
            id: "padrao:fabric".into(),
            nome: "Fabric (padrões)".into(),
            descricao: "Padrões de prompt prontos para resumir e extrair ideias de notícias e vídeos.".into(),
            fonte: "GitHub · danielmiessler/Fabric".into(),
            tipo: "padrão".into(),
            instrucoes_url: "https://raw.githubusercontent.com/danielmiessler/Fabric/main/README.md".into(),
            comando: "Descarregar só os padrões de danielmiessler/Fabric (pasta data/patterns) para a pasta de padrões do Pi, mantendo a atribuição MIT. Não instalar o programa Fabric.".into(),
            pagina_url: "https://github.com/danielmiessler/Fabric".into(),
            nota: "Licença MIT. São os padrões, não o programa.".into(),
            confirmacao_reforcada: false,
        },
        ItemLoja {
            id: "skill:education-agent-skills".into(),
            nome: "Education Agent Skills".into(),
            descricao: "Skills para ensinar melhor: planos de aula, avaliação e feedback. Escolher só algumas.".into(),
            fonte: "Skills · GitHub".into(),
            tipo: "skill".into(),
            instrucoes_url: "https://raw.githubusercontent.com/GarethManning/education-agent-skills/main/README.md".into(),
            comando: "npx skills add GarethManning/education-agent-skills -y".into(),
            pagina_url: "https://github.com/GarethManning/education-agent-skills".into(),
            nota: "Licença CC BY-SA 4.0: adaptações têm de ser partilhadas nos mesmos termos.".into(),
            confirmacao_reforcada: false,
        },
        ItemLoja {
            id: "skill:inkworks".into(),
            nome: "Inkworks".into(),
            descricao: "Desenho técnico 3D animado de máquinas, explicado fase a fase.".into(),
            fonte: "Skills · GitHub".into(),
            tipo: "skill".into(),
            instrucoes_url: "https://raw.githubusercontent.com/Moh4696/inkworks-skill/main/README.md".into(),
            comando: "npx skills add Moh4696/inkworks-skill -y".into(),
            pagina_url: "https://github.com/Moh4696/inkworks-skill".into(),
            nota: "Licença MIT.".into(),
            confirmacao_reforcada: false,
        },
        ItemLoja {
            id: "skill:stick-scene".into(),
            nome: "Stick Scene".into(),
            descricao: "Bonequinhos de palito animados para mostrar o que um produto faz.".into(),
            fonte: "Skills · GitHub".into(),
            tipo: "skill".into(),
            instrucoes_url: "https://raw.githubusercontent.com/nilbuild/stick-scene/main/README.md".into(),
            comando: "npx skills add nilbuild/stick-scene -y".into(),
            pagina_url: "https://github.com/nilbuild/stick-scene".into(),
            nota: "Licença MIT.".into(),
            confirmacao_reforcada: false,
        },
        ItemLoja {
            id: "ferramenta:agent-desktop".into(),
            nome: "agent-desktop".into(),
            descricao: "Ferramenta para o Pi usar programas do PC sem API, pela árvore de acessibilidade.".into(),
            fonte: "GitHub · vercel-labs/agent-desktop".into(),
            tipo: "ferramenta".into(),
            instrucoes_url: "https://raw.githubusercontent.com/vercel-labs/agent-desktop/main/README.md".into(),
            comando: "npm install -g agent-desktop".into(),
            pagina_url: "https://github.com/vercel-labs/agent-desktop".into(),
            nota: "Licença Apache-2.0. É a ferramenta mais poderosa e arriscada: só usar com confirmação em cada ação.".into(),
            confirmacao_reforcada: true,
        },
        skill(
            "skill:emil-design-eng",
            "Design Engineering (Emil Kowalski)",
            "Polimento de interface e animações: o que faz uma UI parecer bem feita.",
            "emilkowalski/skills",
            "emil-design-eng",
        ),
        skill(
            "skill:animate",
            "Animate (Emil Kowalski)",
            "Construir animações de interface com bom gosto e desempenho.",
            "emilkowalski/skills",
            "animate",
        ),
        skill(
            "skill:apple-design",
            "Apple Design (Emil Kowalski)",
            "Princípios de design da Apple aplicados a interfaces web.",
            "emilkowalski/skills",
            "apple-design",
        ),
        skill(
            "skill:web-design-engineer",
            "Web Design Engineer (ConardLi)",
            "Desenhar páginas e interfaces completas, do sistema visual ao código.",
            "ConardLi/garden-skills",
            "web-design-engineer",
        ),
        skill(
            "skill:frontend-design",
            "Frontend Design (Vercel)",
            "Skill de design frontend do diretório skills.sh.",
            "vercel-labs/agent-skills",
            "frontend-design",
        ),
    ]
}

fn cliente() -> AppResult<reqwest::Client> {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(30))
        .user_agent("AssistentePessoal/0.1")
        .build()
        .map_err(|_| AppError::Message("Não foi possível preparar a ligação à Biblioteca".into()))
}

async fn ler_limitado(resposta: reqwest::Response, limite: usize) -> AppResult<Vec<u8>> {
    if !resposta.status().is_success() {
        return Err(AppError::Message(format!(
            "A fonte respondeu com erro ({}).",
            resposta.status().as_u16()
        )));
    }
    let mut corpo = Vec::new();
    let mut resposta = resposta;
    while let Some(parte) = resposta
        .chunk()
        .await
        .map_err(|_| AppError::Message("A ligação à Biblioteca caiu a meio".into()))?
    {
        corpo.extend_from_slice(&parte);
        if corpo.len() > limite {
            corpo.truncate(limite);
            break;
        }
    }
    Ok(corpo)
}

fn analisar_pesquisa_npm(json: &Value) -> Vec<ItemLoja> {
    json.get("objects")
        .and_then(Value::as_array)
        .map(|objetos| {
            objetos
                .iter()
                .filter_map(|objeto| {
                    let pacote = objeto.get("package")?;
                    let nome = pacote.get("name")?.as_str()?.to_owned();
                    if nome.is_empty() {
                        return None;
                    }
                    Some(ItemLoja {
                        id: format!("npm:{nome}"),
                        descricao: pacote
                            .get("description")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_owned(),
                        fonte: "Packages do Pi · npm".into(),
                        tipo: "plugin".into(),
                        instrucoes_url: format!("https://registry.npmjs.org/{nome}/latest"),
                        comando: format!("pi install npm:{nome}"),
                        pagina_url: format!("https://pi.dev/packages?name={nome}"),
                        nota: String::new(),
                        confirmacao_reforcada: false,
                        nome,
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

async fn pesquisar_npm_com(base_url: &str, termo: &str) -> AppResult<Vec<ItemLoja>> {
    let resposta = cliente()?
        .get(format!("{}/-/v1/search", base_url.trim_end_matches('/')))
        .query(&[("text", format!("pi {termo}")), ("size", "20".to_owned())])
        .send()
        .await
        .map_err(|_| {
            AppError::Message(
                "Sem ligação à loja (npm). Confirma a internet e tenta outra vez.".into(),
            )
        })?;
    let corpo = ler_limitado(resposta, LIMITE_PESQUISA).await?;
    let json: Value = serde_json::from_slice(&corpo)
        .map_err(|_| AppError::Message("Resposta da loja ilegível".into()))?;
    Ok(analisar_pesquisa_npm(&json))
}

/// Só fontes conhecidas podem entregar instruções ao Pi.
fn url_permitida(url: &str) -> bool {
    let Some(resto) = url.strip_prefix("https://") else {
        return false;
    };
    let anfitriao = resto.split('/').next().unwrap_or_default();
    matches!(
        anfitriao,
        "raw.githubusercontent.com" | "registry.npmjs.org" | "github.com" | "pi.dev" | "skills.sh"
    )
}

async fn instrucoes_com(url: &str) -> AppResult<String> {
    if !url_permitida(url) {
        return Err(AppError::Message(
            "Fonte de instruções não reconhecida — instalação recusada por segurança.".into(),
        ));
    }
    let resposta = cliente()?
        .get(url)
        .send()
        .await
        .map_err(|_| AppError::Message("Sem ligação para buscar as instruções da skill.".into()))?;
    let corpo = ler_limitado(resposta, LIMITE_INSTRUCOES).await?;
    let texto = String::from_utf8_lossy(&corpo).into_owned();
    if texto.trim().is_empty() {
        return Err(AppError::Message("O ficheiro de instruções veio vazio.".into()));
    }
    Ok(texto)
}

#[tauri::command]
pub fn catalogo_biblioteca() -> Vec<ItemLoja> {
    catalogo()
}

#[tauri::command]
pub async fn pesquisar_biblioteca(
    termo: String,
    state: State<'_, AppState>,
) -> AppResult<Vec<ItemLoja>> {
    let termo = termo.trim();
    if termo.is_empty() {
        return Ok(catalogo());
    }
    let base_url = state.manager.config.settings().biblioteca_npm_base_url;
    let mut resultados = pesquisar_npm_com(&base_url, termo).await?;
    // Skills do catálogo que combinam com a pesquisa vêm primeiro.
    let termo_min = termo.to_lowercase();
    let mut locais: Vec<ItemLoja> = catalogo()
        .into_iter()
        .filter(|item| {
            item.nome.to_lowercase().contains(&termo_min)
                || item.descricao.to_lowercase().contains(&termo_min)
        })
        .collect();
    locais.retain(|local| !resultados.iter().any(|item| item.id == local.id));
    locais.append(&mut resultados);
    Ok(locais)
}

#[tauri::command]
pub async fn instrucoes_biblioteca(url: String) -> AppResult<String> {
    instrucoes_com(&url).await
}

#[tauri::command]
pub fn listar_instalacoes() -> AppResult<Vec<InstalacaoBiblioteca>> {
    let ligacao = abrir_base()?;
    let mut consulta = ligacao
        .prepare(
            "SELECT item_id, nome, estado, atualizado_em FROM instalacoes_biblioteca ORDER BY atualizado_em DESC",
        )
        .map_err(|erro| AppError::Message(format!("Erro na base de dados: {erro}")))?;
    let linhas = consulta
        .query_map([], |linha| {
            Ok(InstalacaoBiblioteca {
                item_id: linha.get(0)?,
                nome: linha.get(1)?,
                estado: linha.get(2)?,
                atualizado_em: linha.get(3)?,
            })
        })
        .map_err(|erro| AppError::Message(format!("Erro na base de dados: {erro}")))?;
    let mut instalacoes = Vec::new();
    for linha in linhas {
        instalacoes.push(linha.map_err(|erro| AppError::Message(format!("Erro na base de dados: {erro}")))?);
    }
    Ok(instalacoes)
}

#[tauri::command]
pub fn registar_instalacao(item_id: String, nome: String, estado: String) -> AppResult<()> {
    if !["a_instalar", "instalada", "falhou"].contains(&estado.as_str()) {
        return Err(AppError::Message("Estado de instalação inválido".into()));
    }
    let ligacao = abrir_base()?;
    ligacao
        .execute(
            "INSERT INTO instalacoes_biblioteca (item_id, nome, estado, atualizado_em)
             VALUES (?1, ?2, ?3, datetime('now'))
             ON CONFLICT(item_id) DO UPDATE SET nome = ?2, estado = ?3, atualizado_em = datetime('now')",
            rusqlite::params![item_id, nome, estado],
        )
        .map_err(|erro| AppError::Message(format!("Erro na base de dados: {erro}")))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    fn servidor_falso(corpo: &'static str) -> (String, std::thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let endereco = listener.local_addr().unwrap();
        let tarefa = std::thread::spawn(move || {
            let (mut fluxo, _) = listener.accept().unwrap();
            let mut pedido = Vec::new();
            let mut buffer = [0u8; 4096];
            loop {
                let lidos = fluxo.read(&mut buffer).unwrap();
                if lidos == 0 {
                    break;
                }
                pedido.extend_from_slice(&buffer[..lidos]);
                if pedido.windows(4).any(|janela| janela == b"\r\n\r\n") {
                    break;
                }
            }
            let resposta = format!(
                "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{}",
                corpo.len(),
                corpo
            );
            fluxo.write_all(resposta.as_bytes()).unwrap();
            String::from_utf8_lossy(&pedido).into_owned()
        });
        (format!("http://{endereco}"), tarefa)
    }

    #[tokio::test]
    async fn pesquisa_npm_com_servidor_falso() {
        let (base, tarefa) = servidor_falso(
            r#"{"objects":[{"package":{"name":"pi-exemplo","description":"Extensão de exemplo"}}]}"#,
        );
        let itens = pesquisar_npm_com(&base, "exemplo").await.unwrap();
        let pedido = tarefa.join().unwrap();
        assert!(pedido.contains("/-/v1/search"), "{pedido}");
        assert_eq!(itens.len(), 1);
        assert_eq!(itens[0].comando, "pi install npm:pi-exemplo");
        assert_eq!(itens[0].fonte, "Packages do Pi · npm");
    }

    #[test]
    fn catalogo_tem_fontes_reais_e_comandos() {
        let itens = catalogo();
        assert!(itens.iter().any(|item| item.id == "npm:pi-code"));
        assert!(itens.iter().any(|item| item.nome.contains("Emil")));
        assert!(itens.iter().all(|item| url_permitida(&item.instrucoes_url)));
        assert!(itens.iter().all(|item| !item.comando.is_empty()));
        // Recomendados aprovados por Samuel (2026-12-13).
        for id in [
            "skill:task-observer",
            "github:openartifactsai/open-artifacts",
            "ferramenta:skill-anything",
            "padrao:fabric",
            "skill:education-agent-skills",
            "skill:inkworks",
            "skill:stick-scene",
            "ferramenta:agent-desktop",
        ] {
            assert!(itens.iter().any(|item| item.id == id), "falta {id}");
        }
        // Estudar/imitir e ignorado ficam fora do catálogo.
        for nome in ["Animation Handbook", "Surf", "DeepDiagram", "Immergo", "Blinko"] {
            assert!(!itens.iter().any(|item| item.nome == nome), "{nome} não devia estar");
        }
        let educacao = itens.iter().find(|i| i.id == "skill:education-agent-skills").unwrap();
        assert!(educacao.nota.contains("CC BY-SA"), "{}", educacao.nota);
        let agente = itens.iter().find(|i| i.id == "ferramenta:agent-desktop").unwrap();
        assert!(agente.confirmacao_reforcada);
        assert_eq!(agente.tipo, "ferramenta");
    }

    #[tokio::test]
    async fn instrucoes_recusam_fonte_desconhecida() {
        let erro = instrucoes_com("https://exemplo.mau/SKILL.md")
            .await
            .unwrap_err()
            .to_string();
        assert!(erro.contains("não reconhecida"), "{erro}");
        assert!(!url_permitida("http://raw.githubusercontent.com/a/b"));
    }

    #[test]
    fn pesquisa_vazia_nao_inventa() {
        assert!(analisar_pesquisa_npm(&serde_json::json!({"objects": []})).is_empty());
        assert!(analisar_pesquisa_npm(&serde_json::json!({})).is_empty());
    }
}
