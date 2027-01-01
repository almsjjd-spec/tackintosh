//! Floating centred bottom dock (`Layer::Top`, no exclusive zone).

use crate::apps::{self, AppRegistry};
use crate::config::{
    apply_glass_classes, Config, DOCK_SIZE_DEFAULT, DOCK_SIZE_MAX, DOCK_SIZE_MIN,
};
use crate::state::{ShellCommand, ShellState};
use async_channel::Sender as AsyncSender;
use gtk4 as gtk;
use gtk4::prelude::*;
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

pub struct DockItem {
    pub desktop_id: String,
    pub button: gtk::Button,
    pub dot: gtk::Box,
    pub base_icon_px: i32,
}

pub struct Dock {
    pub window: gtk::Window,
    container: gtk::Box,
    items_box: gtk::Box,
    items: Vec<DockItem>,
    state: Rc<RefCell<ShellState>>,
    apps: AppRegistry,
    cmd_tx: AsyncSender<ShellCommand>,
    launchpad: Rc<RefCell<crate::launchpad::Launchpad>>,
    /// Whether auto-hide is enabled (read from config).
    auto_hide: bool,
    /// Monitor the dock lives on, kept so auto-hide can be reconfigured.
    monitor: Option<gtk::gdk::Monitor>,
    /// Thin bottom-edge trigger strip that reveals the dock when auto-hiding.
    trigger_window: Rc<RefCell<Option<gtk::Window>>>,
    /// Monotonic token that cancels stale hide timers.
    hide_generation: Rc<Cell<u64>>,
    /// Pointer is currently over the dock capsule window.
    pointer_inside: Rc<Cell<bool>>,
    /// Occlusion explicitly reported by the KWin bridge geometry tracker.
    explicit_occlusion: Rc<Cell<Option<bool>>>,
    /// Fallback used until a geometry report arrives: an app window is focused.
    active_window_present: Rc<Cell<bool>>,
    /// Dock was temporarily revealed from the bottom-edge trigger.
    edge_revealed: Rc<Cell<bool>>,
    /// Shared flag checked by the persistent dock enter/leave controllers.
    auto_hide_active: Rc<Cell<bool>>,
}

pub fn build_dock(
    _display: &gtk::gdk::Display,
    monitor: &gtk::gdk::Monitor,
    state: Rc<RefCell<ShellState>>,
    apps: AppRegistry,
    cmd_tx: AsyncSender<ShellCommand>,
    launchpad: Rc<RefCell<crate::launchpad::Launchpad>>,
) -> Dock {
    let window = gtk::Window::new();
    window.set_decorated(false);

    // Layer-shell MUST be initialised before present()/realize().
    window.init_layer_shell();
    // Overlay so dock stays above full-screen Launchpad (Layer::Top).
    window.set_layer(Layer::Overlay);
    // Bottom edge only: the window shrinks to the width of its contents so the
    // dock floats centred at the bottom instead of spanning the screen.
    window.set_anchor(Edge::Bottom, true);
    // The window itself reaches the screen bottom (transparent padding below
    // the capsule) so auto-hide pointer tracking works at the bottom edge.
    window.set_margin(Edge::Bottom, 0);
    // NO exclusive zone: maximised windows may float behind/around the dock.
    window.set_keyboard_mode(KeyboardMode::None);
    window.set_monitor(monitor);

    // Transparent top area reserved for the floating hover tooltip above the
    // capsule, so the visible capsule itself stays a compact ~66px tall.
    let outer = gtk::Box::new(gtk::Orientation::Vertical, 0);
    outer.set_halign(gtk::Align::Center);
    outer.set_valign(gtk::Align::End);
    let tooltip_spacer = gtk::Box::new(gtk::Orientation::Vertical, 0);
    tooltip_spacer.set_size_request(-1, 38);
    outer.append(&tooltip_spacer);

    let container = gtk::Box::new(gtk::Orientation::Vertical, 0);
    container.add_css_class("tackintosh-dock-container");
    container.set_hexpand(false);
    container.set_vexpand(false);
    container.set_halign(gtk::Align::Center);
    container.set_valign(gtk::Align::Center);
    container.set_margin_bottom(6);

    let items_box = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    items_box.set_halign(gtk::Align::Center);
    items_box.set_valign(gtk::Align::Center);
    items_box.set_spacing(0);
    container.append(&items_box);

    outer.append(&container);
    window.set_child(Some(&outer));

    {
        let config = state.borrow().config.clone();
        apply_glass_classes(&container, &config);
    }

    let monitor_clone = monitor.clone();
    let mut dock = Dock {
        window,
        container: container.clone(),
        items_box,
        items: Vec::new(),
        state: state.clone(),
        apps,
        cmd_tx,
        launchpad,
        auto_hide: false,
        monitor: Some(monitor_clone),
        trigger_window: Rc::new(RefCell::new(None)),
        hide_generation: Rc::new(Cell::new(0)),
        pointer_inside: Rc::new(Cell::new(false)),
        explicit_occlusion: Rc::new(Cell::new(None)),
        active_window_present: Rc::new(Cell::new(false)),
        edge_revealed: Rc::new(Cell::new(false)),
        auto_hide_active: Rc::new(Cell::new(false)),
    };
    dock.install_auto_hide_controllers();
    // rebuild() applies the initial auto-hide config exactly once (creating
    // the edge trigger strip and hiding the dock when enabled).
    dock.rebuild();
    dock
}

/// Append the first installed app matching one of `candidates`.
fn push_role(
    dock: &mut Dock,
    seen: &mut std::collections::HashSet<String>,
    candidates: &[&str],
    label_override: Option<&str>,
    bundled_icon: Option<&str>,
    pixel_size: i32,
) {
    let state = dock.state.borrow();
    for id in candidates {
        if let Some(app) = dock.apps.find(id) {
            if seen.insert(app.desktop_id.clone()) {
                let label = label_override.unwrap_or(&app.name);
                let (button, dot) = dock_item_button(
                    &app.desktop_id,
                    label,
                    app.icon.as_deref().unwrap_or(""),
                    bundled_icon,
                    state.is_running(&app.desktop_id),
                    pixel_size,
                    &dock.apps,
                    &dock.state,
                    &dock.cmd_tx,
                    &dock.launchpad,
                );
                dock.items_box.append(&button);
                dock.items.push(DockItem {
                    desktop_id: app.desktop_id.clone(),
                    button,
                    dot,
                    base_icon_px: pixel_size,
                });
                return;
            }
        }
    }
}

pub fn rebuild_dock(dock: &mut Dock) {
    while let Some(child) = dock.items_box.first_child() {
        dock.items_box.remove(&child);
    }
    dock.items.clear();
    {
        let config = dock.state.borrow().config.clone();
        apply_glass_classes(&dock.container, &config);
    }

    let config = dock.state.borrow().config.clone();
    let pixel_size = if config.dock_size > 0 {
        config.dock_size.clamp(DOCK_SIZE_MIN, DOCK_SIZE_MAX)
    } else {
        DOCK_SIZE_DEFAULT
    };
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    let launchpad_id = "org.tackintosh.launchpad".to_string();
    seen.insert(launchpad_id.clone());

    // macOS-style lineup: Finder, Launchpad, Browser, Terminal, Geany,
    // Photos (Gwenview), System Settings, OpenCode.
    push_role(dock, &mut seen, &["org.kde.dolphin.desktop", "org.gnome.Nautilus.desktop", "thunar.desktop", "nautilus.desktop"], Some("Finder"), Some("apps/finder.png"), pixel_size);

    let (launchpad_button, launchpad_dot) = dock_item_button(
        &launchpad_id,
        "Launchpad",
        "view-app-grid-symbolic",
        Some("apps/launchpad.png"),
        dock.state.borrow().is_running(&launchpad_id),
        pixel_size,
        &dock.apps,
        &dock.state,
        &dock.cmd_tx,
        &dock.launchpad,
    );
    dock.items_box.append(&launchpad_button);
    dock.items.push(DockItem {
        desktop_id: launchpad_id.clone(),
        button: launchpad_button,
        dot: launchpad_dot,
        base_icon_px: pixel_size,
    });

    push_role(dock, &mut seen, &["firefox.desktop", "org.mozilla.firefox.desktop", "zen-browser.desktop", "app.zen_browser.zen.desktop", "chromium.desktop", "google-chrome.desktop"], None, Some("apps/safari.png"), pixel_size);
    push_role(dock, &mut seen, &["org.kde.konsole.desktop", "kitty.desktop", "Alacritty.desktop", "com.mitchellh.ghostty.desktop"], None, Some("apps/terminal.png"), pixel_size);
    push_role(dock, &mut seen, &["tackintosh-geany.desktop", "geany.desktop", "org.geany.geany.desktop"], None, None, pixel_size);
    push_role(dock, &mut seen, &["org.kde.gwenview.desktop", "gwenview.desktop", "org.gnome.eog.desktop", "eog.desktop"], Some("Photos"), Some("apps/photos.png"), pixel_size);
    push_role(dock, &mut seen, &["tackintosh-settings.desktop", "systemsettings.desktop", "org.kde.systemsettings.desktop", "gnome-control-center.desktop"], None, Some("apps/system-settings.png"), pixel_size);
    push_role(dock, &mut seen, &["ai.opencode.desktop.desktop", "ai.opencode.desktop", "opencode.desktop"], None, None, pixel_size);

    // Honour any additional user-pinned apps.
    for desktop_id in &config.pinned_dock {
        if desktop_id == &launchpad_id || !seen.insert(desktop_id.clone()) {
            continue;
        }
        let Some(app) = dock.apps.find(desktop_id) else {
            continue;
        };
        let (button, dot) = dock_item_button(
            desktop_id,
            &app.name,
            app.icon.as_deref().unwrap_or(""),
            None,
            dock.state.borrow().is_running(desktop_id),
            pixel_size,
            &dock.apps,
            &dock.state,
            &dock.cmd_tx,
            &dock.launchpad,
        );
        dock.items_box.append(&button);
        dock.items.push(DockItem {
            desktop_id: desktop_id.clone(),
            button,
            dot,
            base_icon_px: pixel_size,
        });
    }

    // Smooth neighbor-aware hover magnification via GTK4 CSS `transform`
    // transitions (hovered 1.22x + lift, adjacent 1.10x).
    let magnify_buttons: Vec<gtk::Button> = dock.items.iter().map(|it| it.button.clone()).collect();
    for (idx, btn) in magnify_buttons.iter().enumerate() {
        let buttons = magnify_buttons.clone();
        let motion = gtk::EventControllerMotion::new();
        motion.connect_enter(move |_, _, _| {
            for (i, b) in buttons.iter().enumerate() {
                b.remove_css_class("dock-hover");
                b.remove_css_class("dock-neighbor");
                if i == idx {
                    b.add_css_class("dock-hover");
                } else if i.abs_diff(idx) == 1 {
                    b.add_css_class("dock-neighbor");
                }
            }
        });
        btn.add_controller(motion);
    }
    let leave_buttons = magnify_buttons.clone();
    let leave = gtk::EventControllerMotion::new();
    leave.connect_leave(move |_| {
        for b in &leave_buttons {
            b.remove_css_class("dock-hover");
            b.remove_css_class("dock-neighbor");
        }
    });
    dock.items_box.add_controller(leave);

    // Re-apply smart hide when the config changed (e.g. after ReloadConfig).
    let new_auto_hide = dock.state.borrow().config.dock_auto_hide;
    if new_auto_hide != dock.auto_hide {
        dock.auto_hide = new_auto_hide;
        if new_auto_hide {
            if let Some(monitor) = dock.monitor.clone() {
                let display = gtk::gdk::Display::default()
                    .expect("tackintosh-dock: no gdk display");
                dock.setup_auto_hide(&display, &monitor);
                dock.apply_smart_hide();
            }
        } else {
            dock.teardown_auto_hide();
            dock.show_dock();
        }
    }
}

fn dock_item_button(
    desktop_id: &str,
    label: &str,
    icon_name: &str,
    bundled_icon: Option<&str>,
    running: bool,
    pixel_size: i32,
    apps: &AppRegistry,
    state: &Rc<RefCell<ShellState>>,
    cmd_tx: &AsyncSender<ShellCommand>,
    launchpad: &Rc<RefCell<crate::launchpad::Launchpad>>,
) -> (gtk::Button, gtk::Box) {
    let button = gtk::Button::new();
    button.add_css_class("dock-item-button");
    button.set_valign(gtk::Align::Center);
    button.set_halign(gtk::Align::Center);
    button.set_has_frame(false);

    let column = gtk::Box::new(gtk::Orientation::Vertical, 2);
    column.add_css_class("dock-icon-stack");
    column.set_halign(gtk::Align::Center);
    column.set_valign(gtk::Align::Center);

    // Crisp full-color squircle icon (bundled macOS asset or theme icon).
    let icon_px = pixel_size.clamp(DOCK_SIZE_MIN, DOCK_SIZE_MAX);
    let image: gtk::Widget = bundled_icon
        .and_then(|file| apps::bundled_icon_widget(file, icon_px))
        .unwrap_or_else(|| {
            if desktop_id == "org.tackintosh.launchpad" {
                // Prefer bundled colorful Launchpad icon, then theme icons.
                let mut bundled: Option<std::path::PathBuf> = apps::bundled_icon_path("launchpad.svg");
                if bundled.is_none() {
                    bundled = Some(std::path::PathBuf::from("assets/icons/launchpad.svg")).filter(|p| p.is_file());
                }
                if let Some(p) = bundled {
                    let img = gtk::Image::from_file(p.to_string_lossy().as_ref());
                    img.set_pixel_size(icon_px);
                    img.upcast()
                } else {
                    apps::icon_widget("rocket", label, icon_px, &["view-app-grid-symbolic", "applications-all", "application-x-executable"])
                }
            } else {
                apps::icon_widget(icon_name, label, icon_px, &["application-x-executable", "application-x-desktop"])
            }
        });
    column.append(&image);

    let dot = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    dot.add_css_class("dock-running-dot");
    dot.set_halign(gtk::Align::Center);
    // Keep the dot allocated (transparent when not running) so the dock
    // height never jumps when apps launch or quit.
    dot.set_opacity(if running { 1.0 } else { 0.0 });
    column.append(&dot);

    // Hover tooltip pill floats above the capsule (measured out of layout).
    let overlay = gtk::Overlay::new();
    overlay.set_child(Some(&column));

    let text = gtk::Label::new(Some(label));
    text.set_wrap(false);
    // Natural label width keeps the floating pill fully readable; the
    // overlay is unmeasured and unclipped so it can extend past the icon.
    text.set_halign(gtk::Align::Center);
    text.set_valign(gtk::Align::Start);
    text.add_css_class("dock-tooltip-pill");
    text.add_css_class("dock-tooltip");
    text.add_css_class("liquid-glass-pill");
    {
        let config = state.borrow().config.clone();
        apply_glass_classes(&text, &config);
    }
    text.set_opacity(0.0);
    overlay.add_overlay(&text);
    overlay.set_measure_overlay(&text, false);
    overlay.set_clip_overlay(&text, false);

    button.set_child(Some(&overlay));

    let tip_enter = text.clone();
    let tip_leave = text.clone();
    let motion = gtk::EventControllerMotion::new();
    motion.connect_enter(move |_, _, _| tip_enter.set_opacity(1.0));
    motion.connect_leave(move |_| tip_leave.set_opacity(0.0));
    button.add_controller(motion);

    let desktop_id_owned = desktop_id.to_string();
    let click_state = state.clone();
    let click_apps = apps.clone();
    let click_cmd_tx = cmd_tx.clone();
    let click_launchpad = launchpad.clone();
    button.connect_clicked(move |_| {
        if desktop_id_owned == "org.tackintosh.launchpad" {
            let _ = click_cmd_tx.try_send(ShellCommand::ToggleLaunchpad);
        } else if let Some(app) = click_apps.find(&desktop_id_owned) {
            launch_and_track(app, &click_state);
        }
        let _ = click_launchpad;
    });

    let desktop_id_owned2 = desktop_id.to_string();
    let right_state = state.clone();
    let right_apps = apps.clone();
    let right_cmd_tx = cmd_tx.clone();
    let button_clone = button.clone();
    let gesture = gtk::GestureClick::new();
    gesture.set_button(3);
    gesture.set_propagation_phase(gtk::PropagationPhase::Bubble);
    gesture.connect_pressed(move |_, n_press, _, _| {
        if n_press == 1 {
            show_dock_context_menu(&button_clone, &desktop_id_owned2, &right_apps, &right_state, right_cmd_tx.clone());
        }
    });
    button.add_controller(gesture);

    (button, dot)
}

fn launch_and_track(app: &apps::DesktopApp, state: &Rc<RefCell<ShellState>>) {
    use std::process::{Command, Stdio};
    let (program, args) = apps::parse_exec(app.exec.as_deref().unwrap_or(""));
    if program.is_empty() {
        return;
    }
    let mut cmd = Command::new(program);
    cmd.args(args);
    cmd.stdin(Stdio::null());
    cmd.stdout(Stdio::null());
    cmd.stderr(Stdio::null());

    let desktop_id = app.desktop_id.clone();
    match cmd.spawn() {
        Ok(mut child) => {
            let id = desktop_id.clone();
            let tx = {
                let state = state.borrow();
                state.stopped_tx.clone()
            };
            std::thread::spawn(move || {
                let _ = child.wait();
                let _ = tx.send(id);
            });
            let mut state = state.borrow_mut();
            state.running.insert(desktop_id.clone());
        }
        Err(err) => {
            eprintln!("tackintosh-shell: failed to launch {}: {}", app.name, err);
        }
    }
}

fn show_dock_context_menu(
    button: &gtk::Button,
    desktop_id: &str,
    apps: &AppRegistry,
    state: &Rc<RefCell<ShellState>>,
    cmd_tx: AsyncSender<ShellCommand>,
) {
    let popup_cmd_tx = cmd_tx.clone();
    let popover = popover_with_parent(button.upcast_ref::<gtk::Widget>());
    popover.set_position(gtk::PositionType::Bottom);

    let box_ = gtk::Box::new(gtk::Orientation::Vertical, 0);
    box_.set_margin_top(6);
    box_.set_margin_bottom(6);
    box_.set_margin_start(6);
    box_.set_margin_end(6);
    box_.add_css_class("tackintosh-popover");
    {
        let config = state.borrow().config.clone();
        apply_glass_classes(&box_, &config);
    }

    let pinned = state.borrow().config.pinned_dock.contains(&desktop_id.to_string());

    if desktop_id != "org.tackintosh.launchpad" {
        let keep_label = if pinned { "Remove from Dock" } else { "Keep in Dock" };
        let row = gtk::Button::with_label(keep_label);
        row.add_css_class("tackmenu-item");
        row.set_hexpand(true);
        let desktop_id = desktop_id.to_string();
        let state = state.clone();
        let cmd_tx = cmd_tx.clone();
        let popover = popover.clone();
        row.connect_clicked(move |_| {
            popover.popdown();
            let mut state = state.borrow_mut();
            if state.config.pinned_dock.contains(&desktop_id) {
                state.config.pinned_dock.retain(|id| id != &desktop_id);
            } else {
                state.config.pinned_dock.push(desktop_id.clone());
            }
            let _ = state.config.save();
            drop(state);
            let _ = cmd_tx.try_send(ShellCommand::RebuildUI);
        });
        box_.append(&row);
    }

    let open_row = gtk::Button::with_label("Open");
    open_row.add_css_class("tackmenu-item");
    open_row.set_hexpand(true);
    let open_desktop_id = desktop_id.to_string();
    let open_apps = apps.clone();
    let open_state = state.clone();
    open_row.connect_clicked(move |_| {
        if let Some(app) = open_apps.find(&open_desktop_id) {
            launch_and_track(app, &open_state);
        }
    });
    box_.append(&open_row);

    if desktop_id != "org.tackintosh.launchpad" {
        let quit_desktop_id = desktop_id.to_string();
        let quit_row = gtk::Button::with_label("Quit");
        quit_row.add_css_class("tackmenu-item");
        quit_row.set_hexpand(true);
        let quit_state = state.clone();
        let popover = popover.clone();
        quit_row.connect_clicked(move |_| {
            popover.popdown();
            let mut state = quit_state.borrow_mut();
            state.running.remove(&quit_desktop_id);
            drop(state);
            let _ = cmd_tx.try_send(ShellCommand::RebuildUI);
        });
        box_.append(&quit_row);
    }

    popover.set_child(Some(&box_));
    let _ = popup_cmd_tx.try_send(ShellCommand::OverlayOpened(
        crate::state::OverlayKind::Menu,
    ));
    popover.popup();
}

/// Create a popover parented to `widget` so it pops up next to the trigger.
fn popover_with_parent(parent: &impl IsA<gtk::Widget>) -> gtk::Popover {
    let popover = gtk::Popover::new();
    popover.set_parent(parent);
    popover
}

impl Dock {
    pub fn rebuild(&mut self) {
        rebuild_dock(self);
    }

    /// Re-apply the active glass theme classes after a config reload.
    pub fn apply_glass(&self, config: &Config) {
        apply_glass_classes(&self.container, config);
    }

    /// Stop tracking a child that has exited (so the running dot disappears).
    pub fn note_stopped(&mut self, desktop_id: &str) {
        {
            let mut state = self.state.borrow_mut();
            state.running.remove(desktop_id);
        }
        self.refresh_running();
    }

    /// Toggle running indicator dots to match the current running-app sets.
    pub fn refresh_running(&self) {
        let state = self.state.borrow();
        for item in &self.items {
            item.dot
                .set_opacity(if state.is_running(&item.desktop_id) { 1.0 } else { 0.0 });
        }
    }

    /// Reveal the dock, hide the edge trigger and cancel any pending hide.
    pub fn show_dock(&self) {
        self.cancel_hide_timer();
        self.edge_revealed.set(false);
        if let Some(trigger) = self.trigger_window.borrow().as_ref() {
            trigger.set_visible(false);
        }
        self.window.set_visible(true);
        let _ = self.window.present();
    }

    /// Hide the dock immediately and re-arm the bottom-edge trigger strip.
    pub fn hide_dock(&self) {
        self.cancel_hide_timer();
        self.edge_revealed.set(false);
        self.window.set_visible(false);
        if self.auto_hide_active.get() {
            if let Some(trigger) = self.trigger_window.borrow().as_ref() {
                trigger.set_visible(true);
                let _ = trigger.present();
            }
        }
    }

    /// Explicit occlusion report from the KWin bridge: `true` when a visible
    /// application window overlaps the bottom dock zone.
    pub fn set_occlusion(&self, occluded: bool) {
        self.explicit_occlusion.set(Some(occluded));
        self.apply_smart_hide();
    }

    /// Fallback until the bridge reports geometry: any focused app window
    /// counts as occluding so the dock still auto-hides with an older bridge.
    pub fn set_active_window_present(&self, present: bool) {
        self.active_window_present.set(present);
        if self.explicit_occlusion.get().is_none() {
            self.apply_smart_hide();
        }
    }

    fn is_occluded(&self) -> bool {
        self.explicit_occlusion
            .get()
            .unwrap_or_else(|| self.active_window_present.get())
    }

    /// macOS-style smart hide: keep the dock visible on a clear desktop and
    /// while the pointer is in it; otherwise hide it and reveal it from the
    /// bottom edge whenever a window overlaps the dock area.
    fn apply_smart_hide(&self) {
        if !self.auto_hide_active.get() {
            return;
        }
        if !self.is_occluded() {
            self.show_dock();
        } else if !self.pointer_inside.get() && !self.edge_revealed.get() {
            self.hide_dock();
        }
    }

    fn cancel_hide_timer(&self) {
        self.hide_generation
            .set(self.hide_generation.get().wrapping_add(1));
    }

    /// Install the persistent pointer enter/leave controllers on the dock
    /// window once. The handlers consult `auto_hide_active`, so enabling and
    /// disabling auto-hide never stacks duplicate controllers.
    fn install_auto_hide_controllers(&self) {
        let active = Rc::clone(&self.auto_hide_active);
        let pointer_inside = Rc::clone(&self.pointer_inside);
        let edge_revealed = Rc::clone(&self.edge_revealed);
        let window = self.window.clone();

        // Pointer leaving the dock: hide shortly after, but only if an app
        // window actually overlaps the dock zone (desktop stays clear).
        let leave = gtk::EventControllerMotion::new();
        {
            let active = Rc::clone(&active);
            let pointer_inside = Rc::clone(&pointer_inside);
            let explicit = Rc::clone(&self.explicit_occlusion);
            let active_present = Rc::clone(&self.active_window_present);
            let token = Rc::clone(&self.hide_generation);
            let trigger_window = Rc::clone(&self.trigger_window);
            let window = window.clone();
            leave.connect_leave(move |_| {
                pointer_inside.set(false);
                if !active.get() {
                    return;
                }
                let occluded = explicit.get().unwrap_or_else(|| active_present.get());
                token.set(token.get().wrapping_add(1));
                if !occluded {
                    if let Some(trigger) = trigger_window.borrow().as_ref() {
                        trigger.set_visible(false);
                    }
                    window.set_visible(true);
                    return;
                }
                // Hide after the macOS-like half-second grace delay.
                let generation = token.get();
                let active_t = Rc::clone(&active);
                let token_t = Rc::clone(&token);
                let pointer_t = Rc::clone(&pointer_inside);
                let explicit_t = Rc::clone(&explicit);
                let active_present_t = Rc::clone(&active_present);
                let window_t = window.clone();
                let trigger_t = Rc::clone(&trigger_window);
                gtk::glib::timeout_add_local_once(
                    std::time::Duration::from_millis(500),
                    move || {
                        if !active_t.get()
                            || token_t.get() != generation
                            || pointer_t.get()
                        {
                            return;
                        }
                        let occluded = explicit_t
                            .get()
                            .unwrap_or_else(|| active_present_t.get());
                        if !occluded {
                            return;
                        }
                        window_t.set_visible(false);
                        if let Some(trigger) = trigger_t.borrow().as_ref() {
                            trigger.set_visible(true);
                            let _ = trigger.present();
                        }
                    },
                );
            });
        }
        self.window.add_controller(leave);

        // Pointer (re)entering the dock: cancel any pending hide and keep the
        // capsule mapped while the user interacts with it.
        let enter = gtk::EventControllerMotion::new();
        {
            let active = Rc::clone(&active);
            let pointer_inside = Rc::clone(&pointer_inside);
            let edge_revealed = Rc::clone(&edge_revealed);
            let token = Rc::clone(&self.hide_generation);
            let trigger_window = Rc::clone(&self.trigger_window);
            let window = window.clone();
            enter.connect_enter(move |_, _, _| {
                if !active.get() {
                    return;
                }
                pointer_inside.set(true);
                edge_revealed.set(false);
                token.set(token.get().wrapping_add(1));
                if let Some(trigger) = trigger_window.borrow().as_ref() {
                    trigger.set_visible(false);
                }
                window.set_visible(true);
                let _ = window.present();
            });
        }
        self.window.add_controller(enter);
    }

    /// Wire up the bottom-edge trigger strip for auto-hide mode. Entering the
    /// trigger strip reveals the dock; leaving the dock schedules a hide.
    fn setup_auto_hide(&mut self, _display: &gtk::gdk::Display, monitor: &gtk::gdk::Monitor) {
        self.auto_hide_active.set(true);
        if self.trigger_window.borrow().is_some() {
            return;
        }

        // Trigger strip along the bottom edge. Use an explicit monitor-wide
        // width: anchoring left+right alone is not enough on all compositors
        // and a 1px-wide surface would make the dock impossible to reveal.
        let geom = monitor.geometry();
        let trigger_width = geom.width().max(1);
        let trigger_height = 8;
        let trigger = gtk::Window::new();
        trigger.set_decorated(false);
        trigger.init_layer_shell();
        trigger.set_layer(Layer::Overlay);
        trigger.set_anchor(Edge::Bottom, true);
        trigger.set_anchor(Edge::Left, true);
        trigger.set_margin(Edge::Bottom, 0);
        trigger.set_keyboard_mode(KeyboardMode::None);
        trigger.set_monitor(monitor);
        trigger.set_exclusive_zone(0);
        let trigger_area = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        trigger_area.add_css_class("dock-autohide-trigger");
        trigger_area.set_size_request(trigger_width, trigger_height);
        trigger_area.set_hexpand(true);
        trigger_area.set_vexpand(true);
        trigger.set_child(Some(&trigger_area));
        trigger.set_default_size(trigger_width, trigger_height);
        trigger.set_visible(false);
        let _ = trigger.present();
        *self.trigger_window.borrow_mut() = Some(trigger.clone());

        let dock_window = self.window.clone();
        let active = Rc::clone(&self.auto_hide_active);
        let pointer_inside = Rc::clone(&self.pointer_inside);
        let edge_revealed = Rc::clone(&self.edge_revealed);
        let token = Rc::clone(&self.hide_generation);
        let trigger_cell = Rc::clone(&self.trigger_window);
        let trigger_for_enter = trigger.clone();
        let motion = gtk::EventControllerMotion::new();
        motion.connect_enter(move |_, _, _| {
            if !active.get() {
                return;
            }
            pointer_inside.set(false);
            edge_revealed.set(true);
            token.set(token.get().wrapping_add(1));
            trigger_for_enter.set_visible(false);
            dock_window.set_visible(true);
            let _ = dock_window.present();

            // If the pointer stays at the bottom edge outside the dock's
            // width, slide away again shortly; entering the dock cancels this.
            let generation = token.get();
            let active_t = Rc::clone(&active);
            let token_t = Rc::clone(&token);
            let pointer_t = Rc::clone(&pointer_inside);
            let revealed_t = Rc::clone(&edge_revealed);
            let window_t = dock_window.clone();
            let trigger_t = Rc::clone(&trigger_cell);
            gtk::glib::timeout_add_local_once(
                std::time::Duration::from_millis(900),
                move || {
                    if !active_t.get() || token_t.get() != generation || pointer_t.get() {
                        return;
                    }
                    revealed_t.set(false);
                    window_t.set_visible(false);
                    if let Some(trigger) = trigger_t.borrow().as_ref() {
                        trigger.set_visible(true);
                        let _ = trigger.present();
                    }
                },
            );
        });
        trigger.add_controller(motion);
        let _ = _display;
    }

    /// Destroy the edge trigger strip and cancel pending auto-hide timers.
    fn teardown_auto_hide(&mut self) {
        self.auto_hide_active.set(false);
        self.cancel_hide_timer();
        self.pointer_inside.set(false);
        self.edge_revealed.set(false);
        if let Some(trigger) = self.trigger_window.borrow_mut().take() {
            trigger.set_visible(false);
            trigger.close();
        }
    }
}
