//! tackintosh-settings: standalone System Settings application (Milestone 1
//! placeholder). Reads and writes `~/.config/tackintosh-shell/config.toml`
//! and asks the shell to reload via the `org.tackintosh.Shell` D-Bus name.

use gtk4 as gtk;
use gtk4::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;
use tackintosh_shell::config::{Config, ThemeMode};

fn main() {
    let app = gtk::Application::new(Some("org.tackintosh.Settings"), Default::default());
    app.connect_activate(|app| {
        let window = gtk::ApplicationWindow::new(app);
        window.set_title(Some("Tackintosh Settings"));
        window.set_default_size(700, 520);

        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        root.set_hexpand(true);
        root.set_vexpand(true);

        let header = gtk::Label::new(Some("Tackintosh System Settings"));
        header.set_halign(gtk::Align::Center);
        header.set_margin_top(24);
        header.set_margin_bottom(24);
        root.append(&header);

        // --- Appearance ---
        let appearance = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        appearance.set_halign(gtk::Align::Center);
        appearance.set_margin_bottom(16);
        let light = gtk::Button::with_label("Light");
        let dark = gtk::Button::with_label("Dark");
        appearance.append(&light);
        appearance.append(&dark);
        root.append(&appearance);

        let config = Config::load();
        let state = Rc::new(RefCell::new(config));

        let state_l = state.clone();
        let light_l = light.clone();
        let dark_l = dark.clone();
        light.connect_clicked(move |_| {
            let mut state = state_l.borrow_mut();
            state.theme = ThemeMode::Light;
            let _ = state.save();
            light_l.add_css_class("active");
            dark_l.remove_css_class("active");
            eprintln!("tackintosh-settings: theme set to light");
        });

        let state_d = state;
        let light_d = light.clone();
        let dark_d = dark.clone();
        dark.connect_clicked(move |_| {
            let mut state = state_d.borrow_mut();
            state.theme = ThemeMode::Dark;
            let _ = state.save();
            dark_d.add_css_class("active");
            light_d.remove_css_class("active");
            eprintln!("tackintosh-settings: theme set to dark");
        });

        // Ask the running shell to reload its configuration.
        let reload = gtk::Button::with_label("Reload Shell Configuration");
        reload.set_halign(gtk::Align::Center);
        reload.set_margin_top(24);
        reload.connect_clicked(move |_| {
            let _ = std::process::Command::new("dbus-send")
                .args([
                    "--session",
                    "--dest=org.tackintosh.Shell",
                    "/org/tackintosh/Shell",
                    "org.tackintosh.Shell.ReloadConfig",
                ])
                .status();
            eprintln!("tackintosh-settings: reload requested");
        });
        root.append(&reload);

        window.set_child(Some(&root));
        window.present();
    });
    app.run();
}

