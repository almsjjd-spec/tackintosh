//! Desktop wallpaper surface (`Layer::Background`) plus clickable
//! `~/Desktop` shortcuts.

use crate::apps::{self, AppRegistry};
use crate::config::{self, Config};
use gtk4::prelude::*;
use gtk4 as gtk;
use gtk4_layer_shell::LayerShell;
use std::path::PathBuf;

fn default_wallpaper_path() -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();

    // Installed/system locations — prefer the macOS Sonoma-style gradient
    // wallpapers installed under /usr/share/backgrounds/tackintosh.
    candidates.push(PathBuf::from("/usr/share/backgrounds/tackintosh/tackintosh.jpg"));
    candidates.push(PathBuf::from("/usr/share/backgrounds/tackintosh/tackintosh-alt.jpg"));
    candidates.push(PathBuf::from("/usr/share/tackintosh-shell/wallpapers/tackintosh.jpg"));
    candidates.push(PathBuf::from("/usr/share/tackintosh-shell/wallpapers/tackintosh-alt.jpg"));
    candidates.push(PathBuf::from("/usr/share/tackintosh-shell/wallpapers/golden-gate.svg"));
    candidates.push(PathBuf::from("/usr/share/backgrounds/tackintosh/golden-gate.svg"));

    // Source checkout / local asset locations.
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("assets/wallpapers/tackintosh.jpg"));
        candidates.push(cwd.join("assets/wallpapers/tackintosh-alt.jpg"));
        candidates.push(cwd.join("assets/wallpapers/golden-gate.svg"));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("../share/tackintosh-shell/wallpapers/tackintosh.jpg"));
            candidates.push(dir.join("../share/tackintosh-shell/wallpapers/tackintosh-alt.jpg"));
            candidates.push(dir.join("../share/tackintosh-shell/wallpapers/golden-gate.svg"));
            candidates.push(dir.join("../../assets/wallpapers/golden-gate.svg"));
        }
    }

    candidates.into_iter().find(|p| p.is_file())
}

pub struct Wallpaper {
    pub window: gtk::Window,
    pub picture: gtk::Picture,
}

pub fn build_wallpaper_window(
    _display: &gtk::gdk::Display,
    monitor: &gtk::gdk::Monitor,
    cfg: &Config,
    _apps: &AppRegistry,
    is_primary: bool,
) -> Wallpaper {
    let window = gtk::Window::new();
    window.set_decorated(false);
    // Layer-shell MUST be initialised before present()/realize().
    window.init_layer_shell();
    window.set_monitor(monitor);
    window.set_layer(gtk4_layer_shell::Layer::Background);
    window.set_anchor(gtk4_layer_shell::Edge::Top, true);
    window.set_anchor(gtk4_layer_shell::Edge::Bottom, true);
    window.set_anchor(gtk4_layer_shell::Edge::Left, true);
    window.set_anchor(gtk4_layer_shell::Edge::Right, true);
    window.set_keyboard_mode(gtk4_layer_shell::KeyboardMode::None);

    // Use an overlay so the wallpaper, fallback gradient and desktop shortcut
    // layer all cover the full layer-shell surface instead of competing for
    // vertical space in a box (which left an unpainted band at the bottom).
    let overlay = gtk::Overlay::new();
    overlay.set_hexpand(true);
    overlay.set_vexpand(true);
    window.set_child(Some(&overlay));

    // Default gradient backdrop so the surface is never transparent when no
    // wallpaper is configured.
    let fallback = gtk::Box::new(gtk::Orientation::Vertical, 0);
    fallback.set_hexpand(true);
    fallback.set_vexpand(true);
    fallback.add_css_class("wallpaper-fallback");
    overlay.set_child(Some(&fallback));

    // Wallpaper picture rendered with content-fit cover, filling the overlay.
    let picture = gtk::Picture::new();
    let wallpaper_path = config::resolve_wallpaper(cfg).or_else(default_wallpaper_path);
    if let Some(path) = wallpaper_path {
        picture.set_file(Some(&gtk::gio::File::for_path(&path)));
    } else {
        // Last-resort: keep the fallback layer visible.
        eprintln!("tackintosh-shell: no wallpaper found; using fallback background");
    }
    picture.set_content_fit(gtk::ContentFit::Cover);
    picture.set_hexpand(true);
    picture.set_vexpand(true);
    picture.set_halign(gtk::Align::Fill);
    picture.set_valign(gtk::Align::Fill);
    overlay.add_overlay(&picture);

    // Clickable shortcuts from ~/Desktop, only on the primary monitor.
    if is_primary {
        let scrolled = gtk::ScrolledWindow::new();
        scrolled.set_hexpand(true);
        scrolled.set_vexpand(true);
        scrolled.set_valign(gtk::Align::Start);
        scrolled.set_halign(gtk::Align::Start);
        scrolled.set_margin_top(24);
        scrolled.set_margin_start(24);
        scrolled.set_hscrollbar_policy(gtk::PolicyType::Never);

        let flow = desktop_shortcut_flow();
        scrolled.set_child(Some(&flow));
        overlay.add_overlay(&scrolled);
    }

    Wallpaper { window, picture }
}

/// Flow of `.desktop` shortcut buttons found in `~/Desktop`.
fn desktop_shortcut_flow() -> gtk::FlowBox {
    let flow = gtk::FlowBox::new();
    flow.set_valign(gtk::Align::Start);
    flow.set_hexpand(true);
    flow.set_row_spacing(14);
    flow.set_column_spacing(14);
    flow.set_homogeneous(true);
    flow.set_max_children_per_line(6);

    let desktop_dir = dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("/home/alam"))
        .join("Desktop");

    if let Ok(entries) = std::fs::read_dir(&desktop_dir) {
        let theme = gtk::IconTheme::for_display(
            &gtk::gdk::Display::default().expect("no gdk display"),
        );

        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().map_or(false, |ext| ext == "desktop") {
                match freedesktop_desktop_entry::DesktopEntry::from_path(&path, None::<&[&str]>) {
                    Ok(desktop_entry) => {
                        if desktop_entry.no_display() || desktop_entry.hidden() {
                            continue;
                        }
                        if desktop_entry.type_() != Some("Application") {
                            continue;
                        }
                        let desktop_id = path
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("")
                            .to_string();
                        let name = desktop_entry
                            .name(&[] as &[&str])
                            .map(|n| n.into_owned())
                            .unwrap_or_else(|| desktop_id.trim_end_matches(".desktop").to_string());
                        let app = apps::DesktopApp {
                            desktop_id,
                            path,
                            name,
                            comment: desktop_entry.comment(&[] as &[&str]).map(|n| n.into_owned()),
                            exec: desktop_entry.exec().map(|s| s.to_string()),
                            icon: desktop_entry.icon().map(|s| s.to_string()),
                            terminal: desktop_entry.terminal(),
                            no_display: desktop_entry.no_display(),
                        };
                        flow.append(&desktop_shortcut_tile(&app, &theme));
                    }
                    Err(err) => {
                        eprintln!("tackintosh-shell: failed to parse {:?}: {}", path, err);
                    }
                }
            }
        }
    }

    flow
}

fn desktop_shortcut_tile(app: &apps::DesktopApp, theme: &gtk::IconTheme) -> gtk::Button {
    let button = gtk::Button::new();
    button.add_css_class("desktop-shortcut");
    button.set_valign(gtk::Align::Start);
    button.set_halign(gtk::Align::Center);
    button.set_vexpand(false);

    let column = gtk::Box::new(gtk::Orientation::Vertical, 6);
    column.set_halign(gtk::Align::Center);
    column.set_spacing(6);

    let image = gtk::Image::from_icon_name(&apps::icon_name(
        theme,
        app.icon.as_deref().unwrap_or(""),
        &["application-x-desktop"],
    ));
    image.set_pixel_size(32);
    column.append(&image);

    let label = gtk::Label::new(Some(&app.name));
    label.set_wrap(true);
    label.set_width_chars(14);
    column.append(&label);

    button.set_child(Some(&column));

    let desktop_id = app.desktop_id.clone();
    let app_name_clone = app.name.clone();
    let exec_clone = app.exec.clone();
    button.connect_clicked(move |_| {
        let app = apps::DesktopApp {
            desktop_id: desktop_id.clone(),
            path: std::path::PathBuf::new(),
            name: app_name_clone.clone(),
            comment: None,
            exec: exec_clone.clone(),
            icon: None,
            terminal: false,
            no_display: false,
        };
        apps::launch_desktop_app(&app, None);
        eprintln!("tackintosh-shell: launched desktop shortcut {}", app_name_clone);
    });

    button
}
