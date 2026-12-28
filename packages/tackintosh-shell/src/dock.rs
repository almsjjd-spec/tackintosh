//! Floating centred bottom dock (`Layer::Top`, no exclusive zone).

use crate::apps::{self, AppRegistry};
use crate::config::Config;
use crate::state::{ShellCommand, ShellState};
use async_channel::Sender as AsyncSender;
use gtk4::prelude::*;
use gtk4 as gtk;
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use gtk::glib::object::IsClass as _;
use std::cell::RefCell;
use std::rc::Rc;

pub struct DockItem {
    pub desktop_id: String,
    pub button: gtk::Button,
}

pub struct Dock {
    pub window: gtk::Window,
    items_box: gtk::Box,
    items: Vec<DockItem>,
    state: Rc<RefCell<ShellState>>,
    apps: AppRegistry,
    cmd_tx: AsyncSender<ShellCommand>,
    launchpad: Rc<RefCell<crate::launchpad::Launchpad>>,
}

pub fn build_dock(
    display: &gtk::gdk::Display,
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
    window.set_layer(Layer::Top);
    // Bottom edge only: the window shrinks to the width of its contents so the
    // dock floats centred at the bottom instead of spanning the screen.
    window.set_anchor(Edge::Bottom, true);
    window.set_margin(Edge::Bottom, 8);
    // NO exclusive zone: maximised windows may float behind/around the dock.
    window.set_keyboard_mode(KeyboardMode::None);
    window.set_monitor(monitor);

    let container = gtk::Box::new(gtk::Orientation::Vertical, 0);
    container.add_css_class("tackintosh-dock-container");
    container.set_hexpand(false);
    container.set_vexpand(false);
    container.set_halign(gtk::Align::Center);
    container.set_valign(gtk::Align::End);

    let items_box = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    items_box.set_halign(gtk::Align::Center);
    items_box.set_valign(gtk::Align::Center);
    items_box.set_spacing(2);
    container.append(&items_box);

    window.set_child(Some(&container));

    let mut dock = Dock {
        window,
        items_box,
        items: Vec::new(),
        state: state.clone(),
        apps,
        cmd_tx,
        launchpad,
    };
    dock.rebuild();
    dock
}

pub fn rebuild_dock(dock: &mut Dock) {
    while let Some(child) = dock.items_box.first_child() {
        child.unparent();
    }
    dock.items.clear();

    let state = dock.state.borrow();
    let config = &state.config;

    // Launchpad trigger icon first.
    let launchpad_id = "org.tackintosh.launchpad".to_string();
    let launchpad_button = dock_item_button(
        &launchpad_id,
        "Launchpad",
        "view-app-grid-symbolic",
        state.running.contains(&launchpad_id),
        &dock.apps,
        &dock.state,
        &dock.cmd_tx,
        &dock.launchpad,
    );
    dock.items_box.append(&launchpad_button);
    dock.items.push(DockItem {
        desktop_id: launchpad_id.clone(),
        button: launchpad_button,
    });

    // Separator between the trigger and pinned apps.
    let sep = gtk::Separator::new(gtk::Orientation::Vertical);
    sep.add_css_class("dock-separator");
    sep.set_valign(gtk::Align::Center);
    dock.items_box.append(&sep);

    for desktop_id in &config.pinned_dock {
        if desktop_id == &launchpad_id {
            continue;
        }
        let icon = app_icon(desktop_id, &dock.apps).unwrap_or("");
        let button = dock_item_button(
            desktop_id,
            &app_name(desktop_id, &dock.apps),
            icon,
            state.running.contains(desktop_id),
            &dock.apps,
            &dock.state,
            &dock.cmd_tx,
            &dock.launchpad,
        );
        dock.items_box.append(&button);
        dock.items.push(DockItem {
            desktop_id: desktop_id.clone(),
            button,
        });
    }
    drop(state);
}

fn app_name(desktop_id: &str, apps: &AppRegistry) -> String {
    apps.find(desktop_id)
        .map(|a| a.name.clone())
        .unwrap_or_else(|| desktop_id.trim_end_matches(".desktop").to_string())
}

fn app_icon<'a>(desktop_id: &str, apps: &'a AppRegistry) -> Option<&'a str> {
    apps.find(desktop_id).and_then(|a| a.icon.as_deref())
}

#[allow(clippy::too_many_arguments)]
fn dock_item_button(
    desktop_id: &str,
    label: &str,
    icon_name: &str,
    running: bool,
    apps: &AppRegistry,
    state: &Rc<RefCell<ShellState>>,
    cmd_tx: &AsyncSender<ShellCommand>,
    launchpad: &Rc<RefCell<crate::launchpad::Launchpad>>,
) -> gtk::Button {
    let button = gtk::Button::new();
    button.add_css_class("dock-item-button");
    button.set_valign(gtk::Align::Center);
    button.set_halign(gtk::Align::Center);

    let column = gtk::Box::new(gtk::Orientation::Vertical, 4);
    column.set_halign(gtk::Align::Center);
    column.set_valign(gtk::Align::Center);

    let theme = gtk::IconTheme::for_display(
        &gtk::gdk::Display::default().expect("no gdk display"),
    );
    let image = gtk::Image::from_icon_name(&apps::icon_name(
        &theme,
        icon_name,
        &["application-x-desktop"],
    ));
    image.set_pixel_size(28);
    column.append(&image);

    let dot = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    dot.add_css_class("dock-running-dot");
    dot.set_visible(running);
    column.append(&dot);

    let text = gtk::Label::new(Some(label));
    text.set_wrap(true);
    text.set_width_chars(10);
    text.set_halign(gtk::Align::Center);
    column.append(&text);

    button.set_child(Some(&column));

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

    button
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
    let popover = popover_with_parent(button.upcast_ref::<gtk::Widget>());
    popover.set_position(gtk::PositionType::Bottom);

    let box_ = gtk::Box::new(gtk::Orientation::Vertical, 0);
    box_.set_margin_top(6);
    box_.set_margin_bottom(6);
    box_.set_margin_start(6);
    box_.set_margin_end(6);
    box_.add_css_class("tackintosh-popover");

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

    /// Stop tracking a child that has exited (so the running dot disappears).
    pub fn note_stopped(&mut self, desktop_id: &str) {
        let mut state = self.state.borrow_mut();
        state.running.remove(desktop_id);
    }
}
