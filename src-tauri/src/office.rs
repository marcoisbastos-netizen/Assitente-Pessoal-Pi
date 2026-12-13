//! Passo 4c — Ver Word, Excel e PowerPoint dentro da app
//! (modelo DeepSeek Harness: converter → PDF → mostrar).
//!
//! O documento nunca é aberto no Word/Excel/PowerPoint noutra janela:
//! o LibreOffice headless converte-o para PDF e o PDF é mostrado no
//! leitor de PDF do 4b, dentro da app.
//!
//! Armadilhas do LibreOffice headless (as mesmas que o dsh-viewer
//! documenta, ver PESQUISA-APIS-SO.md 2.2):
//! - Dois processos `soffice` não podem partilhar o perfil do
//!   utilizador — por isso cada conversão usa um **perfil privado**
//!   (`-env:UserInstallation=file:///...`), criado num diretório
//!   temporário e apagado no fim.
//! - Se o LibreOffice já estiver aberto no ambiente de trabalho, uma
//!   chamada headless pode sair sem produzir nada — por isso as
//!   conversões correm numa **fila em série** (um mutex global, uma
//!   conversão de cada vez).
//! - Um ficheiro mau não pode bloquear a app — cada conversão tem um
//!   **timeout de 90 s**; ao expirar, o processo é morto.
//! - O PDF convertido fica em **cache** (pasta
//!   `~/.assistente-pessoal/cache-office/`) e só é convertido de
//!   novo quando o ficheiro muda (a chave da cache inclui o caminho,
//!   o tamanho e a data de modificação). PDFs com mais de 30 dias
//!   sem uso são limpos quando há uma conversão nova.
//!
//! Âmbito: só ficheiros dentro da pasta do utilizador (a mesma regra
//! do 4b, `ficheiros::resolver_no_ambito`). Se o LibreOffice não
//! estiver instalado, os comandos devolvem um erro claro em vez de
//! falhar em silêncio — o frontend mostra como instalar.
//!
//! A deteção procura, por ordem: a variável de ambiente
//! `ASSISTENTE_SOFFICE` (caminho explícito, útil para testes e para
//! instalações fora do sítio habitual), `soffice` no PATH e os
//! caminhos habituais de instalação no Windows e no Linux.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime};

use crate::error::{AppError, AppResult};
use crate::ficheiros::{pasta_base, resolver_no_ambito};
use crate::models::{DocumentoOffice, EstadoOffice};

/// Timeout de cada conversão: 90 s (PESQUISA-APIS-SO.md 2.2).
const TIMEOUT_CONVERSAO: Duration = Duration::from_secs(90);
/// Idade máxima de um PDF em cache sem uso: 30 dias.
const IDADE_MAX_CACHE_DIAS: u64 = 30;

/// Extensões Office suportadas e o filtro de exportação para PDF do
/// LibreOffice. Word, Excel e PowerPoint (atuais e antigos), mais
/// OpenDocument e RTF, que o LibreOffice também converte.
const EXTENSOES_OFFICE: &[(&str, &str)] = &[
    ("docx", "writer_pdf_Export"),
    ("doc", "writer_pdf_Export"),
    ("odt", "writer_pdf_Export"),
    ("rtf", "writer_pdf_Export"),
    ("xlsx", "calc_pdf_Export"),
    ("xls", "calc_pdf_Export"),
    ("ods", "calc_pdf_Export"),
    ("pptx", "impress_pdf_Export"),
    ("ppt", "impress_pdf_Export"),
    ("odp", "impress_pdf_Export"),
];

/// Fila em série: uma conversão de cada vez (ver o cabeçalho).
fn fila() -> &'static Mutex<()> {
    static FILA: OnceLock<Mutex<()>> = OnceLock::new();
    FILA.get_or_init(|| Mutex::new(()))
}

fn erro(mensagem: &str) -> AppError {
    AppError::Message(mensagem.to_string())
}

pub fn e_office(nome: &str) -> bool {
    let extensao = nome
        .rsplit('.')
        .next()
        .map(|e| e.to_lowercase())
        .unwrap_or_default();
    EXTENSOES_OFFICE
        .iter()
        .any(|(ext, _)| *ext == extensao)
}

fn filtro_para(extensao: &str) -> Option<&'static str> {
    EXTENSOES_OFFICE
        .iter()
        .find(|(ext, _)| *ext == extensao)
        .map(|(_, filtro)| *filtro)
}

/// Procura o executável do LibreOffice (`soffice`). Devolve `None`
/// quando não está instalado — nunca falha.
pub fn encontrar_soffice() -> Option<PathBuf> {
    if let Ok(explicito) = std::env::var("ASSISTENTE_SOFFICE") {
        let caminho = PathBuf::from(explicito.trim());
        if caminho.is_file() {
            return Some(caminho);
        }
    }
    if let Ok(no_path) = which::which("soffice") {
        return Some(no_path);
    }
    if let Ok(no_path) = which::which("soffice.exe") {
        return Some(no_path);
    }
    #[cfg(windows)]
    {
        for candidato in [
            r"C:\Program Files\LibreOffice\program\soffice.exe",
            r"C:\Program Files (x86)\LibreOffice\program\soffice.exe",
        ] {
            let caminho = PathBuf::from(candidato);
            if caminho.is_file() {
                return Some(caminho);
            }
        }
    }
    #[cfg(not(windows))]
    {
        for candidato in ["/usr/bin/soffice", "/usr/local/bin/soffice", "/opt/libreoffice/program/soffice"] {
            let caminho = PathBuf::from(candidato);
            if caminho.is_file() {
                return Some(caminho);
            }
        }
    }
    None
}

/// Pasta da cache dos PDFs convertidos:
/// `~/.assistente-pessoal/cache-office/`. Nos testes, a variável
/// `ASSISTENTE_CACHE_OFFICE` aponta a cache para uma pasta temporária.
fn pasta_cache() -> AppResult<PathBuf> {
    if let Ok(explicita) = std::env::var("ASSISTENTE_CACHE_OFFICE") {
        let pasta = PathBuf::from(explicita.trim());
        std::fs::create_dir_all(&pasta)
            .map_err(|_| erro("Não foi possível criar a pasta de cache dos documentos"))?;
        return Ok(pasta);
    }
    let pasta = pasta_base()?.join(".assistente-pessoal").join("cache-office");
    std::fs::create_dir_all(&pasta)
        .map_err(|_| erro("Não foi possível criar a pasta de cache dos documentos"))?;
    Ok(pasta)
}

/// Chave da cache: caminho + tamanho + data de modificação. Se o
/// ficheiro mudar, a chave muda e a conversão é refeita.
fn chave_cache(ficheiro: &Path) -> AppResult<String> {
    let metadados = std::fs::metadata(ficheiro).map_err(|_| erro("Ficheiro não encontrado"))?;
    let modificado = metadados
        .modified()
        .ok()
        .and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let mut soma = DefaultHasher::new();
    ficheiro.to_string_lossy().hash(&mut soma);
    metadados.len().hash(&mut soma);
    modificado.hash(&mut soma);
    Ok(format!("{:016x}", soma.finish()))
}

/// URL `file:///` do perfil privado do LibreOffice. No Windows o
/// caminho usa `/` em vez de `\`.
fn url_perfil(perfil: &Path) -> String {
    let texto = perfil.to_string_lossy().replace('\\', "/");
    if texto.starts_with('/') {
        format!("file://{texto}")
    } else {
        format!("file:///{texto}")
    }
}

/// Limpa PDFs da cache com mais de 30 dias sem uso. Falhas são
/// ignoradas — a limpeza nunca pode impedir uma conversão.
fn limpar_cache_antiga(pasta: &Path) {
    let agora = SystemTime::now();
    let limite = Duration::from_secs(IDADE_MAX_CACHE_DIAS * 24 * 60 * 60);
    let Ok(entradas) = std::fs::read_dir(pasta) else {
        return;
    };
    for entrada in entradas.flatten() {
        let caminho = entrada.path();
        if caminho.extension().map(|e| e != "pdf").unwrap_or(true) {
            continue;
        }
        let antigo = entrada
            .metadata()
            .ok()
            .and_then(|m| m.modified().ok())
            .and_then(|t| agora.duration_since(t).ok())
            .map(|idade| idade > limite)
            .unwrap_or(false);
        if antigo {
            let _ = std::fs::remove_file(caminho);
        }
    }
}

/// Espera por um processo filho com timeout. Ao expirar, mata-o e
/// devolve erro. A saída é limitada: só a primeira linha do stderr
/// é usada na mensagem de erro. O processo é esperado por sondagem
/// (`try_wait`) para se manter a posse do `Child` e se poder matá-lo.
fn esperar_com_timeout(mut filho: Child, timeout: Duration) -> AppResult<std::process::Output> {
    let inicio = std::time::Instant::now();
    loop {
        match filho.try_wait() {
            Ok(Some(_)) => {
                return filho
                    .wait_with_output()
                    .map_err(|_| erro("Não foi possível correr o LibreOffice"));
            }
            Ok(None) => {
                if inicio.elapsed() >= timeout {
                    let _ = filho.kill();
                    let _ = filho.wait();
                    return Err(erro(
                        "A conversão demorou demasiado tempo (limite de 90 segundos)",
                    ));
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(_) => return Err(erro("Não foi possível correr o LibreOffice")),
        }
    }
}

fn converter_office_em(
    ficheiro: &Path,
    soffice: Option<&Path>,
    timeout: Duration,
) -> AppResult<(PathBuf, bool)> {
    let soffice = match soffice {
        Some(caminho) => caminho.to_path_buf(),
        None => {
            return Err(erro(
                "O LibreOffice não está instalado. Instala o LibreOffice (gratuito) em https://www.libreoffice.org para veres documentos do Word, Excel e PowerPoint dentro da app.",
            ));
        }
    };
    let extensao = ficheiro
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let filtro = filtro_para(&extensao)
        .ok_or_else(|| erro("Este tipo de ficheiro não é um documento Office"))?;
    if !ficheiro.is_file() {
        return Err(erro("Ficheiro não encontrado"));
    }

    // Fila em série: uma conversão de cada vez.
    let _guarda = fila().lock().unwrap_or_else(|e| e.into_inner());
    let pasta = pasta_cache()?;
    limpar_cache_antiga(&pasta);
    let chave = chave_cache(ficheiro)?;
    let pdf = pasta.join(format!("{chave}.pdf"));
    if pdf.is_file() {
        return Ok((pdf, true));
    }

    // Perfil privado por conversão, apagado no fim.
    let perfil = tempfile::TempDir::new_in(&pasta)
        .map_err(|_| erro("Não foi possível criar o perfil temporário do LibreOffice"))?;
    let saida = tempfile::TempDir::new_in(&pasta)
        .map_err(|_| erro("Não foi possível criar a pasta temporária de saída"))?;
    let nome_base = ficheiro
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "documento".to_string());
    let pdf_gerado = saida.path().join(format!("{nome_base}.pdf"));

    let filho = Command::new(&soffice)
        .args([
            "--headless",
            "--norestore",
            &format!("-env:UserInstallation={}", url_perfil(perfil.path())),
            "--convert-to",
            &format!("pdf:{filtro}"),
            "--outdir",
        ])
        .arg(saida.path())
        .arg(ficheiro)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|_| erro("Não foi possível iniciar o LibreOffice"))?;
    let resultado = esperar_com_timeout(filho, timeout)?;
    if !resultado.status.success() || !pdf_gerado.is_file() {
        let detalhe = String::from_utf8_lossy(&resultado.stderr)
            .lines()
            .next()
            .unwrap_or("")
            .trim()
            .to_string();
        let mensagem = if detalhe.is_empty() {
            "O LibreOffice não conseguiu converter o ficheiro".to_string()
        } else {
            format!("O LibreOffice não conseguiu converter o ficheiro: {detalhe}")
        };
        return Err(erro(&mensagem));
    }
    std::fs::rename(&pdf_gerado, &pdf)
        .map_err(|_| erro("Não foi possível guardar o PDF convertido"))?;
    Ok((pdf, false))
}

/// Diz se o LibreOffice está instalado e onde. Nunca falha — quando
/// não está instalado, devolve `instalado: false`.
#[tauri::command]
pub fn estado_office() -> AppResult<EstadoOffice> {
    let caminho = encontrar_soffice();
    Ok(EstadoOffice {
        instalado: caminho.is_some(),
        caminho: caminho.map(|c| c.to_string_lossy().into_owned()),
    })
}

/// Converte um documento Office (.docx/.xlsx/.pptx e outros) para PDF
/// com o LibreOffice e devolve o caminho do PDF em cache. Só dentro
/// da pasta do utilizador. Se o PDF já estiver em cache e o ficheiro
/// não mudou, devolve-o sem converter de novo (`em_cache: true`).
#[tauri::command]
pub fn converter_office(caminho: String) -> AppResult<DocumentoOffice> {
    let ficheiro = resolver_no_ambito(Some(&caminho))?;
    let (pdf, em_cache) =
        converter_office_em(&ficheiro, encontrar_soffice().as_deref(), TIMEOUT_CONVERSAO)?;
    Ok(DocumentoOffice {
        pdf_caminho: pdf.to_string_lossy().into_owned(),
        origem: ficheiro.to_string_lossy().into_owned(),
        em_cache,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write as _;
    use std::sync::Mutex as StdMutex;

    /// Os testes que mexem na variável de ambiente correm em série.
    static AMBIENTE: StdMutex<()> = StdMutex::new(());

    /// Um "LibreOffice" falso: um script que escreve um PDF falso na
    /// pasta de `--outdir`, com o nome do ficheiro de entrada.
    fn soffice_falso(pasta: &Path) -> PathBuf {
        let script = pasta.join("soffice-falso.sh");
        let mut ficheiro = std::fs::File::create(&script).expect("criar script falso");
        ficheiro
            .write_all(
                b"#!/bin/sh\noutdir=\"\"\ninput=\"\"\nprev=\"\"\nfor a in \"$@\"; do\n  if [ \"$prev\" = \"--outdir\" ]; then outdir=\"$a\"; fi\n  case \"$a\" in *.docx|*.doc|*.xlsx|*.xls|*.pptx|*.ppt|*.odt|*.ods|*.odp|*.rtf) input=\"$a\";; esac\n  prev=\"$a\"\ndone\nbase=$(basename \"$input\")\nstem=\"${base%.*}\"\nprintf '%%PDF-1.4 falso\\n' > \"$outdir/$stem.pdf\"\n",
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

    /// Aponta a cache dos PDFs para uma pasta temporária (para os
    /// testes não sujarem a pasta do utilizador).
    fn cache_teste(temp: &tempfile::TempDir) {
        let cache = temp.path().join("cache-office");
        unsafe {
            std::env::set_var("ASSISTENTE_CACHE_OFFICE", &cache);
        }
    }

    fn documento_teste(pasta: &Path, nome: &str) -> PathBuf {
        let caminho = pasta.join(nome);
        std::fs::write(&caminho, b"conteudo falso").expect("escrever documento");
        caminho
    }

    #[test]
    fn estado_office_nao_falha() {
        let estado = estado_office().expect("estado");
        // Nesta VM o LibreOffice está instalado; no PC do Samuel pode
        // não estar — o teste só garante que a função não falha e que
        // o caminho, quando existe, aponta para um ficheiro.
        if estado.instalado {
            let caminho = estado.caminho.expect("caminho quando instalado");
            assert!(Path::new(&caminho).is_file(), "o caminho tem de existir");
        } else {
            assert!(estado.caminho.is_none());
        }
    }

    #[test]
    fn converter_com_soffice_falso_e_cache() {
        let _guarda = AMBIENTE.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempfile::tempdir().expect("pasta temporária");
        // A cache aponta para a pasta temporária, para não sujar a
        // pasta do utilizador com PDFs de teste.
        cache_teste(&temp);
        let falso = soffice_falso(temp.path());
        let documento = documento_teste(temp.path(), "relatorio.docx");
        let (pdf, em_cache) =
            converter_office_em(&documento, Some(&falso), Duration::from_secs(30))
                .expect("converter com o falso");
        assert!(!em_cache, "a primeira conversão não vem da cache");
        assert!(pdf.is_file(), "o PDF tem de existir");
        assert_eq!(pdf.extension().and_then(|e| e.to_str()), Some("pdf"));
        let (pdf2, em_cache2) =
            converter_office_em(&documento, Some(&falso), Duration::from_secs(30))
                .expect("converter outra vez");
        assert!(em_cache2, "a segunda conversão vem da cache");
        assert_eq!(pdf, pdf2);
    }

    #[test]
    fn converter_sem_libreoffice_da_erro_claro() {
        let _guarda = AMBIENTE.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempfile::tempdir().expect("pasta temporária");
        cache_teste(&temp);
        let documento = documento_teste(temp.path(), "relatorio.docx");
        let erro = converter_office_em(&documento, None, Duration::from_secs(30))
            .expect_err("sem LibreOffice tem de falhar");
        assert!(
            erro.to_string().contains("LibreOffice não está instalado"),
            "o erro tem de dizer que falta o LibreOffice, foi: {erro}"
        );
    }

    #[test]
    fn converter_tipo_nao_office_da_erro() {
        let _guarda = AMBIENTE.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempfile::tempdir().expect("pasta temporária");
        cache_teste(&temp);
        let falso = soffice_falso(temp.path());
        let texto = documento_teste(temp.path(), "nota.txt");
        assert!(converter_office_em(&texto, Some(&falso), Duration::from_secs(30)).is_err());
    }

    #[test]
    fn converter_com_timeout_mata_a_espera() {
        let _guarda = AMBIENTE.lock().unwrap_or_else(|e| e.into_inner());
        let temp = tempfile::tempdir().expect("pasta temporária");
        cache_teste(&temp);
        // Um "soffice" que dorme: com timeout de 1 s, a conversão
        // tem de falhar depressa, sem bloquear o teste.
        let script = temp.path().join("soffice-lento.sh");
        std::fs::write(&script, "#!/bin/sh\nsleep 30\n").expect("escrever script lento");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755))
                .expect("permissão de execução");
        }
        let documento = documento_teste(temp.path(), "relatorio.docx");
        let inicio = std::time::Instant::now();
        let erro = converter_office_em(&documento, Some(&script), Duration::from_secs(1))
            .expect_err("o timeout tem de falhar");
        assert!(
            inicio.elapsed() < Duration::from_secs(10),
            "o timeout não pode demorar 30 s"
        );
        assert!(
            erro.to_string().contains("demasiado tempo"),
            "o erro tem de falar do tempo, foi: {erro}"
        );
    }

    #[test]
    fn url_perfil_usa_barras() {
        assert_eq!(
            url_perfil(Path::new(r"C:\Users\Samuel\perfil")),
            "file:///C:/Users/Samuel/perfil"
        );
        assert_eq!(
            url_perfil(Path::new("/tmp/perfil")),
            "file:///tmp/perfil"
        );
    }

    #[test]
    fn extensoes_office_reconhecidas() {
        assert!(e_office("relatorio.docx"));
        assert!(e_office("tabela.XLSX"));
        assert!(e_office("slides.ppt"));
        assert!(!e_office("nota.txt"));
        assert!(!e_office("foto.png"));
        assert_eq!(filtro_para("docx"), Some("writer_pdf_Export"));
        assert_eq!(filtro_para("xlsx"), Some("calc_pdf_Export"));
        assert_eq!(filtro_para("pptx"), Some("impress_pdf_Export"));
        assert_eq!(filtro_para("txt"), None);
    }
}
