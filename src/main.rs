//! tackintosh-shell entrypoint: GTK4 + Tokio, CSS loader, the
//! `org.tackintosh.Shell` D-Bus server and all layer-shell surfaces.

use async_channel;
use gtk4 as gtk;
use gtk4::gio::prelude::*;
use gtk4::prelude::*;
use gtk4_layer_shell::LayerShell;
use std::cell::RefCell;
use std::rc::Rc;

use tackintosh_shell::appmenu::{AppMenuRegistrar, AppMenuRegistration, AppMenuRequest};
use tackintosh_shell::apps::AppRegistry;
use tackintosh_shell::{
    config::{apply_liquid_glass_css, resolve_wallpaper, Config},
    dock::build_dock,
    launchpad::Launchpad,
    notifications::{NotificationServer, NotificationSignal, Notifications},
    spotlight::Spotlight,
    state::{OverlayKind, ShellCommand, ShellState},
    tackmenu::build_tackmenu_bar,
    wallpaper::{build_wallpaper_window, Wallpaper},
    window_tracker,
};

fn main() {
    // GTK 4.24 binds ext_background_effect_manager_v1 natively and drives
    // blur regions from CSS `backdrop-filter` on the glass nodes.
    let app = gtk::Application::new(Some("org.tackintosh.Shell"), gtk::gio::ApplicationFlags::NON_UNIQUE);
    app.connect_activate(activate);
    app.run();
}

fn activate(app: &gtk::Application) {
    let _hold = app.hold();
    std::mem::forget(_hold);
    configure_gtk_settings();
    load_css();

    let config = Config::load();
    apply_liquid_glass_css(&config);
    let apps = AppRegistry::load();
    let display = gtk::gdk::Display::default()
        .expect("tackintosh-shell: no gdk display available");
    eprintln!(
        "tackintosh-shell: display={} layer_shell_supported={}",
        display.name(),
        gtk4_layer_shell::is_supported()
    );
    let monitors = display.monitors();
    let primary = monitors
        .item(0)
        .and_downcast::<gtk::gdk::Monitor>()
        .expect("tackintosh-shell: no monitors found");

    let (cmd_tx, cmd_rx) = async_channel::bounded::<ShellCommand>(64);
    let (menu_req_tx, menu_req_rx) = async_channel::bounded::<AppMenuRequest>(32);
    let (notif_close_tx, notif_close_rx) = async_channel::bounded::<u32>(32);
    let (notif_signal_tx, notif_signal_rx) =
        async_channel::unbounded::<NotificationSignal>();
    let (stopped_tx, stopped_rx) = std::sync::mpsc::channel::<String>();

    let state = Rc::new(RefCell::new(ShellState::new(config, apps, stopped_tx)));
    state.borrow_mut().menu_request_tx = Some(menu_req_tx);

    // Seed the /proc fallback running set before building the dock so dots
    // appear immediately even if the KWin bridge script isn't loaded yet.
    let initial_proc_running = {
        let s = state.borrow();
        window_tracker::scan_running_apps(&s.apps)
    };
    state.borrow_mut().proc_running = initial_proc_running;

    // Global menu fallback actions (File / Edit / View / Window / Help).
    setup_app_actions(app, state.clone());

    // Background thread: Tokio + the `org.tackintosh.Shell` D-Bus server,
    // `com.canonical.AppMenu.Registrar`, and the DBusMenu request worker.
    let zbus_tx = cmd_tx.clone();
    std::thread::spawn(move || {
        let rt = tokio::runtime::Runtime::new().expect("tackintosh-shell: tokio runtime");
        if let Err(err) = rt.block_on(zbus_main(
            zbus_tx,
            menu_req_rx,
            notif_close_tx,
            notif_signal_rx,
        )) {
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
        // Ignore panel exclusive zones on the wallpaper layer: maximized
        // windows still stop below the reserved menu bar, but the wallpaper
        // keeps covering the full screen behind the translucent bar instead
        // of leaving a black strip there.
        wp.window.set_exclusive_zone(-1);
        wallpapers.push(wp);
    }

    let notifications = Rc::new(RefCell::new(Notifications::new(
        &display,
        &primary,
        &state.borrow().config,
        notif_signal_tx,
    )));

    let mut tackmenus: Vec<tackintosh_shell::tackmenu::TackMenu> = Vec::new();
    for i in 0..monitors.n_items() {
        let monitor = monitors
            .item(i)
            .and_downcast::<gtk::gdk::Monitor>()
            .expect("tackintosh-shell: missing monitor");
        let tm = build_tackmenu_bar(
            app,
            &display,
            &monitor,
            state.clone(),
            &cmd_tx,
            notifications.clone(),
        );
        tackmenus.push(tm);
    }

    let launchpad = Rc::new(RefCell::new(Launchpad::new(
        &display,
        &primary,
        state.clone(),
        state.borrow().apps.clone(),
        cmd_tx.clone(),
    )));

    let dock = Rc::new(RefCell::new(build_dock(
        &display,
        &primary,
        state.clone(),
        state.borrow().apps.clone(),
        cmd_tx.clone(),
        launchpad.clone(),
    )));

    let spotlight = Rc::new(RefCell::new(Spotlight::new(
        &display,
        &primary,
        state.clone(),
        state.borrow().apps.clone(),
    )));

    // 1:1 pinch-to-open on the primary wallpaper (empty desktop area).
    if let Some(wp) = wallpapers.first() {
        Launchpad::attach_open_pinch(&launchpad, &wp.window);
    }

    // ---- Present: every surface already had init_layer_shell() called ----
    for wp in &wallpapers {
        wp.window.present();
    }
    for tm in &tackmenus {
        tm.window.present();
    }
    // The dock decides visibility from window occlusion (smart hide); present
    // it here so an empty desktop starts with the dock visible.
    dock.borrow().window.present();


    // Launchpad and Spotlight start hidden; they are presented on toggle.


    // ---- GTK main loop: handle D-Bus commands on the main thread ----
    let notifications_close = notifications.clone();
    gtk::glib::MainContext::default().spawn_local(async move {
        while let Ok(id) = notif_close_rx.recv().await {
            notifications_close.borrow().close_notification(id);
        }
    });
    let clock_labels: Vec<gtk::Label> = tackmenus.iter().map(|tm| tm.clock.clone()).collect();
    let state_cmd = state.clone();
    let dock_cmd = dock.clone();
    let launchpad_cmd = launchpad.clone();
    let spotlight_cmd = spotlight.clone();
    let notifications_cmd = notifications.clone();
    gtk::glib::MainContext::default().spawn_local(async move {
        while let Ok(cmd) = cmd_rx.recv().await {
            match cmd {
                ShellCommand::ToggleLaunchpad => {
                    let visible = launchpad_cmd.borrow().is_visible();
                    if visible {
                        launchpad_cmd.borrow_mut().hide();
                    } else {
                        close_other_overlays(
                            OverlayKind::Launchpad,
                            &spotlight_cmd,
                            &launchpad_cmd,
                            &notifications_cmd,
                            &tackmenus,
                        );
                        launchpad_cmd.borrow_mut().show();
                    }
                }
                ShellCommand::ToggleSpotlight => {
                    let visible = spotlight_cmd.borrow().is_visible();
                    if visible {
                        spotlight_cmd.borrow_mut().hide();
                    } else {
                        close_other_overlays(
                            OverlayKind::Spotlight,
                            &spotlight_cmd,
                            &launchpad_cmd,
                            &notifications_cmd,
                            &tackmenus,
                        );
                        spotlight_cmd.borrow_mut().show();
                    }
                }
                ShellCommand::OverlayOpened(kind) => {
                    close_other_overlays(
                        kind,
                        &spotlight_cmd,
                        &launchpad_cmd,
                        &notifications_cmd,
                        &tackmenus,
                    );
                }
                ShellCommand::ReloadConfig => {
                    reload_config(
                        &state_cmd,
                        &mut wallpapers,
                        &mut tackmenus,
                        dock_cmd.clone(),
                        launchpad_cmd.clone(),
                        spotlight_cmd.clone(),
                        notifications_cmd.clone(),
                    );
                }
                ShellCommand::RebuildUI => {
                    dock_cmd.borrow_mut().rebuild();
                    launchpad_cmd.borrow_mut().rebuild();
                }
                ShellCommand::AppMenuRegistered {
                    window_id,
                    service_name,
                    menu_path,
                } => {
                    let request = {
                        let mut s = state_cmd.borrow_mut();
                        s.app_menus.insert(
                            window_id,
                            AppMenuRegistration {
                                service_name: service_name.clone(),
                                menu_path: menu_path.clone(),
                            },
                        );
                        if s.active_window.as_ref().map(|a| a.window_id) == Some(window_id) {
                            s.menu_entries.clear();
                            s.menu_window_id = None;
                            Some(AppMenuRequest::FetchLayout {
                                window_id,
                                service_name,
                                menu_path,
                            })
                        } else {
                            None
                        }
                    };
                    if let Some(req) = request {
                        let tx = state_cmd.borrow().menu_request_tx.clone();
                        if let Some(tx) = tx {
                            let _ = tx.try_send(req);
                        }
                    }
                    refresh_tackmenu_menus(&mut tackmenus, &state_cmd);
                }
                ShellCommand::AppMenuUnregistered { window_id } => {
                    let affected = {
                        let mut s = state_cmd.borrow_mut();
                        s.app_menus.remove(&window_id);
                        if s.menu_window_id == Some(window_id)
                            || s.active_window.as_ref().map(|a| a.window_id) == Some(window_id)
                        {
                            s.menu_entries.clear();
                            s.menu_window_id = None;
                            true
                        } else {
                            false
                        }
                    };
                    if affected {
                        refresh_tackmenu_menus(&mut tackmenus, &state_cmd);
                    }
                }
                ShellCommand::AppMenuLayout { window_id, entries } => {
                    let applied = {
                        let mut s = state_cmd.borrow_mut();
                        let active_id = s.active_window.as_ref().map(|a| a.window_id);
                        if active_id == Some(window_id) && s.app_menus.contains_key(&window_id) {
                            s.menu_entries = entries;
                            s.menu_window_id = Some(window_id);
                            true
                        } else {
                            false
                        }
                    };
                    if applied {
                        refresh_tackmenu_menus(&mut tackmenus, &state_cmd);
                    }
                }
                ShellCommand::ActiveWindowChanged {
                    app_id,
                    title,
                    window_id,
                } => {
                    let request = {
                        let mut s = state_cmd.borrow_mut();
                        window_tracker::set_active_window(&mut s, app_id, title, window_id);
                        s.menu_entries.clear();
                        s.menu_window_id = None;
                        if let Some(active) = s.active_window.as_ref() {
                            s.app_menus.get(&active.window_id).map(|reg| {
                                AppMenuRequest::FetchLayout {
                                    window_id: active.window_id,
                                    service_name: reg.service_name.clone(),
                                    menu_path: reg.menu_path.clone(),
                                }
                            })
                        } else {
                            None
                        }
                    };
                    if let Some(req) = request {
                        let tx = state_cmd.borrow().menu_request_tx.clone();
                        if let Some(tx) = tx {
                            let _ = tx.try_send(req);
                        }
                    }
                    let name = {
                        let s = state_cmd.borrow();
                        window_tracker::active_app_display_name(&s)
                    };
                    for tm in tackmenus.iter() {
                        tm.set_app_name(&name);
                    }
                    refresh_tackmenu_menus(&mut tackmenus, &state_cmd);
                    let has_active = state_cmd.borrow().active_window.is_some();
                    dock_cmd.borrow().set_active_window_present(has_active);
                }
                ShellCommand::DockOcclusionChanged { occluded } => {
                    dock_cmd.borrow().set_occlusion(occluded);
                }
                ShellCommand::RunningAppsChanged { app_ids } => {
                    let changed = {
                        let mut s = state_cmd.borrow_mut();
                        window_tracker::update_bridge_running(&mut s, &app_ids)
                    };
                    if changed {
                        dock_cmd.borrow().refresh_running();
                    }
                }
                ShellCommand::Notification { .. } => {
                    notifications_cmd.borrow().on_notification(&cmd);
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

    // Periodic /proc fallback scan so running dots work without the KWin bridge.
    let state_proc = state.clone();
    let dock_proc = dock.clone();
    gtk::glib::timeout_add_seconds_local(3, move || {
        let running = {
            let s = state_proc.borrow();
            window_tracker::scan_running_apps(&s.apps)
        };
        let changed = {
            let mut s = state_proc.borrow_mut();
            window_tracker::update_proc_running(&mut s, running)
        };
        if changed {
            dock_proc.borrow().refresh_running();
        }
        gtk::glib::ControlFlow::Continue
    });
}

fn refresh_tackmenu_menus(
    tackmenus: &mut [tackintosh_shell::tackmenu::TackMenu],
    state: &Rc<RefCell<ShellState>>,
) {
    for tm in tackmenus.iter_mut() {
        tm.refresh_global_menu(state);
    }
}

fn configure_gtk_settings() {
    let Some(settings) = gtk::Settings::default() else { return; };
    // Prefer a colorful macOS-like icon theme when present; fall back gracefully.
    let icon_candidates = [
        "MacTahoe-dark",
        "MacTahoe",
        "WhiteSur-dark",
        "WhiteSur",
        "McMojave-circle-dark",
        "Papirus-Dark",
        "Papirus",
        "Adwaita",
    ];
    let mut chosen: Option<&str> = None;
    let search_dirs = [
        dirs::home_dir().unwrap_or_default().join(".local/share/icons"),
        dirs::home_dir().unwrap_or_default().join(".icons"),
        std::path::PathBuf::from("/usr/share/icons"),
        std::path::PathBuf::from("/usr/local/share/icons"),
    ];
    for name in icon_candidates {
        if search_dirs.iter().any(|d| d.join(name).is_dir()) {
            chosen = Some(name);
            break;
        }
    }
    if let Some(name) = chosen {
        settings.set_gtk_icon_theme_name(Some(name));
        eprintln!("tackintosh-shell: icon theme = {name}");
    }
    // Dark shell styling, Inter font per spec.
    settings.set_gtk_application_prefer_dark_theme(true);
    settings.set_gtk_font_name(Some("Inter 13"));
    // Expose our bundled asset icon dir when running from source.
    if let Some(display) = gtk::gdk::Display::default() {
        let theme = gtk::IconTheme::for_display(&display);
        let cwd_icons = std::env::current_dir().unwrap_or_default().join("assets/icons");
        if cwd_icons.is_dir() {
            theme.add_search_path(cwd_icons.to_string_lossy().as_ref());
        }
    }
}

fn load_css() {
    let provider = gtk::CssProvider::new();
    let mut loaded = false;
    // Prefer the source asset next to the executable/cwd during development,
    // but also load the installed system stylesheet.
    let mut candidates: Vec<std::path::PathBuf> = vec![
        std::path::PathBuf::from("assets/style.css"),
        std::path::PathBuf::from("/usr/share/tackintosh-shell/style.css"),
    ];
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("../share/tackintosh-shell/style.css"));
            candidates.push(dir.join("../../assets/style.css"));
        }
    }
    for path in candidates {
        if path.is_file() {
            provider.load_from_path(path.to_string_lossy().as_ref());
            loaded = true;
            eprintln!("tackintosh-shell: loaded css {}", path.display());
            break;
        }
    }
    if !loaded {
        provider.load_from_string("window { background-color: transparent; }\n");
    }
    if let Some(display) = gtk::gdk::Display::default() {
        // Load above the user GTK theme (~/.config/gtk-4.0/gtk.css is
        // installed at STYLE_PROVIDER_PRIORITY_USER = 800 and otherwise
        // overrides our shell styling with opaque window/button defaults).
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_USER + 100,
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

/// Dismiss every shell overlay except the kind about to be shown, so
/// Spotlight, Launchpad, Control Center, Notification Center and menu bar
/// popovers never stack on top of each other.
fn close_other_overlays(
    kind: OverlayKind,
    spotlight: &Rc<RefCell<Spotlight>>,
    launchpad: &Rc<RefCell<Launchpad>>,
    notifications: &Rc<RefCell<Notifications>>,
    tackmenus: &[tackintosh_shell::tackmenu::TackMenu],
) {
    if kind != OverlayKind::Spotlight && spotlight.borrow().is_visible() {
        spotlight.borrow_mut().hide();
    }
    if kind != OverlayKind::Launchpad && launchpad.borrow().is_visible() {
        launchpad.borrow_mut().hide_immediate();
    }
    if kind != OverlayKind::Notifications && notifications.borrow().is_visible() {
        notifications.borrow_mut().hide_drawer();
    }
    for tm in tackmenus {
        tm.dismiss_overlays_for(kind);
    }
}

fn reload_config(
    state: &Rc<RefCell<ShellState>>,
    wallpapers: &mut Vec<Wallpaper>,
    tackmenus: &mut Vec<tackintosh_shell::tackmenu::TackMenu>,
    dock: Rc<RefCell<tackintosh_shell::dock::Dock>>,
    launchpad: Rc<RefCell<Launchpad>>,
    spotlight: Rc<RefCell<Spotlight>>,
    notifications: Rc<RefCell<Notifications>>,
) {
    let new_config = Config::load();
    apply_liquid_glass_css(&new_config);
    let theme = new_config.theme;
    {
        let mut s = state.borrow_mut();
        s.config = new_config.clone();
    }
    for tm in tackmenus.iter_mut() {
        tm.refresh_theme(theme);
        tm.apply_glass(&new_config);
    }
    for wp in wallpapers.iter_mut() {
        // Keep the built-in pin wallpaper when no custom wallpaper is set;
        // clearing the picture here would drop the default and expose the
        // flat fallback gradient on every ReloadConfig.
        let target = resolve_wallpaper(&state.borrow().config)
            .or_else(default_wallpaper_path);
        if let Some(path) = target {
            wp.picture.set_file(Some(&gtk::gio::File::for_path(path)));
        } else {
            wp.picture.set_file(None::<&gtk::gio::File>);
        }
    }
    dock.borrow_mut().rebuild();
    launchpad.borrow_mut().rebuild();
    spotlight.borrow().apply_glass(&new_config);
    notifications.borrow().apply_glass(&new_config);
    eprintln!("tackintosh-shell: configuration reloaded");
}

/// Locate the bundled default pin wallpaper for dev runs and installed builds.
fn default_wallpaper_path() -> Option<std::path::PathBuf> {
    let mut candidates: Vec<std::path::PathBuf> = vec![
        std::path::PathBuf::from("assets/wallpapers/tackintosh.jpg"),
        std::path::PathBuf::from("/usr/share/tackintosh-shell/wallpapers/tackintosh.jpg"),
    ];
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("../share/tackintosh-shell/wallpapers/tackintosh.jpg"));
            candidates.push(dir.join("../../assets/wallpapers/tackintosh.jpg"));
        }
    }
    candidates.into_iter().find(|path| path.is_file())
}

fn update_clock(label: &gtk::Label) {
    let now = chrono::Local::now();
    // macOS-style clock: "Sat Dec 26 3:09 AM" (single-digit 12h hour).
    let hour = now.format("%I").to_string();
    let hour = hour.trim_start_matches('0');
    let hour = if hour.is_empty() { "12" } else { hour };
    label.set_label(&format!(
        "{} {} {} {}:{} {}",
        now.format("%a"),
        now.format("%b"),
        now.format("%-d"),
        hour,
        now.format("%M"),
        now.format("%p")
    ));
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

    async fn rebuild_ui(&self) -> zbus::fdo::Result<()> {
        let _ = self.cmd_tx.try_send(ShellCommand::RebuildUI);
        Ok(())
    }

    /// Push the currently focused window from the KWin window bridge script.
    async fn notify_active_window(
        &self,
        app_id: String,
        title: String,
        window_id: u32,
    ) -> zbus::fdo::Result<()> {
        let _ = self
            .cmd_tx
            .send(ShellCommand::ActiveWindowChanged {
                app_id,
                title,
                window_id,
            })
            .await;
        Ok(())
    }

    /// String-typed dock occlusion notification from the KWin bridge: `"1"`
    /// when any visible application window overlaps the bottom dock zone.
    async fn notify_dock_occlusion_joined(&self, occluded: String) -> zbus::fdo::Result<()> {
        let occluded = matches!(
            occluded.trim().to_ascii_lowercase().as_str(),
            "1" | "true" | "yes"
        );
        let _ = self
            .cmd_tx
            .send(ShellCommand::DockOcclusionChanged { occluded })
            .await;
        Ok(())
    }

    /// String-typed variant of `NotifyActiveWindow` used by KWin `callDBus`
    /// (JS numbers serialize as `i`/`d`, not `u`).
    async fn notify_active_window_joined(
        &self,
        app_id: String,
        title: String,
        window_id: String,
    ) -> zbus::fdo::Result<()> {
        let window_id = window_id.trim().parse::<u32>().unwrap_or(0);
        let _ = self
            .cmd_tx
            .send(ShellCommand::ActiveWindowChanged {
                app_id,
                title,
                window_id,
            })
            .await;
        Ok(())
    }

    /// Push the list of running applications from the KWin window bridge.
    async fn notify_running_apps(&self, app_ids: Vec<String>) -> zbus::fdo::Result<()> {
        let _ = self
            .cmd_tx
            .send(ShellCommand::RunningAppsChanged { app_ids })
            .await;
        Ok(())
    }

    /// Delimited variant of `NotifyRunningApps` (used by KWin `callDBus`,
    /// which serializes JS arrays as `av` rather than `as`).
    async fn notify_running_apps_joined(&self, app_ids: String) -> zbus::fdo::Result<()> {
        let app_ids = window_tracker::parse_app_id_list(&app_ids);
        let _ = self
            .cmd_tx
            .send(ShellCommand::RunningAppsChanged { app_ids })
            .await;
        Ok(())
    }
}

async fn zbus_main(
    cmd_tx: async_channel::Sender<ShellCommand>,
    menu_req_rx: async_channel::Receiver<AppMenuRequest>,
    notif_close_tx: async_channel::Sender<u32>,
    notif_signal_rx: async_channel::Receiver<NotificationSignal>,
) -> zbus::Result<()> {
    let connection = zbus::Connection::session().await?;
    let server = ShellServer {
        cmd_tx: cmd_tx.clone(),
    };
    let path = zbus::zvariant::ObjectPath::try_from("/org/tackintosh/Shell")?;
    connection.object_server().at(path, server).await?;
    // Register the D-Bus name. If it's already taken (e.g. a previous
    // instance didn't exit cleanly), log a warning and continue — the shell
    // still runs, external D-Bus commands just won't reach it until the old
    // instance goes away.
    if let Err(err) = connection.request_name("org.tackintosh.Shell").await {
        eprintln!(
            "tackintosh-shell: warning: could not request D-Bus name 'org.tackintosh.Shell': {err}"
        );
    }

    // Register org.freedesktop.Notifications on the same connection.
    let notif_server = NotificationServer {
        cmd_tx: cmd_tx.clone(),
        close_tx: notif_close_tx,
    };
    let notif_path =
        zbus::zvariant::ObjectPath::try_from("/org/freedesktop/Notifications")?;
    connection.object_server().at(notif_path, notif_server).await?;
    if let Err(err) = connection.request_name("org.freedesktop.Notifications").await {
        eprintln!(
            "tackintosh-shell: warning: could not request D-Bus name 'org.freedesktop.Notifications': {err}"
        );
    }

    // Forward notification UI dismissals / action clicks back to clients as
    // standard org.freedesktop.Notifications signals.
    let signal_conn = connection.clone();
    tokio::task::spawn(async move {
        while let Ok(signal) = notif_signal_rx.recv().await {
            let result = match signal {
                NotificationSignal::Action { id, action } => {
                    signal_conn
                        .emit_signal(
                            None::<&str>,
                            "/org/freedesktop/Notifications",
                            "org.freedesktop.Notifications",
                            "ActionInvoked",
                            &(id, action.as_str()),
                        )
                        .await
                }
                NotificationSignal::Closed { id, reason } => {
                    signal_conn
                        .emit_signal(
                            None::<&str>,
                            "/org/freedesktop/Notifications",
                            "org.freedesktop.Notifications",
                            "NotificationClosed",
                            &(id, reason),
                        )
                        .await
                }
            };
            if let Err(err) = result {
                eprintln!("tackintosh-shell: notification signal failed: {err}");
            }
        }
    });

    // Register com.canonical.AppMenu.Registrar so apps exporting a DBusMenu
    // can register their window/menu object with us.
    let (registrar, _registry) = AppMenuRegistrar::new(cmd_tx.clone());
    let registrar_path =
        zbus::zvariant::ObjectPath::try_from("/com/canonical/AppMenu/Registrar")?;
    connection.object_server().at(registrar_path, registrar).await?;
    if let Err(err) = connection
        .request_name("com.canonical.AppMenu.Registrar")
        .await
    {
        eprintln!(
            "tackintosh-shell: warning: could not request D-Bus name 'com.canonical.AppMenu.Registrar': {err}"
        );
    }

    // DBusMenu worker: fetch layouts and send click events off the GTK thread.
    let conn_menu = connection.clone();
    let cmd_menu = cmd_tx;
    tokio::task::spawn(async move {
        while let Ok(req) = menu_req_rx.recv().await {
            match req {
                AppMenuRequest::FetchLayout {
                    window_id,
                    service_name,
                    menu_path,
                } => {
                    match tackintosh_shell::appmenu::fetch_layout(
                        &conn_menu,
                        &service_name,
                        &menu_path,
                    )
                    .await
                    {
                        Ok(entries) => {
                            let _ = cmd_menu
                                .send(ShellCommand::AppMenuLayout { window_id, entries })
                                .await;
                        }
                        Err(err) => {
                            eprintln!(
                                "tackintosh-shell: DBusMenu GetLayout failed for window {window_id}: {err}"
                            );
                        }
                    }
                }
                AppMenuRequest::Click {
                    service_name,
                    menu_path,
                    item_id,
                } => {
                    if let Err(err) = tackintosh_shell::appmenu::send_click_event(
                        &conn_menu,
                        &service_name,
                        &menu_path,
                        item_id,
                    )
                    .await
                    {
                        eprintln!(
                            "tackintosh-shell: DBusMenu Event failed for item {item_id}: {err}"
                        );
                    }
                }
            }
        }
    });

    std::future::pending::<()>().await;
    Ok(())
}
