use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager};

use crate::state::AppState;

pub fn spawn(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut ticker = tokio::time::interval(Duration::from_secs(1));
        loop {
            ticker.tick().await;
            let state = app.state::<AppState>();
            let snapshot = state.overview();
            let _ = app.emit("monitor://snapshot", snapshot);
        }
    });
}
