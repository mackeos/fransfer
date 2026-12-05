use std::path::PathBuf;

const MARKER_START: &str = "# >>> Fransfer autostart >>>";
const MARKER_END: &str = "# <<< Fransfer autostart <<<";
const SNIPPET: &str = "fransfer-autostart.conf";

const RULES_MARKER_START: &str = "# >>> Fransfer window rules >>>";
const RULES_MARKER_END: &str = "# <<< Fransfer window rules <<<";

/// The native folder picker opens inside the tiled layout on Hyprland, which
/// buries it behind a resize. Match its title (set by the dialog plugin call)
/// so it always floats above the app instead.
const PICKER_DIALOG_TITLE: &str = "Choose a folder to share";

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

/// Write (once) a marker-managed block with the window rules Fransfer needs,
/// so the native folder picker floats instead of tiling. Idempotent: the file
/// is only touched and Hyprland only reloaded when the block changed.
pub fn ensure_window_rules() -> Result<(), String> {
    let Some(directory) = config_dir() else {
        return Ok(());
    };
    std::fs::create_dir_all(&directory).map_err(|err| err.to_string())?;
    let main_path = directory.join("hyprland.conf");

    // `windowrulev2` covers Hyprland releases before 0.53; the plain
    // `windowrule` line covers 0.53+ where the v2 syntax became the default.
    // On older releases the plain line is a harmless no-op (it is parsed with
    // the legacy syntax and never matches a class).
    let block = format!(
        "{RULES_MARKER_START}\n\
         # Keep Fransfer's folder picker floating instead of tiled\n\
         windowrulev2 = float, title:^{PICKER_DIALOG_TITLE}$\n\
         windowrule = float, title:^{PICKER_DIALOG_TITLE}$\n\
         {RULES_MARKER_END}\n"
    );

    let existing = std::fs::read_to_string(&main_path).unwrap_or_default();
    if let Some(current) = extract_block(&existing, RULES_MARKER_START, RULES_MARKER_END) {
        if current == block {
            return Ok(());
        }
    }

    let cleaned = remove_block_between(&existing, RULES_MARKER_START, RULES_MARKER_END);
    let mut next = cleaned;
    if !next.trim_end().is_empty() && !next.ends_with('\n') {
        next.push('\n');
    }
    next.push_str(&block);
    std::fs::write(&main_path, next)
        .map_err(|err| format!("cannot update {}: {err}", main_path.display()))?;

    // Apply the new rules to the running session, best-effort.
    let _ = std::process::Command::new("hyprctl")
        .arg("reload")
        .output();
    Ok(())
}

fn extract_block(content: &str, start_marker: &str, end_marker: &str) -> Option<String> {
    let start = content.find(start_marker)?;
    let end = content.find(end_marker)? + end_marker.len();
    if end > content.len() {
        return None;
    }
    Some(content[start..end].to_string())
}

fn remove_block_between(content: &str, start_marker: &str, end_marker: &str) -> String {
    let mut output = String::new();
    let mut skipping = false;

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed == start_marker {
            skipping = true;
            continue;
        }
        if skipping && trimmed == end_marker {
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

fn remove_block(content: &str) -> String {
    remove_block_between(content, MARKER_START, MARKER_END)
}
