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

/// Classes of the xdg-desktop-portal implementations that own the chooser
/// window when GTK routes the dialog through the portal.
const PORTAL_CLASSES: &str = "org\\.freedesktop\\.impl\\.portal\\.desktop\\.(gtk|gtk3|gnome|kde|lxqt|wlr)";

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
///
/// Hyprland 0.53 replaced the `windowrulev2` syntax with a `match:` based one
/// and old `windowrulev2` lines silently do nothing there, so the syntax is
/// chosen from the running compositor's version and the rules are additionally
/// applied immediately via `hyprctl keyword` (a config reload can silently
/// fail when the user's own config has an error).
pub fn ensure_window_rules() -> Result<(), String> {
    let Some(directory) = config_dir() else {
        return Ok(());
    };
    std::fs::create_dir_all(&directory).map_err(|err| err.to_string())?;
    let main_path = directory.join("hyprland.conf");

    let new_syntax = hyprland_uses_new_rule_syntax();
    let block = rules_block(new_syntax);

    let existing = std::fs::read_to_string(&main_path).unwrap_or_default();
    if let Some(current) = extract_block(&existing, RULES_MARKER_START, RULES_MARKER_END) {
        if current == block {
            apply_runtime_rules(new_syntax);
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

    apply_runtime_rules(new_syntax);

    // Apply the persisted rules to the running session, best-effort.
    let _ = std::process::Command::new("hyprctl")
        .arg("reload")
        .output();
    Ok(())
}

/// Window rules for the folder picker, in the syntax of the running Hyprland.
/// The title regex is intentionally unanchored: GTK and the portal may both
/// append their own decoration to the title. When the version cannot be
/// detected, both syntaxes are emitted (the wrong one only warns).
fn rules_block(new_syntax: Option<bool>) -> String {
    let mut lines = vec![format!(
        "# Keep Fransfer's folder picker floating instead of tiled"
    )];
    match new_syntax {
        Some(true) => {
            lines.push(format!(
                "windowrule = float on, match:title {PICKER_DIALOG_TITLE}"
            ));
            lines.push(format!(
                "windowrule = float on, match:class ^{PORTAL_CLASSES}$, match:title {PICKER_DIALOG_TITLE}"
            ));
        }
        Some(false) => {
            lines.push(format!(
                "windowrulev2 = float, title:{PICKER_DIALOG_TITLE}"
            ));
            lines.push(format!(
                "windowrulev2 = float, class:^{PORTAL_CLASSES}$, title:{PICKER_DIALOG_TITLE}"
            ));
        }
        None => {
            lines.push(format!(
                "windowrule = float on, match:title {PICKER_DIALOG_TITLE}"
            ));
            lines.push(format!(
                "windowrule = float on, match:class ^{PORTAL_CLASSES}$, match:title {PICKER_DIALOG_TITLE}"
            ));
            lines.push(format!(
                "windowrulev2 = float, title:{PICKER_DIALOG_TITLE}"
            ));
            lines.push(format!(
                "windowrulev2 = float, class:^{PORTAL_CLASSES}$, title:{PICKER_DIALOG_TITLE}"
            ));
        }
    }
    format!(
        "{RULES_MARKER_START}\n{}\n{RULES_MARKER_END}\n",
        lines.join("\n")
    )
}

/// Apply the rules to the running compositor via `hyprctl keyword`, so they
/// take effect even when reloading the whole config fails.
fn apply_runtime_rules(new_syntax: Option<bool>) {
    let apply = |rule: &str, value: &str| {
        let _ = std::process::Command::new("hyprctl")
            .args(["keyword", rule, value])
            .output();
    };
    let portal_match = format!("^{PORTAL_CLASSES}$");
    match new_syntax {
        Some(true) => {
            apply(
                "windowrule",
                &format!("float on, match:title {PICKER_DIALOG_TITLE}"),
            );
            apply(
                "windowrule",
                &format!(
                    "float on, match:class {portal_match}, match:title {PICKER_DIALOG_TITLE}"
                ),
            );
        }
        Some(false) => {
            apply(
                "windowrulev2",
                &format!("float, title:{PICKER_DIALOG_TITLE}"),
            );
            apply(
                "windowrulev2",
                &format!("float, class:{portal_match}, title:{PICKER_DIALOG_TITLE}"),
            );
        }
        None => {
            apply(
                "windowrule",
                &format!("float on, match:title {PICKER_DIALOG_TITLE}"),
            );
            apply(
                "windowrulev2",
                &format!("float, title:{PICKER_DIALOG_TITLE}"),
            );
        }
    }
}

/// `None` when `hyprctl version` is unavailable or unintelligible.
fn hyprland_uses_new_rule_syntax() -> Option<bool> {
    let output = std::process::Command::new("hyprctl")
        .arg("version")
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&output.stdout);
    // Release builds print "Hyprland, version 0.53.2"; scan every token and
    // keep the highest `X.Y.Z` triple found.
    let mut best: Option<(u32, u32)> = None;
    for piece in text.split_whitespace() {
        let piece = piece.trim_end_matches(',');
        let mut parts = piece.split('.');
        let mut numbers = [None; 3];
        let mut extra = false;
        for (index, slot) in numbers.iter_mut().enumerate() {
            match parts.next() {
                Some(value) => *slot = value.parse::<u32>().ok(),
                None => {
                    if index == 0 {
                        extra = true; // not numeric at all
                    }
                    break;
                }
            }
        }
        if extra || parts.next().is_some() || numbers.contains(&None) {
            continue;
        }
        let (major, minor) = (
            numbers[0].unwrap_or(0),
            numbers[1].unwrap_or(0),
        );
        if best.map_or(true, |(bm, bn)| (major, minor) > (bm, bn)) {
            best = Some((major, minor));
        }
    }
    best.map(|(major, minor)| major > 0 && minor >= 53)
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
