//! Passo 4a — APIs do SO: notificações, arranque e estado do PC.
//!
//! - Notificações: `tauri-plugin-notification` v2 (já vinha na base).
//!   Em `tauri dev` o toast no Windows é um popup simples; o toast rico
//!   só aparece com a app instalada (PESQUISA-APIS-SO.md 1.1).
//! - Arranque do SO: `tauri-plugin-autostart` v2.7.0. Ligado por defeito
//!   (DEFINICAO.md 7.9); a configuração inicial pergunta e as definições
//!   permitem mudar. No Windows escreve em `HKCU\...\Run`.
//! - Estado do PC: crate `sysinfo` (discos, memória, rede, SO). A bateria
//!   não existe no `sysinfo` e o HP ProDesk 600 G3 é um desktop sem
//!   bateria, por isso `bateria_percentagem` é sempre `None` por agora;
//!   a app não deve mostrar o cartão de bateria nesse caso.

use sysinfo::{Disks, Networks, System};
use tauri::{AppHandle, Runtime, State};
use tauri_plugin_autostart::ManagerExt as _;
use tauri_plugin_notification::NotificationExt as _;

use crate::{
    commands::AppState,
    conforto::{reter_se_ativo, NaoIncomodar},
    error::{AppError, AppResult},
    models::{DiscoInfo, EstadoPc, RedeInfo},
};

const MAX_TITULO_CHARS: usize = 128;
const MAX_CORPO_CHARS: usize = 512;

/// Envia uma notificação do sistema (título + corpo). Falha de forma
/// explícita quando o título/corpo estão vazios ou são demasiado longos,
/// e quando o plugin não consegue mostrar o aviso (ex.: notificações
/// desligadas no Windows).
///
/// Passo 4d: quando o "não incomodar" próprio da app está ativo, o
/// aviso fica retido em vez de ser mostrado — é mostrado depois,
/// quando o modo desliga.
#[tauri::command]
pub fn enviar_notificacao<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    dnd: State<'_, NaoIncomodar>,
    titulo: String,
    corpo: String,
) -> AppResult<()> {
    let titulo = titulo.trim();
    let corpo = corpo.trim();
    if titulo.is_empty() {
        return Err(AppError::Message(
            "O título da notificação não pode estar vazio".into(),
        ));
    }
    if titulo.chars().count() > MAX_TITULO_CHARS || corpo.chars().count() > MAX_CORPO_CHARS {
        return Err(AppError::Message(
            "Título ou corpo da notificação demasiado longo".into(),
        ));
    }
    if reter_se_ativo(
        &dnd,
        state.manager.config.settings().nao_incomodar_ate,
        titulo,
        corpo,
    ) {
        return Ok(());
    }
    app.notification()
        .builder()
        .title(titulo)
        .body(corpo)
        .show()
        .map_err(|error| AppError::Message(format!("Não foi possível mostrar a notificação: {error}")))
}

/// Lê o estado do arranque do SO (a app abre ao iniciar sessão?).
#[tauri::command]
pub fn obter_arranque<R: Runtime>(app: AppHandle<R>) -> AppResult<bool> {
    app.autolaunch()
        .is_enabled()
        .map_err(|error| AppError::Message(format!("Não foi possível ler o arranque do SO: {error}")))
}

/// Liga ou desliga o arranque do SO e guarda a escolha nas definições,
/// para a configuração inicial e as definições ficarem em sintonia.
#[tauri::command]
pub fn definir_arranque<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    ativo: bool,
) -> AppResult<bool> {
    if ativo {
        app.autolaunch()
            .enable()
            .map_err(|error| AppError::Message(format!("Não foi possível ligar o arranque do SO: {error}")))?;
    } else {
        app.autolaunch()
            .disable()
            .map_err(|error| AppError::Message(format!("Não foi possível desligar o arranque do SO: {error}")))?;
    }
    let settings = state
        .manager
        .config
        .update_settings(crate::models::SettingsPatch {
            theme: None,
            idle_timeout_minutes: None,
            sidebar_collapsed: None,
            pi_path: None,
            active_project_id: None,
            show_reasoning: None,
            terminal_shell: None,
            notify_on_completion: None,
            minimize_to_tray: None,
            autostart: Some(ativo),
            nao_incomodar_ate: None,
            quick_entry_shortcut: None,
            voz_base_url: None,
            provedor_nome: None,
            provedor_modelo_chat: None,
            provedor_modelo_embedding: None,
            voz_modelo_stt: None,
            voz_modelo_tts: None,
            voz_nome: None,
            nome_assistente: None,
            tom_assistente: None,
            mostrar_mascote: None,
            permissoes_sozinho: None,
            feed_nichos: None,
            feed_resumo_agendado: None,
            feed_gnews_base_url: None,
            feed_youtube_base_url: None,
            biblioteca_npm_base_url: None,
            nome_utilizador: None,
            configuracao_inicial_feita: None,
        })?;
    Ok(settings.autostart)
}

/// Estado do PC: memória, discos, redes, SO e nome do PC. A bateria é
/// `None` num desktop sem bateria. Leitura só, sem permissões especiais.
#[tauri::command]
pub fn estado_pc() -> AppResult<EstadoPc> {
    let mut system = System::new_all();
    system.refresh_memory();
    let discos = Disks::new_with_refreshed_list()
        .iter()
        .map(|disco| DiscoInfo {
            nome: disco.name().to_string_lossy().into_owned(),
            ponto_montagem: disco.mount_point().to_string_lossy().into_owned(),
            sistema_ficheiros: disco.file_system().to_string_lossy().into_owned(),
            total_bytes: disco.total_space(),
            livre_bytes: disco.available_space(),
        })
        .collect();
    let redes = Networks::new_with_refreshed_list()
        .iter()
        .map(|(nome, dados)| RedeInfo {
            nome: nome.clone(),
            mac: Some(dados.mac_address().to_string()),
            enderecos_ip: dados
                .ip_networks()
                .iter()
                .map(|rede| rede.addr.to_string())
                .collect(),
        })
        .collect();
    Ok(EstadoPc {
        bateria_percentagem: None,
        memoria_total_bytes: system.total_memory(),
        memoria_usada_bytes: system.used_memory(),
        memoria_livre_bytes: system.free_memory(),
        discos,
        redes,
        sistema_operativo: System::long_os_version(),
        nome_pc: System::host_name(),
    })
}

/// Aplica a definição de arranque guardada quando a app arranca.
/// Chamado no `setup` do `lib.rs`. Um falhanço aqui não pode impedir
/// a app de abrir — regista-se o aviso e continua-se.
pub fn aplicar_arranque_guardado<R: Runtime>(app: &AppHandle<R>, ativo: bool) {
    let resultado = if ativo {
        app.autolaunch().enable()
    } else {
        app.autolaunch().disable()
    };
    if let Err(error) = resultado {
        tracing::warn!("não foi possível aplicar o arranque do SO guardado: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn estado_pc_tem_memoria_e_discos() {
        let estado = estado_pc().expect("estado do PC");
        assert!(estado.memoria_total_bytes > 0, "memória total deve ser > 0");
        assert!(!estado.discos.is_empty(), "deve haver pelo menos um disco");
        assert!(
            estado.discos.iter().any(|disco| disco.total_bytes > 0),
            "pelo menos um disco deve ter capacidade"
        );
    }

    #[test]
    fn estado_pc_serializa_sem_bateria_num_desktop() {
        let estado = estado_pc().expect("estado do PC");
        let json = serde_json::to_value(&estado).expect("serializar estado do PC");
        // Num desktop sem bateria a chave existe e é null — o frontend
        // esconde o cartão de bateria nesse caso.
        assert!(json.get("bateriaPercentagem").is_some());
        assert!(json["bateriaPercentagem"].is_null());
        assert!(json.get("memoriaTotalBytes").is_some());
    }
}
