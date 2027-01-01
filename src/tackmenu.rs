//! TackMenu: the 36px `Layer::Top` global menu bar.

use crate::appmenu::{AppMenuRequest, MenuEntry};
use crate::apps;
use crate::config::{
    apply_glass_classes, bar_text_is_light, wallpaper_top_luma, Config, ThemeMode,
    GLASS_MODE_REDUCED,
};
use crate::control_center::ControlCenter;
use crate::notifications::Notifications;
use crate::state::ShellCommand;
use crate::state::ShellState;
use gtk4::prelude::*;
use gtk4 as gtk;
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::cell::RefCell;
use std::rc::Rc;

pub struct TackMenu {
    pub window: gtk::Window,
    pub bar: gtk::Box,
    pub app_name: gtk::Label,
    pub clock: gtk::Label,
    pub battery: gtk::Button,
    pub wifi: gtk::Button,
    pub volume: gtk::Button,
    pub control_center: Rc<RefCell<ControlCenter>>,
    app: gtk::Application,
    glass_widgets: Vec<gtk::Widget>,
    menu_glass_widgets: Vec<gtk::Widget>,
    menu_box: gtk::Box,
    menu_popovers: Vec<gtk::Popover>,
    system_popover: gtk::Popover,
    menu_signature: Option<String>,
    pub popovers: Vec<gtk::Popover>,
    cmd_tx: async_channel::Sender<ShellCommand>,
}

pub fn build_tackmenu_bar(
    app: &gtk::Application,
    _display: &gtk::gdk::Display,
    monitor: &gtk::gdk::Monitor,
    state: Rc<RefCell<ShellState>>,
    cmd_tx: &async_channel::Sender<ShellCommand>,
    notifications: Rc<RefCell<Notifications>>,
) -> TackMenu {
    let window = gtk::Window::new();
    window.set_decorated(false);
    window.init_layer_shell();
    window.set_layer(Layer::Top);
    window.set_anchor(Edge::Top, true);
    window.set_anchor(Edge::Left, true);
    window.set_anchor(Edge::Right, true);
    window.set_margin(Edge::Top, 0);
    // Reserve the menu bar height so maximized windows and their window
    // buttons/titlebar start below the bar instead of overlapping it.
    window.set_exclusive_zone(36);
    window.set_keyboard_mode(KeyboardMode::None);
    window.set_monitor(monitor);

    let config = state.borrow().config.clone();
    let bar = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    bar.add_css_class("tackmenu");
    if matches!(config.theme, ThemeMode::Light) {
        bar.add_css_class("light");
    }
    apply_glass_classes(&bar, &config);
    apply_bar_appearance(&bar, &config);
    bar.set_hexpand(true);
    bar.set_valign(gtk::Align::Center);
    bar.set_height_request(36);
    window.set_child(Some(&bar));

    let mut glass_widgets: Vec<gtk::Widget> = Vec::new();

    // Left: Tackintosh system menu.
    let system_button = gtk::Button::new();
    system_button.add_css_class("tackmenu-item");
    system_button.add_css_class("topbar-apple");
    system_button.add_css_class("tackmenu-icon-button");
    system_button.set_valign(gtk::Align::Center);
    system_button.set_halign(gtk::Align::Start);
    system_button.set_has_frame(false);
    let system_icon: gtk::Widget = match apps::bundled_icon_image("tackintosh-menu-sharp.svg", 20) {
        Some(img) => img.upcast(),
        None => {
            let img = gtk::Image::from_icon_name("emblem-system-symbolic");
            img.set_pixel_size(20);
            img.upcast()
        }
    };
    system_button.set_child(Some(&system_icon));
    system_button.set_tooltip_text(Some("Tackintosh"));
    let (system_popover, system_box) =
        system_popover(app, &system_button, &window, state.clone(), cmd_tx.clone());
    apply_glass_classes(&system_box, &config);
    glass_widgets.push(system_box.upcast());
    system_button.connect_clicked({
        let system_popover = system_popover.clone();
        let cmd_tx = cmd_tx.clone();
        move |_| {
            let _ = cmd_tx.try_send(ShellCommand::OverlayOpened(
                crate::state::OverlayKind::Menu,
            ));
            system_popover.popup();
        }
    });
    bar.append(&system_button);

    // Bold active app name (defaults to "Finder" when no window is focused).
    let app_name = gtk::Label::new(Some("Finder"));
    app_name.add_css_class("tackmenu-app-name");
    app_name.set_valign(gtk::Align::Center);
    bar.append(&app_name);

    // Global menu container: populated from the active window's DBusMenu when
    // available, otherwise with the static fallback menus.
    let menu_box = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    bar.append(&menu_box);

    let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    spacer.set_hexpand(true);
    bar.append(&spacer);

    // Right: compact macOS 27 menu bar extras. Wi-Fi lives directly in the
    // bar; brightness, sound, Bluetooth and displays are controlled from
    // Control Center instead of cluttering the bar with duplicate glyphs.
    let status = status_indicators(&bar, state.clone());
    bar.append(&status.wifi);
    let _ = &status.volume;
    let _ = &status.battery;

    // Control Center button (icon).
    let cc_button = gtk::Button::new();
    cc_button.add_css_class("tackmenu-item");
    cc_button.add_css_class("topbar-tray-btn");
    cc_button.add_css_class("tackmenu-icon-button");
    cc_button.set_valign(gtk::Align::Center);
    cc_button.set_has_frame(false);
    cc_button.set_tooltip_text(Some("Control Center"));
    let cc_icon = status_image("preferences-system-symbolic", "control-center.svg", 20);
    cc_button.set_child(Some(&cc_icon));
    bar.append(&cc_button);
    let cc = Rc::new(RefCell::new(ControlCenter::new(&cc_button, &config)));
    // macOS-style active pill behind the Control Center icon while open.
    let cc_btn_open = cc_button.clone();
    cc.borrow().popover.connect_show(move |_| {
        cc_btn_open.add_css_class("cc-open");
    });
    let cc_btn_closed = cc_button.clone();
    cc.borrow().popover.connect_hide(move |_| {
        cc_btn_closed.remove_css_class("cc-open");
    });
    let cc_closure = cc.clone();
    let cc_cmd_tx = cmd_tx.clone();
    cc_button.connect_clicked(move |_| {
        let opening = !cc_closure.borrow().is_visible();
        if opening {
            let _ = cc_cmd_tx.try_send(ShellCommand::OverlayOpened(
                crate::state::OverlayKind::ControlCenter,
            ));
        }
        cc_closure.borrow_mut().toggle();
    });

    // Spotlight search trigger (icon) — sits beside Control Center, like macOS.
    let spotlight_button = gtk::Button::new();
    spotlight_button.add_css_class("tackmenu-item");
    spotlight_button.add_css_class("topbar-tray-btn");
    spotlight_button.add_css_class("tackmenu-icon-button");
    spotlight_button.set_valign(gtk::Align::Center);
    spotlight_button.set_has_frame(false);
    spotlight_button.set_tooltip_text(Some("Spotlight Search"));
    let spotlight_icon = status_image("system-search-symbolic", "search.svg", 20);
    spotlight_button.set_child(Some(&spotlight_icon));
    let spotlight_cmd_tx = cmd_tx.clone();
    spotlight_button.connect_clicked(move |_| {
        let _ = spotlight_cmd_tx.try_send(ShellCommand::ToggleSpotlight);
    });
    bar.append(&spotlight_button);

    // Live clock.
    let clock = gtk::Label::new(None);
    clock.add_css_class("tackmenu-item");
    clock.add_css_class("topbar-clock");
    clock.set_valign(gtk::Align::Center);
    update_clock(&clock);

    // Click the clock to toggle the notification drawer.
    let clock_gesture = gtk::GestureClick::new();
    clock_gesture.set_propagation_phase(gtk::PropagationPhase::Bubble);
    let nc = notifications.clone();
    let nc_cmd_tx = cmd_tx.clone();
    clock_gesture.connect_pressed(move |_, _, _, _| {
        let opening = !nc.borrow().is_visible();
        if opening {
            let _ = nc_cmd_tx.try_send(ShellCommand::OverlayOpened(
                crate::state::OverlayKind::Notifications,
            ));
        }
        nc.borrow_mut().toggle_drawer();
    });
    clock.add_controller(clock_gesture);

    bar.append(&clock);

    let window_clone = window.clone();
    let state_show = state.clone();
    window.connect_show(move |_| {
        state_show.borrow_mut().active_surface = Some(window_clone.clone());
    });

    let mut tackmenu = TackMenu {
        window,
        bar,
        app_name,
        clock,
        battery: status.battery,
        wifi: status.wifi,
        volume: status.volume,
        control_center: cc,
        app: app.clone(),
        glass_widgets,
        menu_glass_widgets: Vec::new(),
        menu_box,
        menu_popovers: Vec::new(),
        system_popover,
        menu_signature: None,
        popovers: Vec::new(),
        cmd_tx: cmd_tx.clone(),
    };
    tackmenu.refresh_global_menu(&state);
    tackmenu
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

    /// Dismiss every overlay owned by this menu bar except the one about to
    /// open, so only a single shell overlay is ever visible at a time.
    pub fn dismiss_overlays_for(&self, kind: crate::state::OverlayKind) {
        if kind != crate::state::OverlayKind::ControlCenter {
            self.control_center.borrow_mut().hide();
        }
        if kind != crate::state::OverlayKind::Menu {
            self.system_popover.popdown();
            for popover in &self.menu_popovers {
                popover.popdown();
            }
        }
    }

    /// Re-apply glass mode, chromatic aberration, and theme classes.
    pub fn apply_glass(&self, config: &Config) {
        apply_glass_classes(&self.bar, config);
        apply_bar_appearance(&self.bar, config);
        for widget in &self.glass_widgets {
            apply_glass_classes(widget, config);
        }
        for widget in &self.menu_glass_widgets {
            apply_glass_classes(widget, config);
        }
        self.control_center.borrow().apply_glass(config);
    }

    pub fn set_app_name(&self, name: &str) {
        self.app_name.set_label(name);
    }

    /// Rebuild the global menu bar from the active window's DBusMenu layout,
    /// falling back to the static File/Edit/View/Window/Help menus.
    pub fn refresh_global_menu(&mut self, state: &Rc<RefCell<ShellState>>) {
        let config = state.borrow().config.clone();
        let live_data: Option<(String, String, Vec<MenuEntry>)> = {
            let s = state.borrow();
            let active_id = s.active_window.as_ref().map(|w| w.window_id);
            match (active_id, s.menu_window_id) {
                (Some(active_window_id), Some(menu_window_id))
                    if active_window_id == menu_window_id =>
                {
                    s.app_menus.get(&active_window_id).and_then(|reg| {
                        let entries: Vec<MenuEntry> = s
                            .menu_entries
                            .iter()
                            .filter(|entry| {
                                entry.visible
                                    && !entry.is_separator
                                    && !entry.label.trim().is_empty()
                            })
                            .cloned()
                            .collect();
                        if entries.is_empty() {
                            None
                        } else {
                            Some((
                                reg.service_name.clone(),
                                reg.menu_path.clone(),
                                entries,
                            ))
                        }
                    })
                }
                _ => None,
            }
        };

        let (has_active, active_signature) = {
            let s = state.borrow();
            match &s.active_window {
                Some(win) => (
                    true,
                    format!("{}:{}:{}", win.window_id, win.app_id, win.title),
                ),
                None => (false, String::new()),
            }
        };

        // macOS keeps the active app name and its menus visible even on the
        // desktop: when nothing is focused the system shows "Finder" with the
        // standard File/Edit/View/Go/Window/Help menus.
        if !has_active {
            self.app_name.set_label("Finder");
        }
        self.app_name.set_visible(true);
        self.menu_box.set_visible(true);

        let signature = match &live_data {
            Some((service, path, entries)) => {
                format!("live:{service}:{path}:{entries:?}")
            }
            None if has_active => format!("fallback:{active_signature}"),
            None => "fallback:finder".to_string(),
        };
        if self.menu_signature.as_deref() == Some(signature.as_str()) {
            return;
        }
        self.menu_signature = Some(signature);

        // Pop down and detach old global menu popovers before removing their
        // trigger buttons.
        for popover in self.menu_popovers.drain(..) {
            popover.popdown();
            popover.unparent();
        }
        while let Some(child) = self.menu_box.first_child() {
            self.menu_box.remove(&child);
        }
        self.menu_glass_widgets.clear();

        let menu_tx = state.borrow().menu_request_tx.clone();
        let mut new_popovers: Vec<gtk::Popover> = Vec::new();

        if let Some((service_name, menu_path, entries)) = live_data {
            for entry in entries {
                let item = gtk::Button::with_label(&entry.label);
                item.add_css_class("tackmenu-item");
                item.add_css_class("topbar-menu-item");
                item.set_valign(gtk::Align::Center);
                let (popover, popover_box) = live_menu_popover(
                    &item,
                    &entry,
                    service_name.clone(),
                    menu_path.clone(),
                    menu_tx.clone(),
                );
                apply_glass_classes(&popover_box, &config);
                self.menu_glass_widgets.push(popover_box.upcast());
                let popover_clone = popover.clone();
                let popover_cmd_tx = self.cmd_tx.clone();
                item.connect_clicked(move |_| {
                    let _ = popover_cmd_tx.try_send(ShellCommand::OverlayOpened(
                        crate::state::OverlayKind::Menu,
                    ));
                    popover_clone.popup();
                });
                self.menu_box.append(&item);
                new_popovers.push(popover);
            }
        } else {
            for label in ["File", "Edit", "View", "Go", "Window", "Help"] {
                let item = gtk::Button::with_label(label);
                item.add_css_class("tackmenu-item");
                item.add_css_class("topbar-menu-item");
                item.set_valign(gtk::Align::Center);
                let (popover, popover_box) =
                    global_menu_popover(&self.app, label, &item, state.clone());
                apply_glass_classes(&popover_box, &config);
                self.menu_glass_widgets.push(popover_box.upcast());
                let popover_clone = popover.clone();
                let popover_cmd_tx = self.cmd_tx.clone();
                item.connect_clicked(move |_| {
                    let _ = popover_cmd_tx.try_send(ShellCommand::OverlayOpened(
                        crate::state::OverlayKind::Menu,
                    ));
                    popover_clone.popup();
                });
                self.menu_box.append(&item);
                new_popovers.push(popover);
            }
        }

        self.menu_popovers = new_popovers;
        self.popovers = std::iter::once(self.system_popover.clone())
            .chain(self.menu_popovers.iter().cloned())
            .collect();
    }
}

/// Apply macOS 27 menu bar material classes: `bar-transparent` floats the
/// bar directly over the wallpaper, `bar-tinted` enables the optional glass
/// backing, and `bar-light` switches text/icons to dark for bright backdrops.
fn apply_bar_appearance(bar: &gtk::Box, config: &Config) {
    let luma = wallpaper_top_luma(config);
    // Reduced Transparency always paints a solid bar backing for readability;
    // otherwise the default is macOS 27's floating transparent menu bar.
    let tinted = config.menu_bar_background || config.glass_mode == GLASS_MODE_REDUCED;
    if tinted {
        bar.remove_css_class("bar-transparent");
        bar.add_css_class("bar-tinted");
    } else {
        bar.remove_css_class("bar-tinted");
        bar.add_css_class("bar-transparent");
    }
    if bar_text_is_light(config, luma) {
        bar.add_css_class("bar-light");
    } else {
        bar.remove_css_class("bar-light");
    }
}

fn popover_with_parent(parent: &impl IsA<gtk::Widget>) -> gtk::Popover {
    let popover = gtk::Popover::new();
    popover.set_parent(parent);
    popover.set_has_arrow(false);
    popover
}

/// macOS-style popover menu row: full-width clickable button whose label is
/// left-aligned with comfortable horizontal padding.
fn popover_menu_button(label: &str) -> gtk::Button {
    let row = gtk::Button::new();
    row.add_css_class("tackmenu-item");
    row.set_hexpand(true);
    row.set_halign(gtk::Align::Fill);
    let text = gtk::Label::new(Some(label));
    text.set_halign(gtk::Align::Start);
    text.set_xalign(0.0);
    text.set_hexpand(true);
    row.set_child(Some(&text));
    row
}

fn system_popover(
    app: &gtk::Application,
    anchor: &impl IsA<gtk::Widget>,
    parent_window: &gtk::Window,
    state: Rc<RefCell<ShellState>>,
    cmd_tx: async_channel::Sender<ShellCommand>,
) -> (gtk::Popover, gtk::Box) {
    let popover = popover_with_parent(anchor);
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
        let row = popover_menu_button(label);
        row.set_valign(gtk::Align::Center);

        let label = label.to_string();
        let app = app.clone();
        let state = state.clone();
        let cmd_tx = cmd_tx.clone();
        let parent_clone = parent_window.clone();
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
    (popover, box_)
}

fn live_menu_popover(
    anchor: &impl IsA<gtk::Widget>,
    entry: &MenuEntry,
    service_name: String,
    menu_path: String,
    menu_tx: Option<async_channel::Sender<AppMenuRequest>>,
) -> (gtk::Popover, gtk::Box) {
    let popover = popover_with_parent(anchor);
    popover.set_position(gtk::PositionType::Bottom);

    let box_ = gtk::Box::new(gtk::Orientation::Vertical, 0);
    box_.set_margin_top(6);
    box_.set_margin_bottom(6);
    box_.set_margin_start(6);
    box_.set_margin_end(6);
    box_.add_css_class("tackintosh-popover");

    for child in &entry.children {
        if !child.visible {
            continue;
        }
        if child.is_separator {
            let sep = gtk::Separator::new(gtk::Orientation::Horizontal);
            sep.set_margin_top(4);
            sep.set_margin_bottom(4);
            box_.append(&sep);
            continue;
        }
        let label = if child.children.is_empty() {
            child.label.clone()
        } else {
            format!("{} \u{25b8}", child.label)
        };
        let row = popover_menu_button(&label);
        row.set_sensitive(child.enabled);

        let item_id = child.id;
        let service = service_name.clone();
        let path = menu_path.clone();
        let tx = menu_tx.clone();
        let popover_clone = popover.clone();
        row.connect_clicked(move |_| {
            popover_clone.popdown();
            if let Some(tx) = &tx {
                let _ = tx.try_send(AppMenuRequest::Click {
                    service_name: service.clone(),
                    menu_path: path.clone(),
                    item_id,
                });
            }
        });
        box_.append(&row);
    }

    popover.set_child(Some(&box_));
    (popover, box_)
}

fn global_menu_popover(
    app: &gtk::Application,
    label: &str,
    anchor: &impl IsA<gtk::Widget>,
    state: Rc<RefCell<ShellState>>,
) -> (gtk::Popover, gtk::Box) {
    let popover = popover_with_parent(anchor);
    popover.set_position(gtk::PositionType::Bottom);

    let box_ = gtk::Box::new(gtk::Orientation::Vertical, 0);
    box_.set_margin_top(6);
    box_.set_margin_bottom(6);
    box_.set_margin_start(6);
    box_.set_margin_end(6);
    box_.add_css_class("tackintosh-popover");

    // Finder-style fallback menus. Every enabled action must be safe for the
    // shell itself: never close, minimize, fullscreen or quit the menu bar
    // surface (which is the shell's own layer-shell window).
    let items: &[(&str, &str)] = match label {
        "File" => &[
            ("New Finder Window", "open.home"),
            ("Open Desktop", "open.desktop"),
            ("Open Documents", "open.documents"),
            ("Open Downloads", "open.downloads"),
        ],
        "Edit" => &[("Undo", "edit.undo"), ("Redo", "edit.redo")],
        "View" => &[("Change Wallpaper…", "open.settings")],
        "Go" => &[
            ("Home", "open.home"),
            ("Desktop", "open.desktop"),
            ("Documents", "open.documents"),
            ("Downloads", "open.downloads"),
            ("Applications", "open.apps"),
            ("Computer", "open.computer"),
        ],
        "Window" => &[
            ("Finder", "open.home"),
            ("Bring All to Front", "noop"),
        ],
        "Help" => &[("About Tackintosh Shell", "help.about")],
        _ => &[],
    };

    for (title, action) in items {
        let row = popover_menu_button(title);

        let action = action.to_string();
        let app = app.clone();
        let state = state.clone();
        row.connect_clicked(move |_| {
            match action.as_str() {
                "open.home" => spawn_open_folder(dirs::home_dir()),
                "open.desktop" => {
                    spawn_open_folder(dirs::home_dir().map(|h| h.join("Desktop")))
                }
                "open.documents" => {
                    spawn_open_folder(dirs::home_dir().map(|h| h.join("Documents")))
                }
                "open.downloads" => {
                    spawn_open_folder(dirs::home_dir().map(|h| h.join("Downloads")))
                }
                "open.apps" => spawn_open_folder(Some(
                    std::path::PathBuf::from("/usr/share/applications"),
                )),
                "open.computer" => spawn_open_folder(Some(std::path::PathBuf::from("/"))),
                "open.settings" => spawn_system_settings(),
                "edit.undo" => eprintln!("tackintosh-shell: global menu Edit > Undo"),
                "edit.redo" => eprintln!("tackintosh-shell: global menu Edit > Redo"),
                "help.about" => {
                    if let Some(parent) = state.borrow().active_surface.clone() {
                        show_about_pc(&app, &parent);
                    }
                }
                _ => {}
            }
        });
        box_.append(&row);
    }

    popover.set_child(Some(&box_));
    (popover, box_)
}

fn status_indicators(
    bar: &gtk::Box,
    state: Rc<RefCell<ShellState>>,
) -> StatusLabels {
    let wifi = status_icon_button("network-wireless-symbolic", "wifi.svg", "Wi-Fi");
    let volume = status_icon_button("audio-volume-high-symbolic", "volume.svg", "Volume");
    let battery = status_icon_button("battery-good-symbolic", "battery.svg", "Battery");

    update_wifi_icon(&wifi);
    update_volume_icon(&volume);
    update_battery_icon(&battery);

    let wifi_c = wifi.clone();
    gtk::glib::timeout_add_seconds_local(5, move || {
        update_wifi_icon(&wifi_c);
        gtk::glib::ControlFlow::Continue
    });
    let volume_c = volume.clone();
    gtk::glib::timeout_add_seconds_local(5, move || {
        update_volume_icon(&volume_c);
        gtk::glib::ControlFlow::Continue
    });
    let battery_c = battery.clone();
    gtk::glib::timeout_add_seconds_local(5, move || {
        update_battery_icon(&battery_c);
        gtk::glib::ControlFlow::Continue
    });

    // Repaint theme + wallpaper-adaptive classes when the config changes.
    let bar_clone = bar.clone();
    let state_c = state.clone();
    gtk::glib::timeout_add_seconds_local(10, move || {
        let config = state_c.borrow().config.clone();
        let light = matches!(config.theme, ThemeMode::Light);
        let classes = bar_clone.css_classes();
        let has_light = classes.iter().any(|c| c == "light");
        if light && !has_light {
            bar_clone.add_css_class("light");
        } else if !light && has_light {
            bar_clone.remove_css_class("light");
        }
        apply_bar_appearance(&bar_clone, &config);
        gtk::glib::ControlFlow::Continue
    });

    StatusLabels { wifi, volume, battery }
}

pub struct StatusLabels {
    pub wifi: gtk::Button,
    pub volume: gtk::Button,
    pub battery: gtk::Button,
}

fn status_image(icon_name: &str, bundled_file: &str, pixel_size: i32) -> gtk::Image {
    if let Some(image) = apps::bundled_icon_image(bundled_file, pixel_size) {
        return image;
    }
    let image = gtk::Image::from_icon_name(icon_name);
    image.set_pixel_size(pixel_size);
    image
}

fn status_icon_button(icon_name: &str, bundled_file: &str, tooltip: &str) -> gtk::Button {
    let button = gtk::Button::new();
    button.add_css_class("tackmenu-item");
    button.add_css_class("topbar-tray-btn");
    button.add_css_class("tackmenu-icon-button");
    button.set_valign(gtk::Align::Center);
    button.set_has_frame(false);
    button.set_tooltip_text(Some(tooltip));
    let image = status_image(icon_name, bundled_file, 19);
    button.set_child(Some(&image));
    button
}

fn set_status_icon(button: &gtk::Button, icon_name: &str, tooltip: &str) {
    let bundled_file = match icon_name {
        "network-wireless-symbolic" => "wifi.svg",
        "network-wireless-offline-symbolic" => "wifi-off.svg",
        "audio-volume-high-symbolic" => "volume.svg",
        _ => "battery.svg",
    };
    let image = status_image(icon_name, bundled_file, 19);
    button.set_child(Some(&image));
    button.set_tooltip_text(Some(tooltip));
}

fn update_clock(clock: &gtk::Label) {
    let now = chrono::Local::now();
    // macOS-style clock (e.g. "Sat Dec 26 3:09 AM"): 12-hour single-digit
    // hour without a leading zero, weekday/month/day order.
    let hour = now.format("%I").to_string();
    let hour = hour.trim_start_matches('0');
    let hour = if hour.is_empty() { "12" } else { hour };
    let text = format!(
        "{} {} {} {}:{} {}",
        now.format("%a"),
        now.format("%b"),
        now.format("%-d"),
        hour,
        now.format("%M"),
        now.format("%p")
    );
    clock.set_label(&text);
}

fn update_wifi_icon(button: &gtk::Button) {
    if wifi_available() {
        set_status_icon(button, "network-wireless-symbolic", "Wi-Fi");
    } else {
        set_status_icon(button, "network-wireless-offline-symbolic", "Wi-Fi unavailable");
    }
}

fn update_volume_icon(button: &gtk::Button) {
    // No live volume backend wired yet; show a clean symbolic icon.
    set_status_icon(button, "audio-volume-high-symbolic", "Volume");
}

fn update_battery_icon(button: &gtk::Button) {
    let (icon, label) = battery_status_icon();
    set_status_icon(button, icon, &label);
}

fn wifi_available() -> bool {
    // Check sysfs so interfaces named wlp*/wlo*/wlan* are all detected.
    if let Ok(entries) = std::fs::read_dir("/sys/class/net") {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name == "lo" {
                continue;
            }
            if entry.path().join("wireless").exists()
                || entry.path().join("phy80211").exists()
            {
                return true;
            }
        }
    }
    // Fallback for sandboxes/containers without sysfs: any real interface in
    // /proc/net/wireless (after the two header lines) means Wi-Fi hardware.
    std::fs::read_to_string("/proc/net/wireless")
        .map(|content| content.lines().skip(2).any(|line| line.contains(':')))
        .unwrap_or(false)
}

fn battery_status_icon() -> (&'static str, String) {
    if let Ok(entries) = std::fs::read_dir("/sys/class/power_supply") {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if !name.starts_with("BAT") {
                continue;
            }
            let path = entry.path();
            let capacity = std::fs::read_to_string(path.join("capacity"))
                .ok()
                .and_then(|v| v.trim().parse::<i32>().ok());
            let status = std::fs::read_to_string(path.join("status"))
                .ok()
                .map(|v| v.trim().to_lowercase())
                .unwrap_or_default();
            if let Some(cap) = capacity {
                let charging = status == "charging" || status == "full";
                let icon = if charging {
                    "battery-good-charging-symbolic"
                } else if cap >= 90 {
                    "battery-full-symbolic"
                } else if cap >= 60 {
                    "battery-good-symbolic"
                } else if cap >= 30 {
                    "battery-low-symbolic"
                } else if cap >= 10 {
                    "battery-caution-symbolic"
                } else {
                    "battery-empty-symbolic"
                };
                let label = if charging { format!("Battery {cap}% (Charging)") } else { format!("Battery {cap}%") };
                return (icon, label);
            }
        }
    }
    ("battery-missing-symbolic", "Battery unavailable".to_string())
}

fn show_about_pc(_app: &gtk::Application, parent: &gtk::Window) {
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
        let mut candidates: Vec<std::path::PathBuf> = Vec::new();
        // Installed / PATH name.
        candidates.push(std::path::PathBuf::from("tackintosh-settings"));
        // Dev builds next to the running shell binary.
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                candidates.push(dir.join("tackintosh-settings"));
            }
        }
        // Common local build locations when launched from source checkout.
        candidates.push(std::path::PathBuf::from("./target/release/tackintosh-settings"));
        candidates.push(std::path::PathBuf::from("./target/debug/tackintosh-settings"));

        let mut errors: Vec<String> = Vec::new();
        for cmd in candidates {
            match std::process::Command::new(&cmd).spawn() {
                Ok(_) => {
                    eprintln!("tackintosh-shell: launched settings via {}", cmd.display());
                    return;
                }
                Err(err) => {
                    errors.push(format!("{} ({})", cmd.display(), err));
                }
            }
        }
        eprintln!("tackintosh-shell: System Settings could not be launched. Tried: {}", errors.join("; "));
    });
}

/// Open a folder in the user's default file manager without blocking GTK.
fn spawn_open_folder(path: Option<std::path::PathBuf>) {
    let Some(path) = path.filter(|p| p.exists()) else {
        return;
    };
    std::thread::spawn(move || {
        let _ = std::process::Command::new("xdg-open")
            .arg(&path)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
    });
}

fn spawn_system_command(command: &str, args: &[&str]) {
    let command = command.to_string();
    let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
    std::thread::spawn(move || {
        let _ = std::process::Command::new(command).args(args).status();
    });
}
