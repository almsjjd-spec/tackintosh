//! TackMenu: the 28px `Layer::Top` global menu bar.

use crate::config::{Config, ThemeMode};
use crate::state::ShellCommand;
use crate::state::ShellState;
use gtk4::prelude::*;
use gtk4 as gtk;
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use gtk::glib::object::IsClass as _;
use std::cell::RefCell;
use std::rc::Rc;

pub struct TackMenu {
    pub window: gtk::Window,
    pub bar: gtk::Box,
    pub app_name: gtk::Label,
    pub clock: gtk::Label,
    pub battery: gtk::Label,
    pub wifi: gtk::Label,
    pub volume: gtk::Label,
}

pub fn build_tackmenu_bar(
    app: &gtk::Application,
    display: &gtk::gdk::Display,
    monitor: &gtk::gdk::Monitor,
    state: Rc<RefCell<ShellState>>,
    cmd_tx: &async_channel::Sender<ShellCommand>,
) -> TackMenu {
    let window = gtk::Window::new();
    window.set_decorated(false);
    window.init_layer_shell();
    window.set_layer(Layer::Top);
    window.set_anchor(Edge::Top, true);
    window.set_anchor(Edge::Left, true);
    window.set_anchor(Edge::Right, true);
    window.set_margin(Edge::Top, 0);
    window.auto_exclusive_zone_enable();
    window.set_keyboard_mode(KeyboardMode::None);
    window.set_monitor(monitor);

    let bar = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    bar.add_css_class("tackmenu");
    let theme = state.borrow().config.theme;
    if matches!(theme, ThemeMode::Light) {
        bar.add_css_class("light");
    }
    bar.set_hexpand(true);
    bar.set_valign(gtk::Align::Center);
    bar.set_margin_top(2);
    bar.set_margin_bottom(2);
    window.set_child(Some(&bar));

    // Left: Tackintosh system menu.
    let system_button = gtk::Button::with_label("Tackintosh");
    system_button.add_css_class("tackmenu-item");
    system_button.set_valign(gtk::Align::Center);
    system_button.set_halign(gtk::Align::Start);
    let system_popover = system_popover(app, &window, state.clone(), cmd_tx.clone());
    system_button.connect_clicked(move |_| {
        system_popover.popup();
    });
    bar.append(&system_button);

    // Bold active app name.
    let app_name = gtk::Label::new(Some("Tackintosh Shell"));
    app_name.add_css_class("tackmenu-app-name");
    app_name.set_valign(gtk::Align::Center);
    bar.append(&app_name);

    let sep = gtk::Separator::new(gtk::Orientation::Vertical);
    sep.set_valign(gtk::Align::Center);
    bar.append(&sep);

    // Global menu: File / Edit / View / Window / Help.
    for label in ["File", "Edit", "View", "Window", "Help"] {
        let item = gtk::Button::with_label(label);
        item.add_css_class("tackmenu-item");
        item.set_valign(gtk::Align::Center);
        let popover = global_menu_popover(app, label, &window, state.clone());
        let btn = item.clone();
        item.connect_clicked(move |_| {
            popover.popup();
            let _ = btn;
        });
        bar.append(&item);
    }

    let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    spacer.set_hexpand(true);
    bar.append(&spacer);

    // Right: status indicators.
    let status = status_indicators(&bar, state.clone());
    bar.append(&status.wifi);
    bar.append(&status.volume);
    bar.append(&status.battery);

    // Control Center button.
    let cc_button = gtk::Button::with_label("Control Center");
    cc_button.add_css_class("tackmenu-item");
    cc_button.set_valign(gtk::Align::Center);
    let cc_popover = control_center_popover(&window, state.clone());
    cc_button.connect_clicked(move |_| {
        cc_popover.popup();
    });
    bar.append(&cc_button);

    // Spotlight search trigger.
    let spotlight_button = gtk::Button::with_label("Spotlight");
    spotlight_button.add_css_class("tackmenu-item");
    spotlight_button.set_valign(gtk::Align::Center);
    let cmd_tx = cmd_tx.clone();
    spotlight_button.connect_clicked(move |_| {
        let _ = cmd_tx.try_send(ShellCommand::ToggleSpotlight);
    });
    bar.append(&spotlight_button);

    // Live clock.
    let clock = gtk::Label::new(None);
    clock.add_css_class("tackmenu-item");
    clock.set_valign(gtk::Align::Center);
    update_clock(&clock);
    bar.append(&clock);

    let window_clone = window.clone();
    window.connect_show(move |_| {
        state.borrow_mut().active_surface = Some(window_clone.clone());
    });

    TackMenu {
        window,
        bar,
        app_name,
        clock,
        battery: status.battery,
        wifi: status.wifi,
        volume: status.volume,
    }
}

impl TackMenu {
    /// Re-apply the light/dark theme class after a config reload.
    pub fn refresh_theme(&self, theme: ThemeMode) {
        let light = matches!(theme, ThemeMode::Light);
        let classes = self.bar.css_classes();
        let has_light = classes.iter().any(|c| c == "light");
        if light && !has_light {
            self.bar.add_css_class("light");
        } else if !light && has_light {
            self.bar.remove_css_class("light");
        }
    }

    pub fn set_app_name(&self, name: &str) {
        self.app_name.set_label(name);
    }
}

fn popover_with_parent(parent: &impl IsA<gtk::Widget>) -> gtk::Popover {
    let popover = gtk::Popover::new();
    popover.set_parent(parent);
    popover
}

fn system_popover(
    app: &gtk::Application,
    parent: &gtk::Window,
    state: Rc<RefCell<ShellState>>,
    cmd_tx: async_channel::Sender<ShellCommand>,
) -> gtk::Popover {
    let popover = popover_with_parent(parent);
    popover.set_position(gtk::PositionType::Bottom);

    let box_ = gtk::Box::new(gtk::Orientation::Vertical, 0);
    box_.set_margin_top(6);
    box_.set_margin_bottom(6);
    box_.set_margin_start(6);
    box_.set_margin_end(6);
    box_.add_css_class("tackintosh-popover");

    let rows: &[&str] = &[
        "About This PC",
        "System Settings",
        "Sleep",
        "Restart",
        "Shut Down",
        "Lock Screen",
    ];
    for label in rows {
        let row = gtk::Button::with_label(label);
        row.add_css_class("tackmenu-item");
        row.set_hexpand(true);
        row.set_halign(gtk::Align::Fill);
        row.set_valign(gtk::Align::Center);

        let label = label.to_string();
        let app = app.clone();
        let state = state.clone();
        let cmd_tx = cmd_tx.clone();
        let parent_clone = parent.clone();
        row.connect_clicked(move |_| {
            match label.as_str() {
                "About This PC" => show_about_pc(&app, &parent_clone),
                "System Settings" => spawn_system_settings(),
                "Sleep" => spawn_system_command("systemctl", &["suspend"]),
                "Restart" => spawn_system_command("systemctl", &["reboot"]),
                "Shut Down" => spawn_system_command("systemctl", &["poweroff"]),
                "Lock Screen" => spawn_system_command("loginctl", &["lock-session"]),
                _ => {}
            }
            let _ = state;
            let _ = cmd_tx;
        });
        box_.append(&row);
    }

    popover.set_child(Some(&box_));
    popover
}

fn global_menu_popover(
    app: &gtk::Application,
    label: &str,
    parent: &gtk::Window,
    state: Rc<RefCell<ShellState>>,
) -> gtk::Popover {
    let popover = popover_with_parent(parent);
    popover.set_position(gtk::PositionType::Bottom);

    let box_ = gtk::Box::new(gtk::Orientation::Vertical, 0);
    box_.set_margin_top(6);
    box_.set_margin_bottom(6);
    box_.set_margin_start(6);
    box_.set_margin_end(6);
    box_.add_css_class("tackintosh-popover");

    let items: &[(&str, &str)] = match label {
        "File" => &[
            ("Minimize", "win.minimize"),
            ("Toggle Fullscreen", "win.fullscreen"),
            ("Close Window", "win.close"),
            ("Quit Tackintosh Shell", "app.quit"),
        ],
        "Edit" => &[("Undo", "edit.undo"), ("Redo", "edit.redo")],
        "View" => &[("Enter Fullscreen", "win.fullscreen")],
        "Window" => &[("Minimize", "win.minimize"), ("Close Window", "win.close")],
        "Help" => &[("Tackintosh Help", "help.contents")],
        _ => &[],
    };

    for (title, action) in items {
        let row = gtk::Button::with_label(title);
        row.add_css_class("tackmenu-item");
        row.set_hexpand(true);
        row.set_halign(gtk::Align::Fill);

        let action = action.to_string();
        let app = app.clone();
        let state = state.clone();
        row.connect_clicked(move |_| {
            match action.as_str() {
                "win.close" => {
                    if let Some(surface) = &state.borrow().active_surface {
                        surface.close();
                    }
                }
                "win.minimize" => {
                    if let Some(surface) = &state.borrow().active_surface {
                        surface.hide();
                    }
                }
                "win.fullscreen" => {
                    let mut state = state.borrow_mut();
                    if let Some(surface) = &mut state.active_surface {
                        if surface.is_fullscreen() {
                            surface.set_fullscreened(false);
                        } else {
                            surface.set_fullscreened(true);
                        }
                    }
                }
                "app.quit" => app.quit(),
                "edit.undo" => eprintln!("tackintosh-shell: global menu Edit > Undo"),
                "edit.redo" => eprintln!("tackintosh-shell: global menu Edit > Redo"),
                "help.contents" => {
                    eprintln!("tackintosh-shell: global menu Help > Contents");
                }
                _ => {}
            }
        });
        box_.append(&row);
    }

    popover.set_child(Some(&box_));
    popover
}

/// Control Center popover (Wi-Fi, Volume, Brightness placeholders).
fn control_center_popover(parent: &gtk::Window, _state: Rc<RefCell<ShellState>>) -> gtk::Popover {
    let popover = popover_with_parent(parent);
    popover.set_position(gtk::PositionType::Bottom);

    let box_ = gtk::Box::new(gtk::Orientation::Vertical, 6);
    box_.set_margin_top(12);
    box_.set_margin_bottom(12);
    box_.set_margin_start(12);
    box_.set_margin_end(12);
    box_.add_css_class("tackintosh-popover");

    let tiles: &[(&str, &str)] = &[("Wi-Fi", "network-wireless"), ("Volume", "audio-volume"), ("Bluetooth", "bluetooth"), ("Brightness", "display-brightness")];
    for (title, icon) in tiles {
        let tile = gtk::Button::with_label(title);
        tile.add_css_class("control-center-tile");
        tile.set_hexpand(true);
        let image = gtk::Image::from_icon_name(icon);
        image.set_pixel_size(16);
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        row.set_halign(gtk::Align::Start);
        row.set_valign(gtk::Align::Center);
        row.append(&image);
        row.append(&tile);
        box_.append(&row);
    }

    popover.set_child(Some(&box_));
    popover
}

fn status_indicators(
    bar: &gtk::Box,
    state: Rc<RefCell<ShellState>>,
) -> StatusLabels {
    let wifi = gtk::Label::new(None);
    wifi.add_css_class("tackmenu-item");
    wifi.set_valign(gtk::Align::Center);

    let volume = gtk::Label::new(None);
    volume.add_css_class("tackmenu-item");
    volume.set_valign(gtk::Align::Center);

    let battery = gtk::Label::new(None);
    battery.add_css_class("tackmenu-item");
    battery.set_valign(gtk::Align::Center);

    update_wifi_label(&wifi);
    update_volume_label(&volume);
    update_battery_label(&battery);

    let wifi_c = wifi.clone();
    gtk::glib::timeout_add_seconds_local(5, move || {
        update_wifi_label(&wifi_c);
        gtk::glib::ControlFlow::Continue
    });
    let volume_c = volume.clone();
    gtk::glib::timeout_add_seconds_local(5, move || {
        update_volume_label(&volume_c);
        gtk::glib::ControlFlow::Continue
    });
    let battery_c = battery.clone();
    gtk::glib::timeout_add_seconds_local(5, move || {
        update_battery_label(&battery_c);
        gtk::glib::ControlFlow::Continue
    });

    // Repaint theme classes when the config changes.
    let bar_clone = bar.clone();
    let state_c = state.clone();
    gtk::glib::timeout_add_seconds_local(10, move || {
        let theme = state_c.borrow().config.theme;
        let light = matches!(theme, ThemeMode::Light);
        let classes = bar_clone.css_classes();
        let has_light = classes.iter().any(|c| c == "light");
        if light && !has_light {
            bar_clone.add_css_class("light");
        } else if !light && has_light {
            bar_clone.remove_css_class("light");
        }
        gtk::glib::ControlFlow::Continue
    });

    StatusLabels { wifi, volume, battery }
}

pub struct StatusLabels {
    pub wifi: gtk::Label,
    pub volume: gtk::Label,
    pub battery: gtk::Label,
}

fn update_clock(clock: &gtk::Label) {
    let now = chrono::Local::now();
    clock.set_label(&now.format("%a %b %d  %I:%M %p").to_string());
}

fn update_wifi_label(label: &gtk::Label) {
    label.set_label(if wifi_available() { "Wi-Fi" } else { "Wi-Fi: unavailable" });
}

fn update_volume_label(label: &gtk::Label) {
    label.set_label("Volume");
}

fn update_battery_label(label: &gtk::Label) {
    label.set_label(&battery_status());
}

fn wifi_available() -> bool {
    std::fs::read_to_string("/proc/net/wireless")
        .map(|content| content.lines().any(|line| line.contains("wlan")))
        .unwrap_or(false)
}

fn battery_status() -> String {
    if let Ok(entries) = std::fs::read_dir("/sys/class/power_supply") {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with("BAT") {
                let base = entry.path();
                let capacity = std::fs::read_to_string(base.join("capacity"))
                    .ok()
                    .and_then(|c| c.trim().parse::<u8>().ok())
                    .unwrap_or(0);
                let status = std::fs::read_to_string(base.join("status"))
                    .ok()
                    .map(|s| s.trim().to_string())
                    .unwrap_or_default();
                let icon = if status == "Charging" { "↑" } else { "↓" };
                return format!("Battery {icon} {capacity}%");
            }
        }
    }
    String::new()
}

fn show_about_pc(app: &gtk::Application, parent: &gtk::Window) {
    let dialog = gtk::AboutDialog::new();
    dialog.set_transient_for(Some(parent));
    dialog.set_modal(true);
    dialog.set_program_name(Some("Tackintosh Shell"));
    dialog.set_version(Some("0.1.0"));
    let mut details = String::from("Tackintosh desktop shell on KWin Wayland.\n\n");
    if let Ok(contents) = std::fs::read_to_string("/etc/os-release") {
        for line in contents.lines() {
            if line.starts_with("PRETTY_NAME=") {
                details.push_str(&format!(
                        "{}\n",
                        line.trim_start_matches("PRETTY_NAME=").trim_matches('"')
                    ));
            }
        }
    }
    if let Ok(cpuinfo) = std::fs::read_to_string("/proc/cpuinfo") {
        for line in cpuinfo.lines() {
            if line.starts_with("model name") {
                details.push_str(&format!(
                    "CPU: {}\n",
                    line.split_once(':').map(|(_, v)| v.trim()).unwrap_or("unknown")
                ));
                break;
            }
        }
    }
    if let Ok(meminfo) = std::fs::read_to_string("/proc/meminfo") {
        if let Some(line) = meminfo.lines().find(|l| l.starts_with("MemTotal")) {
            details.push_str(&format!(
                "Memory: {}\n",
                line.split_once(':').map(|(_, v)| v.trim()).unwrap_or("unknown")
            ));
        }
    }
    dialog.set_comments(Some(&details));
    dialog.present();
}

fn spawn_system_settings() {
    std::thread::spawn(move || {
        let _ = std::process::Command::new("tackintosh-settings").status();
    });
}

fn spawn_system_command(command: &str, args: &[&str]) {
    let command = command.to_string();
    let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
    std::thread::spawn(move || {
        let _ = std::process::Command::new(command).args(args).status();
    });
}
