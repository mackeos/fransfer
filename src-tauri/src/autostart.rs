use fransfer_core::AppSettings;
use tauri::AppHandle;
use tauri_plugin_autostart::ManagerExt;

pub fn sync(app: &AppHandle, settings: &AppSettings) -> Result<(), String> {
    let autolaunch = app.autolaunch();
    let plugin_result = if settings.launch_at_login {
        autolaunch.enable()
    } else {
        autolaunch.disable()
    };

    // Hyprland does not implement XDG autostart. Keep both mechanisms in sync so
    // the toggle works on Hyprland as well as on GNOME, KDE and other desktops.
    #[cfg(target_os = "linux")]
    {
        if crate::hyprland::is_hyprland() {
            return crate::hyprland::sync(settings.launch_at_login);
        }
    }

    plugin_result.map_err(|err| format!("could not update login item: {err}"))
}
