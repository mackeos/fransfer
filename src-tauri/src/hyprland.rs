use std::path::PathBuf;

const MARKER_START: &str = "# >>> Fransfer autostart >>>";
const MARKER_END: &str = "# <<< Fransfer autostart <<<";
const SNIPPET: &str = "fransfer-autostart.conf";

fn config_dir() -> Option<PathBuf> {
    std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE")?;
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))?;
    Some(base.join("hypr"))
}

pub fn is_hyprland() -> bool {
    config_dir().is_some()
}

pub fn sync(enabled: bool) -> Result<(), String> {
    let Some(directory) = config_dir() else {
        return Ok(());
    };
    std::fs::create_dir_all(&directory).map_err(|err| err.to_string())?;

    let snippet_path = directory.join(SNIPPET);
    let main_path = directory.join("hyprland.conf");

    if enabled {
        let executable = executable_path();
        std::fs::write(
            &snippet_path,
            format!(
                "exec-once = \"{}\" --hidden\n",
                executable.replace('"', "\\\"")
            ),
        )
        .map_err(|err| format!("cannot write {}: {err}", snippet_path.display()))?;

        let include = format!(
            "{MARKER_START}\nsource = {}\n{MARKER_END}\n",
            snippet_path.display()
        );
        let existing = std::fs::read_to_string(&main_path).unwrap_or_default();
        if !existing.contains(&include) {
            let mut next = existing;
            if !next.trim_end().is_empty() && !next.ends_with('\n') {
                next.push('\n');
            }
            next.push_str(&include);
            std::fs::write(&main_path, next)
                .map_err(|err| format!("cannot update {}: {err}", main_path.display()))?;
        }
    } else {
        let _ = std::fs::remove_file(&snippet_path);
        if let Ok(existing) = std::fs::read_to_string(&main_path) {
            let cleaned = remove_block(&existing);
            if cleaned != existing {
                std::fs::write(&main_path, cleaned)
                    .map_err(|err| format!("cannot update {}: {err}", main_path.display()))?;
            }
        }
    }

    Ok(())
}

fn executable_path() -> String {
    let raw = if let Some(appimage) = std::env::var_os("APPIMAGE") {
        PathBuf::from(appimage)
    } else {
        std::env::current_exe().unwrap_or_else(|_| PathBuf::from("fransfer"))
    };
    match std::fs::canonicalize(&raw) {
        Ok(path) => path.to_string_lossy().to_string(),
        Err(_) => raw.to_string_lossy().to_string(),
    }
}

fn remove_block(content: &str) -> String {
    let mut output = String::new();
    let mut skipping = false;

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed == MARKER_START {
            skipping = true;
            continue;
        }
        if trimmed == MARKER_END {
            skipping = false;
            continue;
        }
        if !skipping {
            output.push_str(line);
            output.push('\n');
        }
    }

    output
}
