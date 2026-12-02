use fransfer_core::AppSettings;
use tauri::AppHandle;
use tauri_plugin_autostart::ManagerExt;

pub fn sync(app: &AppHandle, settings: &AppSettings) {
    let autolaunch = app.autolaunch();
    let result = if settings.launch_at_login {
        autolaunch.enable()
    } else {
        autolaunch.disable()
    };
    if let Err(err) = result {
        tracing::warn!("could not update autostart: {err}");
    }
}
