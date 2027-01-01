//! Notification Center (`org.freedesktop.Notifications`).
//!
//! Full `org.freedesktop.Notifications` D-Bus server (`zbus`) displaying
//! Tackintosh-style top-right toast banners (`.tackintosh-notification-card`)
//! for 5 seconds and archiving notifications into a slide-in right drawer
//! toggled by clicking the `TackMenu` clock.
//!
//! Notifications arrive on the background Tokio/D-Bus thread and are
//! forwarded to the GTK main thread via `ShellCommand::Notification`.

use crate::config::{apply_glass_classes, Config};
use crate::state::ShellCommand;
use gtk4::prelude::*;
use gtk4 as gtk;
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use zbus::zvariant::OwnedValue;

/// Focus mode suppresses toast banners while still archiving notifications in
/// Notification Center. Toggled from Control Center's Focus tile.
static FOCUS_MODE: AtomicBool = AtomicBool::new(false);

pub fn set_focus_mode(on: bool) {
    FOCUS_MODE.store(on, Ordering::Relaxed);
}

pub fn focus_mode() -> bool {
    FOCUS_MODE.load(Ordering::Relaxed)
}

/// Standard D-Bus signals emitted from the background worker when the user
/// interacts with a notification.
#[derive(Debug, Clone)]
pub enum NotificationSignal {
    Action { id: u32, action: String },
    Closed { id: u32, reason: u32 },
}

/// A single desktop notification.
#[derive(Debug, Clone)]
pub struct Notification {
    pub id: u32,
    pub app_name: String,
    pub app_icon: String,
    pub summary: String,
    pub body: String,
    /// `(action_id, label)` pairs, forwarded to D-Bus `ActionInvoked`.
    pub actions: Vec<(String, String)>,
    pub expire_timeout: i32,
}

/// GTK surfaces for the notification drawer and toast banners.
pub struct Notifications {
    pub drawer_window: gtk::Window,
    pub toast_window: gtk::Window,
    drawer_box: gtk::Box,
    drawer_empty: gtk::Label,
    drawer_date: gtk::Label,
    drawer_count: Rc<Cell<usize>>,
    drawer_rows: Rc<RefCell<Vec<(u32, gtk::Box)>>>,
    toast_box: gtk::Box,
    toast_current_id: Rc<Cell<u32>>,
    toast_generation: Rc<Cell<u64>>,
    notifications: Rc<RefCell<Vec<Notification>>>,
    visible: Rc<Cell<bool>>,
    signal_tx: async_channel::Sender<NotificationSignal>,
}

impl Notifications {
    pub fn new(
        _display: &gtk::gdk::Display,
        monitor: &gtk::gdk::Monitor,
        config: &Config,
        signal_tx: async_channel::Sender<NotificationSignal>,
    ) -> Self {
        // --- Slide-in right drawer ---
        // Full-surface click catcher: the drawer card sits top-right, while
        // the transparent rest of the surface dismisses it on outside click.
        let drawer_window = gtk::Window::new();
        drawer_window.set_decorated(false);
        drawer_window.init_layer_shell();
        drawer_window.set_layer(Layer::Overlay);
        drawer_window.set_anchor(Edge::Top, true);
        drawer_window.set_anchor(Edge::Bottom, true);
        drawer_window.set_anchor(Edge::Left, true);
        drawer_window.set_anchor(Edge::Right, true);
        drawer_window.set_keyboard_mode(KeyboardMode::None);
        drawer_window.set_monitor(monitor);
        drawer_window.set_visible(false);

        let drawer_box = gtk::Box::new(gtk::Orientation::Vertical, 0);
        drawer_box.set_hexpand(false);
        drawer_box.set_vexpand(false);
        drawer_box.set_halign(gtk::Align::End);
        drawer_box.set_valign(gtk::Align::Start);
        drawer_box.set_margin_top(8);
        drawer_box.set_margin_end(10);
        drawer_box.set_size_request(340, -1);
        drawer_box.add_css_class("tackintosh-popover");
        drawer_box.add_css_class("notification-drawer");
        apply_glass_classes(&drawer_box, config);
        drawer_window.set_child(Some(&drawer_box));

        // macOS Notification Center header: title + today's date, then an
        // empty-state hint until the first notification arrives.
        let header = gtk::Box::new(gtk::Orientation::Vertical, 2);
        header.add_css_class("notification-header");
        let header_title = gtk::Label::new(Some("Notifications"));
        header_title.set_halign(gtk::Align::Start);
        header_title.add_css_class("notification-header-title");
        header.append(&header_title);
        let today = gtk::Label::new(Some(
            &chrono::Local::now().format("%A, %B %-d").to_string(),
        ));
        let drawer_date = today.clone();
        today.set_halign(gtk::Align::Start);
        today.add_css_class("notification-header-date");
        header.append(&today);
        drawer_box.append(&header);

        let drawer_empty = gtk::Label::new(Some("No new notifications"));
        drawer_empty.set_halign(gtk::Align::Center);
        drawer_empty.add_css_class("notification-empty");
        drawer_box.append(&drawer_empty);

        // Escape dismisses the drawer (macOS notification center behavior).
        let visible_flag = Rc::new(Cell::new(false));
        let drawer_key = drawer_window.clone();
        let visible_key = Rc::clone(&visible_flag);
        let key = gtk::EventControllerKey::new();
        key.set_propagation_phase(gtk::PropagationPhase::Capture);
        key.connect_key_pressed(move |_, keyval, _, _| {
            if keyval == gtk::gdk::Key::Escape {
                drawer_key.set_keyboard_mode(KeyboardMode::None);
                drawer_key.set_visible(false);
                visible_key.set(false);
                gtk::glib::Propagation::Stop
            } else {
                gtk::glib::Propagation::Proceed
            }
        });
        drawer_window.add_controller(key);

        // Click outside the notification card dismisses the drawer.
        let click_window = drawer_window.clone();
        let click_box = drawer_box.clone();
        let click_visible = Rc::clone(&visible_flag);
        let outside_click = gtk::GestureClick::new();
        outside_click.set_propagation_phase(gtk::PropagationPhase::Capture);
        outside_click.connect_pressed(move |_, _, x, y| {
            let inside = click_box
                .compute_bounds(&click_window)
                .map(|bounds| {
                    bounds.contains_point(&gtk::graphene::Point::new(x as f32, y as f32))
                })
                .unwrap_or(false);
            if !inside {
                click_window.set_keyboard_mode(KeyboardMode::None);
                click_window.set_visible(false);
                click_visible.set(false);
            }
        });
        drawer_window.add_controller(outside_click);

        // --- Top-right toast banner ---
        let toast_window = gtk::Window::new();
        toast_window.set_decorated(false);
        toast_window.init_layer_shell();
        toast_window.set_layer(Layer::Overlay);
        toast_window.set_anchor(Edge::Top, true);
        toast_window.set_anchor(Edge::Right, true);
        // Layer-shell offsets by the 36px menu bar exclusive zone; the
        // surrounding margins give the glass card its drop-shadow room.
        toast_window.set_margin(Edge::Top, 0);
        toast_window.set_margin(Edge::Right, 0);
        toast_window.set_keyboard_mode(KeyboardMode::None);
        toast_window.set_monitor(monitor);
        toast_window.set_default_size(400, 190);
        toast_window.set_visible(false);

        let toast_box = gtk::Box::new(gtk::Orientation::Vertical, 0);
        toast_box.set_hexpand(true);
        toast_box.set_vexpand(false);
        toast_box.add_css_class("tackintosh-notification-card");
        toast_box.add_css_class("liquid-glass-card");
        apply_glass_classes(&toast_box, config);

        // Transparent breathing room around the glass card so its soft outer
        // drop shadow is not clipped by the layer-shell surface bounds.
        let toast_root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        toast_root.set_hexpand(true);
        toast_root.set_margin_top(8);
        toast_root.set_margin_bottom(12);
        toast_root.set_margin_start(12);
        toast_root.set_margin_end(4);
        toast_root.append(&toast_box);
        toast_window.set_child(Some(&toast_root));

        Self {
            drawer_window,
            toast_window,
            drawer_box,
            drawer_empty,
            drawer_date,
            drawer_count: Rc::new(Cell::new(0)),
            drawer_rows: Rc::new(RefCell::new(Vec::new())),
            toast_box,
            toast_current_id: Rc::new(Cell::new(0)),
            toast_generation: Rc::new(Cell::new(0)),
            notifications: Rc::new(RefCell::new(Vec::new())),
            visible: visible_flag,
            signal_tx,
        }
    }

    pub fn is_visible(&self) -> bool {
        self.visible.get()
    }

    /// Re-apply the active glass mode and chromatic aberration classes.
    pub fn apply_glass(&self, config: &Config) {
        apply_glass_classes(&self.drawer_box, config);
        apply_glass_classes(&self.toast_box, config);
    }

    pub fn show_drawer(&mut self) {
        // Refresh the header date so a long-running shell stays correct after
        // midnight.
        self.drawer_date.set_label(
            &chrono::Local::now().format("%A, %B %-d").to_string(),
        );
        self.drawer_window.set_keyboard_mode(KeyboardMode::Exclusive);
        self.drawer_window.present();
        self.visible.set(true);
    }

    pub fn hide_drawer(&mut self) {
        self.drawer_window.set_keyboard_mode(KeyboardMode::None);
        self.drawer_window.set_visible(false);
        self.visible.set(false);
    }

    pub fn toggle_drawer(&mut self) {
        if self.visible.get() {
            self.hide_drawer();
        } else {
            self.show_drawer();
        }
    }

    /// Close a notification requested via D-Bus `CloseNotification` (closed
    /// by the notification server, reason 3 per the freedesktop spec).
    pub fn close_notification(&self, id: u32) {
        self.close_with_reason(id, 3);
    }

    fn close_with_reason(&self, id: u32, reason: u32) {
        close_notification_ui(
            id,
            reason,
            &self.drawer_box,
            &self.drawer_rows,
            &self.drawer_empty,
            &self.drawer_count,
            &self.notifications,
            &self.toast_window,
            &self.toast_current_id,
            &self.toast_generation,
            &self.signal_tx,
        );
    }

    /// Build a callback that dismisses notification `id` from both the drawer
    /// and toast, emitting `NotificationClosed` with the supplied reason.
    fn close_invoker(&self, id: u32) -> Rc<dyn Fn()> {
        let drawer_box = self.drawer_box.clone();
        let drawer_rows = Rc::clone(&self.drawer_rows);
        let drawer_empty = self.drawer_empty.clone();
        let drawer_count = Rc::clone(&self.drawer_count);
        let notifications = Rc::clone(&self.notifications);
        let toast_window = self.toast_window.clone();
        let toast_current_id = Rc::clone(&self.toast_current_id);
        let toast_generation = Rc::clone(&self.toast_generation);
        let signal_tx = self.signal_tx.clone();
        Rc::new(move || {
            close_notification_ui(
                id,
                2,
                &drawer_box,
                &drawer_rows,
                &drawer_empty,
                &drawer_count,
                &notifications,
                &toast_window,
                &toast_current_id,
                &toast_generation,
                &signal_tx,
            );
        })
    }

    /// Build a callback that emits `ActionInvoked(id, action)` and then closes
    /// the notification (dismissed by user, reason 2).
    fn action_invoker(&self, id: u32) -> Rc<dyn Fn(String)> {
        let close = self.close_invoker(id);
        let signal_tx = self.signal_tx.clone();
        Rc::new(move |action: String| {
            let _ = signal_tx.try_send(NotificationSignal::Action { id, action });
            close();
        })
    }

    /// Called from the GTK main thread when a D-Bus notification arrives.
    pub fn on_notification(&self, cmd: &ShellCommand) {
        if let ShellCommand::Notification {
            id,
            replaces_id: _,
            app_name,
            summary,
            body,
            icon,
            actions,
            expire_timeout,
        } = cmd
        {
            let notif = Notification {
                id: *id,
                app_name: app_name.clone(),
                app_icon: icon.clone(),
                summary: summary.clone(),
                body: body.clone(),
                actions: actions.clone(),
                expire_timeout: *expire_timeout,
            };

            // Replace any existing notification with the same ID quietly
            // (replacement must not emit NotificationClosed for the old copy).
            let existed = self
                .notifications
                .borrow()
                .iter()
                .any(|n| n.id == notif.id);
            if existed {
                remove_drawer_row(
                    notif.id,
                    &self.drawer_box,
                    &self.drawer_rows,
                    &self.drawer_empty,
                    &self.drawer_count,
                );
                self.notifications
                    .borrow_mut()
                    .retain(|n| n.id != notif.id);
            }

            // Archive in drawer
            self.notifications.borrow_mut().push(notif.clone());
            self.add_drawer_row(&notif);

            // Focus mode still archives notifications, but suppresses banners.
            if focus_mode() {
                self.toast_current_id.set(0);
                self.toast_generation
                    .set(self.toast_generation.get().wrapping_add(1));
                self.toast_window.set_visible(false);
                return;
            }

            // Show toast banner
            self.show_toast(&notif);

            // `expire_timeout == 0` means never auto-dismiss. Negative values
            // use the 5-second macOS default; positive values are milliseconds
            // rounded up to whole seconds. Each toast bumps the generation so
            // an older timer can never hide a newer notification.
            if *expire_timeout == 0 {
                return;
            }
            let secs = if *expire_timeout > 0 {
                ((*expire_timeout as u64).saturating_add(999) / 1000).max(1)
            } else {
                5
            };
            let toast = self.toast_window.clone();
            let generation = self.toast_generation.get();
            let generation_cell = Rc::clone(&self.toast_generation);
            gtk::glib::timeout_add_seconds_local(
                secs.min(u32::MAX as u64) as u32,
                move || {
                    if generation_cell.get() == generation {
                        toast.set_visible(false);
                    }
                    gtk::glib::ControlFlow::Break
                },
            );
        }
    }

    fn add_drawer_row(&self, notif: &Notification) {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        row.add_css_class("notification-row");
        row.set_hexpand(true);
        row.set_margin_top(8);
        row.set_margin_bottom(8);
        row.set_margin_start(8);
        row.set_margin_end(8);
        if let Some(image) = notification_icon(&notif.app_icon) {
            row.append(&image);
        }

        let text_col = gtk::Box::new(gtk::Orientation::Vertical, 2);
        text_col.set_hexpand(true);
        let title = gtk::Label::new(Some(&notif.summary));
        title.set_halign(gtk::Align::Start);
        title.set_hexpand(true);
        title.set_ellipsize(gtk::pango::EllipsizeMode::End);
        title.set_max_width_chars(32);
        title.add_css_class("notification-title");
        text_col.append(&title);
        let body = gtk::Label::new(Some(&notif.body));
        body.set_halign(gtk::Align::Start);
        body.set_hexpand(true);
        body.set_wrap(true);
        body.set_max_width_chars(36);
        body.add_css_class("notification-body");
        text_col.append(&body);
        if let Some(actions) =
            build_action_row(notif, &self.action_invoker(notif.id))
        {
            text_col.append(&actions);
        }
        row.append(&text_col);

        let close = gtk::Button::from_icon_name("window-close-symbolic");
        close.add_css_class("notification-close");
        close.set_halign(gtk::Align::End);
        close.set_valign(gtk::Align::Start);
        close.set_tooltip_text(Some("Dismiss"));
        let close_fn = self.close_invoker(notif.id);
        close.connect_clicked(move |_| close_fn());
        attach_hover_reveal(&row, &close);
        row.append(&close);

        self.drawer_rows.borrow_mut().push((notif.id, row.clone()));
        self.drawer_count.set(self.drawer_count.get() + 1);
        self.drawer_empty.set_visible(false);
        self.drawer_box.append(&row);
    }

    fn show_toast(&self, notif: &Notification) {
        // Clear previous toast content
        while let Some(child) = self.toast_box.first_child() {
            self.toast_box.remove(&child);
        }

        let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        row.add_css_class("notification-row");
        row.set_hexpand(true);
        row.set_margin_top(8);
        row.set_margin_bottom(8);
        row.set_margin_start(8);
        row.set_margin_end(8);
        if let Some(image) = notification_icon(&notif.app_icon) {
            row.append(&image);
        }

        let text_col = gtk::Box::new(gtk::Orientation::Vertical, 2);
        text_col.set_hexpand(true);
        let title = gtk::Label::new(Some(&notif.summary));
        title.set_halign(gtk::Align::Start);
        title.set_hexpand(true);
        title.set_ellipsize(gtk::pango::EllipsizeMode::End);
        title.set_max_width_chars(36);
        title.add_css_class("notification-title");
        text_col.append(&title);
        let body = gtk::Label::new(Some(&notif.body));
        body.set_halign(gtk::Align::Start);
        body.set_hexpand(true);
        body.set_wrap(true);
        body.set_lines(4);
        body.set_ellipsize(gtk::pango::EllipsizeMode::End);
        body.set_max_width_chars(42);
        body.add_css_class("notification-body");
        text_col.append(&body);
        if let Some(actions) =
            build_action_row(notif, &self.action_invoker(notif.id))
        {
            text_col.append(&actions);
        }
        row.append(&text_col);

        let close = gtk::Button::from_icon_name("window-close-symbolic");
        close.add_css_class("notification-close");
        close.set_halign(gtk::Align::End);
        close.set_valign(gtk::Align::Start);
        close.set_tooltip_text(Some("Dismiss"));
        let close_fn = self.close_invoker(notif.id);
        close.connect_clicked(move |_| close_fn());
        attach_hover_reveal(&row, &close);
        row.append(&close);

        self.toast_box.append(&row);
        self.toast_current_id.set(notif.id);
        self.toast_generation
            .set(self.toast_generation.get().wrapping_add(1));
        self.toast_window.set_visible(true);
    }
}

/// macOS 27 keeps the dismiss button hidden until the notification card is
/// hovered.
fn attach_hover_reveal(row: &gtk::Box, close: &gtk::Button) {
    close.set_opacity(0.0);
    let motion = gtk::EventControllerMotion::new();
    let row_h = row.clone();
    let close_h = close.clone();
    motion.connect_enter(move |_, _, _| {
        row_h.add_css_class("hovered");
        close_h.set_opacity(1.0);
    });
    let row_h = row.clone();
    let close_h = close.clone();
    motion.connect_leave(move |_| {
        row_h.remove_css_class("hovered");
        close_h.set_opacity(0.0);
    });
    row.add_controller(motion);
}

fn notification_icon(name: &str) -> Option<gtk::Image> {
    if name.is_empty() {
        return None;
    }
    let image = if name.starts_with('/') && std::path::Path::new(name).is_file() {
        gtk::Image::from_file(name)
    } else {
        gtk::Image::from_icon_name(name)
    };
    image.set_pixel_size(24);
    Some(image)
}

fn build_action_row(
    notif: &Notification,
    invoke: &Rc<dyn Fn(String)>,
) -> Option<gtk::Box> {
    let valid: Vec<&(String, String)> = notif
        .actions
        .iter()
        .filter(|(id, _)| !id.is_empty())
        .collect();
    if valid.is_empty() {
        return None;
    }
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    row.add_css_class("notification-actions");
    row.set_halign(gtk::Align::Start);
    for (id, label) in valid {
        let text = if label.trim().is_empty() {
            if id == "default" {
                "Open"
            } else {
                id.as_str()
            }
        } else {
            label.as_str()
        };
        let button = gtk::Button::with_label(text);
        button.add_css_class("notification-action");
        let invoke = Rc::clone(invoke);
        let id = id.clone();
        button.connect_clicked(move |_| invoke(id.clone()));
        row.append(&button);
    }
    Some(row)
}

#[allow(clippy::too_many_arguments)]
fn close_notification_ui(
    id: u32,
    reason: u32,
    drawer_box: &gtk::Box,
    drawer_rows: &Rc<RefCell<Vec<(u32, gtk::Box)>>>,
    drawer_empty: &gtk::Label,
    drawer_count: &Rc<Cell<usize>>,
    notifications: &Rc<RefCell<Vec<Notification>>>,
    toast_window: &gtk::Window,
    toast_current_id: &Rc<Cell<u32>>,
    toast_generation: &Rc<Cell<u64>>,
    signal_tx: &async_channel::Sender<NotificationSignal>,
) {
    remove_drawer_row(
        id,
        drawer_box,
        drawer_rows,
        drawer_empty,
        drawer_count,
    );
    if toast_current_id.get() == id {
        toast_current_id.set(0);
        toast_generation.set(toast_generation.get().wrapping_add(1));
        toast_window.set_visible(false);
    }
    notifications.borrow_mut().retain(|n| n.id != id);
    let _ = signal_tx.try_send(NotificationSignal::Closed { id, reason });
}

fn remove_drawer_row(
    id: u32,
    drawer_box: &gtk::Box,
    drawer_rows: &Rc<RefCell<Vec<(u32, gtk::Box)>>>,
    drawer_empty: &gtk::Label,
    drawer_count: &Rc<Cell<usize>>,
) {
    let mut rows = drawer_rows.borrow_mut();
    let before = rows.len();
    rows.retain(|(row_id, row)| {
        if *row_id == id {
            drawer_box.remove(row);
            false
        } else {
            true
        }
    });
    let removed = before.saturating_sub(rows.len());
    if removed > 0 {
        let remaining = drawer_count.get().saturating_sub(removed);
        drawer_count.set(remaining);
        if remaining == 0 {
            drawer_empty.set_visible(true);
        }
    }
}

/// `org.freedesktop.Notifications` actions are a flat array of `(id, label)`
/// pairs. Pair them defensively; ignore empty IDs and dangling labels.
fn parse_actions(raw: &[String]) -> Vec<(String, String)> {
    raw.chunks_exact(2)
        .filter_map(|pair| {
            let id = pair[0].trim();
            if id.is_empty() {
                None
            } else {
                Some((id.to_string(), pair[1].clone()))
            }
        })
        .collect()
}

/// D-Bus `org.freedesktop.Notifications` interface implementation.
#[derive(Debug)]
pub struct NotificationServer {
    pub cmd_tx: async_channel::Sender<crate::state::ShellCommand>,
    pub close_tx: async_channel::Sender<u32>,
}

#[zbus::interface(name = "org.freedesktop.Notifications")]
impl NotificationServer {
    async fn notify(
        &self,
        app_name: &str,
        replaces_id: u32,
        app_icon: &str,
        summary: &str,
        body: &str,
        actions: Vec<String>,
        _hints: HashMap<String, OwnedValue>,
        expire_timeout: i32,
    ) -> u32 {
        use std::sync::atomic::{AtomicU32, Ordering};
        static NEXT_ID: AtomicU32 = AtomicU32::new(1);
        let id = if replaces_id != 0 {
            let _ = NEXT_ID.fetch_max(replaces_id.saturating_add(1), Ordering::Relaxed);
            replaces_id
        } else {
            NEXT_ID.fetch_add(1, Ordering::Relaxed)
        };
        let parsed_actions = parse_actions(&actions);
        let _ = self.cmd_tx.try_send(crate::state::ShellCommand::Notification {
            id,
            replaces_id,
            app_name: app_name.to_string(),
            summary: summary.to_string(),
            body: body.to_string(),
            icon: app_icon.to_string(),
            actions: parsed_actions,
            expire_timeout,
        });
        id
    }

    async fn close_notification(&self, id: u32) {
        let _ = self.close_tx.send(id).await;
    }

    async fn get_capabilities(&self) -> Vec<String> {
        vec![
            "body".to_string(),
            "actions".to_string(),
            "icon".to_string(),
        ]
    }

    async fn get_server_information(&self) -> (String, String, String, String) {
        (
            "Tackintosh Shell".to_string(),
            "Tackintosh".to_string(),
            "0.1.0".to_string(),
            "1.2".to_string(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::parse_actions;

    #[test]
    fn notification_actions_pair_ids_and_labels() {
        let raw = vec![
            "default".to_string(),
            "Open".to_string(),
            "reply".to_string(),
            "Reply".to_string(),
            "".to_string(),
            "ignored".to_string(),
            "dangling".to_string(),
        ];
        assert_eq!(
            parse_actions(&raw),
            vec![
                ("default".to_string(), "Open".to_string()),
                ("reply".to_string(), "Reply".to_string()),
            ]
        );
    }
}
