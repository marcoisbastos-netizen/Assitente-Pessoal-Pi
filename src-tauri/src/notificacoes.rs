//! Passo 4g — Ler notificações do Windows.
//!
//! Não existe plugin Tauri para ler notificações de outras apps (o
//! `tauri-plugin-notification` do 4a só envia). O caminho é WinRT
//! `UserNotificationListener`, chamado diretamente de Rust com a crate
//! `windows` (PESQUISA-APIS-SO.md 1.3):
//!
//! - `RequestAccessAsync()` pede a permissão ao utilizador; sem ela, o
//!   Windows devolve a lista vazia **em silêncio** — por isso cada
//!   comando verifica primeiro `GetAccessStatus()` e devolve o estado
//!   de acesso com uma mensagem clara, nunca uma lista vazia muda.
//! - `GetNotificationsAsync(NotificationKinds::Toast)` lista os toasts
//!   ainda ativos no centro de notificações. É uma fotografia, não um
//!   fluxo: o evento de alteração falha numa app não empacotada
//!   (`0x80070490`), por isso o frontend pergunta de 5 em 5 segundos
//!   **só enquanto o painel está aberto** (polling) e compara.
//! - `RemoveNotification(id)` dispensa uma notificação, só quando o
//!   utilizador clica no botão dela no painel.
//!
//! Privacidade: o conteúdo lido **não é guardado** — não vai para o
//! SQLite, nem para ficheiros, nem para registos (logs). Vive só na
//! memória, enquanto o painel está aberto, com título e texto cortados
//! e a lista limitada. Fora do Windows, `suportado` é falso.

use crate::error::{AppError, AppResult};
use crate::models::{EstadoAcessoNotificacoes, EstadoLeituraNotificacoes};
#[cfg(any(windows, test))]
use crate::models::NotificacaoWindows;

/// Máximo de notificações devolvidas de uma vez (as mais recentes).
#[cfg(any(windows, test))]
const MAX_NOTIFICACOES: usize = 50;
/// Corte do título lido — o painel não precisa de textos enormes, e
/// quanto menos conteúdo sensível circular, melhor.
#[cfg(windows)]
const MAX_TITULO: usize = 200;
/// Corte do texto lido.
#[cfg(windows)]
const MAX_TEXTO: usize = 500;
/// Corte do nome da app de origem.
#[cfg(windows)]
const MAX_APP: usize = 100;

fn erro(mensagem: String) -> AppError {
    AppError::Message(mensagem)
}

/// Rótulo do estado de acesso a partir do valor WinRT
/// (`UserNotificationListenerAccessStatus`: 0 não definido, 1
/// permitido, 2 negado). Qualquer outro valor é "desconhecido".
#[cfg(any(windows, test))]
fn acesso_rotulo(valor: i32) -> &'static str {
    match valor {
        0 => "nao_definido",
        1 => "permitido",
        2 => "negado",
        _ => "desconhecido",
    }
}

/// Mensagem clara para cada estado de acesso — é isto que impede a
/// lista vazia silenciosa do Windows de parecer "não há notificações".
fn acesso_mensagem(acesso: &str) -> Option<String> {
    match acesso {
        "permitido" => None,
        "negado" => Some(
            "O Windows não autorizou a app a ler notificações. Abre as definições \
             de privacidade (Definições → Privacidade e segurança → Notificações) \
             e permite o acesso a esta app."
                .into(),
        ),
        "nao_definido" => Some(
            "Ainda não deste permissão para a app ler as notificações do Windows. \
             Prime \"Pedir permissão\" para o Windows te perguntar."
                .into(),
        ),
        _ => Some(
            "Não foi possível confirmar a permissão de leitura de notificações \
             no Windows."
                .into(),
        ),
    }
}

/// Corta um texto a `max` caracteres (por caracteres, não por bytes,
/// para nunca partir um acento a meio), com reticências quando corta.
#[cfg(any(windows, test))]
fn truncar(texto: &str, max: usize) -> String {
    let limpo = texto.trim();
    if limpo.chars().count() <= max {
        return limpo.to_string();
    }
    let cortado: String = limpo.chars().take(max).collect();
    format!("{}…", cortado.trim_end())
}

/// Primeira linha não vazia é o título; o resto, junto, é o texto.
/// É o formato dos toasts genéricos (`ToastGeneric`).
#[cfg(any(windows, test))]
fn titulo_e_texto(linhas: impl IntoIterator<Item = String>) -> (String, String) {
    let mut titulo = String::new();
    let mut resto: Vec<String> = Vec::new();
    for linha in linhas {
        let linha = linha.trim().to_string();
        if linha.is_empty() {
            continue;
        }
        if titulo.is_empty() {
            titulo = linha;
        } else {
            resto.push(linha);
        }
    }
    (titulo, resto.join("\n"))
}

/// `DateTime.UniversalTime` do WinRT (intervalos de 100 ns desde
/// 1601-01-01) para instante Unix (segundos). Valores absurdos dão
/// `None` em vez de uma data inventada.
#[cfg(any(windows, test))]
fn universal_para_unix(universal: i64) -> Option<i64> {
    const SEGUNDOS_1601_A_1970: i64 = 11_644_473_600;
    let unix = universal.checked_div(10_000_000)?.checked_sub(SEGUNDOS_1601_A_1970)?;
    // Antes de 2001 ou depois de 2100 não é uma notificação real.
    (978_307_200..=4_102_444_800).contains(&unix).then_some(unix)
}

/// Ordena da mais recente para a mais antiga e limita a lista.
/// Sem hora conhecida vai para o fim.
#[cfg(any(windows, test))]
fn ordenar_e_limitar(mut lista: Vec<NotificacaoWindows>) -> Vec<NotificacaoWindows> {
    lista.sort_by(|a, b| {
        b.quando_unix
            .unwrap_or(i64::MIN)
            .cmp(&a.quando_unix.unwrap_or(i64::MIN))
            .then_with(|| b.id.cmp(&a.id))
    });
    lista.truncate(MAX_NOTIFICACOES);
    lista
}

fn estado_acesso(suportado: bool, acesso: &str) -> EstadoAcessoNotificacoes {
    EstadoAcessoNotificacoes {
        suportado,
        acesso: acesso.to_string(),
        mensagem: if suportado {
            acesso_mensagem(acesso)
        } else {
            Some("Ler notificações só está disponível no Windows.".into())
        },
    }
}

/// Estado da permissão de leitura, sem pedir nada ao utilizador.
/// Nunca falha: fora do Windows devolve `suportado: false`.
#[tauri::command]
pub async fn estado_acesso_notificacoes() -> AppResult<EstadoAcessoNotificacoes> {
    #[cfg(windows)]
    {
        tokio::task::spawn_blocking(|| {
            windows_impl::acesso_atual().map(|acesso| estado_acesso(true, acesso))
        })
        .await
        .map_err(|_| erro("A leitura de notificações foi interrompida".into()))?
    }
    #[cfg(not(windows))]
    Ok(estado_acesso(false, "desconhecido"))
}

/// Pede a permissão ao Windows (`RequestAccessAsync`). Se o utilizador
/// já tiver negado, o Windows devolve "negado" de imediato, sem voltar
/// a perguntar — nesse caso só as definições de privacidade resolvem,
/// e a mensagem diz isso.
#[tauri::command]
pub async fn pedir_acesso_notificacoes() -> AppResult<EstadoAcessoNotificacoes> {
    #[cfg(windows)]
    {
        tokio::task::spawn_blocking(|| {
            windows_impl::pedir_acesso().map(|acesso| estado_acesso(true, acesso))
        })
        .await
        .map_err(|_| erro("O pedido de permissão foi interrompido".into()))?
    }
    #[cfg(not(windows))]
    Err(erro(
        "Ler notificações só está disponível no Windows".into(),
    ))
}

/// Fotografia das notificações ativas. Sem permissão, devolve a lista
/// vazia **com** o estado de acesso e a mensagem — nunca em silêncio.
/// O frontend chama isto de 5 em 5 segundos com o painel aberto.
#[tauri::command]
pub async fn listar_notificacoes_windows() -> AppResult<EstadoLeituraNotificacoes> {
    #[cfg(windows)]
    {
        tokio::task::spawn_blocking(windows_impl::listar)
            .await
            .map_err(|_| erro("A leitura de notificações foi interrompida".into()))?
    }
    #[cfg(not(windows))]
    Ok(EstadoLeituraNotificacoes {
        suportado: false,
        acesso: "desconhecido".into(),
        mensagem: Some("Ler notificações só está disponível no Windows.".into()),
        notificacoes: Vec::new(),
    })
}

/// Dispensa uma notificação do centro de notificações
/// (`RemoveNotification`). Só corre quando o utilizador clica no
/// botão da notificação no painel; sem permissão, erro claro.
#[tauri::command]
pub async fn dispensar_notificacao_windows(id: u32) -> AppResult<()> {
    #[cfg(windows)]
    {
        tokio::task::spawn_blocking(move || windows_impl::dispensar(id))
            .await
            .map_err(|_| erro("A ação foi interrompida".into()))?
    }
    #[cfg(not(windows))]
    {
        let _ = id;
        Err(erro(
            "Ler notificações só está disponível no Windows".into(),
        ))
    }
}

/// Abre a página de privacidade de notificações do Windows
/// (`ms-settings:privacy-notifications`), com um comando fixo, sem
/// shell. É lá que o utilizador permite ou revoga o acesso.
#[tauri::command]
pub fn abrir_definicoes_notificacoes() -> AppResult<()> {
    #[cfg(windows)]
    {
        std::process::Command::new("explorer.exe")
            .arg("ms-settings:privacy-notifications")
            .spawn()
            .map(|_| ())
            .map_err(|_| {
                erro(
                    "Não foi possível abrir as definições do Windows. Abre-as à mão: \
                     Definições → Privacidade e segurança → Notificações."
                        .into(),
                )
            })
    }
    #[cfg(not(windows))]
    Err(erro(
        "As definições de privacidade de notificações só existem no Windows".into(),
    ))
}

#[cfg(windows)]
mod windows_impl {
    use super::{
        acesso_mensagem, acesso_rotulo, erro, ordenar_e_limitar, titulo_e_texto, truncar,
        universal_para_unix, MAX_APP, MAX_TEXTO, MAX_TITULO,
    };
    use crate::error::AppResult;
    use crate::models::{EstadoLeituraNotificacoes, NotificacaoWindows};
    use windows::UI::Notifications::Management::UserNotificationListener;
    use windows::UI::Notifications::{KnownNotificationBindings, NotificationKinds};

    fn ouvinte() -> AppResult<UserNotificationListener> {
        UserNotificationListener::Current().map_err(|e| {
            erro(format!(
                "Não foi possível falar com o centro de notificações do Windows: {e}"
            ))
        })
    }

    /// Estado de acesso atual, sem pedir nada (`GetAccessStatus`).
    pub fn acesso_atual() -> AppResult<&'static str> {
        let estado = ouvinte()?.GetAccessStatus().map_err(|e| {
            erro(format!(
                "Não foi possível ler a permissão de notificações: {e}"
            ))
        })?;
        Ok(acesso_rotulo(estado.0))
    }

    /// Pede a permissão (`RequestAccessAsync`) e espera pela resposta.
    /// Corre numa thread de trabalho (`spawn_blocking`): a chamada
    /// bloqueia até o utilizador responder ou o Windows decidir.
    pub fn pedir_acesso() -> AppResult<&'static str> {
        let operacao = ouvinte()?.RequestAccessAsync().map_err(|e| {
            erro(format!(
                "Não foi possível pedir a permissão de notificações: {e}"
            ))
        })?;
        let estado = operacao.get().map_err(|e| {
            erro(format!(
                "Não foi possível pedir a permissão de notificações: {e}"
            ))
        })?;
        Ok(acesso_rotulo(estado.0))
    }

    /// Lista os toasts ativos. Sem permissão, lista vazia com a
    /// mensagem do estado — o Windows, sozinho, calava-se.
    pub fn listar() -> AppResult<EstadoLeituraNotificacoes> {
        let ouvinte = ouvinte()?;
        let acesso = acesso_rotulo(
            ouvinte
                .GetAccessStatus()
                .map_err(|e| erro(format!("Não foi possível ler a permissão: {e}")))?
                .0,
        );
        if acesso != "permitido" {
            return Ok(EstadoLeituraNotificacoes {
                suportado: true,
                acesso: acesso.to_string(),
                mensagem: acesso_mensagem(acesso),
                notificacoes: Vec::new(),
            });
        }
        let operacao = ouvinte
            .GetNotificationsAsync(NotificationKinds::Toast)
            .map_err(|e| erro(format!("Não foi possível ler as notificações: {e}")))?;
        let lista = operacao
            .get()
            .map_err(|e| erro(format!("Não foi possível ler as notificações: {e}")))?;
        let mut notificacoes = Vec::new();
        for item in &lista {
            // Uma notificação ilegível não deita a lista abaixo: salta-se
            // essa e mostram-se as outras.
            if let Ok(notificacao) = ler_uma(&item) {
                notificacoes.push(notificacao);
            }
        }
        Ok(EstadoLeituraNotificacoes {
            suportado: true,
            acesso: acesso.to_string(),
            mensagem: None,
            notificacoes: ordenar_e_limitar(notificacoes),
        })
    }

    /// Lê uma notificação: app de origem, hora, título e texto do
    /// toast genérico. Sem ligação genérica, título e texto vazios —
    /// a app e a hora continuam a dizer alguma coisa.
    fn ler_uma(
        item: &windows::UI::Notifications::UserNotification,
    ) -> windows::core::Result<NotificacaoWindows> {
        let id = item.Id()?;
        let quando_unix = item
            .CreationTime()
            .ok()
            .and_then(|hora| universal_para_unix(hora.UniversalTime));
        let app = item
            .AppInfo()
            .and_then(|info| info.DisplayInfo())
            .and_then(|display| display.DisplayName())
            .map(|nome| truncar(&nome.to_string(), MAX_APP))
            .unwrap_or_default();
        let linhas: Vec<String> = (|| -> windows::core::Result<Vec<String>> {
            let visual = item.Notification()?.Visual()?;
            let binding = visual.GetBinding(&KnownNotificationBindings::ToastGeneric()?)?;
            let textos = binding.GetTextElements()?;
            let mut linhas = Vec::new();
            for texto in &textos {
                if let Ok(valor) = texto.Text() {
                    linhas.push(valor.to_string());
                }
            }
            Ok(linhas)
        })()
        .unwrap_or_default();
        let (titulo, texto) = titulo_e_texto(linhas);
        Ok(NotificacaoWindows {
            id,
            app,
            titulo: truncar(&titulo, MAX_TITULO),
            texto: truncar(&texto, MAX_TEXTO),
            quando_unix,
        })
    }

    /// Dispensa uma notificação. Sem permissão, erro claro em vez de
    /// fingir que dispensou.
    pub fn dispensar(id: u32) -> AppResult<()> {
        let ouvinte = ouvinte()?;
        let acesso = acesso_rotulo(
            ouvinte
                .GetAccessStatus()
                .map_err(|e| erro(format!("Não foi possível ler a permissão: {e}")))?
                .0,
        );
        if acesso != "permitido" {
            return Err(erro(
                acesso_mensagem(acesso).unwrap_or_else(|| "Sem permissão.".into()),
            ));
        }
        ouvinte
            .RemoveNotification(id)
            .map_err(|e| erro(format!("Não foi possível dispensar a notificação: {e}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotulos_de_acesso() {
        assert_eq!(acesso_rotulo(0), "nao_definido");
        assert_eq!(acesso_rotulo(1), "permitido");
        assert_eq!(acesso_rotulo(2), "negado");
        assert_eq!(acesso_rotulo(99), "desconhecido");
    }

    #[test]
    fn sem_permissao_ha_sempre_mensagem() {
        // O ponto do 4g: sem permissão nunca é uma lista vazia muda.
        assert!(acesso_mensagem("permitido").is_none());
        for acesso in ["negado", "nao_definido", "desconhecido"] {
            let mensagem = acesso_mensagem(acesso).expect("mensagem");
            assert!(!mensagem.is_empty());
        }
        assert!(acesso_mensagem("negado")
            .unwrap()
            .contains("Privacidade"));
    }

    #[test]
    fn truncar_corta_por_caracteres_e_apara() {
        assert_eq!(truncar("  olá  ", 10), "olá");
        assert_eq!(truncar("notificação", 5), "notif…");
        assert_eq!(truncar("abc", 3), "abc");
        assert_eq!(truncar("", 5), "");
    }

    #[test]
    fn primeira_linha_e_titulo_e_resto_e_texto() {
        let (titulo, texto) = titulo_e_texto(vec![
            "  ".into(),
            "Reunião às 15h".into(),
            "Sala 2".into(),
            "Trazer o relatório".into(),
        ]);
        assert_eq!(titulo, "Reunião às 15h");
        assert_eq!(texto, "Sala 2\nTrazer o relatório");
        let (titulo, texto) = titulo_e_texto(Vec::<String>::new());
        assert_eq!(titulo, "");
        assert_eq!(texto, "");
    }

    #[test]
    fn hora_universal_para_unix() {
        // 2026-12-11T07:00:00Z = 1796972400 (Unix).
        let universal = (1_796_972_400i64 + 11_644_473_600) * 10_000_000;
        assert_eq!(universal_para_unix(universal), Some(1_796_972_400));
        assert_eq!(universal_para_unix(0), None);
        assert_eq!(universal_para_unix(i64::MAX), None);
        assert_eq!(universal_para_unix(-1), None);
    }

    #[test]
    fn ordenar_mais_recente_primeiro_e_limitar() {
        let fazer = |id: u32, quando: Option<i64>| NotificacaoWindows {
            id,
            app: "App".into(),
            titulo: "t".into(),
            texto: String::new(),
            quando_unix: quando,
        };
        let lista = ordenar_e_limitar(vec![
            fazer(1, Some(100)),
            fazer(2, None),
            fazer(3, Some(300)),
            fazer(4, Some(300)),
        ]);
        let ids: Vec<u32> = lista.iter().map(|n| n.id).collect();
        assert_eq!(ids, vec![4, 3, 1, 2]);
        let muitas: Vec<_> = (0..80).map(|i| fazer(i, Some(i64::from(i)))).collect();
        assert_eq!(ordenar_e_limitar(muitas).len(), MAX_NOTIFICACOES);
    }

    #[test]
    fn fora_do_windows_nao_suportado_com_mensagem() {
        // Nesta VM (Linux): suportado falso, mas nunca em silêncio.
        let estado = estado_acesso(false, "desconhecido");
        assert!(!estado.suportado);
        assert!(estado.mensagem.is_some());
    }
}
