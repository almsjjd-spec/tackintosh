//! XDG `.desktop` entry parsing and application launching.
//!
//! Scans `/usr/share/applications` and `~/.local/share/applications`,
//! extracting names, icons and `Exec` commands, and exposes a safe icon
//! name lookup with GTK4 icon theme fallback icons.

use gtk4 as gtk;
use gtk4::prelude::*;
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
    /// Scan XDG application directories in strict priority order and build the registry.
    /// User overrides in ~/.local/share/applications win over system entries.
    pub fn load() -> Self {
        let mut by_id: HashMap<String, DesktopApp> = HashMap::new();
        let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("/home/alam"));
        let data_home = dirs::data_dir().unwrap_or_else(|| home.join(".local/share"));
        let dirs = [
            data_home.join("applications"),
            PathBuf::from("/usr/local/share/applications"),
            PathBuf::from("/usr/share/applications"),
            PathBuf::from("/var/lib/flatpak/exports/share/applications"),
            home.join(".local/share/flatpak/exports/share/applications"),
        ];
        for dir in dirs {
            if let Ok(entries) = std::fs::read_dir(&dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.extension().map_or(false, |ext| ext == "desktop") {
                        match freedesktop_desktop_entry::DesktopEntry::from_path(&path, None::<&[&str]>) {
                            Ok(entry) => {
                                let desktop_id = path
                                    .file_name()
                                    .and_then(|n| n.to_str())
                                    .unwrap_or("")
                                    .to_string();
                                if desktop_id.is_empty() {
                                    continue;
                                }
                                // A higher-priority directory was already seen for this filename.
                                if by_id.contains_key(&desktop_id) {
                                    continue;
                                }
                                if entry.hidden() || entry.type_() != Some("Application") {
                                    continue;
                                }
                                // Keep NoDisplay entries out by default, but allow explicit user
                                // overrides in ~/.local/share/applications (already handled by
                                // priority order) and keep the field for callers.
                                if entry.no_display() {
                                    // Still record nothing from lower-priority dirs; a user override
                                    // with NoDisplay=false would have been seen first and returned above.
                                    continue;
                                }
                                let name = entry
                                    .name(&[] as &[&str])
                                    .map(|n| n.into_owned())
                                    .unwrap_or_else(|| desktop_id.trim_end_matches(".desktop").to_string());
                                let comment = entry.comment(&[] as &[&str]).map(|n| n.into_owned());
                                let exec = entry.exec().map(|s| s.to_string());
                                let icon = entry.icon().map(|s| s.to_string());
                                by_id.insert(
                                    desktop_id.clone(),
                                    DesktopApp {
                                        desktop_id,
                                        path,
                                        name,
                                        comment,
                                        exec,
                                        icon,
                                        terminal: entry.terminal(),
                                        no_display: entry.no_display(),
                                    },
                                );
                            }
                            Err(err) => {
                                eprintln!("tackintosh-shell: failed to parse {:?}: {}", path, err);
                            }
                        }
                    }
                }
            }
        }
        let mut apps: Vec<DesktopApp> = by_id.values().cloned().collect();
        apps.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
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
/// Supports absolute icon file paths and never forces `-symbolic`.
pub fn icon_name<'a>(theme: &'a gtk::IconTheme, icon_name: &'a str, fallbacks: &[&'a str]) -> &'a str {
    if !icon_name.is_empty() {
        let p = std::path::Path::new(icon_name);
        if p.is_absolute() && p.exists() {
            return icon_name;
        }
    }
    std::iter::once(icon_name)
        .chain(fallbacks.iter().copied())
        .find(|n| !n.is_empty() && theme.has_icon(n))
        .unwrap_or("application-x-executable")
}

/// Build a full-color icon image. Supports theme names and absolute .png/.svg paths.
pub fn icon_image(icon: &str, pixel_size: i32, fallbacks: &[&str]) -> gtk::Image {
    let display = gtk::gdk::Display::default().expect("no gdk display");
    let theme = gtk::IconTheme::for_display(&display);
    let resolved = icon_name(&theme, icon, fallbacks);
    let path = std::path::Path::new(resolved);
    let image = if path.is_absolute() && path.exists() {
        gtk::Image::from_file(resolved)
    } else {
        gtk::Image::from_icon_name(resolved)
    };
    image.set_pixel_size(pixel_size);
    image
}

/// Locate a bundled Apple-style SVG glyph from the source tree or installed
/// `/usr/share/tackintosh-shell/icons` directory.
pub fn bundled_icon_path(file_name: &str) -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = vec![
        PathBuf::from("assets/icons").join(file_name),
        PathBuf::from("/usr/share/tackintosh-shell/icons").join(file_name),
    ];
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("../share/tackintosh-shell/icons").join(file_name));
        }
    }
    candidates.into_iter().find(|p| p.is_file())
}

/// Build a crisp bundled SVG image (e.g. menu-bar status glyphs).
pub fn bundled_icon_image(file_name: &str, pixel_size: i32) -> Option<gtk::Image> {
    let path = bundled_icon_path(file_name)?;
    let image = gtk::Image::from_file(path.to_string_lossy().as_ref());
    image.set_pixel_size(pixel_size);
    Some(image)
}

/// Build a bundled macOS app icon inside a fixed-size squircle container.
/// The source PNG includes macOS icon padding/shadow, so the artwork is scaled
/// slightly past the container and clipped to keep visual parity with SVGs.
pub fn bundled_icon_widget(file_name: &str, pixel_size: i32) -> Option<gtk::Widget> {
    let path = bundled_icon_path(file_name)?;
    let wrapper = gtk::Box::new(gtk::Orientation::Vertical, 0);
    wrapper.add_css_class("bundled-app-icon");
    wrapper.set_size_request(pixel_size, pixel_size);
    wrapper.set_halign(gtk::Align::Center);
    wrapper.set_valign(gtk::Align::Center);
    wrapper.set_overflow(gtk::Overflow::Hidden);
    let image = gtk::Image::from_file(path.to_string_lossy().as_ref());
    image.set_pixel_size(((pixel_size as f64) * 1.16).round() as i32);
    wrapper.append(&image);
    Some(wrapper.upcast())
}

/// Build a full-color icon widget with a crisp gradient squircle + first-letter
/// fallback when the icon name does not resolve in the current icon theme.
/// Resolved icons are wrapped in a rounded squircle container so mixed
/// hicolor / Breeze / WhiteSur icon shapes clip to a uniform macOS silhouette.
pub fn icon_widget(icon: &str, app_name: &str, pixel_size: i32, fallbacks: &[&str]) -> gtk::Widget {
    let display = gtk::gdk::Display::default().expect("no gdk display");
    let theme = gtk::IconTheme::for_display(&display);
    let resolved = icon_name(&theme, icon, fallbacks);
    let is_file = Path::new(resolved).is_absolute();
    let available = is_file || theme.has_icon(resolved);

    if available {
        let image = icon_image(resolved, pixel_size, fallbacks);
        image.set_widget_name(&pixel_size.to_string());
        let wrapper = gtk::Box::new(gtk::Orientation::Vertical, 0);
        wrapper.add_css_class("app-icon-squircle");
        wrapper.set_widget_name(&pixel_size.to_string());
        wrapper.set_size_request(pixel_size, pixel_size);
        wrapper.set_halign(gtk::Align::Center);
        wrapper.set_valign(gtk::Align::Center);
        wrapper.set_overflow(gtk::Overflow::Hidden);
        wrapper.append(&image);
        wrapper.upcast()
    } else {
        let box_ = gtk::Box::new(gtk::Orientation::Vertical, 0);
        box_.add_css_class("app-icon-fallback");
        box_.add_css_class("app-icon-squircle");
        box_.set_widget_name(&pixel_size.to_string());
        box_.set_size_request(pixel_size, pixel_size);
        box_.set_halign(gtk::Align::Center);
        box_.set_valign(gtk::Align::Center);
        let label = gtk::Label::new(Some(&fallback_icon_letter(app_name)));
        label.add_css_class("app-icon-fallback-letter");
        box_.append(&label);
        box_.upcast()
    }
}

/// Convenience: produce a squircle-ish fallback letter label (used when no icon paints).
pub fn fallback_icon_letter(name: &str) -> String {
    name.chars().next().unwrap_or('?').to_uppercase().collect()
}
