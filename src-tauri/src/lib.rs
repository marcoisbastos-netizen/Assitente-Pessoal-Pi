#![cfg_attr(not(feature = "desktop"), allow(dead_code))]

mod account_commands;
mod accounts;
mod agenda;
mod artifacts;
mod attachments;
mod browser;
mod catalog;
mod changes;
mod chat_export;
mod chat_marks;
mod commands;
mod config;
mod conforto;
mod connectors;
mod credentials;
#[cfg(feature = "desktop")]
mod desktop_shell;
mod diagnostics;
mod energia;
mod error;
mod file_mentions;
mod ficheiros;
mod manager;
mod models;
mod notificacoes;
mod office;
mod office_edicao;
mod packages;
mod pi_login;
mod project_context;
mod projection;
mod providers;
mod pty;
#[cfg(feature = "desktop")]
mod qol_commands;
mod session_search;
mod sessions;
mod system;
mod terminal;
mod biblioteca_loja;
mod instalador;
mod feed;
mod memoria;
mod voz;
mod windows_job;

#[cfg(feature = "desktop")]
use std::sync::Arc;

#[cfg(feature = "desktop")]
use commands::AppState;
#[cfg(feature = "desktop")]
use config::ConfigStore;
#[cfg(feature = "desktop")]
use connectors::ConnectorManager;
#[cfg(feature = "desktop")]
use credentials::CredentialStore;
#[cfg(feature = "desktop")]
use manager::ProjectManager;
#[cfg(feature = "desktop")]
use packages::PiPackageManager;
#[cfg(feature = "desktop")]
use terminal::TerminalManager;

#[cfg(feature = "desktop")]
pub fn run() {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .with_target(false)
        .try_init();

    let config = Arc::new(ConfigStore::load());
    let credentials = Arc::new(CredentialStore);
    let packages = PiPackageManager::new(config.clone());
    let connectors = ConnectorManager::new(config.clone());
    let terminals = TerminalManager::new(config.clone());
    let shutdown_terminals = terminals.clone();
    let manager = ProjectManager::new(config, credentials);
    let setup_manager = manager.clone();
    let shell_manager = manager.clone();
    let shutdown_manager = manager.clone();
    let artifact_store = Arc::new(artifacts::ArtifactStore::default());
    let protocol_store = artifact_store.clone();

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(
            tauri_plugin_window_state::Builder::default()
                .with_denylist(&[desktop_shell::QUICK_ENTRY_WINDOW])
                .build(),
        )
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(desktop_shell::global_shortcut_plugin())
        .manage(AppState {
            manager,
            packages,
            connectors,
            terminals,
        })
        .manage(conforto::NaoIncomodar::default())
        .manage(artifact_store)
        .register_uri_scheme_protocol(artifacts::PROTOCOL, move |_context, request| {
            protocol_store.respond(request.uri().path())
        })
        .setup(move |app| {
            setup_manager.start_idle_reaper();
            // Passo 4a: aplica o arranque do SO guardado nas definições
            // (ligado por defeito). Um falhanço não impede a app de abrir.
            system::aplicar_arranque_guardado(
                &app.handle().clone(),
                setup_manager.config.settings().autostart,
            );
            desktop_shell::setup(app, shell_manager.clone())?;
            browser_setup(app);
            memoria_setup(app, &setup_manager);
            Ok(())
        })
        .invoke_handler(main_webview_only(tauri::generate_handler![
            commands::initialize,
            commands::diagnose_pi,
            commands::add_project,
            commands::remove_project,
            commands::update_project_trust,
            commands::activate_project,
            commands::restart_project,
            commands::stop_project,
            commands::list_sessions,
            commands::open_session,
            commands::new_session,
            commands::rename_session,
            commands::trash_session,
            commands::load_session_page,
            commands::send_prompt,
            commands::steer,
            commands::follow_up,
            commands::abort,
            commands::list_models,
            commands::set_model,
            commands::set_thinking_level,
            commands::respond_extension_ui,
            commands::list_provider_credentials,
            commands::set_provider_key,
            commands::delete_provider_key,
            commands::get_settings,
            commands::update_settings,
            commands::dismiss_notification,
            system::enviar_notificacao,
            system::obter_arranque,
            system::definir_arranque,
            system::estado_pc,
            conforto::obter_brilho,
            conforto::definir_brilho,
            conforto::obter_volume,
            conforto::definir_volume,
            conforto::definir_mudo,
            conforto::obter_nao_incomodar,
            conforto::definir_nao_incomodar,
            conforto::listar_notificacoes_retidas,
            energia::estado_energia,
            energia::executar_energia,
            ficheiros::listar_pasta,
            ficheiros::ler_texto,
            ficheiros::escrever_texto,
            ficheiros::procurar_media,
            ficheiros::abrir_no_sistema,
            office::estado_office,
            office::converter_office,
            office_edicao::estado_officecli,
            office_edicao::editar_office,
            office_edicao::criar_office,
            office_edicao::desfazer_office,
            agenda::listar_eventos,
            agenda::eventos_do_dia,
            agenda::eventos_da_semana,
            agenda::criar_evento,
            agenda::editar_evento,
            agenda::apagar_evento,
            agenda::listar_tarefas,
            agenda::criar_tarefa,
            agenda::definir_tarefa_feita,
            agenda::apagar_tarefa,
            agenda::listar_objetivos,
            agenda::criar_objetivo,
            agenda::definir_progresso_objetivo,
            agenda::apagar_objetivo,
            agenda::listar_ideias,
            agenda::criar_ideia,
            agenda::apagar_ideia,
            agenda::promover_ideia,
            agenda::listar_biblioteca,
            agenda::registar_biblioteca,
            agenda::remover_biblioteca,
            agenda::listar_lembretes,
            notificacoes::estado_acesso_notificacoes,
            notificacoes::pedir_acesso_notificacoes,
            notificacoes::listar_notificacoes_windows,
            notificacoes::dispensar_notificacao_windows,
            notificacoes::abrir_definicoes_notificacoes,
            biblioteca_loja::catalogo_biblioteca,
            biblioteca_loja::pesquisar_biblioteca,
            biblioteca_loja::instrucoes_biblioteca,
            biblioteca_loja::listar_instalacoes,
            biblioteca_loja::registar_instalacao,
            feed::estado_feed,
            feed::definir_chave_feed,
            feed::apagar_chave_feed,
            feed::buscar_noticias,
            feed::pesquisar_youtube,
            voz::estado_voz,
            voz::definir_chave_voz,
            voz::apagar_chave_voz,
            voz::transcrever_audio,
            voz::sintetizar_voz,
            memoria::estado_memoria,
            memoria::guardar_memoria_rapida,
            memoria::apagar_memoria_rapida,
            memoria::guardar_resumo_sessao,
            memoria::guardar_memoria_vetorial,
            memoria::pesquisar_memoria_vetorial,
            commands::list_pi_packages,
            commands::browse_pi_package_catalog,
            commands::check_pi_update,
            commands::run_pi_package_operation,
            commands::cancel_pi_package_operation,
            commands::reload_pi_resources,
            commands::open_pi_package_config,
            account_commands::list_accounts,
            account_commands::add_account,
            account_commands::rename_account,
            account_commands::remove_account,
            account_commands::set_account_key,
            account_commands::set_default_account,
            account_commands::start_account_login,
            account_commands::answer_account_login,
            account_commands::cancel_account_login,
            account_commands::set_project_account,
            qol_commands::fork_session,
            qol_commands::rename_session_at,
            qol_commands::set_chat_mark,
            qol_commands::search_sessions,
            qol_commands::export_session_markdown,
            qol_commands::search_project_files,
            qol_commands::list_context_files,
            qol_commands::read_context_file,
            qol_commands::write_context_file,
            qol_commands::save_pasted_image,
            qol_commands::quick_entry_submit,
            qol_commands::quick_entry_dismiss,
            commands::list_connectors,
            commands::save_connector,
            commands::delete_connector,
            commands::set_connector_enabled,
            commands::import_connectors,
            commands::reload_connectors,
            commands::list_changes,
            commands::file_diff,
            commands::discard_file_change,
            commands::open_changed_file,
            commands::list_terminal_shells,
            commands::open_terminal,
            commands::write_terminal,
            commands::resize_terminal,
            commands::close_terminal,
            commands::browser_subscribe,
            commands::browser_command,
            artifacts::commands::stage_artifact,
            artifacts::commands::release_artifact,
            artifacts::commands::read_artifact_file,
            artifacts::commands::save_artifact,
            artifacts::commands::open_artifact_external,
        ]))
        .build(tauri::generate_context!())
        .expect("error while building Pi Desktop");

    app.run(move |_handle, event| {
        if matches!(event, tauri::RunEvent::Exit) {
            shutdown_terminals.close_all();
            tauri::async_runtime::block_on(shutdown_manager.shutdown_all());
        }
    });
}

/// App commands are only served to the app's own webviews: the main window and
/// the quick-entry window. Browser-pane child webviews load untrusted pages and
/// must never reach the command surface.
#[cfg(feature = "desktop")]
fn main_webview_only(
    handler: impl Fn(tauri::ipc::Invoke) -> bool + Send + Sync + 'static,
) -> impl Fn(tauri::ipc::Invoke) -> bool + Send + Sync + 'static {
    move |invoke| {
        let label = invoke.message.webview_ref().label();
        if label != "main" && label != desktop_shell::QUICK_ENTRY_WINDOW {
            invoke
                .resolver
                .reject("Commands are not available to this webview");
            return true;
        }
        handler(invoke)
    }
}

/// Passo 5: prepara os ficheiros da vida, regista a extensão pi-vida
/// empacotada para entrar em cada Pi arrancado pela app e inicia o
/// ciclo de lembretes do SQLite (mesmo com o Pi fechado). Falhas aqui
/// não impedem a app de abrir — ficam registadas e a conversa por
/// texto continua.
#[cfg(feature = "desktop")]
fn memoria_setup(app: &mut tauri::App, manager: &Arc<ProjectManager>) {
    use tauri::Manager as _;
    if let Err(error) = memoria::preparar_ficheiros_vida(&manager.config.settings()) {
        tracing::warn!("ficheiros da vida não preparados: {error}");
    }
    let extensao = app
        .path()
        .resolve(
            "pi-extensions/pi-vida/index.ts",
            tauri::path::BaseDirectory::Resource,
        )
        .ok()
        .map(|path| browser::strip_verbatim_prefix(&path))
        .filter(|path| path.is_file());
    match extensao {
        Some(caminho) => memoria::registar_extensao_vida(caminho),
        None => tracing::warn!(
            "extensão pi-vida não encontrada nos recursos; o Pi arranca sem a vida carregada"
        ),
    }
    memoria::iniciar_ciclo_lembretes(app.handle().clone());
    // Pi embutido no instalador: resources/pi-runtime/pi.cmd (Windows)
    // ou pi (Linux), com Node ao lado. Sem ele, a app procura o Pi
    // instalado no sistema, como antes.
    let nome_pi = if cfg!(windows) { "pi.exe" } else { "pi" };
    if let Ok(caminho) = app.path().resolve(
        format!("pi-runtime/{nome_pi}"),
        tauri::path::BaseDirectory::Resource,
    ) {
        let caminho = browser::strip_verbatim_prefix(&caminho);
        if caminho.is_file() {
            crate::diagnostics::registar_pi_embutido(caminho);
        }
    }
    // OfficeCLI embutido ao lado do Pi, quando o instalador o traz.
    let nome_office = if cfg!(windows) { "officecli.exe" } else { "officecli" };
    if let Ok(caminho) = app.path().resolve(
        format!("pi-runtime/{nome_office}"),
        tauri::path::BaseDirectory::Resource,
    ) {
        let caminho = browser::strip_verbatim_prefix(&caminho);
        if caminho.is_file() && std::env::var_os("ASSISTENTE_OFFICECLI").is_none() {
            // SAFETY: definido uma vez no arranque, antes de comandos.
            unsafe { std::env::set_var("ASSISTENTE_OFFICECLI", &caminho) };
        }
    }
    // pi-code embutido: registar como package local do Pi, sem
    // terminal e sem descarregar (ver instalador.rs).
    if let (Ok(recursos), Some(utilizador)) = (
        app.path().resource_dir(),
        crate::instalador::pasta_utilizador(),
    ) {
        let recursos = browser::strip_verbatim_prefix(&recursos);
        if let Err(error) = crate::instalador::preparar_pi_code_embutido(&recursos, &utilizador) {
            tracing::warn!("pi-code embutido não preparado: {error}");
        }
    }
}

/// Creates the browser controller and starts the loopback bridge used by the
/// bundled Pi extension. Failure only disables agent browser tools.
#[cfg(feature = "desktop")]
fn browser_setup(app: &mut tauri::App) {
    use tauri::Manager;

    let controller = browser::controller::BrowserController::new(app.handle().clone());
    app.manage(controller.clone());
    let extension = app
        .path()
        .resolve(
            "pi-extensions/desktop-browser/index.ts",
            tauri::path::BaseDirectory::Resource,
        )
        .ok()
        .map(|path| browser::strip_verbatim_prefix(&path))
        .filter(|path| path.is_file());
    let Some(extension) = extension else {
        tracing::warn!(
            "desktop-browser Pi extension was not found; agent browser tools are disabled"
        );
        return;
    };
    tauri::async_runtime::spawn(async move {
        let bridge = match browser::bridge::Bridge::bind().await {
            Ok(bridge) => bridge,
            Err(error) => {
                tracing::warn!("browser bridge unavailable: {error}");
                return;
            }
        };
        let Ok(address) = bridge.local_addr() else {
            return;
        };
        browser::set_agent_launch(browser::AgentLaunch {
            extension,
            address: address.to_string(),
            token: bridge.token().to_owned(),
        });
        bridge
            .serve(Arc::new(browser::controller::AgentBrowser(controller)))
            .await;
    });
}

#[cfg(test)]
mod capability_tests {
    use serde_json::Value;

    /// `opener:allow-open-url` without a URL scope refuses every link ("Not allowed to open
    /// url"), which broke sign-in pages, chat links, and package pages.
    #[test]
    fn the_main_window_may_open_web_links_only() {
        let capability: Value =
            serde_json::from_str(include_str!("../capabilities/default.json")).expect("json");
        let opener = capability["permissions"]
            .as_array()
            .expect("permissions")
            .iter()
            .find(|permission| permission["identifier"] == "opener:allow-open-url")
            .expect("opener permission with a scope");
        let mut urls: Vec<&str> = opener["allow"]
            .as_array()
            .expect("allow list")
            .iter()
            .filter_map(|entry| entry["url"].as_str())
            .collect();
        urls.sort_unstable();
        assert_eq!(urls, ["http://*", "https://*"]);
    }
}
