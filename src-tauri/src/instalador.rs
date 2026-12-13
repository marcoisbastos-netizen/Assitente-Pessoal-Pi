//! Instalador / primeira execução (2026-12-13): o instalador Windows
//! traz o Pi standalone, o pi-code e o OfficeCLI embutidos como
//! recursos. Na primeira abertura, a app regista o pi-code como
//! package local do Pi — sem terminal, sem descarregar nada e sem
//! sobrescrever definições que o utilizador já tenha.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};

/// Acrescenta `caminho` ao campo `packages` das settings do Pi,
/// preservando tudo o resto. Devolve true se mudou alguma coisa.
pub fn mesclar_package_local(settings: &mut Value, caminho: &str) -> bool {
    if !settings.is_object() {
        *settings = json!({});
    }
    let objeto = settings.as_object_mut().expect("objeto garantido acima");
    let packages = objeto
        .entry("packages".to_owned())
        .or_insert_with(|| json!([]));
    if !packages.is_array() {
        *packages = json!([]);
    }
    let lista = packages.as_array_mut().expect("array garantido acima");
    if lista.iter().any(|item| item.as_str() == Some(caminho)) {
        return false;
    }
    lista.push(json!(caminho));
    true
}

fn copiar_pasta(origem: &Path, destino: &Path) -> std::io::Result<()> {
    fs::create_dir_all(destino)?;
    for entrada in fs::read_dir(origem)? {
        let entrada = entrada?;
        let alvo = destino.join(entrada.file_name());
        if entrada.file_type()?.is_dir() {
            copiar_pasta(&entrada.path(), &alvo)?;
        } else {
            fs::copy(entrada.path(), &alvo)?;
        }
    }
    Ok(())
}

/// Prepara o pi-code embutido: copia de `resources/pi-packages/pi-code`
/// para `~/.assistente-pessoal/pi-packages/pi-code` (se ainda não lá
/// estiver) e regista o caminho local em `~/.pi/agent/settings.json`,
/// mesclando sem apagar o que já existir. Sem o recurso (build de
/// desenvolvimento), não faz nada.
pub fn preparar_pi_code_embutido(pasta_recursos: &Path, pasta_utilizador: &Path) -> Result<bool, String> {
    let origem = pasta_recursos.join("pi-packages").join("pi-code");
    if !origem.join("package.json").is_file() {
        return Ok(false);
    }
    let destino = pasta_utilizador
        .join(".assistente-pessoal")
        .join("pi-packages")
        .join("pi-code");
    if !destino.join("package.json").is_file() {
        copiar_pasta(&origem, &destino).map_err(|erro| erro.to_string())?;
    }
    let pasta_agent = pasta_utilizador.join(".pi").join("agent");
    fs::create_dir_all(&pasta_agent).map_err(|erro| erro.to_string())?;
    let caminho_settings = pasta_agent.join("settings.json");
    let mut settings: Value = fs::read(&caminho_settings)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_else(|| json!({}));
    let caminho = destino.to_string_lossy().into_owned();
    if mesclar_package_local(&mut settings, &caminho) {
        let temporario = caminho_settings.with_extension("json.tmp");
        fs::write(
            &temporario,
            serde_json::to_string_pretty(&settings).map_err(|erro| erro.to_string())?,
        )
        .map_err(|erro| erro.to_string())?;
        fs::rename(&temporario, &caminho_settings).map_err(|erro| erro.to_string())?;
    }
    Ok(true)
}

pub fn pasta_utilizador() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mescla_sem_apagar_o_que_existe() {
        let mut settings = json!({"model": "x", "packages": ["npm:outro"]});
        assert!(mesclar_package_local(&mut settings, "C:\\pi-code"));
        assert_eq!(settings["model"], "x");
        assert_eq!(settings["packages"][0], "npm:outro");
        assert_eq!(settings["packages"][1], "C:\\pi-code");
        assert!(!mesclar_package_local(&mut settings, "C:\\pi-code"));
    }

    #[test]
    fn prepara_pi_code_e_regista_uma_vez() {
        let recursos = tempfile::tempdir().unwrap();
        let utilizador = tempfile::tempdir().unwrap();
        let origem = recursos.path().join("pi-packages/pi-code");
        fs::create_dir_all(&origem).unwrap();
        fs::write(origem.join("package.json"), r#"{"name":"pi-code"}"#).unwrap();
        // Settings existentes do utilizador são preservadas.
        let agent = utilizador.path().join(".pi/agent");
        fs::create_dir_all(&agent).unwrap();
        fs::write(agent.join("settings.json"), r#"{"theme":"dark"}"#).unwrap();

        assert!(preparar_pi_code_embutido(recursos.path(), utilizador.path()).unwrap());
        assert!(preparar_pi_code_embutido(recursos.path(), utilizador.path()).unwrap());
        let settings: Value =
            serde_json::from_slice(&fs::read(agent.join("settings.json")).unwrap()).unwrap();
        assert_eq!(settings["theme"], "dark");
        assert_eq!(settings["packages"].as_array().unwrap().len(), 1);
        assert!(utilizador
            .path()
            .join(".assistente-pessoal/pi-packages/pi-code/package.json")
            .is_file());
    }

    #[test]
    fn sem_recurso_nao_faz_nada() {
        let recursos = tempfile::tempdir().unwrap();
        let utilizador = tempfile::tempdir().unwrap();
        assert!(!preparar_pi_code_embutido(recursos.path(), utilizador.path()).unwrap());
    }
}
