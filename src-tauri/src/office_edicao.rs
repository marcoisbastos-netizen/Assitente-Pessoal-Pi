//! Passo 4h — Editar Word, Excel e PowerPoint com o OfficeCLI.
//!
//! Proposta aprovada por Samuel em `passo4/DECISAO-4H.md`: pede-se em
//! conversa (ou no painel Ficheiros), não é edição visual com o rato.
//! O OfficeCLI é um binário único e gratuito que cria/altera
//! `.docx`/`.xlsx`/`.pptx` sem Microsoft Office instalado; ver o
//! resultado continua a ser o 4c (LibreOffice converte para PDF e a
//! app mostra dentro dela).
//!
//! Salvaguardas aprovadas, todas no lado Rust:
//! - Antes de mexer num ficheiro existente, guarda uma **cópia do
//!   original** em `~/.assistente-pessoal/copias-office/` — dá para
//!   desfazer (`desfazer_office`).
//! - No fim corre `officecli validate`; se a edição ou a validação
//!   falhar, o original é **reposto automaticamente** a partir da
//!   cópia e o erro é devolvido com clareza.
//! - **Apagar conteúdo ou substituir** (texto ou o ficheiro inteiro)
//!   exige `confirmado: true` — sem ele o Rust recusa-se, mesmo que
//!   o frontend peça (DEFINICAO.md 1.15).
//! - Sem o OfficeCLI instalado, o erro diz o que falta e onde
//!   instalar — nunca falha em silêncio.
//!
//! Âmbito: só dentro da pasta do utilizador (a regra do 4b). Só
//! `.docx`/`.xlsx`/`.pptx` — os formatos antigos e OpenDocument
//! continuam só para ver (4c), porque o OfficeCLI não os escreve.
//! Os comandos são fixos e tipados (adicionar / substituir / apagar
//! texto / criar); não há shell nem argumentos livres do frontend.
//! Uma edição de cada vez (fila em série) e timeout de 60 s por
//! chamada, para um ficheiro mau não bloquear a app.
//!
//! A deteção procura, por ordem: a variável `ASSISTENTE_OFFICECLI`,
//! `officecli` no PATH e os sítios habituais
//! (`~/.assistente-pessoal/`, `~/.local/bin/` e, no Windows,
//! `Program Files\OfficeCLI\`).

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime};

use crate::error::{AppError, AppResult};
use crate::ficheiros::{pasta_base, resolver_no_ambito};
use crate::models::{EstadoOfficeCli, ResultadoEdicaoOffice};

const TIMEOUT: Duration = Duration::from_secs(60);
const EXTENSOES_EDITAVEIS: &[&str] = &["docx", "xlsx", "pptx"];
const MAX_TEXTO: usize = 20_000;

fn fila() -> &'static Mutex<()> {
    static FILA: OnceLock<Mutex<()>> = OnceLock::new();
    FILA.get_or_init(|| Mutex::new(()))
}

fn erro(mensagem: &str) -> AppError {
    AppError::Message(mensagem.to_string())
}

fn extensao(ficheiro: &Path) -> String {
    ficheiro
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

fn exigir_editavel(ficheiro: &Path) -> AppResult<String> {
    let ext = extensao(ficheiro);
    if EXTENSOES_EDITAVEIS.contains(&ext.as_str()) {
        Ok(ext)
    } else {
        Err(erro(
            "Só dá para editar .docx, .xlsx e .pptx com o OfficeCLI. Este formato continua a poder ser visto dentro da app (passo 4c).",
        ))
    }
}

/// Procura o binário do OfficeCLI. `None` quando não está instalado.
pub fn encontrar_officecli() -> Option<PathBuf> {
    if let Ok(explicito) = std::env::var("ASSISTENTE_OFFICECLI") {
        let caminho = PathBuf::from(explicito.trim());
        if caminho.is_file() {
            return Some(caminho);
        }
    }
    if let Ok(no_path) = which::which("officecli") {
        return Some(no_path);
    }
    if let Ok(no_path) = which::which("officecli.exe") {
        return Some(no_path);
    }
    if let Ok(base) = pasta_base() {
        for candidato in [
            base.join(".assistente-pessoal").join("officecli"),
            base.join(".assistente-pessoal").join("officecli.exe"),
            base.join(".local").join("bin").join("officecli"),
        ] {
            if candidato.is_file() {
                return Some(candidato);
            }
        }
    }
    #[cfg(windows)]
    {
        for candidato in [
            r"C:\Program Files\OfficeCLI\officecli.exe",
            r"C:\Program Files (x86)\OfficeCLI\officecli.exe",
        ] {
            let caminho = PathBuf::from(candidato);
            if caminho.is_file() {
                return Some(caminho);
            }
        }
    }
    None
}

fn exigir_officecli(cli: Option<&Path>) -> AppResult<PathBuf> {
    cli.map(|c| c.to_path_buf()).ok_or_else(|| {
        erro(
            "O OfficeCLI não está instalado. É um só ficheiro, gratuito: instala-o de https://github.com/iOfficeAI/OfficeCLI/releases (ou põe o binário em ~/.assistente-pessoal/) e tenta outra vez. Sem ele, os documentos continuam a poder ser vistos dentro da app.",
        )
    })
}

/// Pasta das cópias de segurança. Nos testes,
/// `ASSISTENTE_COPIAS_OFFICE` aponta para uma pasta temporária.
fn pasta_copias() -> AppResult<PathBuf> {
    if let Ok(explicita) = std::env::var("ASSISTENTE_COPIAS_OFFICE") {
        let pasta = PathBuf::from(explicita.trim());
        std::fs::create_dir_all(&pasta)
            .map_err(|_| erro("Não foi possível criar a pasta das cópias de segurança"))?;
        return Ok(pasta);
    }
    let pasta = pasta_base()?
        .join(".assistente-pessoal")
        .join("copias-office");
    std::fs::create_dir_all(&pasta)
        .map_err(|_| erro("Não foi possível criar a pasta das cópias de segurança"))?;
    Ok(pasta)
}

/// Guarda uma cópia do ficheiro antes de mexer. O nome junta o nome
/// original, um resumo do caminho e o instante, para não colidir.
fn guardar_copia(ficheiro: &Path) -> AppResult<PathBuf> {
    let pasta = pasta_copias()?;
    // Nanossegundos, não segundos: editar e desfazer no mesmo segundo
    // não podem gerar o mesmo nome e esmagar a cópia do original.
    let agora = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let mut soma = DefaultHasher::new();
    ficheiro.to_string_lossy().hash(&mut soma);
    agora.hash(&mut soma);
    let nome_base = ficheiro
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "documento".to_string());
    let copia = pasta.join(format!(
        "{nome_base}-{:016x}-{agora}.{}",
        soma.finish(),
        extensao(ficheiro)
    ));
    std::fs::copy(ficheiro, &copia)
        .map_err(|_| erro("Não foi possível guardar a cópia de segurança do documento"))?;
    Ok(copia)
}

/// Corre o OfficeCLI com argumentos fixos e timeout. Erro claro com
/// a primeira linha da saída quando o comando falha.
fn correr(cli: &Path, args: &[&str], ficheiro: &Path) -> AppResult<()> {
    let mut filho = Command::new(cli)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|_| erro("Não foi possível iniciar o OfficeCLI"))?;
    let inicio = std::time::Instant::now();
    loop {
        match filho.try_wait() {
            Ok(Some(_)) => {
                let saida = filho
                    .wait_with_output()
                    .map_err(|_| erro("Não foi possível correr o OfficeCLI"))?;
                if saida.status.success() {
                    return Ok(());
                }
                let detalhe = String::from_utf8_lossy(&saida.stderr)
                    .lines()
                    .chain(String::from_utf8_lossy(&saida.stdout).lines())
                    .map(str::trim)
                    .find(|linha| !linha.is_empty())
                    .unwrap_or("")
                    .chars()
                    .take(500)
                    .collect::<String>();
                let nome = ficheiro
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                return Err(erro(&if detalhe.is_empty() {
                    format!("O OfficeCLI não conseguiu alterar {nome}")
                } else {
                    format!("O OfficeCLI não conseguiu alterar {nome}: {detalhe}")
                }));
            }
            Ok(None) => {
                if inicio.elapsed() >= TIMEOUT {
                    let _ = filho.kill();
                    let _ = filho.wait();
                    return Err(erro(
                        "A edição demorou demasiado tempo (limite de 60 segundos)",
                    ));
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(_) => return Err(erro("Não foi possível correr o OfficeCLI")),
        }
    }
}

fn validar(cli: &Path, ficheiro: &Path) -> AppResult<()> {
    correr(cli, &["validate", &ficheiro.to_string_lossy()], ficheiro)
        .map_err(|_| erro("A validação do documento falhou no fim da edição"))
}

fn texto_valido(texto: Option<&str>, campo: &str) -> AppResult<String> {
    let texto = texto.unwrap_or("").trim().to_string();
    if texto.is_empty() {
        return Err(erro(&format!("Falta o {campo}")));
    }
    if texto.chars().count() > MAX_TEXTO {
        return Err(erro("Texto demasiado grande para uma só edição"));
    }
    Ok(texto)
}

/// Célula Excel simples, ex. `A1`, `B12`, `AA3`.
fn celula_valida(celula: Option<&str>) -> AppResult<String> {
    let celula = celula.unwrap_or("").trim().to_uppercase();
    let letras = celula.chars().take_while(|c| c.is_ascii_alphabetic()).count();
    let digitos = &celula[letras..];
    if letras == 0
        || letras > 3
        || digitos.is_empty()
        || !digitos.chars().all(|c| c.is_ascii_digit())
        || digitos.starts_with('0')
    {
        return Err(erro("Célula inválida — usa por exemplo A1 ou B12"));
    }
    Ok(celula)
}

/// Argumentos de "adicionar" por tipo de documento.
fn args_adicionar(ext: &str, ficheiro: &Path, texto: &str, celula: Option<&str>) -> AppResult<Vec<String>> {
    let caminho = ficheiro.to_string_lossy().into_owned();
    Ok(match ext {
        "docx" => vec![
            "add".into(),
            caminho,
            "/body".into(),
            "--type".into(),
            "paragraph".into(),
            "--prop".into(),
            format!("text={texto}"),
        ],
        "xlsx" => vec![
            "set".into(),
            caminho,
            format!("/sheet[1]/cell[{}]", celula_valida(celula)?),
            "--prop".into(),
            format!("value={texto}"),
        ],
        "pptx" => vec![
            "add".into(),
            caminho,
            "/".into(),
            "--type".into(),
            "slide".into(),
            "--prop".into(),
            format!("title={texto}"),
        ],
        _ => return Err(erro("Tipo de documento não editável")),
    })
}

fn resultado(ficheiro: &Path, copia: Option<PathBuf>, mensagem: &str) -> ResultadoEdicaoOffice {
    ResultadoEdicaoOffice {
        caminho: ficheiro.to_string_lossy().into_owned(),
        copia_caminho: copia.map(|c| c.to_string_lossy().into_owned()),
        validado: true,
        mensagem: mensagem.to_string(),
    }
}

fn editar_office_em(
    ficheiro: &Path,
    cli: Option<&Path>,
    acao: &str,
    texto: Option<&str>,
    procurar: Option<&str>,
    celula: Option<&str>,
    confirmado: bool,
) -> AppResult<ResultadoEdicaoOffice> {
    let ext = exigir_editavel(ficheiro)?;
    if !ficheiro.is_file() {
        return Err(erro("Ficheiro não encontrado"));
    }
    // Apagar/substituir conteúdo exige confirmação (DEFINICAO 1.15).
    if matches!(acao, "substituir" | "apagar_texto") && !confirmado {
        return Err(erro(
            "Esta alteração apaga ou substitui conteúdo e precisa da tua confirmação primeiro",
        ));
    }
    let cli = exigir_officecli(cli)?;
    let args: Vec<String> = match acao {
        "adicionar" => args_adicionar(&ext, ficheiro, &texto_valido(texto, "texto a adicionar")?, celula)?,
        "substituir" | "apagar_texto" => {
            let procurar = texto_valido(procurar, "texto a procurar")?;
            let novo = if acao == "apagar_texto" {
                String::new()
            } else {
                texto_valido(texto, "texto novo")?
            };
            vec![
                "set".into(),
                ficheiro.to_string_lossy().into_owned(),
                "/".into(),
                "--prop".into(),
                format!("find={procurar}"),
                "--prop".into(),
                format!("replace={novo}"),
            ]
        }
        _ => return Err(erro("Ação desconhecida — usa adicionar, substituir ou apagar_texto")),
    };

    let _guarda = fila().lock().unwrap_or_else(|e| e.into_inner());
    let copia = guardar_copia(ficheiro)?;
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let tentativa = correr(&cli, &refs, ficheiro).and_then(|()| validar(&cli, ficheiro));
    if let Err(e) = tentativa {
        // Repõe o original: uma edição falhada nunca deixa o
        // documento pior do que estava.
        let _ = std::fs::copy(&copia, ficheiro);
        return Err(erro(&format!(
            "{e}. O documento original foi reposto a partir da cópia de segurança."
        )));
    }
    Ok(resultado(
        ficheiro,
        Some(copia),
        "Alteração aplicada e validada. A cópia do original ficou guardada para desfazeres.",
    ))
}

fn criar_office_em(
    destino: &Path,
    cli: Option<&Path>,
    titulo: Option<&str>,
    texto: Option<&str>,
    confirmado: bool,
) -> AppResult<ResultadoEdicaoOffice> {
    let ext = exigir_editavel(destino)?;
    let existe = destino.is_file();
    if existe && !confirmado {
        return Err(erro(
            "Já existe um ficheiro com esse nome. Substituí-lo precisa da tua confirmação primeiro",
        ));
    }
    let cli = exigir_officecli(cli)?;
    let pasta = destino
        .parent()
        .ok_or_else(|| erro("Pasta de destino inválida"))?;
    if !pasta.is_dir() {
        return Err(erro("A pasta de destino não existe"));
    }

    let _guarda = fila().lock().unwrap_or_else(|e| e.into_inner());
    // Cria e preenche num ficheiro temporário ao lado; só substitui o
    // destino depois de validar — nunca deixa um documento a meio.
    let temporario = pasta.join(format!(
        ".assistente-novo-{}-{}.{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0),
        ext
    ));
    let construir = (|| -> AppResult<()> {
        correr(&cli, &["create", &temporario.to_string_lossy()], destino)?;
        if let Some(titulo) = titulo.map(str::trim).filter(|t| !t.is_empty()) {
            let args = args_adicionar(&ext, &temporario, titulo, Some("A1"))?;
            let refs: Vec<&str> = args.iter().map(String::as_str).collect();
            correr(&cli, &refs, destino)?;
        }
        if let Some(texto) = texto.map(str::trim).filter(|t| !t.is_empty()) {
            let celula = if titulo.map(str::trim).filter(|t| !t.is_empty()).is_some() {
                "A2"
            } else {
                "A1"
            };
            let args = args_adicionar(&ext, &temporario, texto, Some(celula))?;
            let refs: Vec<&str> = args.iter().map(String::as_str).collect();
            correr(&cli, &refs, destino)?;
        }
        validar(&cli, &temporario)
    })();
    if let Err(e) = construir {
        let _ = std::fs::remove_file(&temporario);
        return Err(e);
    }
    let copia = if existe {
        Some(guardar_copia(destino)?)
    } else {
        None
    };
    std::fs::rename(&temporario, destino).map_err(|_| {
        let _ = std::fs::remove_file(&temporario);
        erro("Não foi possível guardar o documento novo")
    })?;
    Ok(resultado(
        destino,
        copia,
        "Documento criado e validado.",
    ))
}

fn desfazer_office_em(
    ficheiro: &Path,
    copia: &Path,
    cli: Option<&Path>,
    confirmado: bool,
) -> AppResult<ResultadoEdicaoOffice> {
    exigir_editavel(ficheiro)?;
    if !confirmado {
        return Err(erro(
            "Desfazer substitui o documento atual pela cópia guardada e precisa da tua confirmação primeiro",
        ));
    }
    if !copia.is_file() {
        return Err(erro("A cópia de segurança já não existe"));
    }
    let cli = exigir_officecli(cli)?;
    let _guarda = fila().lock().unwrap_or_else(|e| e.into_inner());
    // Guarda também o estado atual, para o próprio desfazer poder
    // ser desfeito.
    let copia_atual = if ficheiro.is_file() {
        Some(guardar_copia(ficheiro)?)
    } else {
        None
    };
    std::fs::copy(copia, ficheiro)
        .map_err(|_| erro("Não foi possível repor a cópia de segurança"))?;
    if let Err(e) = validar(&cli, ficheiro) {
        if let Some(atual) = &copia_atual {
            let _ = std::fs::copy(atual, ficheiro);
        }
        return Err(erro(&format!(
            "{e}. O documento atual foi mantido."
        )));
    }
    Ok(resultado(
        ficheiro,
        copia_atual,
        "Documento reposto a partir da cópia de segurança e validado.",
    ))
}

/// Diz se o OfficeCLI está instalado e onde. Nunca falha.
#[tauri::command]
pub fn estado_officecli() -> AppResult<EstadoOfficeCli> {
    let caminho = encontrar_officecli();
    Ok(EstadoOfficeCli {
        instalado: caminho.is_some(),
        caminho: caminho.map(|c| c.to_string_lossy().into_owned()),
    })
}

/// Edita um documento (.docx/.xlsx/.pptx) com o OfficeCLI:
/// `adicionar`, `substituir` ou `apagar_texto`. Cópia do original
/// antes, validação no fim, reposição automática se falhar.
/// Substituir/apagar exige `confirmado: true`.
#[tauri::command]
pub fn editar_office(
    caminho: String,
    acao: String,
    texto: Option<String>,
    procurar: Option<String>,
    celula: Option<String>,
    confirmado: bool,
) -> AppResult<ResultadoEdicaoOffice> {
    let ficheiro = resolver_no_ambito(Some(&caminho))?;
    editar_office_em(
        &ficheiro,
        encontrar_officecli().as_deref(),
        &acao,
        texto.as_deref(),
        procurar.as_deref(),
        celula.as_deref(),
        confirmado,
    )
}

/// Cria um documento novo (.docx/.xlsx/.pptx) com título e texto
/// opcionais. Se já existir um ficheiro com esse nome, substituí-lo
/// exige `confirmado: true` e guarda cópia do anterior.
#[tauri::command]
pub fn criar_office(
    caminho: String,
    titulo: Option<String>,
    texto: Option<String>,
    confirmado: bool,
) -> AppResult<ResultadoEdicaoOffice> {
    // O ficheiro pode ainda não existir: resolve a pasta mãe dentro
    // do âmbito e junta só o nome, sem separadores.
    let pedido = PathBuf::from(caminho.trim());
    let nome = pedido
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .ok_or_else(|| erro("Nome de ficheiro inválido"))?;
    let pasta_pedida = pedido
        .parent()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();
    let pasta = resolver_no_ambito(if pasta_pedida.is_empty() {
        None
    } else {
        Some(&pasta_pedida)
    })?;
    let destino = pasta.join(nome);
    criar_office_em(
        &destino,
        encontrar_officecli().as_deref(),
        titulo.as_deref(),
        texto.as_deref(),
        confirmado,
    )
}

/// Desfaz uma edição: repõe a cópia de segurança guardada. Exige
/// `confirmado: true`; o estado atual também fica guardado.
#[tauri::command]
pub fn desfazer_office(
    caminho: String,
    copia_caminho: String,
    confirmado: bool,
) -> AppResult<ResultadoEdicaoOffice> {
    let ficheiro = resolver_no_ambito(Some(&caminho))?;
    let copia = resolver_no_ambito(Some(&copia_caminho))?;
    desfazer_office_em(&ficheiro, &copia, encontrar_officecli().as_deref(), confirmado)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write as _;
    use std::sync::Mutex as StdMutex;

    static AMBIENTE: StdMutex<()> = StdMutex::new(());

    /// Um "OfficeCLI" falso: `create` escreve o ficheiro, `add`/`set`
    /// acrescentam os argumentos, `validate` falha se o conteúdo
    /// tiver INVALIDO.
    fn officecli_falso(pasta: &Path) -> PathBuf {
        let script = pasta.join("officecli-falso.sh");
        let mut ficheiro = std::fs::File::create(&script).expect("criar script falso");
        ficheiro
            .write_all(
                b"#!/bin/sh\ncmd=\"$1\"; file=\"$2\"\ncase \"$cmd\" in\n  create) printf 'NOVO\\n' > \"$file\" ;;\n  add|set) printf '%s\\n' \"$*\" >> \"$file\" ;;\n  validate) if grep -q INVALIDO \"$file\"; then echo 'schema error' >&2; exit 1; fi ;;\n  *) echo 'comando desconhecido' >&2; exit 1 ;;\nesac\n",
            )
            .expect("escrever script");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755))
                .expect("permissão de execução");
        }
        script
    }

    fn copias_teste(temp: &tempfile::TempDir) {
        unsafe {
            std::env::set_var("ASSISTENTE_COPIAS_OFFICE", temp.path().join("copias"));
        }
    }

    fn documento(pasta: &Path, nome: &str, conteudo: &str) -> PathBuf {
        let caminho = pasta.join(nome);
        std::fs::write(&caminho, conteudo).expect("escrever documento");
        caminho
    }

    #[test]
    fn sem_officecli_da_erro_claro() {
        let _g = AMBIENTE.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempfile::tempdir().expect("temp");
        copias_teste(&temp);
        let doc = documento(temp.path(), "relatorio.docx", "original");
        let e = editar_office_em(&doc, None, "adicionar", Some("ola"), None, None, false)
            .expect_err("sem OfficeCLI tem de falhar");
        assert!(e.to_string().contains("OfficeCLI não está instalado"), "{e}");
        assert_eq!(std::fs::read_to_string(&doc).unwrap(), "original");
    }

    #[test]
    fn adicionar_guarda_copia_e_valida() {
        let _g = AMBIENTE.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempfile::tempdir().expect("temp");
        copias_teste(&temp);
        let falso = officecli_falso(temp.path());
        let doc = documento(temp.path(), "relatorio.docx", "original\n");
        let r = editar_office_em(&doc, Some(&falso), "adicionar", Some("Novo parágrafo"), None, None, false)
            .expect("adicionar");
        assert!(r.validado);
        let copia = PathBuf::from(r.copia_caminho.expect("cópia"));
        assert_eq!(std::fs::read_to_string(&copia).unwrap(), "original\n");
        assert!(std::fs::read_to_string(&doc).unwrap().contains("Novo parágrafo"));
    }

    #[test]
    fn substituir_e_apagar_exigem_confirmacao() {
        let _g = AMBIENTE.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempfile::tempdir().expect("temp");
        copias_teste(&temp);
        let falso = officecli_falso(temp.path());
        let doc = documento(temp.path(), "relatorio.docx", "original");
        for acao in ["substituir", "apagar_texto"] {
            let e = editar_office_em(&doc, Some(&falso), acao, Some("novo"), Some("original"), None, false)
                .expect_err("sem confirmação tem de recusar");
            assert!(e.to_string().contains("confirmação"), "{e}");
        }
        assert_eq!(std::fs::read_to_string(&doc).unwrap(), "original");
    }

    #[test]
    fn validacao_falhada_repoe_o_original() {
        let _g = AMBIENTE.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempfile::tempdir().expect("temp");
        copias_teste(&temp);
        let falso = officecli_falso(temp.path());
        let doc = documento(temp.path(), "relatorio.docx", "original\n");
        let e = editar_office_em(&doc, Some(&falso), "adicionar", Some("INVALIDO"), None, None, false)
            .expect_err("validação falhada tem de falhar");
        assert!(e.to_string().contains("reposto"), "{e}");
        assert_eq!(std::fs::read_to_string(&doc).unwrap(), "original\n");
    }

    #[test]
    fn criar_novo_e_substituir_exige_confirmacao() {
        let _g = AMBIENTE.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempfile::tempdir().expect("temp");
        copias_teste(&temp);
        let falso = officecli_falso(temp.path());
        let destino = temp.path().join("novo.docx");
        let r = criar_office_em(&destino, Some(&falso), Some("Título"), Some("Corpo"), false)
            .expect("criar novo");
        assert!(r.validado && r.copia_caminho.is_none());
        let antes = std::fs::read_to_string(&destino).unwrap();
        assert!(antes.contains("Título") && antes.contains("Corpo"));
        let e = criar_office_em(&destino, Some(&falso), Some("Outro"), None, false)
            .expect_err("substituir sem confirmação recusa");
        assert!(e.to_string().contains("confirmação"), "{e}");
        assert_eq!(std::fs::read_to_string(&destino).unwrap(), antes);
        let r2 = criar_office_em(&destino, Some(&falso), Some("Outro"), None, true)
            .expect("substituir confirmado");
        assert!(r2.copia_caminho.is_some(), "guarda cópia do anterior");
    }

    #[test]
    fn desfazer_repoe_a_copia() {
        let _g = AMBIENTE.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempfile::tempdir().expect("temp");
        copias_teste(&temp);
        let falso = officecli_falso(temp.path());
        let doc = documento(temp.path(), "relatorio.docx", "original\n");
        let r = editar_office_em(&doc, Some(&falso), "adicionar", Some("extra"), None, None, false)
            .expect("adicionar");
        let copia = PathBuf::from(r.copia_caminho.clone().expect("cópia"));
        let e = desfazer_office_em(&doc, &copia, Some(&falso), false)
            .expect_err("desfazer sem confirmação recusa");
        assert!(e.to_string().contains("confirmação"), "{e}");
        desfazer_office_em(&doc, &copia, Some(&falso), true).expect("desfazer");
        assert_eq!(std::fs::read_to_string(&doc).unwrap(), "original\n");
    }

    #[test]
    fn tipo_nao_editavel_e_celula_invalida() {
        let _g = AMBIENTE.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempfile::tempdir().expect("temp");
        copias_teste(&temp);
        let falso = officecli_falso(temp.path());
        let odt = documento(temp.path(), "nota.odt", "original");
        assert!(editar_office_em(&odt, Some(&falso), "adicionar", Some("x"), None, None, false).is_err());
        let xlsx = documento(temp.path(), "tabela.xlsx", "original");
        assert!(editar_office_em(&xlsx, Some(&falso), "adicionar", Some("10"), None, Some("1A"), false).is_err());
        assert!(editar_office_em(&xlsx, Some(&falso), "adicionar", Some("10"), None, Some("B12"), false).is_ok());
        assert_eq!(celula_valida(Some("aa3")).unwrap(), "AA3");
    }
}
