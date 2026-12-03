use std::process::Command;

#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

use std::path::{Path, PathBuf};

fn unit_path() -> PathBuf {
    dirs_config_dir().join("systemd/user/fransfer.service")
}

fn dirs_config_dir() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .unwrap_or_else(|| PathBuf::from(".config"))
}

fn server_command() -> (PathBuf, Vec<String>) {
    // AppImages expose the real image path through APPIMAGE. Running the image
    // with --headless keeps the service working after the mount point is gone.
    if let Some(appimage) = std::env::var_os("APPIMAGE") {
        return (PathBuf::from(appimage), vec!["--headless".to_string()]);
    }

    let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("fransfer"));
    if let Some(directory) = exe.parent() {
        let candidate = directory.join("fransfer-server");
        if candidate.exists() {
            return (candidate, Vec::new());
        }
    }
    (exe, vec!["--headless".to_string()])
}

fn systemctl_available() -> bool {
    Command::new("systemctl")
        .arg("--user")
        .arg("show-environment")
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

pub fn status() -> String {
    if !systemctl_available() {
        return "unavailable".to_string();
    }
    match Command::new("systemctl")
        .args(["--user", "is-enabled", "fransfer.service"])
        .output()
    {
        Ok(output) if output.status.success() => "enabled".to_string(),
        Ok(output) => {
            let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if text.is_empty() {
                "disabled".to_string()
            } else {
                text
            }
        }
        Err(_) => "unavailable".to_string(),
    }
}

pub fn install(data_dir: &Path) -> Result<String, String> {
    if !systemctl_available() {
        return Err("systemctl --user is not available on this system".to_string());
    }
    let unit_dir = unit_path().parent().unwrap().to_path_buf();
    std::fs::create_dir_all(&unit_dir).map_err(|e| e.to_string())?;
    let (binary, mut args) = server_command();
    args.push("--data-dir".to_string());
    args.push(data_dir.to_string_lossy().to_string());
    let quoted = args
        .iter()
        .map(|arg| quote(arg))
        .collect::<Vec<_>>()
        .join(" ");
    let unit = format!(
        "[Unit]\nDescription=Fransfer file servers\nAfter=network-online.target\nWants=network-online.target\n\n[Service]\nType=simple\nExecStart={} {}\nRestart=on-failure\nRestartSec=3\n\n[Install]\nWantedBy=default.target\n",
        quote(&binary.to_string_lossy()),
        quoted
    );
    let path = unit_path();
    std::fs::write(&path, unit).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644));
    }
    run_systemctl(&["--user", "daemon-reload"])?;
    run_systemctl(&["--user", "enable", "--now", "fransfer.service"])?;
    Ok(format!(
        "systemd user service installed at {}",
        path.display()
    ))
}

pub fn remove() -> Result<String, String> {
    let path = unit_path();
    let _ = run_systemctl(&["--user", "disable", "--now", "fransfer.service"]);
    if path.exists() {
        std::fs::remove_file(&path).map_err(|e| e.to_string())?;
    }
    let _ = run_systemctl(&["--user", "daemon-reload"]);
    Ok("systemd user service removed".to_string())
}

fn run_systemctl(args: &[&str]) -> Result<String, String> {
    let output = Command::new("systemctl")
        .args(args)
        .output()
        .map_err(|e| format!("cannot run systemctl: {e}"))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    } else {
        Err(format!(
            "systemctl failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}

fn quote(value: &str) -> String {
    format!("\"{}\"", value.replace('"', "\\\""))
}
