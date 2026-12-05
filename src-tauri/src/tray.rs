use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, State};

use crate::state::AppState;

const TRAY_ID: &str = "main";
const SERVER_PREFIX: &str = "server:";

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let menu = match build_menu(app) {
        Ok(menu) => menu,
        Err(_) => {
            // The store may not be readable yet; fall back to a minimal menu.
            let show = MenuItem::with_id(app, "show", "Show Fransfer", true, None::<&str>)
                .expect("tray menu item");
            let quit = MenuItem::with_id(app, "quit", "Quit Fransfer", true, None::<&str>)
                .expect("tray menu item");
            Menu::with_items(app, &[&show, &quit]).expect("fallback tray menu")
        }
    };

    let icon = tauri::include_image!("icons/tray.png");

    // On macOS the tray uses a monochrome template icon; elsewhere the
    // silhouette is drawn as-is.
    #[cfg(target_os = "macos")]
    let builder = TrayIconBuilder::with_id(TRAY_ID).icon_templated(icon);
    #[cfg(not(target_os = "macos"))]
    let builder = TrayIconBuilder::with_id(TRAY_ID).icon(icon);

    builder
        .menu(&menu)
        .tooltip("Fransfer")
        .show_menu_on_left_click(false)
        .on_menu_event(handle_menu_event)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                toggle_window(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

/// Rebuild the tray menu from the current server list and runtime states.
pub fn refresh(app: &AppHandle) {
    match build_menu(app) {
        Ok(menu) => {
            if let Some(tray) = app.tray_by_id(TRAY_ID) {
                if let Err(error) = tray.set_menu(Some(menu)) {
                    tracing::warn!("cannot refresh tray menu: {error}");
                }
            }
        }
        Err(error) => tracing::warn!("cannot build tray menu: {error}"),
    }
}

struct ServerEntry {
    id: String,
    name: String,
    running: bool,
}

fn server_entries(app: &AppHandle) -> Vec<ServerEntry> {
    app.try_state::<AppState>()
        .map(|state: State<AppState>| {
            state
                .store
                .list_servers()
                .unwrap_or_default()
                .into_iter()
                .map(|server| {
                    let running = state.manager.is_running(&server.id);
                    ServerEntry {
                        id: server.id,
                        name: server.name,
                        running,
                    }
                })
                .collect()
        })
        .unwrap_or_default()
}

fn build_menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let show = MenuItem::with_id(app, "show", "Show Fransfer", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit Fransfer", true, None::<&str>)?;
    let servers = server_entries(app);

    if servers.is_empty() {
        let empty = MenuItem::with_id(app, "no-servers", "No servers yet", false, None::<&str>)?;
        Menu::with_items(app, &[&show, &empty, &quit])
    } else {
        let before = PredefinedMenuItem::separator(app)?;
        let after = PredefinedMenuItem::separator(app)?;
        let submenu = Submenu::with_id(app, "servers", "Servers", true)?;
        for server in &servers {
            let item = CheckMenuItem::with_id(
                app,
                format!("{SERVER_PREFIX}{}", server.id),
                &server.name,
                true,
                server.running,
                None::<&str>,
            )?;
            submenu.append(&item)?;
        }
        Menu::with_items(app, &[&show, &before, &submenu, &after, &quit])
    }
}

fn handle_menu_event(app: &AppHandle, event: tauri::menu::MenuEvent) {
    let id = event.id().as_ref().to_string();
    match id.as_str() {
        "show" => show_window(app),
        "quit" => app.exit(0),
        "no-servers" => {}
        _ => {
            if let Some(server_id) = id.strip_prefix(SERVER_PREFIX) {
                toggle_server(app, server_id.to_string());
            }
        }
    }
}

fn toggle_server(app: &AppHandle, server_id: String) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    let running = state.manager.is_running(&server_id);
    let manager = state.manager.clone();
    let store = state.store.clone();
    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        let result = if running {
            manager.stop(&server_id).await
        } else {
            match store.get_server(&server_id) {
                Ok(server) => manager.start(server).await,
                Err(error) => Err(error.to_string()),
            }
        };
        if let Err(error) = result {
            tracing::warn!("tray toggle failed for server {server_id}: {error}");
        }
        // The monitor loop also refreshes on state changes; refresh here so
        // rapid clicks stay accurate.
        refresh(&handle);
    });
}

pub fn show_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

pub fn toggle_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        if window.is_visible().unwrap_or(false) && window.is_focused().unwrap_or(false) {
            let _ = window.hide();
        } else {
            show_window(app);
        }
    }
}
