mod autostart;
mod commands;
mod hyprland;
mod monitor;
mod notify;
mod state;
mod systemd;
mod tray;

use fransfer_core::{AppSettings, ConfigStore, Metrics, ServerManager};
use tauri::Manager;

use crate::state::AppState;

pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let data_dir = fransfer_core::paths::default_data_dir();
    if let Err(error) = std::fs::create_dir_all(&data_dir) {
        eprintln!(
            "cannot create data directory {}: {error}",
            data_dir.display()
        );
    }
    let store = match ConfigStore::open(data_dir.join("fransfer.db")) {
        Ok(store) => store,
        Err(error) => {
            eprintln!("cannot open configuration database: {error}");
            std::process::exit(1);
        }
    };
    let metrics = Metrics::new(store.clone());
    let manager = ServerManager::new(store.clone(), metrics.clone(), data_dir.clone());
    let settings: AppSettings = store.get_settings().unwrap_or_default();

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(
            tauri_plugin_window_state::Builder::default()
                // Do not restore visibility: quitting from the tray while the
                // window is hidden should never make the next launch "invisible".
                .with_state_flags(
                    tauri_plugin_window_state::StateFlags::all()
                        .difference(tauri_plugin_window_state::StateFlags::VISIBLE),
                )
                .build(),
        )
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--hidden"]),
        ))
        .manage(AppState {
            store,
            metrics,
            manager,
            data_dir,
        })
        .invoke_handler(tauri::generate_handler![
            commands::list_servers,
            commands::get_server,
            commands::create_server,
            commands::update_server,
            commands::delete_server,
            commands::start_server,
            commands::stop_server,
            commands::restart_server,
            commands::server_status,
            commands::generate_certificate,
            commands::generate_host_key,
            commands::list_users,
            commands::create_user,
            commands::update_user,
            commands::delete_user,
            commands::list_folders,
            commands::save_folder,
            commands::delete_folder,
            commands::get_settings,
            commands::save_settings,
            commands::get_activity,
            commands::clear_activity,
            commands::get_transfers,
            commands::clear_transfers,
            commands::get_connections,
            commands::get_overview,
            commands::get_data_dir,
            commands::get_version,
            commands::install_systemd_service,
            commands::remove_systemd_service,
            commands::get_systemd_status,
            commands::export_activity,
            commands::export_config,
            commands::import_config,
            commands::send_test_notification,
        ])
        .setup(move |app| {
            let handle = app.handle().clone();
            tray::create(&handle)?;
            monitor::spawn(handle.clone());
            if let Err(error) = autostart::sync(&handle, &settings) {
                tracing::warn!("{error}");
            }
            if let Err(error) = hyprland::ensure_window_rules() {
                tracing::warn!("cannot sync Hyprland window rules: {error}");
            }

            let state = app.state::<AppState>();
            let start_on_launch = state
                .store
                .get_settings()
                .map(|settings| settings.start_servers_on_launch)
                .unwrap_or(true);
            if start_on_launch {
                let manager = state.manager.clone();
                tauri::async_runtime::spawn(async move {
                    manager.start_all_autostart().await;
                });
            }

            if std::env::args().any(|arg| arg == "--hidden") {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.hide();
                }
            }
            Ok(())
        })
        .on_window_event(|window, event| match event {
            tauri::WindowEvent::CloseRequested { api, .. } => {
                if let Some(state) = window.app_handle().try_state::<AppState>() {
                    let settings = state.store.get_settings().unwrap_or_default();
                    if settings.close_action == fransfer_core::CloseAction::HideToTray {
                        api.prevent_close();
                        let _ = window.hide();
                    }
                } else {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
            tauri::WindowEvent::Resized(_) => {
                if let Some(state) = window.app_handle().try_state::<AppState>() {
                    let settings = state.store.get_settings().unwrap_or_default();
                    if settings.minimize_action == fransfer_core::MinimizeAction::HideToTray
                        && window.is_minimized().unwrap_or(false)
                    {
                        let _ = window.hide();
                    }
                }
            }
            _ => {}
        })
        .build(tauri::generate_context!())
        .expect("error while building Fransfer")
        .run(|_app, _event| {});
}
