//! Passo 4b — Explorador de ficheiros, PDF, bloco de notas e media local.
//!
//! Tudo dentro da app, sem abrir programas noutra janela (DEFINICAO.md 7.4).
//! O âmbito é a pasta do utilizador: nenhum caminho fora dela é aceite,
//! nem por `..` nem por ligação simbólica (o caminho é resolvido com
//! `canonicalize` e comparado com a pasta base). Não há escrita fora de
//! `.txt`/`.md` e nada apaga ficheiros.
//!
//! - Explorador: `listar_pasta` (pastas primeiro, depois ficheiros).
//! - Bloco de notas: `ler_texto` / `escrever_texto` (limite 1 MB).
//! - Media local: `procurar_media` (áudio/vídeo por nome, só ficheiros
//!   do PC). A reprodução é HTML5 no frontend, com o ficheiro servido
//!   pelo protocolo `asset://` (ver `tauri.conf.json`).
//! - PDF: não precisa de comando Rust — o frontend mostra o ficheiro
//!   com `convertFileSrc` num `<iframe>` (o WebView2 tem leitor de PDF
//!   embutido). `abrir_no_sistema` é só o fallback ("abrir fora").
//!
//! A lógica vive em funções `*_em` que recebem a pasta base, para os
//! testes usarem uma pasta temporária; os comandos Tauri são só a camada
//! fina que resolve o âmbito (pasta do utilizador).

use std::fs;
use std::path::{Path, PathBuf};

use crate::error::{AppError, AppResult};
use crate::models::{EntradaFicheiro, FicheiroMedia};

/// Limite de leitura/escrita de texto (bloco de notas): 1 MB.
const MAX_TEXTO_BYTES: u64 = 1024 * 1024;
/// Profundidade máxima da procura de media e número máximo de resultados.
const MAX_MEDIA_PROFUNDIDADE: usize = 4;
const MAX_MEDIA_RESULTADOS: usize = 1000;

const EXTENSOES_AUDIO: &[&str] = &["mp3", "wav", "ogg", "m4a", "flac"];
const EXTENSOES_VIDEO: &[&str] = &["mp4", "webm", "mkv", "mov", "avi"];
/// Formatos que o WebView2 reproduz de certeza. Os outros são listados
/// na mesma, mas o leitor avisa "formato não suportado" em vez de
/// falhar em silêncio (PESQUISA-APIS-SO.md 2.3).
const FORMATOS_SUPORTADOS: &[&str] = &["mp3", "wav", "ogg", "m4a", "mp4", "webm"];

fn erro(mensagem: &str) -> AppError {
    AppError::Message(mensagem.to_string())
}

/// Pasta base do âmbito: a pasta do utilizador.
pub(crate) fn pasta_base() -> AppResult<PathBuf> {
    let base = directories::UserDirs::new()
        .map(|dirs| dirs.home_dir().to_path_buf())
        .ok_or_else(|| erro("Não foi possível determinar a pasta do utilizador"))?;
    base.canonicalize()
        .map_err(|_| erro("Não foi possível determinar a pasta do utilizador"))
}

/// Resolve um caminho dentro do âmbito. `None` (ou vazio) é a pasta base.
/// Rejeita `..`, caminhos absolutos fora da base e ligações simbólicas
/// que saiam dela.
pub(crate) fn resolver_no_ambito(caminho: Option<&str>) -> AppResult<PathBuf> {
    let base = pasta_base()?;
    let pedido = caminho.unwrap_or("").trim();
    if pedido.is_empty() {
        return Ok(base);
    }
    let candidato = Path::new(pedido);
    let junto = if candidato.is_absolute() {
        candidato.to_path_buf()
    } else {
        base.join(candidato)
    };
    let resolvido = junto
        .canonicalize()
        .map_err(|_| erro("Pasta ou ficheiro não encontrado"))?;
    if !resolvido.starts_with(&base) {
        return Err(erro("Caminho fora da pasta do utilizador"));
    }
    Ok(resolvido)
}

fn tipo_media(extensao: &str) -> Option<&'static str> {
    if EXTENSOES_AUDIO.contains(&extensao) {
        Some("audio")
    } else if EXTENSOES_VIDEO.contains(&extensao) {
        Some("video")
    } else {
        None
    }
}

fn listar_pasta_em(pasta: &Path) -> AppResult<Vec<EntradaFicheiro>> {
    if !pasta.is_dir() {
        return Err(erro("O caminho não é uma pasta"));
    }
    let mut entradas = Vec::new();
    let lidos = fs::read_dir(pasta).map_err(|_| erro("Não foi possível ler a pasta"))?;
    for entrada in lidos {
        let entrada = match entrada {
            Ok(entrada) => entrada,
            Err(_) => continue,
        };
        let caminho = entrada.path();
        let nome = entrada.file_name().to_string_lossy().into_owned();
        let metadados = entrada.metadata().ok();
        let e_pasta = metadados.as_ref().map(|m| m.is_dir()).unwrap_or(false);
        let extensao = if e_pasta {
            None
        } else {
            caminho
                .extension()
                .map(|e| e.to_string_lossy().to_lowercase())
        };
        entradas.push(EntradaFicheiro {
            nome,
            caminho: caminho.to_string_lossy().into_owned(),
            e_pasta,
            tamanho_bytes: metadados.as_ref().map(|m| m.len()),
            modificado_unix: metadados
                .as_ref()
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs() as i64),
            extensao,
        });
    }
    // Pastas primeiro, depois ficheiros; dentro de cada grupo, por nome.
    entradas.sort_by(|a, b| {
        b.e_pasta
            .cmp(&a.e_pasta)
            .then_with(|| a.nome.to_lowercase().cmp(&b.nome.to_lowercase()))
    });
    Ok(entradas)
}

fn ler_texto_em(ficheiro: &Path) -> AppResult<String> {
    let metadados = fs::metadata(ficheiro).map_err(|_| erro("Ficheiro não encontrado"))?;
    if !metadados.is_file() {
        return Err(erro("O caminho não é um ficheiro"));
    }
    if metadados.len() > MAX_TEXTO_BYTES {
        return Err(erro(
            "Ficheiro demasiado grande para o bloco de notas (limite 1 MB)",
        ));
    }
    fs::read_to_string(ficheiro).map_err(|_| erro("O ficheiro não é texto válido (UTF-8)"))
}

fn escrever_texto_em(ficheiro: &Path, conteudo: &str) -> AppResult<()> {
    if conteudo.len() as u64 > MAX_TEXTO_BYTES {
        return Err(erro("Texto demasiado grande (limite 1 MB)"));
    }
    let extensao = ficheiro
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase());
    if !matches!(extensao.as_deref(), Some("txt") | Some("md")) {
        return Err(erro("O bloco de notas só guarda ficheiros .txt e .md"));
    }
    if !ficheiro
        .parent()
        .map(|pasta| pasta.is_dir())
        .unwrap_or(false)
    {
        return Err(erro("A pasta do ficheiro não existe"));
    }
    fs::write(ficheiro, conteudo).map_err(|_| erro("Não foi possível guardar o ficheiro"))?;
    Ok(())
}

fn procurar_media_em(base: &Path, termo: &str) -> AppResult<Vec<FicheiroMedia>> {
    let termo = termo.trim().to_lowercase();
    let mut resultados = Vec::new();
    // Pilha de (pasta, profundidade). Sem recursão, para não rebentar
    // com pastas muito fundas.
    let mut pilha = vec![(base.to_path_buf(), 0usize)];
    while let Some((pasta, profundidade)) = pilha.pop() {
        if resultados.len() >= MAX_MEDIA_RESULTADOS {
            break;
        }
        let lidos = match fs::read_dir(&pasta) {
            Ok(lidos) => lidos,
            Err(_) => continue,
        };
        for entrada in lidos {
            let entrada = match entrada {
                Ok(entrada) => entrada,
                Err(_) => continue,
            };
            let caminho = entrada.path();
            if entrada
                .file_type()
                .ok()
                .map(|t| t.is_dir())
                .unwrap_or(false)
            {
                let nome = entrada.file_name().to_string_lossy().into_owned();
                if nome.starts_with('.') || profundidade >= MAX_MEDIA_PROFUNDIDADE {
                    continue;
                }
                pilha.push((caminho, profundidade + 1));
                continue;
            }
            let extensao = caminho
                .extension()
                .map(|e| e.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            let Some(tipo) = tipo_media(&extensao) else {
                continue;
            };
            let nome = entrada.file_name().to_string_lossy().into_owned();
            if !termo.is_empty() && !nome.to_lowercase().contains(&termo) {
                continue;
            }
            resultados.push(FicheiroMedia {
                nome,
                caminho: caminho.to_string_lossy().into_owned(),
                tipo: tipo.to_string(),
                suportado: FORMATOS_SUPORTADOS.contains(&extensao.as_str()),
                tamanho_bytes: entrada.metadata().ok().map(|m| m.len()),
            });
            if resultados.len() >= MAX_MEDIA_RESULTADOS {
                break;
            }
        }
    }
    resultados.sort_by(|a, b| a.nome.to_lowercase().cmp(&b.nome.to_lowercase()));
    Ok(resultados)
}

/// Lista uma pasta dentro da pasta do utilizador. Sem caminho, lista a
/// pasta do utilizador.
#[tauri::command]
pub fn listar_pasta(caminho: Option<String>) -> AppResult<Vec<EntradaFicheiro>> {
    let pasta = resolver_no_ambito(caminho.as_deref())?;
    listar_pasta_em(&pasta)
}

/// Lê um ficheiro de texto (limite 1 MB). Só dentro da pasta do utilizador.
#[tauri::command]
pub fn ler_texto(caminho: String) -> AppResult<String> {
    let ficheiro = resolver_no_ambito(Some(&caminho))?;
    ler_texto_em(&ficheiro)
}

/// Escreve um ficheiro de texto. Só `.txt` e `.md`, só dentro da pasta
/// do utilizador, limite 1 MB. A pasta tem de existir.
#[tauri::command]
pub fn escrever_texto(caminho: String, conteudo: String) -> AppResult<()> {
    let ficheiro = resolver_no_ambito(Some(&caminho))?;
    escrever_texto_em(&ficheiro, &conteudo)
}

/// Procura ficheiros de áudio e vídeo por nome, a partir de uma pasta
/// (por defeito a pasta do utilizador). Com o termo vazio, lista até
/// 1000 ficheiros. Só ficheiros do PC, nada de online.
#[tauri::command]
pub fn procurar_media(raiz: Option<String>, termo: String) -> AppResult<Vec<FicheiroMedia>> {
    let base = resolver_no_ambito(raiz.as_deref())?;
    procurar_media_em(&base, &termo)
}

/// Abre um ficheiro na app predefinida do Windows ("abrir fora"). É o
/// fallback para os tipos que a app não mostra dentro dela. Só dentro
/// da pasta do utilizador.
#[tauri::command]
pub fn abrir_no_sistema(caminho: String) -> AppResult<()> {
    let ficheiro = resolver_no_ambito(Some(&caminho))?;
    if !ficheiro.is_file() {
        return Err(erro("Ficheiro não encontrado"));
    }
    #[cfg(windows)]
    let resultado = std::process::Command::new("cmd")
        .args(["/C", "start", "", &ficheiro.to_string_lossy()])
        .spawn();
    #[cfg(not(windows))]
    let resultado = std::process::Command::new("xdg-open").arg(&ficheiro).spawn();
    resultado.map_err(|_| erro("Não foi possível abrir o ficheiro"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write as _;

    fn pasta_teste() -> (tempfile::TempDir, PathBuf) {
        let temp = tempfile::tempdir().expect("pasta temporária");
        let base = temp.path().join("casa");
        fs::create_dir(&base).expect("criar pasta de teste");
        (temp, base)
    }

    fn escrever(caminho: &Path, conteudo: &str) {
        let mut ficheiro = fs::File::create(caminho).expect("criar ficheiro de teste");
        ficheiro.write_all(conteudo.as_bytes()).expect("escrever");
    }

    #[test]
    fn listar_pasta_poe_pastas_primeiro() {
        let (_temp, base) = pasta_teste();
        fs::create_dir(base.join("zzz-pasta")).expect("pasta");
        escrever(&base.join("a.txt"), "olá");
        escrever(&base.join("b.mp3"), "x");
        let entradas = listar_pasta_em(&base).expect("listar");
        assert_eq!(entradas.len(), 3);
        assert!(entradas[0].e_pasta, "a pasta vem primeiro");
        assert_eq!(entradas[0].nome, "zzz-pasta");
        assert_eq!(entradas[1].nome, "a.txt");
        assert_eq!(entradas[2].extensao.as_deref(), Some("mp3"));
    }

    #[test]
    fn ler_e_escrever_texto() {
        let (_temp, base) = pasta_teste();
        let caminho = base.join("nota.md");
        escrever_texto_em(&caminho, "# Olá\n").expect("escrever");
        assert_eq!(ler_texto_em(&caminho).expect("ler"), "# Olá\n");
        // Extensão proibida falha.
        assert!(escrever_texto_em(&base.join("nota.exe"), "x").is_err());
        // Ficheiro demasiado grande falha.
        let grande = "x".repeat((MAX_TEXTO_BYTES + 1) as usize);
        assert!(escrever_texto_em(&base.join("grande.txt"), &grande).is_err());
    }

    #[test]
    fn procurar_media_filtra_por_nome_e_tipo() {
        let (_temp, base) = pasta_teste();
        escrever(&base.join("musica-favorita.mp3"), "x");
        escrever(&base.join("video.mp4"), "x");
        escrever(&base.join("documento.docx"), "x");
        let todos = procurar_media_em(&base, "").expect("procurar");
        assert_eq!(todos.len(), 2, "só media, não documentos");
        assert!(todos.iter().any(|m| m.tipo == "audio"));
        assert!(todos.iter().any(|m| m.tipo == "video"));
        let filtrados = procurar_media_em(&base, "favorita").expect("filtrar");
        assert_eq!(filtrados.len(), 1);
        assert_eq!(filtrados[0].nome, "musica-favorita.mp3");
        assert!(filtrados[0].suportado);
    }

    #[test]
    fn caminho_fora_do_ambito_e_rejeitado() {
        // `resolver_no_ambito` com um caminho absoluto fora da pasta do
        // utilizador tem de falhar, com o ficheiro a existir ou não.
        let fora = if cfg!(windows) {
            "C:\\Windows\\System32\\drivers\\etc\\hosts"
        } else {
            "/etc/hosts"
        };
        assert!(resolver_no_ambito(Some(fora)).is_err());
        assert!(resolver_no_ambito(Some("../../fora")).is_err());
    }
}
