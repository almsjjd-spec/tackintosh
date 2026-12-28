//! Active-window and running-application tracking.
//!
//! Primary source is the KWin 6 bridge script (`kwin-window-bridge`) which
//! pushes updates over D-Bus to `org.tackintosh.Shell`. A `/proc` scanner
//! provides a best-effort fallback for running dots when the bridge script is
//! not loaded yet.

use crate::apps::{self, AppRegistry};
use crate::state::{ActiveWindowInfo, ShellState};
use std::collections::HashSet;

/// Resolve an arbitrary app id / desktop file / resource class to a known
/// desktop ID from the registry.
pub fn resolve_desktop_id(apps: &AppRegistry, raw: &str) -> Option<String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return None;
    }
    if let Some(app) = apps.find(raw) {
        return Some(app.desktop_id.clone());
    }
    let with_ext = if raw.ends_with(".desktop") {
        raw.to_string()
    } else {
        format!("{raw}.desktop")
    };
    if let Some(app) = apps.find(&with_ext) {
        return Some(app.desktop_id.clone());
    }

    let lower = raw.to_ascii_lowercase();
    let stem = lower.strip_suffix(".desktop").unwrap_or(&lower);
    for app in apps.apps() {
        let id_lower = app.desktop_id.to_ascii_lowercase();
        let id_stem = id_lower.strip_suffix(".desktop").unwrap_or(&id_lower);
        let id_last = id_stem.rsplit('.').next().unwrap_or(id_stem);
        if id_lower == lower
            || id_stem == stem
            || id_last == stem
            || app.name.to_ascii_lowercase() == stem
        {
            return Some(app.desktop_id.clone());
        }
    }
    None
}

/// Human-readable application name for the active-window label.
pub fn display_name_for_app(apps: &AppRegistry, app_id: &str) -> String {
    let raw = app_id.trim();
    if raw.is_empty() {
        return "Finder".to_string();
    }
    if let Some(app) = apps.find(raw) {
        return app.name.clone();
    }
    let with_ext = if raw.ends_with(".desktop") {
        raw.to_string()
    } else {
        format!("{raw}.desktop")
    };
    if let Some(app) = apps.find(&with_ext) {
        return app.name.clone();
    }
    let lower = raw.to_ascii_lowercase();
    let stem = lower.strip_suffix(".desktop").unwrap_or(&lower);
    for app in apps.apps() {
        let id_lower = app.desktop_id.to_ascii_lowercase();
        let id_stem = id_lower.strip_suffix(".desktop").unwrap_or(&id_lower);
        let id_last = id_stem.rsplit('.').next().unwrap_or(id_stem);
        if id_lower == lower || id_stem == stem || id_last == stem {
            return app.name.clone();
        }
    }

    // Fallback: prettify the raw id (last reverse-DNS segment, capitalized).
    let stem = raw.strip_suffix(".desktop").unwrap_or(raw);
    let last = stem.rsplit('.').next().unwrap_or(stem);
    let mut chars = last.chars();
    match chars.next() {
        Some(first) => {
            let mut out = first.to_uppercase().collect::<String>();
            out.push_str(chars.as_str());
            out
        }
        None => "Finder".to_string(),
    }
}

/// Display name for the currently focused window, defaulting to "Finder".
pub fn active_app_display_name(state: &ShellState) -> String {
    match &state.active_window {
        Some(window) => display_name_for_app(&state.apps, &window.app_id),
        None => "Finder".to_string(),
    }
}

fn is_shell_self_window(app_id: &str) -> bool {
    let lower = app_id.trim().to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "tackintosh-shell"
            | "tackintosh-shell.desktop"
            | "org.tackintosh.shell"
            | "org.tackintosh.shell.desktop"
    )
}

/// Update the active window in state. Returns true when it changed.
pub fn set_active_window(
    state: &mut ShellState,
    app_id: String,
    title: String,
    window_id: u32,
) -> bool {
    let normalized = resolve_desktop_id(&state.apps, &app_id)
        .unwrap_or_else(|| app_id.trim().to_string());
    let title = title.trim().to_string();
    // The KWin window bridge can report our own layer-shell surfaces (for
    // example the wallpaper or menu bar) as active. The shell is chrome, not
    // an application, so an idle desktop must stay clean (logo + tray + clock)
    // and never show a "Tackintosh Shell" app name or fallback File/Edit menus.
    let next = if is_shell_self_window(&app_id)
        || is_shell_self_window(&normalized)
        || (normalized.is_empty() && title.is_empty() && window_id == 0)
    {
        None
    } else {
        Some(ActiveWindowInfo {
            app_id: normalized,
            title,
            window_id,
        })
    };
    if state.active_window == next {
        return false;
    }
    state.active_window = next;
    true
}

/// Parse a delimited list of app ids sent by the KWin bridge script.
pub fn parse_app_id_list(raw: &str) -> Vec<String> {
    raw.split(|ch| ch == '\n' || ch == ',' || ch == ';' || ch == '|')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(str::to_string)
        .collect()
}

/// Resolve a list of raw app ids to desktop IDs (unmatched ids are kept).
pub fn resolve_running_ids(apps: &AppRegistry, raw_ids: &[String]) -> HashSet<String> {
    let mut resolved = HashSet::new();
    for raw in raw_ids {
        let raw = raw.trim();
        if raw.is_empty() {
            continue;
        }
        if let Some(id) = resolve_desktop_id(apps, raw) {
            resolved.insert(id);
        } else {
            resolved.insert(raw.to_string());
        }
    }
    resolved
}

/// Update the KWin-bridge running set. Returns true when it changed.
pub fn update_bridge_running(state: &mut ShellState, raw_ids: &[String]) -> bool {
    let resolved = resolve_running_ids(&state.apps, raw_ids);
    if state.bridge_running == resolved {
        return false;
    }
    state.bridge_running = resolved;
    true
}

/// Update the `/proc` fallback running set. Returns true when it changed.
pub fn update_proc_running(state: &mut ShellState, running: HashSet<String>) -> bool {
    if state.proc_running == running {
        return false;
    }
    state.proc_running = running;
    true
}

/// Best-effort scan of `/proc` to match running processes to `.desktop` apps.
pub fn scan_running_apps(apps: &AppRegistry) -> HashSet<String> {
    let mut process_names: HashSet<String> = HashSet::new();
    if let Ok(entries) = std::fs::read_dir("/proc") {
        for entry in entries.flatten() {
            let file_name = entry.file_name();
            let pid = file_name.to_string_lossy();
            if pid.is_empty() || !pid.chars().all(|c| c.is_ascii_digit()) {
                continue;
            }
            let base = entry.path();
            if let Ok(comm) = std::fs::read_to_string(base.join("comm")) {
                let comm = comm.trim().to_ascii_lowercase();
                if !comm.is_empty() {
                    process_names.insert(comm);
                }
            }
            if let Ok(cmdline) = std::fs::read(base.join("cmdline")) {
                if let Some(first) = cmdline.split(|b| *b == 0).find(|s| !s.is_empty()) {
                    let exe = String::from_utf8_lossy(first);
                    let exe_base = exe.rsplit('/').next().unwrap_or(&exe).to_ascii_lowercase();
                    if !exe_base.is_empty() {
                        process_names.insert(exe_base);
                    }
                }
            }
        }
    }

    let mut running = HashSet::new();
    for app in apps.apps() {
        let id_lower = app.desktop_id.to_ascii_lowercase();
        let id_stem = id_lower.strip_suffix(".desktop").unwrap_or(&id_lower);
        let id_last = id_stem.rsplit('.').next().unwrap_or(id_stem);
        let name_lower = app.name.to_ascii_lowercase();
        let exec_base = app
            .exec
            .as_deref()
            .map(|exec| {
                let (program, _) = apps::parse_exec(exec);
                program
                    .rsplit('/')
                    .next()
                    .unwrap_or(&program)
                    .to_ascii_lowercase()
            })
            .unwrap_or_default();

        let mut candidates = vec![id_lower.clone(), id_stem.to_string(), id_last.to_string()];
        if !exec_base.is_empty() {
            candidates.push(exec_base);
        }
        if !name_lower.is_empty() {
            candidates.push(name_lower);
        }
        if candidates
            .iter()
            .any(|candidate| !candidate.is_empty() && process_names.contains(candidate))
        {
            running.insert(app.desktop_id.clone());
        }
    }
    running
}
