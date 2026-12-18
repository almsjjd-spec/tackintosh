//! tackintosh-shell entrypoint: GTK4 + Tokio, CSS loader, the
//! `org.tackintosh.Shell` D-Bus server and all layer-shell surfaces.

use async_channel;
use futures_util::stream::StreamExt;
use gtk4 as gtk;
use gtk4::gio::prelude::*;
use gtk4::prelude::*;
use gtk4_layer_shell::LayerShell;
use std::cell::RefCell;
use std::rc::Rc;

use tackintosh_shell::apps::AppRegistry;
use tackintosh_shell::{
    apps,
    config::{resolve_wallpaper, Config},
    dock::build_dock,
    launchpad::Launchpad,
    state::{ShellCommand, ShellState},
    tackmenu::build_tackmenu_bar,
    wallpaper::{build_wallpaper_window, Wallpaper},
};

fn main() {
    let app = gtk::Application::new(Some("org.tackintosh.Shell"), gtk::gio::ApplicationFlags::NON_UNIQUE);
    app.connect_activate(activate);
    app.run();
}

fn activate(app: &gtk::Application) {
    let _hold = app.hold();
    std::mem::forget(_hold);
    load_css();

    let config = Config::load();
    let apps = AppRegistry::load();
    let display = gtk::gdk::Display::default()
        .expect("tackintosh-shell: no gdk display available");
    let monitors = display.monitors();
    let primary = monitors
        .item(0)
        .and_downcast::<gtk::gdk::Monitor>()
        .expect("tackintosh-shell: no monitors found");

    let (cmd_tx, cmd_rx) = async_channel::bounded::<ShellCommand>(16);
    let (stopped_tx, stopped_rx) = std::sync::mpsc::channel::<String>();

    let state = Rc::new(RefCell::new(ShellState::new(config, apps, stopped_tx)));

    // Global menu fallback actions (File / Edit / View / Window / Help).
    setup_app_actions(app, state.clone());

    // Background thread: Tokio + the `org.tackintosh.Shell` D-Bus server and
    // the `com.canonical.AppMenu.Registrar` listener.
    let zbus_tx = cmd_tx.clone();
    std::thread::spawn(move || {
        let rt = tokio::runtime::Runtime::new().expect("tackintosh-shell: tokio runtime");
        if let Err(err) = rt.block_on(zbus_main(zbus_tx)) {
            eprintln!("tackintosh-shell: D-Bus error: {err}");
        }
    });

    // ---- Layer-shell surfaces (init_layer_shell is called inside each
    // ---- builder, strictly before present()).
    let mut wallpapers: Vec<Wallpaper> = Vec::new();
    for i in 0..monitors.n_items() {
        let monitor = monitors
            .item(i)
            .and_downcast::<gtk::gdk::Monitor>()
            .expect("tackintosh-shell: missing monitor");
        let is_primary = i == 0;
        let wp = build_wallpaper_window(
            &display,
            &monitor,
            &state.borrow().config,
            &state.borrow().apps,
            is_primary,
        );
        wallpapers.push(wp);
    }
    let mut tackmenus: Vec<tackintosh_shell::tackmenu::TackMenu> = Vec::new();
    for i in 0..monitors.n_items() {
        let monitor = monitors
            .item(i)
            .and_downcast::<gtk::gdk::Monitor>()
            .expect("tackintosh-shell: missing monitor");
        let tm = build_tackmenu_bar(app, &display, &monitor, state.clone(), &cmd_tx);
        tackmenus.push(tm);
    }

    let launchpad = Rc::new(RefCell::new(Launchpad::new(
        &display,
        &primary,
        state.clone(),
        state.borrow().apps.clone(),
    )));

    let dock = Rc::new(RefCell::new(build_dock(
        &display,
        &primary,
        state.clone(),
        state.borrow().apps.clone(),
        cmd_tx.clone(),
        launchpad.clone(),
    )));

    let (spotlight_window, _spotlight_entry) =
        build_spotlight_window(&display, &primary, &state.borrow().apps);

    // ---- Present: every surface already had init_layer_shell() called ----
    for wp in &wallpapers {
        wp.window.present();
    }
    for tm in &tackmenus {
        tm.window.present();
    }
    dock.borrow().window.present();
    // Launchpad and Spotlight start hidden; they are presented on toggle.

    // ---- GTK main loop: handle D-Bus commands on the main thread ----
    let clock_labels: Vec<gtk::Label> = tackmenus.iter().map(|tm| tm.clock.clone()).collect();
    let state_cmd = state.clone();
    let dock_cmd = dock.clone();
    let launchpad_cmd = launchpad.clone();
    gtk::glib::MainContext::default().spawn_local(async move {
        while let Ok(cmd) = cmd_rx.recv().await {
            match cmd {
                ShellCommand::ToggleLaunchpad => {
                    launchpad_cmd.borrow_mut().toggle();
                }
                ShellCommand::ToggleSpotlight => {
                    if state_cmd.borrow().spotlight_visible {
                        hide_spotlight(&spotlight_window, &state_cmd);
                    } else {
                        show_spotlight(&spotlight_window, &state_cmd);
                    }
                }
                ShellCommand::ReloadConfig => {
                    reload_config(
                        &state_cmd,
                        &mut wallpapers,
                        &mut tackmenus,
                        dock_cmd.clone(),
                        launchpad_cmd.clone(),
                    );
                }
                ShellCommand::RebuildUI => {
                    dock_cmd.borrow_mut().rebuild();
                    launchpad_cmd.borrow_mut().rebuild();
                }
                ShellCommand::AppMenuRegistered { window_id } => {
                    state_cmd
                        .borrow_mut()
                        .app_menus
                        .insert(window_id, String::new());
                }
                ShellCommand::AppMenuUnregistered { window_id } => {
                    state_cmd.borrow_mut().app_menus.remove(&window_id);
                }
            }
        }
    });

    // Live clock on every bar.
    gtk::glib::timeout_add_seconds_local(1, move || {
        for label in &clock_labels {
            update_clock(label);
        }
        gtk::glib::ControlFlow::Continue
    });

    // Drain "application stopped" notifications so dock running dots update.
    let dock_stopped = dock.clone();
    let state_stopped = state.clone();
    gtk::glib::timeout_add_seconds_local(1, move || {
        while let Ok(id) = stopped_rx.try_recv() {
            state_stopped.borrow_mut().running.remove(&id);
            dock_stopped.borrow_mut().note_stopped(&id);
        }
        gtk::glib::ControlFlow::Continue
    });
}

fn load_css() {
    let provider = gtk::CssProvider::new();
    let mut loaded = false;
    for path in ["assets/style.css", "/usr/share/tackintosh-shell/style.css"] {
        if std::path::Path::new(path).exists() {
            provider.load_from_path(path);
            loaded = true;
            break;
        }
    }
    if !loaded {
        // Minimal fallback so the shell is usable without the stylesheet.
        provider.load_from_string("window { background-color: transparent; }\n");
    }
    if let Some(display) = gtk::gdk::Display::default() {
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}

fn setup_app_actions(app: &gtk::Application, state: Rc<RefCell<ShellState>>) {
    let state_close = state.clone();
    let win_close = gtk::gio::ActionEntry::builder("win.close")
        .activate(move |_, _, _| {
            if let Some(surface) = &state_close.borrow().active_surface {
                surface.close();
            }
        })
        .build();

    let state_min = state.clone();
    let win_minimize = gtk::gio::ActionEntry::builder("win.minimize")
        .activate(move |_, _, _| {
            if let Some(surface) = &state_min.borrow().active_surface {
                surface.set_visible(false);
            }
        })
        .build();

    let state_fs = state;
    let win_fullscreen = gtk::gio::ActionEntry::builder("win.fullscreen")
        .activate(move |_, _, _| {
            if let Some(surface) = &state_fs.borrow().active_surface {
                surface.set_fullscreened(!surface.is_fullscreen());
            }
        })
        .build();

    let app_quit = gtk::gio::ActionEntry::builder("app.quit")
        .activate(|app: &gtk::Application, _, _| {
            app.quit();
        })
        .build();

    let edit_undo = gtk::gio::ActionEntry::builder("edit.undo")
        .activate(|_, _, _| {
            eprintln!("tackintosh-shell: global menu Edit > Undo");
        })
        .build();

    let edit_redo = gtk::gio::ActionEntry::builder("edit.redo")
        .activate(|_, _, _| {
            eprintln!("tackintosh-shell: global menu Edit > Redo");
        })
        .build();

    let help_contents = gtk::gio::ActionEntry::builder("help.contents")
        .activate(|_, _, _| {
            eprintln!("tackintosh-shell: global menu Help > Contents");
        })
        .build();

    app.add_action_entries([
        win_close,
        win_minimize,
        win_fullscreen,
        app_quit,
        edit_undo,
        edit_redo,
        help_contents,
    ]);
}

fn build_spotlight_window(
    _display: &gtk::gdk::Display,
    monitor: &gtk::gdk::Monitor,
    apps: &AppRegistry,
) -> (gtk::Window, gtk::Entry) {
    let window = gtk::Window::new();
    window.set_decorated(false);
    window.init_layer_shell();
    window.set_layer(gtk4_layer_shell::Layer::Overlay);
    window.set_anchor(gtk4_layer_shell::Edge::Top, true);
    window.set_anchor(gtk4_layer_shell::Edge::Bottom, true);
    window.set_anchor(gtk4_layer_shell::Edge::Left, true);
    window.set_anchor(gtk4_layer_shell::Edge::Right, true);
    window.set_keyboard_mode(gtk4_layer_shell::KeyboardMode::None);
    window.set_monitor(monitor);
    window.set_default_size(700, 180);

    let vbox = gtk::Box::new(gtk::Orientation::Vertical, 12);
    vbox.add_css_class("tackintosh-spotlight");
    vbox.set_halign(gtk::Align::Center);
    vbox.set_valign(gtk::Align::Center);
    vbox.set_margin_top(36);
    vbox.set_margin_bottom(36);
    vbox.set_margin_start(64);
    vbox.set_margin_end(64);

    let entry = gtk::Entry::new();
    entry.set_placeholder_text(Some("Search applications"));
    entry.add_css_class("spotlight-entry");
    entry.set_width_chars(48);

    let list = gtk::ListBox::new();
    list.set_hexpand(true);
    list.set_size_request(560, 300);
    list.set_selection_mode(gtk::SelectionMode::None);

    let apps_c = apps.clone();
    let list_c = list.clone();
    entry.connect_changed(move |e| {
        spotlight_filter(&list_c, e.text().to_string(), &apps_c);
    });

    let apps_a = apps.clone();
    let window_c = window.clone();
    list.connect_row_activated(move |_, row| {
        let desktop_id = row.tooltip_text().unwrap_or_default();
        if let Some(app) = apps_a.find(&desktop_id) {
            apps::launch_desktop_app(&app, None);
            eprintln!("tackintosh-shell: spotlight launched {}", app.desktop_id);
        }
        window_c.set_keyboard_mode(gtk4_layer_shell::KeyboardMode::None);
        window_c.set_visible(false);
    });

    let window_k = window.clone();
    let key_controller = gtk::EventControllerKey::new();
    key_controller.connect_key_pressed(move |_, keyval, _, _| {
        if keyval == gtk::gdk::Key::Escape {
            window_k.set_keyboard_mode(gtk4_layer_shell::KeyboardMode::None);
            window_k.set_visible(false);
            gtk::glib::Propagation::Stop
        } else {
            gtk::glib::Propagation::Proceed
        }
    });
    window.add_controller(key_controller);

    let window_c2 = window.clone();
    let gesture = gtk::GestureClick::new();
    gesture.connect_pressed(move |_, _, _, _| {
        window_c2.set_keyboard_mode(gtk4_layer_shell::KeyboardMode::None);
        window_c2.set_visible(false);
    });
    window.add_controller(gesture);

    window.set_child(Some(&vbox));
    vbox.append(&entry);
    vbox.append(&list);

    (window, entry)
}

fn spotlight_filter(list: &gtk::ListBox, text: String, apps: &AppRegistry) {
    let lower = text.to_lowercase();
    while let Some(child) = list.first_child() {
        child.unparent();
    }
    for app in apps.apps() {
        if app.name.to_lowercase().contains(&lower) {
            let row = gtk::ListBoxRow::new();
            row.set_tooltip_text(Some(&app.desktop_id));
            let label = gtk::Label::new(Some(&app.name));
            label.set_halign(gtk::Align::Start);
            label.set_margin_start(12);
            row.set_child(Some(&label));
            list.append(&row);
        }
    }
}

fn show_spotlight(window: &gtk::Window, state: &Rc<RefCell<ShellState>>) {
    window.set_keyboard_mode(gtk4_layer_shell::KeyboardMode::Exclusive);
    window.present();
    state.borrow_mut().spotlight_visible = true;
}

fn hide_spotlight(window: &gtk::Window, state: &Rc<RefCell<ShellState>>) {
    window.set_keyboard_mode(gtk4_layer_shell::KeyboardMode::None);
    window.set_visible(false);
    state.borrow_mut().spotlight_visible = false;
}

fn reload_config(
    state: &Rc<RefCell<ShellState>>,
    wallpapers: &mut Vec<Wallpaper>,
    tackmenus: &mut Vec<tackintosh_shell::tackmenu::TackMenu>,
    dock: Rc<RefCell<tackintosh_shell::dock::Dock>>,
    launchpad: Rc<RefCell<Launchpad>>,
) {
    let new_config = Config::load();
    let theme = new_config.theme;
    {
        let mut s = state.borrow_mut();
        s.config = new_config;
    }
    for tm in tackmenus.iter_mut() {
        tm.refresh_theme(theme);
    }
    for wp in wallpapers.iter_mut() {
        if let Some(path) = resolve_wallpaper(&state.borrow().config) {
            wp.picture.set_file(Some(&gtk::gio::File::for_path(path)));
        } else {
            wp.picture.set_file(None::<&gtk::gio::File>);
        }
    }
    dock.borrow_mut().rebuild();
    launchpad.borrow_mut().rebuild();
    eprintln!("tackintosh-shell: configuration reloaded");
}

fn update_clock(label: &gtk::Label) {
    let now = chrono::Local::now();
    label.set_label(&now.format("%a %b %d  %I:%M %p").to_string());
}

// ---------------------------------------------------------------------------
// org.tackintosh.Shell D-Bus server (lives on the background Tokio thread).

#[derive(Debug)]
struct ShellServer {
    cmd_tx: async_channel::Sender<ShellCommand>,
}

#[zbus::interface(name = "org.tackintosh.Shell")]
impl ShellServer {
    async fn toggle_launchpad(&self) -> zbus::fdo::Result<()> {
        let _ = self.cmd_tx.try_send(ShellCommand::ToggleLaunchpad);
        Ok(())
    }

    async fn toggle_spotlight(&self) -> zbus::fdo::Result<()> {
        let _ = self.cmd_tx.try_send(ShellCommand::ToggleSpotlight);
        Ok(())
    }

    async fn reload_config(&self) -> zbus::fdo::Result<()> {
        let _ = self.cmd_tx.try_send(ShellCommand::ReloadConfig);
        Ok(())
    }
}

async fn zbus_main(cmd_tx: async_channel::Sender<ShellCommand>) -> zbus::Result<()> {
    let connection = zbus::Connection::session().await?;
    let server = ShellServer {
        cmd_tx: cmd_tx.clone(),
    };
    let path = zbus::zvariant::ObjectPath::try_from("/org/tackintosh/Shell")?;
    connection.object_server().at(path, server).await?;
    connection.request_name("org.tackintosh.Shell").await?;

    // Listen for com.canonical.AppMenu.Registrar signals so the global menu
    // can track which applications publish dbusmenu trees.
    let conn_clone = connection.clone();
    tokio::task::spawn(async move {
        let _ = registrar_listener(conn_clone, cmd_tx).await;
    });

    std::future::pending::<()>().await;
    Ok(())
}

async fn registrar_listener(
    connection: zbus::Connection,
    cmd_tx: async_channel::Sender<ShellCommand>,
) -> zbus::Result<()> {
    use zbus::message::Type;

    let rule = zbus::MatchRule::builder()
        .msg_type(Type::Signal)
        .interface("com.canonical.AppMenu.Registrar")?
        .build();
    let mut stream = zbus::MessageStream::for_match_rule(rule, &connection, Some(16)).await?;

    while let Some(msg) = stream.next().await {
        let Ok(msg) = msg else { continue };
        if msg.message_type() != Type::Signal {
            continue;
        }
        let header = msg.header();
        let member = header.member().map(|s| s.as_str()).unwrap_or("");
        match member {
            "RegisterWindow" => {
                match msg.body().deserialize::<(u32, zbus::zvariant::ObjectPath)>() {
                    Ok((window_id, _path)) => {
                        eprintln!(
                            "tackintosh-shell: global menu registered for window {window_id}"
                        );
                        let _ = cmd_tx
                            .send(ShellCommand::AppMenuRegistered { window_id })
                            .await;
                    }
                    Err(err) => {
                        eprintln!("tackintosh-shell: failed to read RegisterWindow: {err}");
                    }
                }
            }
            "UnregisterWindow" => {
                match msg.body().deserialize::<(u32, zbus::zvariant::ObjectPath)>() {
                    Ok((window_id, _path)) => {
                        let _ = cmd_tx
                            .send(ShellCommand::AppMenuUnregistered { window_id })
                            .await;
                    }
                    Err(err) => {
                        eprintln!("tackintosh-shell: failed to read UnregisterWindow: {err}");
                    }
                }
            }
            _ => {}
        }
    }
    Ok(())
}
