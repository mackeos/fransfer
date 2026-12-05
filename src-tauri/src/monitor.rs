use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager};

use crate::state::AppState;

pub fn spawn(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut ticker = tokio::time::interval(Duration::from_secs(1));
        let mut last_signature = String::new();
        loop {
            ticker.tick().await;
            let state = app.state::<AppState>();
            let snapshot = state.overview();
            let _ = app.emit("monitor://snapshot", snapshot);

            let signature = tray_signature(&app);
            if signature != last_signature {
                last_signature = signature;
                crate::tray::refresh(&app);
            }
        }
    });
}

/// Compact fingerprint of the server list and their runtime states, used to
/// decide when the tray menu has to be rebuilt.
fn tray_signature(app: &AppHandle) -> String {
    use std::fmt::Write;
    let mut out = String::new();
    let Some(state) = app.try_state::<AppState>() else {
        return out;
    };
    for server in state.store.list_servers().unwrap_or_default() {
        let runtime = state.manager.status_for(&server.id);
        let _ = write!(
            &mut out,
            "{}|{}|{:?}|{:?};",
            server.id, server.name, server.protocol, runtime.state
        );
    }
    out
}
