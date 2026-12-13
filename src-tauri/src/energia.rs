//! Passo 4e — Energia: bloquear, suspender e desligar o PC, sempre com
//! confirmação (PESQUISA-APIS-SO.md 1.6; DEFINICAO.md 1.15, confirmado
//! por Samuel: desligar, suspender ou bloquear o PC precisa sempre de
//! confirmação, nunca sozinho).
//!
//! Não há plugin Tauri para isto — são comandos do próprio Windows:
//! bloquear por Win32 (`LockWorkStation`), suspender por Win32
//! (`SetSuspendState`) e desligar por `shutdown.exe` com argumentos
//! fixos. Não há shell nem comandos arbitrários: os argumentos são
//! fixos no código e o frontend não pode passar nenhum.
//!
//! A confirmação vive nos dois lados, e a do Rust é a que vale:
//! - o frontend pede a confirmação ao utilizador antes de chamar o
//!   comando (ver `energia-settings.tsx`);
//! - o comando Rust `executar_energia` recusa-se a correr sem
//!   `confirmado: true` — o Pi nunca pode chamar estes comandos sem
//!   passar por essa confirmação, porque a regra está no lado Rust.
//!
//! Antes de suspender ou desligar, a app verifica se o Pi ainda está
//! a trabalhar (`ProjectManager::projetos_ocupados`, decidido por
//! `agent_settled`, nunca por `agent_end`). Se estiver, o comando
//! recusa-se, salvo se o utilizador confirmar uma segunda vez a
//! saber disso (`ignorar_trabalho_em_curso: true`). Bloquear não
//! precisa dessa segunda verificação — é reversível e não interrompe
//! o Pi — mas precisa sempre da confirmação.
//!
//! Notas do Windows:
//! - Suspender: se a hibernação estiver ligada, o Windows hiberna em
//!   vez de suspender. Desligá-la (`powercfg -h off`) precisa de
//!   administrador e não é feito pela app.
//! - Desligar: `shutdown.exe /s /t 0` desliga já, sem tempo de espera.
//! - Fora do Windows, os comandos devolvem "não suportado" — nunca
//!   correm nada.
//!
//! Nada disto é executado a partir daqui: o código só fica pronto
//! para correr no PC do Samuel, com ele a confirmar na app.

use serde::Deserialize;
use tauri::State;

use crate::{
    commands::AppState,
    error::{AppError, AppResult},
    models::EstadoEnergia,
};

fn erro(mensagem: String) -> AppError {
    AppError::Message(mensagem)
}

/// Ação de energia pedida. Os nomes chegam do frontend como
/// `"bloquear"`, `"suspender"` ou `"desligar"`; outro valor é
/// rejeitado pela desserialização, antes de qualquer execução.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AcaoEnergia {
    Bloquear,
    Suspender,
    Desligar,
}

impl AcaoEnergia {
    /// Nome legível, para mensagens de confirmação e de erro.
    pub fn descricao(&self) -> &'static str {
        match self {
            Self::Bloquear => "bloquear o PC",
            Self::Suspender => "suspender o PC",
            Self::Desligar => "desligar o PC",
        }
    }
}

/// Estado da energia: se é suportado neste SO e se o Pi está ocupado.
/// Nunca falha — fora do Windows, `suportado` é falso.
#[tauri::command]
pub async fn estado_energia(state: State<'_, AppState>) -> AppResult<EstadoEnergia> {
    let ocupados = state.manager.projetos_ocupados().await;
    Ok(EstadoEnergia {
        suportado: cfg!(windows),
        pi_ocupado: !ocupados.is_empty(),
        projetos_ocupados: ocupados,
    })
}

/// Porta de segurança (pura, testada): decide se uma ação de energia
/// pode correr. Falha quando falta a confirmação, e quando o Pi ainda
/// está a trabalhar e o utilizador não confirmou a saber disso.
fn verificar_execucao(
    acao: AcaoEnergia,
    confirmado: bool,
    ignorar_trabalho_em_curso: bool,
    ocupados: &[String],
) -> AppResult<()> {
    if !confirmado {
        return Err(erro(format!(
            "Para {} é preciso confirmar primeiro — a ação não foi executada.",
            acao.descricao()
        )));
    }
    if !ocupados.is_empty() && !ignorar_trabalho_em_curso {
        return Err(erro(format!(
            "O Pi ainda está a trabalhar em {} — espera que termine ou confirma de novo para {} mesmo assim.",
            ocupados.join(", "),
            acao.descricao()
        )));
    }
    Ok(())
}

/// Executa a ação de energia pedida. A confirmação é obrigatória no
/// lado Rust (`confirmado` tem de ser `true`) e o Pi ocupado bloqueia
/// a execução salvo confirmação expressa (`ignorar_trabalho_em_curso`).
#[tauri::command]
pub async fn executar_energia(
    state: State<'_, AppState>,
    acao: AcaoEnergia,
    confirmado: bool,
    ignorar_trabalho_em_curso: bool,
) -> AppResult<()> {
    if !cfg!(windows) {
        return Err(erro(
            "Bloquear, suspender e desligar só estão disponíveis no Windows.".into(),
        ));
    }
    let ocupados = state.manager.projetos_ocupados().await;
    verificar_execucao(acao, confirmado, ignorar_trabalho_em_curso, &ocupados)?;
    executar_no_windows(acao)
}

/// Execução propriamente dita, só no Windows. Comandos fixos, sem
/// shell: bloquear e suspender por Win32, desligar por `shutdown.exe`.
#[cfg(windows)]
fn executar_no_windows(acao: AcaoEnergia) -> AppResult<()> {
    match acao {
        AcaoEnergia::Bloquear => {
            // Devolve `Result<()>` na crate `windows` 0.61.
            unsafe { windows::Win32::System::Shutdown::LockWorkStation() }
                .map_err(|_| erro("Não foi possível bloquear o PC.".into()))
        }
        AcaoEnergia::Suspender => {
            // Na crate `windows` 0.61 os argumentos são `bool` e o
            // resultado é `bool` (não `BOOL`).
            // hibernar = false, forçar = false, sem eventos de acordar.
            // Se a hibernação estiver ligada, o Windows hiberna em vez
            // de suspender — a app não muda essa definição.
            let ok = unsafe {
                windows::Win32::System::Power::SetSuspendState(false, false, false)
            };
            if ok {
                Ok(())
            } else {
                Err(erro("Não foi possível suspender o PC.".into()))
            }
        }
        AcaoEnergia::Desligar => {
            let estado = std::process::Command::new("shutdown.exe")
                .args(["/s", "/t", "0"])
                .status()
                .map_err(|error| erro(format!("Não foi possível desligar o PC: {error}")))?;
            if estado.success() {
                Ok(())
            } else {
                Err(erro("O Windows recusou desligar o PC.".into()))
            }
        }
    }
}

/// Fora do Windows não há nada para executar — o erro é devolvido
/// antes de se chegar aqui, mas a função existe para o código compilar
/// em todos os alvos.
#[cfg(not(windows))]
fn executar_no_windows(_acao: AcaoEnergia) -> AppResult<()> {
    Err(erro(
        "Bloquear, suspender e desligar só estão disponíveis no Windows.".into(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sem_confirmacao_nunca_executa() {
        for acao in [AcaoEnergia::Bloquear, AcaoEnergia::Suspender, AcaoEnergia::Desligar] {
            let resultado = verificar_execucao(acao, false, false, &[]);
            assert!(resultado.is_err(), "{acao:?} sem confirmação devia falhar");
            let resultado = verificar_execucao(acao, false, true, &[]);
            assert!(resultado.is_err(), "{acao:?} sem confirmação devia falhar");
        }
    }

    #[test]
    fn pi_ocupado_bloqueia_sem_segunda_confirmacao() {
        let ocupados = vec!["projeto-a".to_string(), "projeto-b".to_string()];
        let resultado =
            verificar_execucao(AcaoEnergia::Desligar, true, false, &ocupados);
        assert!(resultado.is_err());
        assert!(resultado.unwrap_err().to_string().contains("projeto-a"));
    }

    #[test]
    fn pi_ocupado_executa_com_segunda_confirmacao() {
        let ocupados = vec!["projeto-a".to_string()];
        assert!(verificar_execucao(AcaoEnergia::Suspender, true, true, &ocupados).is_ok());
    }

    #[test]
    fn pi_livre_executa_com_confirmacao() {
        assert!(verificar_execucao(AcaoEnergia::Bloquear, true, false, &[]).is_ok());
        assert!(verificar_execucao(AcaoEnergia::Desligar, true, false, &[]).is_ok());
    }

    #[test]
    fn acao_desserializa_do_frontend() {
        let acao: AcaoEnergia = serde_json::from_str("\"bloquear\"").unwrap();
        assert_eq!(acao, AcaoEnergia::Bloquear);
        let acao: AcaoEnergia = serde_json::from_str("\"suspender\"").unwrap();
        assert_eq!(acao, AcaoEnergia::Suspender);
        let acao: AcaoEnergia = serde_json::from_str("\"desligar\"").unwrap();
        assert_eq!(acao, AcaoEnergia::Desligar);
        assert!(serde_json::from_str::<AcaoEnergia>("\"hibernar\"").is_err());
        assert!(serde_json::from_str::<AcaoEnergia>("\"shutdown\"").is_err());
    }

    #[test]
    fn descricoes_sao_legiveis() {
        assert_eq!(AcaoEnergia::Bloquear.descricao(), "bloquear o PC");
        assert_eq!(AcaoEnergia::Suspender.descricao(), "suspender o PC");
        assert_eq!(AcaoEnergia::Desligar.descricao(), "desligar o PC");
    }
}
