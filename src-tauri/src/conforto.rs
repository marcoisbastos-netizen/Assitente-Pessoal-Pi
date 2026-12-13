//! Passo 4d — Brilho do ecrã, volume e "não incomodar" próprio.
//!
//! Brilho (PESQUISA-APIS-SO.md 1.4): tenta WMI primeiro (ecrã interno,
//! via PowerShell com comandos fixos) e DDC/CI depois (monitor externo,
//! via APIs Win32). Quando nenhum responde, os comandos devolvem
//! `suportado: false` em vez de falhar em silêncio — o frontend mostra
//! "não suportado neste ecrã". Depende do monitor: a maioria dos
//! monitores de secretária não expõe brilho ao Windows, por isso o
//! teste no PC do Samuel é obrigatório.
//!
//! Volume: Core Audio do Windows (`IAudioEndpointVolume`, via crate
//! `windows`). Sem permissões especiais; funciona numa app não
//! empacotada. Fora do Windows, `suportado` é falso.
//!
//! "Não incomodar": é um **modo próprio da app** — não há API pública
//! para mudar o modo do Windows (Focus Assist). Quando está ativo, a
//! app guarda os avisos em vez de os mostrar (`enviar_notificacao`,
//! em `system.rs`, retém-nos); ao desligar, mostra os retidos (no
//! máximo 10, mais um resumo se houver mais). O "até" fica guardado
//! nas definições (`settings.nao_incomodar_ate`) e sobrevive a
//! reinícios; as notificações retidas ficam só em memória. O estado
//! do Windows é só lido (`SHQueryUserNotificationState`), para a app
//! não avisar quando o Windows já está em apresentação ou ecrã inteiro.

use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

#[cfg(windows)]
use std::time::Duration;

use tauri::{AppHandle, Runtime, State};
use tauri_plugin_notification::NotificationExt as _;

use crate::commands::AppState;
use crate::error::{AppError, AppResult};
use crate::models::{EstadoBrilho, EstadoNaoIncomodar, EstadoVolume, NotificacaoRetida};

/// Máximo de notificações retidas em memória; as mais antigas saem
/// quando chegam novas. Os lembretes com a app fechada não passam
/// por aqui — continuam pelo Agendador de Tarefas (passo 5).
const MAX_RETIDAS: usize = 20;
/// Quantas notificações retidas são mostradas ao desligar o modo.
const MAX_MOSTRAR_AO_DESLIGAR: usize = 10;
/// Timeout de cada chamada ao PowerShell (WMI): o WMI pode ser lento,
/// mas não pode bloquear a app. Só no Windows (é onde o PowerShell corre).
#[cfg(windows)]
const TIMEOUT_POWERSHELL: Duration = Duration::from_secs(15);

fn erro(mensagem: String) -> AppError {
    AppError::Message(mensagem)
}

/// Instante Unix atual (segundos).
pub fn agora_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// O "não incomodar" está ativo? Um "até" no passado conta como
/// desligado — não é preciso limpar a definição para ele parar.
pub fn dnd_esta_ativo(ate_unix: Option<i64>) -> bool {
    ate_unix.map(|ate| ate > agora_unix()).unwrap_or(false)
}

/// Notificações retidas pelo "não incomodar" (só em memória).
/// Gerido pelo Tauri (`App::manage`) e partilhado com `system.rs`.
pub struct NaoIncomodar {
    retidas: Mutex<Vec<NotificacaoRetida>>,
}

impl Default for NaoIncomodar {
    fn default() -> Self {
        Self {
            retidas: Mutex::new(Vec::new()),
        }
    }
}

impl NaoIncomodar {
    /// Guarda um aviso retido. Quando chega ao limite, sai o mais antigo.
    pub fn reter(&self, titulo: String, corpo: String) {
        let mut retidas = self.retidas.lock().unwrap_or_else(|e| e.into_inner());
        if retidas.len() >= MAX_RETIDAS {
            retidas.remove(0);
        }
        retidas.push(NotificacaoRetida {
            titulo,
            corpo,
            quando_unix: agora_unix(),
        });
    }

    pub fn listar(&self) -> Vec<NotificacaoRetida> {
        self.retidas
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn contar(&self) -> usize {
        self.retidas
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .len()
    }

    /// Tira todas as retidas de uma vez (ao desligar o modo).
    pub fn libertar(&self) -> Vec<NotificacaoRetida> {
        let mut retidas = self.retidas.lock().unwrap_or_else(|e| e.into_inner());
        std::mem::take(&mut *retidas)
    }
}

/// Se o "não incomodar" estiver ativo, retém o aviso e devolve `true`.
/// Chamado por `system::enviar_notificacao` antes de mostrar o toast.
pub fn reter_se_ativo(
    dnd: &NaoIncomodar,
    ate_unix: Option<i64>,
    titulo: &str,
    corpo: &str,
) -> bool {
    if !dnd_esta_ativo(ate_unix) {
        return false;
    }
    dnd.reter(titulo.to_string(), corpo.to_string());
    true
}

// ---------------------------------------------------------------------------
// Brilho
// ---------------------------------------------------------------------------

/// Lê o brilho atual (0–100). Nunca falha: devolve `suportado: false`
/// quando nenhum ecrã responde ou fora do Windows.
#[tauri::command]
pub fn obter_brilho() -> AppResult<EstadoBrilho> {
    #[cfg(windows)]
    {
        if let Some(nivel) = brilho_wmi_ler()? {
            return Ok(EstadoBrilho {
                suportado: true,
                brilho: Some(nivel),
                metodo: Some("wmi".into()),
            });
        }
        if let Some(nivel) = brilho_ddc_ler() {
            return Ok(EstadoBrilho {
                suportado: true,
                brilho: Some(nivel),
                metodo: Some("ddc".into()),
            });
        }
        Ok(EstadoBrilho {
            suportado: false,
            brilho: None,
            metodo: None,
        })
    }
    #[cfg(not(windows))]
    Ok(EstadoBrilho {
        suportado: false,
        brilho: None,
        metodo: None,
    })
}

/// Define o brilho (0–100) pelo mesmo caminho que respondeu à leitura
/// (WMI primeiro, DDC/CI depois). Erro claro quando nenhum ecrã aceita.
#[tauri::command]
pub fn definir_brilho(nivel: u8) -> AppResult<EstadoBrilho> {
    if nivel > 100 {
        return Err(erro("O brilho tem de estar entre 0 e 100".into()));
    }
    #[cfg(windows)]
    {
        if brilho_wmi_definir(nivel)? {
            return obter_brilho();
        }
        if brilho_ddc_definir(nivel) {
            return obter_brilho();
        }
        return Err(erro(
            "Brilho não suportado neste ecrã: nem o WMI nem o DDC/CI responderam. \
            A maioria dos monitores de secretária não expõe brilho ao Windows."
                .into(),
        ));
    }
    #[cfg(not(windows))]
    {
        let _ = nivel;
        Err(erro(
            "O brilho do ecrã só está disponível no Windows".into(),
        ))
    }
}

/// Corre o PowerShell com um comando fixo e devolve a saída (texto
/// aparado) ou `None` quando o comando correu mas não devolveu nada
/// útil (ex.: a classe WMI não existe neste PC). Só falha quando o
/// PowerShell não arranca ou o tempo esgota — tal como `office.rs`,
/// espera por sondagem (`try_wait`) para poder matar o processo.
#[cfg(windows)]
fn correr_powershell(comando: &str) -> AppResult<Option<String>> {
    use std::process::{Command, Stdio};

    let exe = which::which("powershell.exe").unwrap_or_else(|_| "powershell.exe".into());
    let mut filho = Command::new(exe)
        .args(["-NoProfile", "-NonInteractive", "-Command", comando])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| erro("Não foi possível correr o PowerShell".into()))?;
    let inicio = std::time::Instant::now();
    loop {
        match filho.try_wait() {
            Ok(Some(_)) => {
                let saida = filho
                    .wait_with_output()
                    .map_err(|_| erro("Não foi possível ler a saída do PowerShell".into()))?;
                if !saida.status.success() {
                    return Ok(None);
                }
                let texto = String::from_utf8_lossy(&saida.stdout).trim().to_string();
                return Ok(if texto.is_empty() { None } else { Some(texto) });
            }
            Ok(None) => {
                if inicio.elapsed() >= TIMEOUT_POWERSHELL {
                    let _ = filho.kill();
                    let _ = filho.wait();
                    return Err(erro(
                        "O PowerShell demorou demasiado tempo (limite de 15 segundos)".into(),
                    ));
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(_) => return Err(erro("Não foi possível correr o PowerShell".into())),
        }
    }
}

/// Brilho atual por WMI (ecrã interno). `Ok(None)` quando o PC não
/// expõe brilho por WMI — é o caso da maioria dos monitores externos.
#[cfg(windows)]
fn brilho_wmi_ler() -> AppResult<Option<u8>> {
    let saida = correr_powershell(
        "Get-CimInstance -Namespace root/wmi -ClassName WmiMonitorBrightness \
         | Select-Object -ExpandProperty CurrentBrightness",
    )?;
    let Some(texto) = saida else {
        return Ok(None);
    };
    Ok(texto.trim().parse::<u8>().ok().filter(|n| *n <= 100))
}

/// Define o brilho por WMI. Devolve `true` quando o Windows aceitou
/// (ReturnValue 0); `false` quando o WMI não responde neste PC.
#[cfg(windows)]
fn brilho_wmi_definir(nivel: u8) -> AppResult<bool> {
    let comando = format!(
        "$m = Get-CimInstance -Namespace root/wmi -ClassName WmiMonitorBrightnessMethods; \
         $r = Invoke-CimMethod -InputObject $m -MethodName WmiSetBrightness \
         -Arguments @{{Timeout=1; Brightness={nivel}}}; $r.ReturnValue"
    );
    let saida = correr_powershell(&comando)?;
    Ok(saida.as_deref().map(str::trim) == Some("0"))
}

/// Brilho por DDC/CI (monitor externo), via APIs Win32. Devolve `None`
/// quando nenhum monitor físico responde — a maioria dos monitores
/// precisa do DDC/CI ligado nas definições do próprio monitor.
#[cfg(windows)]
fn brilho_ddc_ler() -> Option<u8> {
    let mut resultado = None;
    para_cada_monitor_fisico(|monitor| {
        if resultado.is_some() {
            return;
        }
        let mut minimo = 0u32;
        let mut atual = 0u32;
        let mut maximo = 0u32;
        let ok = unsafe {
            windows::Win32::Devices::Display::GetMonitorBrightness(
                monitor, &mut minimo, &mut atual, &mut maximo,
            ) != 0
        };
        if ok && maximo > minimo {
            let normalizado = ((atual.saturating_sub(minimo)) * 100 / (maximo - minimo)) as u8;
            resultado = Some(normalizado.min(100));
        }
    });
    resultado
}

/// Define o brilho por DDC/CI em todos os monitores que aceitam.
/// Devolve `true` quando pelo menos um aceitou.
#[cfg(windows)]
fn brilho_ddc_definir(nivel: u8) -> bool {
    let mut aplicado = false;
    para_cada_monitor_fisico(|monitor| {
        let ok = unsafe {
            windows::Win32::Devices::Display::SetMonitorBrightness(monitor, u32::from(nivel)) != 0
        };
        if ok {
            aplicado = true;
        }
    });
    aplicado
}

/// Corre `f` em cada monitor físico do PC e liberta os handles no fim.
/// Os monitores que não respondem são saltados em silêncio.
#[cfg(windows)]
fn para_cada_monitor_fisico(mut f: impl FnMut(windows::Win32::Foundation::HANDLE)) {
    use windows::Win32::Devices::Display::{
        DestroyPhysicalMonitors, GetNumberOfPhysicalMonitorsFromHMONITOR,
        GetPhysicalMonitorsFromHMONITOR, PHYSICAL_MONITOR,
    };
    use windows::Win32::Foundation::{LPARAM, RECT};
    use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, HDC, HMONITOR};
    use windows::core::BOOL;

    unsafe extern "system" fn recolher(
        monitor: HMONITOR,
        _dc: HDC,
        _rect: *mut RECT,
        dados: LPARAM,
    ) -> BOOL {
        let lista = unsafe { &mut *(dados.0 as *mut Vec<HMONITOR>) };
        lista.push(monitor);
        BOOL(1)
    }

    let mut ecras: Vec<HMONITOR> = Vec::new();
    let ok = unsafe {
        EnumDisplayMonitors(
            None,
            None,
            Some(recolher),
            LPARAM(&mut ecras as *mut Vec<HMONITOR> as isize),
        )
        .as_bool()
    };
    if !ok {
        return;
    }
    for ecra in ecras {
        unsafe {
            let mut quantidade = 0u32;
            if GetNumberOfPhysicalMonitorsFromHMONITOR(ecra, &mut quantidade).is_err()
                || quantidade == 0
            {
                continue;
            }
            let mut lote: Vec<PHYSICAL_MONITOR> =
                vec![std::mem::zeroed(); quantidade as usize];
            if GetPhysicalMonitorsFromHMONITOR(ecra, &mut lote).is_err() {
                continue;
            }
            for fisico in &lote {
                f(fisico.hPhysicalMonitor);
            }
            let _ = DestroyPhysicalMonitors(&lote);
        }
    }
}

// ---------------------------------------------------------------------------
// Volume
// ---------------------------------------------------------------------------

/// Volume atual do sistema (0.0–1.0) e se está silenciado. Nunca falha:
/// fora do Windows devolve `suportado: false`.
#[tauri::command]
pub fn obter_volume() -> AppResult<EstadoVolume> {
    #[cfg(windows)]
    {
        volume_windows()
    }
    #[cfg(not(windows))]
    Ok(EstadoVolume {
        suportado: false,
        volume: 0.0,
        silenciado: false,
    })
}

/// Define o volume (0.0–1.0). Rejeita valores fora do intervalo e
/// `NaN`. Devolve o estado depois da alteração.
#[tauri::command]
pub fn definir_volume(nivel: f32) -> AppResult<EstadoVolume> {
    if !(0.0..=1.0).contains(&nivel) {
        return Err(erro("O volume tem de estar entre 0 e 1".into()));
    }
    #[cfg(windows)]
    {
        com_volume(|volume| unsafe {
            volume.SetMasterVolumeLevelScalar(nivel, std::ptr::null())?;
            Ok(())
        })?;
        volume_windows()
    }
    #[cfg(not(windows))]
    {
        let _ = nivel;
        Err(erro("O volume do sistema só está disponível no Windows".into()))
    }
}

/// Liga ou desliga o silêncio do sistema. Devolve o estado depois da
/// alteração.
#[tauri::command]
pub fn definir_mudo(mudo: bool) -> AppResult<EstadoVolume> {
    #[cfg(windows)]
    {
        com_volume(|volume| unsafe {
            volume.SetMute(mudo, std::ptr::null())?;
            Ok(())
        })?;
        volume_windows()
    }
    #[cfg(not(windows))]
    {
        let _ = mudo;
        Err(erro("O volume do sistema só está disponível no Windows".into()))
    }
}

/// Lê o volume por Core Audio (`IAudioEndpointVolume`). Só no Windows.
#[cfg(windows)]
fn volume_windows() -> AppResult<EstadoVolume> {
    com_volume(|volume| {
        let nivel = unsafe { volume.GetMasterVolumeLevelScalar()? };
        let mudo = unsafe { volume.GetMute()? };
        Ok(EstadoVolume {
            suportado: true,
            volume: nivel.clamp(0.0, 1.0),
            silenciado: mudo.as_bool(),
        })
    })
}

/// Corre `f` com o `IAudioEndpointVolume` do dispositivo de saída
/// predefinido, tratando do COM (iniciar/fechar) à volta. O padrão é
/// o do projeto deej2 (ver PESQUISA-APIS-SO.md 1.4).
#[cfg(windows)]
fn com_volume<T>(
    f: impl FnOnce(
        &windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume,
    ) -> windows::core::Result<T>,
) -> AppResult<T> {
    use windows::Win32::Media::Audio::{
        eConsole, eRender, IMMDeviceEnumerator, MMDeviceEnumerator,
    };
    use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_APARTMENTTHREADED,
    };

    unsafe {
        let inicio = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        if inicio.is_err() {
            return Err(erro("Não foi possível iniciar o áudio do Windows".into()));
        }
        let resultado: windows::core::Result<T> = (|| {
            let enumerador: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let dispositivo = enumerador.GetDefaultAudioEndpoint(eRender, eConsole)?;
            let volume: IAudioEndpointVolume = dispositivo.Activate(CLSCTX_ALL, None)?;
            f(&volume)
        })();
        CoUninitialize();
        resultado.map_err(|e| {
            erro(format!(
                "Não foi possível falar com o áudio do Windows: {e}"
            ))
        })
    }
}

// ---------------------------------------------------------------------------
// "Não incomodar" próprio da app
// ---------------------------------------------------------------------------

/// Lê o estado do "não incomodar" do Windows
/// (`SHQueryUserNotificationState`). Só leitura; fora do Windows, ou
/// quando a leitura falha, devolve `"desconhecido"`.
fn estado_notificacao_windows() -> String {
    #[cfg(windows)]
    {
        use windows::Win32::UI::Shell::{
            SHQueryUserNotificationState, QUNS_ACCEPTS_NOTIFICATIONS, QUNS_BUSY,
            QUNS_PRESENTATION_MODE, QUNS_QUIET_TIME, QUNS_RUNNING_D3D_FULL_SCREEN,
        };
        unsafe {
            let estado = match SHQueryUserNotificationState() {
                Ok(estado) => estado,
                Err(_) => return "desconhecido".into(),
            };
            match estado {
                QUNS_ACCEPTS_NOTIFICATIONS => "aceita",
                QUNS_BUSY => "ocupado",
                QUNS_RUNNING_D3D_FULL_SCREEN => "ecra_inteiro",
                QUNS_PRESENTATION_MODE => "apresentacao",
                QUNS_QUIET_TIME => "hora_silencio",
                _ => "desconhecido",
            }
            .to_string()
        }
    }
    #[cfg(not(windows))]
    "desconhecido".to_string()
}

/// Estado atual do "não incomodar": se está ativo, até quando, quantos
/// avisos estão retidos e o que o Windows diz sobre notificações.
#[tauri::command]
pub fn obter_nao_incomodar(
    state: State<'_, AppState>,
    dnd: State<'_, NaoIncomodar>,
) -> AppResult<EstadoNaoIncomodar> {
    let ate = state.manager.config.settings().nao_incomodar_ate;
    Ok(EstadoNaoIncomodar {
        ativo: dnd_esta_ativo(ate),
        ate_unix: ate,
        retidas: dnd.contar(),
        windows_estado: estado_notificacao_windows(),
    })
}

/// Liga o "não incomodar" até ao instante Unix `ate_unix`, ou desliga-o
/// com `None`. Ao desligar, mostra os avisos retidos (no máximo 10,
/// mais um resumo se houver mais) e limpa a lista. Uma hora no passado
/// é rejeitada — o modo tem de ser no futuro.
#[tauri::command]
pub fn definir_nao_incomodar<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    dnd: State<'_, NaoIncomodar>,
    ate_unix: Option<i64>,
) -> AppResult<EstadoNaoIncomodar> {
    if let Some(ate) = ate_unix
        && ate <= agora_unix()
    {
        return Err(erro(
            "A hora do \"não incomodar\" tem de ser no futuro".into(),
        ));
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
            autostart: None,
            nao_incomodar_ate: Some(ate_unix),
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
    if ate_unix.is_none() {
        mostrar_retidas(&app, &dnd);
    }
    Ok(EstadoNaoIncomodar {
        ativo: dnd_esta_ativo(settings.nao_incomodar_ate),
        ate_unix: settings.nao_incomodar_ate,
        retidas: dnd.contar(),
        windows_estado: estado_notificacao_windows(),
    })
}

/// Mostra os avisos retidos quando o modo desliga (no máximo 10) e,
/// se houver mais, um resumo com a contagem. Falhas a mostrar um aviso
/// não impedem os outros — cada um é tentado por si.
fn mostrar_retidas<R: Runtime>(app: &AppHandle<R>, dnd: &NaoIncomodar) {
    let retidas = dnd.libertar();
    if retidas.is_empty() {
        return;
    }
    let total = retidas.len();
    for retida in retidas.into_iter().take(MAX_MOSTRAR_AO_DESLIGAR) {
        let _ = app
            .notification()
            .builder()
            .title(retida.titulo)
            .body(retida.corpo)
            .show();
    }
    if total > MAX_MOSTRAR_AO_DESLIGAR {
        let _ = app
            .notification()
            .builder()
            .title("Notificações retidas")
            .body(format!(
                "Mais {} notificações ficaram retidas durante o \"não incomodar\".",
                total - MAX_MOSTRAR_AO_DESLIGAR
            ))
            .show();
    }
}

/// Lista os avisos retidos, do mais antigo ao mais recente.
#[tauri::command]
pub fn listar_notificacoes_retidas(
    dnd: State<'_, NaoIncomodar>,
) -> AppResult<Vec<NotificacaoRetida>> {
    Ok(dnd.listar())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dnd_ativo_so_com_hora_futura() {
        assert!(dnd_esta_ativo(Some(agora_unix() + 3600)));
        assert!(!dnd_esta_ativo(Some(agora_unix() - 1)));
        assert!(!dnd_esta_ativo(Some(agora_unix())));
        assert!(!dnd_esta_ativo(None));
    }

    #[test]
    fn reter_limita_a_20_e_libertar_esvazia() {
        let dnd = NaoIncomodar::default();
        for i in 0..25 {
            dnd.reter(format!("Aviso {i}"), "corpo".into());
        }
        assert_eq!(dnd.contar(), MAX_RETIDAS);
        let lista = dnd.listar();
        assert_eq!(lista[0].titulo, "Aviso 5", "o mais antigo sai primeiro");
        assert_eq!(lista[19].titulo, "Aviso 24");
        let libertadas = dnd.libertar();
        assert_eq!(libertadas.len(), MAX_RETIDAS);
        assert_eq!(dnd.contar(), 0);
        assert!(dnd.listar().is_empty());
    }

    #[test]
    fn reter_se_ativo_so_retem_quando_ativo() {
        let dnd = NaoIncomodar::default();
        assert!(!reter_se_ativo(&dnd, None, "t", "c"));
        assert!(!reter_se_ativo(&dnd, Some(agora_unix() - 10), "t", "c"));
        assert_eq!(dnd.contar(), 0);
        assert!(reter_se_ativo(&dnd, Some(agora_unix() + 600), "t", "c"));
        assert_eq!(dnd.contar(), 1);
    }

    #[test]
    fn brilho_sem_suporte_fora_do_windows() {
        // Nesta VM (Linux) nenhum ecrã responde: o comando nunca falha,
        // devolve suportado: false para o frontend mostrar a mensagem.
        let estado = obter_brilho().expect("obter brilho");
        assert!(!estado.suportado);
        assert!(estado.brilho.is_none());
        assert!(estado.metodo.is_none());
    }

    #[test]
    fn definir_brilho_rejeita_acima_de_100() {
        assert!(definir_brilho(101).is_err());
        assert!(definir_brilho(255).is_err());
    }

    #[test]
    fn volume_sem_suporte_fora_do_windows() {
        let estado = obter_volume().expect("obter volume");
        assert!(!estado.suportado);
        assert!(definir_volume(0.5).is_err());
        assert!(definir_mudo(true).is_err());
    }

    #[test]
    fn definir_volume_rejeita_fora_do_intervalo() {
        assert!(definir_volume(-0.1).is_err());
        assert!(definir_volume(1.01).is_err());
        assert!(definir_volume(f32::NAN).is_err());
        assert!(definir_volume(f32::INFINITY).is_err());
    }

    #[test]
    fn estado_windows_desconhecido_fora_do_windows() {
        assert_eq!(estado_notificacao_windows(), "desconhecido");
    }
}
