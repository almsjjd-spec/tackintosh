//! XDG `.desktop` entry parsing and application launching.
//!
//! Scans `/usr/share/applications` and `~/.local/share/applications`,
//! extracting names, icons and `Exec` commands, and exposes a safe icon
//! name lookup with GTK4 icon theme fallback icons.

use gtk4 as gtk;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;

/// A parsed `.desktop` application entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopApp {
    /// Desktop file id, e.g. `org.kde.dolphin.desktop`.
    pub desktop_id: String,
    /// Full path to the `.desktop` file.
    pub path: PathBuf,
    /// Display name.
    pub name: String,
    /// Comment / description, if any.
    pub comment: Option<String>,
    /// Exec command line (field codes stripped).
    pub exec: Option<String>,
    /// Icon name, if any.
    pub icon: Option<String>,
    /// Whether the entry claims to run in a terminal.
    pub terminal: bool,
    /// Whether the entry should not be shown in menus.
    pub no_display: bool,
}

/// All known applications, indexed by desktop id.
#[derive(Debug, Default, Clone)]
pub struct AppRegistry {
    apps: Vec<DesktopApp>,
    by_id: HashMap<String, DesktopApp>,
}

/// Sender half used to report that a launched application has exited.
pub type AppStoppedTx = mpsc::Sender<String>;

impl AppRegistry {
    /// Scan both XDG application directories and build the registry.
    pub fn load() -> Self {
        let mut apps = Vec::new();
        let dirs = [
            dirs::data_dir()
                .unwrap_or_else(|| PathBuf::from("/home/alam/.local/share"))
                .join("applications"),
            PathBuf::from("/usr/share/applications"),
        ];
        for dir in dirs {
            if let Ok(entries) = std::fs::read_dir(&dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.extension().map_or(false, |ext| ext == "desktop") {
                        match freedesktop_desktop_entry::DesktopEntry::from_path(&path, None::<&[&str]>) {
                            Ok(entry) => {
                                if entry.no_display() || entry.hidden() {
                                    continue;
                                }
                                if entry.type_() != Some("Application") {
                                    continue;
                                }
                                let desktop_id = path
                                    .file_name()
                                    .and_then(|n| n.to_str())
                                    .unwrap_or("")
                                    .to_string();
                                let name = entry
                                    .name(&[] as &[&str])
                                    .map(|n| n.into_owned())
                                    .unwrap_or_else(|| desktop_id.trim_end_matches(".desktop").to_string());
                                let comment = entry.comment(&[] as &[&str]).map(|n| n.into_owned());
                                let exec = entry.exec().map(|s| s.to_string());
                                let icon = entry.icon().map(|s| s.to_string());
                                apps.push(DesktopApp {
                                    desktop_id,
                                    path,
                                    name,
                                    comment,
                                    exec,
                                    icon,
                                    terminal: entry.terminal(),
                                    no_display: entry.no_display(),
                                });
                            }
                            Err(err) => {
                                eprintln!("tackintosh-shell: failed to parse {:?}: {}", path, err);
                            }
                        }
                    }
                }
            }
        }
        apps.sort_by(|a, b| a.name.cmp(&b.name));
        let by_id = apps.iter().map(|a| (a.desktop_id.clone(), a.clone())).collect();
        Self { apps, by_id }
    }

    /// All applications sorted by name.
    pub fn apps(&self) -> &[DesktopApp] {
        &self.apps
    }

    /// Look up an application by its desktop id.
    pub fn find(&self, desktop_id: &str) -> Option<&DesktopApp> {
        self.by_id.get(desktop_id)
    }

    /// Look up an application by its display name.
    pub fn find_by_name(&self, name: &str) -> Option<&DesktopApp> {
        self.apps.iter().find(|a| a.name == name)
    }
}

/// Strip `.desktop` Exec field codes (`%f`, `%u`, `%F`, `%U`, `%i`, `%c`, …)
/// and split the command into program + arguments.
pub fn parse_exec(exec: &str) -> (String, Vec<String>) {
    let cleaned: String = exec
        .chars()
        .enumerate()
        .filter_map(|(i, c)| {
            if c == '%' {
                // Skip the field code character following the percent sign.
                let _ = exec.chars().nth(i + 1);
                None
            } else {
                Some(c)
            }
        })
        .collect();
    let mut parts = cleaned.split_whitespace();
    let program = parts.next().unwrap_or("").to_string();
    let args = parts.map(|s| s.to_string()).collect();
    (program, args)
}

/// Launch a desktop app. Returns `true` if the command was spawned.
///
/// The process is detached so the shell outlives launched applications. When
/// the process exits, `desktop_id` is sent on `stopped_tx` so dock running
/// dots can be updated.
pub fn launch_desktop_app(app: &DesktopApp, stopped_tx: Option<&AppStoppedTx>) -> bool {
    let (program, args) = match &app.exec {
        Some(exec) => parse_exec(exec),
        None => return false,
    };
    if program.is_empty() {
        return false;
    }
    let mut cmd = Command::new(program);
    cmd.args(args);
    cmd.stdin(Stdio::null());
    cmd.stdout(Stdio::null());
    cmd.stderr(Stdio::null());

    let desktop_id = app.desktop_id.clone();
    let tx = stopped_tx.cloned();

    match cmd.spawn() {
        Ok(mut child) => {
            if let Some(tx) = tx {
                let id = desktop_id.clone();
                thread::spawn(move || {
                    let _ = child.wait();
                    let _ = tx.send(id);
                });
            }
            true
        }
        Err(err) => {
            eprintln!(
                "tackintosh-shell: failed to launch {}: {}",
                app.name, err
            );
            false
        }
    }
}

/// Resolve an icon name through GTK4's icon theme with fallbacks.
pub fn icon_name<'a>(theme: &'a gtk::IconTheme, icon_name: &'a str, fallbacks: &[&'a str]) -> &'a str {
    std::iter::once(icon_name)
        .chain(fallbacks.iter().copied())
        .find(|n| !n.is_empty() && theme.has_icon(n))
        .unwrap_or("application-x-executable-symbolic")
}
