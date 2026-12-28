//! Classic full-screen Launchpad (`Layer::Top`, 5×7 paged grid).
//!
//! Supports 280ms zoom-and-blur open/close, 1:1 trackpad pinch, horizontal
//! swipe / scroll / arrow pagination with overscroll bounce, folders with
//! editable titles, long-press/Alt jiggle mode, drag reorder/folder creation,
//! and persistence to `~/.config/tackintosh-shell/launchpad.json`.

use crate::apps::{self, AppRegistry};
use crate::config::{apply_glass_classes, Config, LaunchpadFolder};
use crate::state::{ShellCommand, ShellState};
use async_channel::Sender as AsyncSender;
use gtk4 as gtk;
use gtk4::prelude::*;
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use serde::{Deserialize, Serialize};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

const PAGE_COLS: i32 = 7;
const PAGE_ROWS: i32 = 5;
const PAGE_SIZE: usize = (PAGE_COLS * PAGE_ROWS) as usize;
const BASE_ICON_PX: i32 = 64;
const ZOOM_MS: u64 = 280;
const ZOOM_OPEN_FROM: f32 = 1.14;
const ZOOM_CLOSE_TO: f32 = 1.12;
const FOLDER_MARKER: &str = "[folder] ";

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct LaunchpadLayout {
    #[serde(default)]
    order: Vec<String>,
    #[serde(default)]
    folders: Vec<LaunchpadFolder>,
}

fn launchpad_layout_path() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("/home/alam/.config"))
        .join("tackintosh-shell")
        .join("launchpad.json")
}

fn load_launchpad_layout(config: &Config) -> Option<LaunchpadLayout> {
    let path = launchpad_layout_path();
    std::fs::read_to_string(&path)
        .ok()
        .and_then(|content| serde_json::from_str::<LaunchpadLayout>(&content).ok())
        .or_else(|| {
            if config.launchpad_order.is_empty() && config.launchpad_folders.is_empty() {
                None
            } else {
                Some(LaunchpadLayout {
                    order: config.launchpad_order.clone(),
                    folders: config.launchpad_folders.clone(),
                })
            }
        })
}

fn save_launchpad_layout(state: &Rc<RefCell<ShellState>>) {
    let layout = {
        let s = state.borrow();
        LaunchpadLayout {
            order: s.config.launchpad_order.clone(),
            folders: s.config.launchpad_folders.clone(),
        }
    };
    let mut cfg = {
        let s = state.borrow();
        s.config.clone()
    };
    cfg.launchpad_order = layout.order.clone();
    cfg.launchpad_folders = layout.folders.clone();
    let _ = cfg.save();
    let path = launchpad_layout_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(content) = serde_json::to_string_pretty(&layout) {
        let _ = std::fs::write(path, content);
    }
}

/// Shared context passed to tile/folder builders.
#[derive(Clone)]
struct GridCtx {
    state: Rc<RefCell<ShellState>>,
    apps: AppRegistry,
    cmd_tx: AsyncSender<ShellCommand>,
    folder_popovers: Rc<RefCell<Vec<gtk::Popover>>>,
    edit_mode: Rc<Cell<bool>>,
    root: gtk::Box,
}

impl GridCtx {
    fn request_rebuild(&self) {
        let _ = self.cmd_tx.try_send(ShellCommand::RebuildUI);
    }

    fn save(&self) {
        save_launchpad_layout(&self.state);
    }
}

pub struct Launchpad {
    pub window: gtk::Window,
    pub entry: gtk::Entry,
    root: gtk::Box,
    viewport: gtk::Box,
    dots_box: gtk::Box,
    ctx: GridCtx,
    visible: bool,
    pending_hide: Rc<Cell<bool>>,
    anim_gen: Rc<Cell<u64>>,
    pinch_active: Rc<Cell<bool>>,
}

impl Launchpad {
    pub fn new(
        _display: &gtk::gdk::Display,
        monitor: &gtk::gdk::Monitor,
        state: Rc<RefCell<ShellState>>,
        apps: AppRegistry,
        cmd_tx: AsyncSender<ShellCommand>,
    ) -> Self {
        let window = gtk::Window::new();
        window.set_decorated(false);

        // Layer-shell MUST be initialised before present()/realize().
        window.init_layer_shell();
        // Full-screen overlay below the dock (dock uses Layer::Overlay).
        window.set_layer(Layer::Top);
        window.set_exclusive_zone(-1);
        window.set_anchor(Edge::Top, true);
        window.set_anchor(Edge::Bottom, true);
        window.set_anchor(Edge::Left, true);
        window.set_anchor(Edge::Right, true);
        window.set_keyboard_mode(KeyboardMode::None);
        window.set_monitor(monitor);

        let config = state.borrow().config.clone();
        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        root.add_css_class("tackintosh-launchpad-overlay");
        root.add_css_class("launchpad-backdrop");
        apply_glass_classes(&root, &config);
        root.set_hexpand(true);
        root.set_vexpand(true);
        window.set_child(Some(&root));

        // Centered frosted search pill with a leading magnifier glyph.
        let search_row = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        search_row.set_halign(gtk::Align::Center);
        search_row.set_valign(gtk::Align::Start);
        search_row.set_margin_top(28);
        let search_box = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        search_box.add_css_class("launchpad-search-box");
        search_box.set_halign(gtk::Align::Center);
        search_box.set_valign(gtk::Align::Center);
        let search_icon = gtk::Image::from_icon_name("edit-find-symbolic");
        search_icon.set_pixel_size(15);
        search_icon.add_css_class("launchpad-search-icon");
        search_icon.set_valign(gtk::Align::Center);
        search_box.append(&search_icon);
        let entry = gtk::Entry::new();
        entry.set_placeholder_text(Some("Search"));
        entry.add_css_class("launchpad-search-input");
        entry.set_width_chars(26);
        entry.set_hexpand(true);
        search_box.append(&entry);
        search_row.append(&search_box);
        root.append(&search_row);

        // Paginated 7x5 grid.
        let viewport = gtk::Box::new(gtk::Orientation::Vertical, 0);
        viewport.add_css_class("launchpad-grid-container");
        viewport.set_hexpand(true);
        viewport.set_vexpand(true);
        viewport.set_halign(gtk::Align::Center);
        viewport.set_valign(gtk::Align::Center);
        viewport.set_margin_bottom(24);
        root.append(&viewport);

        // Pagination dots sit above the floating dock.
        let dots_box = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        dots_box.set_halign(gtk::Align::Center);
        dots_box.set_valign(gtk::Align::End);
        dots_box.set_margin_bottom(96);
        root.append(&dots_box);

        let pending_hide = Rc::new(Cell::new(false));
        let anim_gen = Rc::new(Cell::new(0u64));
        let edit_mode = Rc::new(Cell::new(false));
        let pinch_active = Rc::new(Cell::new(false));
        let folder_popovers: Rc<RefCell<Vec<gtk::Popover>>> = Rc::new(RefCell::new(Vec::new()));

        let ctx = GridCtx {
            state: state.clone(),
            apps: apps.clone(),
            cmd_tx: cmd_tx.clone(),
            folder_popovers: folder_popovers.clone(),
            edit_mode: edit_mode.clone(),
            root: root.clone(),
        };

        // ---- Escape / Alt / Left / Right ----
        let key_window = window.clone();
        let key_root = root.clone();
        let key_viewport = viewport.clone();
        let key_dots = dots_box.clone();
        let key_pending = pending_hide.clone();
        let key_gen = anim_gen.clone();
        let key_edit = edit_mode.clone();
        let key_entry = entry.clone();
        let key_ctx = ctx.clone();
        let key_controller = gtk::EventControllerKey::new();
        key_controller.set_propagation_phase(gtk::PropagationPhase::Capture);
        key_controller.connect_key_pressed(move |_, keyval, _, _| {
            match keyval {
                gtk::gdk::Key::Escape => {
                    if key_edit.get() {
                        set_edit_mode(&key_ctx, false);
                        return gtk::glib::Propagation::Stop;
                    }
                    animate_hide(
                        &key_window,
                        &key_root,
                        &key_viewport,
                        &key_pending,
                        &key_gen,
                        &key_entry,
                    );
                    gtk::glib::Propagation::Stop
                }
                gtk::gdk::Key::Alt_L | gtk::gdk::Key::Alt_R => {
                    set_edit_mode(&key_ctx, !key_edit.get());
                    gtk::glib::Propagation::Stop
                }
                gtk::gdk::Key::Left => {
                    paginate(&key_viewport, &key_dots, -1);
                    gtk::glib::Propagation::Stop
                }
                gtk::gdk::Key::Right => {
                    paginate(&key_viewport, &key_dots, 1);
                    gtk::glib::Propagation::Stop
                }
                _ => gtk::glib::Propagation::Proceed,
            }
        });
        window.add_controller(key_controller);

        // ---- Click outside closes (or exits jiggle mode) ----
        let click_window = window.clone();
        let click_viewport = viewport.clone();
        let click_pending = pending_hide.clone();
        let click_gen = anim_gen.clone();
        let click_entry = entry.clone();
        let click_ctx = ctx.clone();
        let click_gesture = gtk::GestureClick::new();
        click_gesture.set_propagation_phase(gtk::PropagationPhase::Bubble);
        click_gesture.connect_pressed(move |_, _, x, y| {
            if let Some(widget) = click_window.pick(x, y, gtk::PickFlags::DEFAULT) {
                let mut current = Some(widget);
                while let Some(w) = current {
                    if w.has_css_class("launchpad-folder-card")
                        || w.has_css_class("launchpad-search-box")
                        || w.has_css_class("launchpad-folder-popover")
                        || w.has_css_class("launchpad-app-tile")
                        || w.has_css_class("launchpad-page-dot")
                        || w.has_css_class("launchpad-drop-cell")
                        || w.downcast_ref::<gtk::Entry>().is_some()
                    {
                        return;
                    }
                    current = w.parent();
                }
            }
            if click_ctx.edit_mode.get() {
                set_edit_mode(&click_ctx, false);
                return;
            }
            animate_hide(
                &click_window,
                &click_ctx.root,
                &click_viewport,
                &click_pending,
                &click_gen,
                &click_entry,
            );
        });
        window.add_controller(click_gesture);

        // ---- 1:1 pinch-to-close ----
        let zoom = gtk::GestureZoom::new();
        zoom.set_propagation_phase(gtk::PropagationPhase::Capture);
        {
            let active = pinch_active.clone();
            let vp = viewport.clone();
            let rt = root.clone();
            zoom.connect_scale_changed(move |_, scale| {
                if scale <= 0.98 || scale >= 1.02 {
                    active.set(true);
                    // Pinch out (scale < 1) shrinks/fades toward close; pinch in
                    // (scale > 1) gently enlarges the grid before release.
                    let progress = ((1.0 - scale) / 0.18).clamp(0.0, 1.0) as f32;
                    let ease = 1.0 - (1.0 - progress).powi(3);
                    let zoom_scale = 1.0 + (ZOOM_CLOSE_TO - 1.0) * ease;
                    apply_grid_scale(&vp, zoom_scale);
                    rt.set_opacity((1.0 - ease * 0.92) as f64);
                }
            });
        }
        {
            let active = pinch_active.clone();
            let win = window.clone();
            let rt = root.clone();
            let vp = viewport.clone();
            let entry_c = entry.clone();
            let pending = pending_hide.clone();
            let gen = anim_gen.clone();
            zoom.connect_end(move |_, _| {
                if !active.get() {
                    return;
                }
                active.set(false);
                if rt.opacity() < 0.72 {
                    animate_hide(&win, &rt, &vp, &pending, &gen, &entry_c);
                } else {
                    apply_grid_scale(&vp, 1.0);
                    rt.set_opacity(1.0);
                }
            });
        }
        {
            let active = pinch_active.clone();
            let vp = viewport.clone();
            let rt = root.clone();
            zoom.connect_cancel(move |_, _| {
                active.set(false);
                apply_grid_scale(&vp, 1.0);
                rt.set_opacity(1.0);
            });
        }
        root.add_controller(zoom);

        // ---- Horizontal swipe with rubber-band overscroll bounce ----
        let swipe_viewport = viewport.clone();
        let swipe_dots = dots_box.clone();
        let swipe = gtk::GestureSwipe::new();
        swipe.set_propagation_phase(gtk::PropagationPhase::Bubble);
        swipe.connect_swipe(move |_, velocity_x, _| {
            let dir = if velocity_x < -80.0 { 1 } else if velocity_x > 80.0 { -1 } else { return };
            paginate_bounce(&swipe_viewport, &swipe_dots, dir, velocity_x);
        });
        viewport.add_controller(swipe);

        // ---- Horizontal scroll + vertical wheel pagination ----
        let scroll_viewport = viewport.clone();
        let scroll_dots = dots_box.clone();
        let scroll_controller = gtk::EventControllerScroll::new(
            gtk::EventControllerScrollFlags::VERTICAL
                | gtk::EventControllerScrollFlags::HORIZONTAL,
        );
        scroll_controller.set_propagation_phase(gtk::PropagationPhase::Bubble);
        scroll_controller.connect_scroll(move |_, dx, dy| {
            let dir = if dx.abs() > dy.abs() {
                if dx > 0.5 { 1 } else if dx < -0.5 { -1 } else { 0 }
            } else if dy > 0.5 {
                1
            } else if dy < -0.5 {
                -1
            } else {
                0
            };
            if dir == 0 {
                return gtk::glib::Propagation::Proceed;
            }
            paginate_bounce(&scroll_viewport, &scroll_dots, dir, dx + dy);
            gtk::glib::Propagation::Stop
        });
        viewport.add_controller(scroll_controller);

        // ---- Live search filtering ----
        let filter_viewport = viewport.clone();
        let filter_dots = dots_box.clone();
        let filter_ctx = ctx.clone();
        entry.connect_changed(move |e| {
            let config = filter_ctx.state.borrow().config.clone();
            let mut fps = filter_ctx.folder_popovers.borrow_mut();
            rebuild_pages(
                &filter_viewport,
                &filter_dots,
                &config,
                e.text().to_string(),
                &filter_ctx,
                &mut fps,
            );
        });

        // Enter launches the first matching app tile.
        let activate_viewport = viewport.clone();
        entry.connect_activate(move |_| {
            for page in box_children(&activate_viewport) {
                if !page.is_visible() {
                    continue;
                }
                if let Some(grid) = page.downcast_ref::<gtk::Grid>() {
                    let mut child = grid.first_child();
                    while let Some(c) = child {
                        if let Some(btn) = c.downcast_ref::<gtk::Button>() {
                            if btn.has_css_class("launchpad-app-tile") {
                                btn.emit_clicked();
                                return;
                            }
                        }
                        child = c.next_sibling();
                    }
                }
            }
        });

        Self {
            window,
            entry,
            root,
            viewport,
            dots_box,
            ctx,
            visible: false,
            pending_hide,
            anim_gen,
            pinch_active,
        }
    }

    /// Attach a 1:1 pinch-to-open gesture on a full-screen desktop surface.
    pub fn attach_open_pinch(lp: &Rc<RefCell<Self>>, target: &gtk::Window) {
        let lp = lp.clone();
        let zoom = gtk::GestureZoom::new();
        zoom.set_propagation_phase(gtk::PropagationPhase::Capture);
        let active = Rc::new(Cell::new(false));
        let active_changed = active.clone();
        let active_end = active.clone();
        let lp_changed = lp.clone();
        zoom.connect_scale_changed(move |_, scale| {
            if scale > 1.02 {
                let progress = ((scale - 1.0) / 0.16).clamp(0.0, 1.0) as f32;
                active_changed.set(true);
                let mut app = lp_changed.borrow_mut();
                if !app.window.is_visible() {
                    app.present_window();
                }
                app.set_zoom_progress(progress);
            }
        });
        let lp_end = lp.clone();
        zoom.connect_end(move |_, _| {
            if !active_end.get() {
                return;
            }
            active_end.set(false);
            let mut app = lp_end.borrow_mut();
            // Commit to fully open if pinched far enough; otherwise close.
            if app.root.opacity() >= 0.45 {
                let from = app.root.opacity() as f32;
                app.animate_open_from(from);
            } else {
                app.hide_immediate();
            }
        });
        let lp_cancel = lp.clone();
        zoom.connect_cancel(move |_, _| {
            active.set(false);
            let mut app = lp_cancel.borrow_mut();
            if app.window.is_visible() {
                app.animate_open();
            } else {
                app.hide_immediate();
            }
        });
        target.add_controller(zoom);
    }

    pub fn is_visible(&self) -> bool {
        self.window.is_visible()
    }

    fn present_window(&mut self) {
        self.pending_hide.set(false);
        self.anim_gen.set(self.anim_gen.get() + 1);
        self.window.set_keyboard_mode(KeyboardMode::Exclusive);
        self.window.set_visible(true);
        self.window.present();
        self.visible = true;
        self.rebuild();
        self.entry.grab_focus();
    }

    pub fn show(&mut self) {
        self.present_window();
        self.animate_open();
    }

    pub fn hide(&mut self) {
        if !self.window.is_visible() {
            return;
        }
        animate_hide(
            &self.window,
            &self.root,
            &self.viewport,
            &self.pending_hide,
            &self.anim_gen,
            &self.entry,
        );
    }

    pub fn hide_immediate(&mut self) {
        self.anim_gen.set(self.anim_gen.get() + 1);
        hide_window(&self.window);
        self.visible = false;
        self.pending_hide.set(false);
        self.pinch_active.set(false);
        self.entry.set_text("");
        set_edit_mode(&self.ctx, false);
        self.root.set_opacity(1.0);
        apply_grid_scale(&self.viewport, 1.0);
        self.viewport.set_margin_top(0);
    }

    pub fn toggle(&mut self) {
        if self.window.is_visible() {
            self.hide();
        } else {
            self.show();
        }
    }

    /// Map a 0..1 progress value to the 1.14 -> 1.0 zoom + fade.
    fn set_zoom_progress(&self, progress: f32) {
        let e = 1.0 - (1.0 - progress.clamp(0.0, 1.0)).powi(3);
        let scale = ZOOM_OPEN_FROM - (ZOOM_OPEN_FROM - 1.0) * e;
        self.root.set_opacity(e as f64);
        apply_grid_scale(&self.viewport, scale);
        self.viewport.set_margin_top(((1.0 - e) * 24.0) as i32);
    }

    fn animate_open(&self) {
        self.animate_open_from(0.0);
    }

    /// Continue the open zoom from an existing opacity (used by pinch-to-open).
    fn animate_open_from(&self, start_opacity: f32) {
        let gen = self.anim_gen.get() + 1;
        self.anim_gen.set(gen);
        self.pending_hide.set(false);
        let start_e = start_opacity.clamp(0.0, 1.0);
        let root = self.root.clone();
        let viewport = self.viewport.clone();
        let anim_gen = self.anim_gen.clone();
        let start = std::time::Instant::now();
        gtk::glib::timeout_add_local(std::time::Duration::from_millis(16), move || {
            if anim_gen.get() != gen {
                return gtk::glib::ControlFlow::Break;
            }
            let t = (start.elapsed().as_secs_f32() * 1000.0 / ZOOM_MS as f32).min(1.0);
            let e = start_e + (1.0 - start_e) * (1.0 - (1.0 - t).powi(3));
            let scale = ZOOM_OPEN_FROM - (ZOOM_OPEN_FROM - 1.0) * e;
            root.set_opacity(e as f64);
            apply_grid_scale(&viewport, scale);
            viewport.set_margin_top(((1.0 - e) * 24.0) as i32);
            if t >= 1.0 {
                root.set_opacity(1.0);
                apply_grid_scale(&viewport, 1.0);
                viewport.set_margin_top(0);
                return gtk::glib::ControlFlow::Break;
            }
            gtk::glib::ControlFlow::Continue
        });
    }

    /// Rebuild from persisted layout, config, app registry and search text.
    pub fn rebuild(&mut self) {
        {
            let mut s = self.ctx.state.borrow_mut();
            if let Some(layout) = load_launchpad_layout(&s.config) {
                s.config.launchpad_order = layout.order;
                s.config.launchpad_folders = layout.folders;
            }
        }
        let config = self.ctx.state.borrow().config.clone();
        apply_glass_classes(&self.root, &config);
        let mut fps = self.ctx.folder_popovers.borrow_mut();
        rebuild_pages(
            &self.viewport,
            &self.dots_box,
            &config,
            self.entry.text().to_string(),
            &self.ctx,
            &mut fps,
        );
    }

    pub fn apply_glass(&self, config: &Config) {
        apply_glass_classes(&self.root, config);
    }
}

fn hide_window(window: &gtk::Window) {
    window.set_keyboard_mode(KeyboardMode::None);
    window.set_visible(false);
}

/// 280ms reverse zoom-and-fade close. Generation token cancels stale runs.
fn animate_hide(
    window: &gtk::Window,
    root: &gtk::Box,
    viewport: &gtk::Box,
    pending_hide: &Rc<Cell<bool>>,
    anim_gen: &Rc<Cell<u64>>,
    entry: &gtk::Entry,
) {
    if pending_hide.get() || !window.is_visible() {
        return;
    }
    let gen = anim_gen.get() + 1;
    anim_gen.set(gen);
    pending_hide.set(true);
    let start_opacity = root.opacity() as f32;
    let window = window.clone();
    let root = root.clone();
    let viewport = viewport.clone();
    let entry = entry.clone();
    let pending_hide = pending_hide.clone();
    let anim_gen = anim_gen.clone();
    let start = std::time::Instant::now();
    gtk::glib::timeout_add_local(std::time::Duration::from_millis(16), move || {
        if anim_gen.get() != gen {
            return gtk::glib::ControlFlow::Break;
        }
        let t = (start.elapsed().as_secs_f32() * 1000.0 / ZOOM_MS as f32).min(1.0);
        let e = 1.0 - (1.0 - t).powi(3);
        let scale = 1.0 + (ZOOM_CLOSE_TO - 1.0) * e;
        root.set_opacity((start_opacity * (1.0 - e)).max(0.0) as f64);
        apply_grid_scale(&viewport, scale);
        viewport.set_margin_top((18.0 * e) as i32);
        if t >= 1.0 {
            hide_window(&window);
            root.set_opacity(1.0);
            apply_grid_scale(&viewport, 1.0);
            viewport.set_margin_top(0);
            entry.set_text("");
            pending_hide.set(false);
            return gtk::glib::ControlFlow::Break;
        }
        gtk::glib::ControlFlow::Continue
    });
}

/// Scale the visible grid's icons, tile boxes and spacing for the zoom timeline.
fn apply_grid_scale(viewport: &gtk::Box, scale: f32) {
    for page in box_children(viewport) {
        if !page.is_visible() {
            continue;
        }
        let Some(grid) = page.downcast_ref::<gtk::Grid>() else { continue };
        grid.set_column_spacing((18.0 * scale).round().max(0.0) as u32);
        grid.set_row_spacing((18.0 * scale).round().max(0.0) as u32);
        let mut child = grid.first_child();
        while let Some(w) = child {
            if let Some(btn) = w.downcast_ref::<gtk::Button>() {
                btn.set_size_request(
                    (112.0 * scale).round() as i32,
                    (104.0 * scale).round() as i32,
                );
                scale_widget_icon(&btn.clone().upcast(), scale);
            }
            child = w.next_sibling();
        }
    }
}

fn scale_widget_icon(widget: &gtk::Widget, scale: f32) {
    let base = widget.widget_name().parse::<i32>().unwrap_or(BASE_ICON_PX).max(8);
    let target = (base as f32 * scale).round() as i32;
    if let Some(img) = widget.downcast_ref::<gtk::Image>() {
        img.set_pixel_size(target.max(8));
        return;
    }
    if widget.has_css_class("app-icon-fallback") || widget.has_css_class("app-icon-squircle") {
        widget.set_size_request(target.max(8), target.max(8));
        let mut child = widget.first_child();
        while let Some(c) = child {
            scale_widget_icon(&c, scale);
            child = c.next_sibling();
        }
        return;
    }
    let mut child = widget.first_child();
    while let Some(c) = child {
        scale_widget_icon(&c, scale);
        child = c.next_sibling();
    }
}

/// Jiggle mode alternates small margin classes on tiles (GTK4 CSS has no
/// @keyframes); a GTK timeout drives the wobble at ~140ms.
fn set_edit_mode(ctx: &GridCtx, on: bool) {
    if ctx.edit_mode.get() == on {
        return;
    }
    ctx.edit_mode.set(on);
    if on {
        ctx.root.add_css_class("jiggle-mode");
    } else {
        ctx.root.remove_css_class("jiggle-mode");
    }
    let edit = ctx.edit_mode.clone();
    let root = ctx.root.clone();
    ctx.request_rebuild();
    if !on {
        return;
    }
    let phase = Rc::new(Cell::new(false));
    gtk::glib::timeout_add_local(std::time::Duration::from_millis(140), move || {
        if !edit.get() {
            root.remove_css_class("jiggle-mode");
            return gtk::glib::ControlFlow::Break;
        }
        let a = !phase.get();
        phase.set(a);
        let mut page = root.first_child();
        while let Some(w) = page {
            if w.has_css_class("launchpad-grid-container") {
                let mut child = w.first_child();
                while let Some(tile) = child {
                    if tile.has_css_class("launchpad-app-tile")
                        || tile.has_css_class("launchpad-folder-card")
                    {
                        let even = ((tile.as_ptr() as usize) & 2) == 0;
                        let jiggle_a = even == a;
                        if jiggle_a {
                            tile.add_css_class("jiggle-a");
                            tile.remove_css_class("jiggle-b");
                        } else {
                            tile.add_css_class("jiggle-b");
                            tile.remove_css_class("jiggle-a");
                        }
                    }
                    child = tile.next_sibling();
                }
            }
            page = w.next_sibling();
        }
        gtk::glib::ControlFlow::Continue
    });
}

/// Children of a box, in order.
fn box_children(box_: &gtk::Box) -> Vec<gtk::Widget> {
    let mut out = Vec::new();
    let mut child = box_.first_child();
    while let Some(c) = child {
        out.push(c.clone());
        child = c.next_sibling();
    }
    out
}

fn page_count(viewport: &gtk::Box) -> usize {
    box_children(viewport).len()
}

fn page_position(viewport: &gtk::Box) -> usize {
    box_children(viewport)
        .into_iter()
        .position(|c| c.is_visible())
        .unwrap_or(0)
}

fn set_page_position(viewport: &gtk::Box, position: usize) {
    for (i, child) in box_children(viewport).into_iter().enumerate() {
        child.set_visible(i == position);
    }
}

fn update_dots_from_viewport(viewport: &gtk::Box, dots_box: &gtk::Box) {
    let position = page_position(viewport);
    for (i, child) in box_children(dots_box).into_iter().enumerate() {
        if let Some(dot) = child.downcast_ref::<gtk::Button>() {
            if i == position {
                dot.add_css_class("active");
            } else {
                dot.remove_css_class("active");
            }
        }
    }
}

fn paginate(viewport: &gtk::Box, dots_box: &gtk::Box, dir: i32) -> i32 {
    let n = page_count(viewport);
    if n <= 1 {
        return 0;
    }
    let pos = page_position(viewport) as i32;
    let next = (pos + dir).clamp(0, n as i32 - 1);
    if next != pos {
        set_page_position(viewport, next as usize);
        update_dots_from_viewport(viewport, dots_box);
    }
    next - pos
}

fn paginate_bounce(viewport: &gtk::Box, dots_box: &gtk::Box, dir: i32, delta: f64) {
    let moved = paginate(viewport, dots_box, dir);
    if moved == 0 {
        // Rubber-band overscroll bounce.
        let bounce = ((delta.abs() / 90.0).clamp(4.0, 22.0) * -(dir as f64)) as i32;
        viewport.set_margin_start(bounce);
        let viewport_c = viewport.clone();
        gtk::glib::timeout_add_local(std::time::Duration::from_millis(18), move || {
            viewport_c.set_margin_start(0);
            gtk::glib::ControlFlow::Break
        });
    }
}

fn ordered_ids(config: &Config, apps: &AppRegistry, search: &str) -> Vec<String> {
    let lower = search.trim().to_lowercase();
    let folder_names: Vec<String> = config
        .launchpad_folders
        .iter()
        .map(|f| f.name.clone())
        .collect();
    let mut folder_members: std::collections::HashSet<String> = std::collections::HashSet::new();
    for f in &config.launchpad_folders {
        for id in &f.desktop_ids {
            folder_members.insert(id.clone());
        }
    }

    if !lower.is_empty() {
        // Search shows matching loose apps, matching folder names, and matching
        // apps inside folders (so no application is hidden by folder grouping).
        let mut out: Vec<String> = Vec::new();
        for name in &folder_names {
            if name.to_lowercase().contains(&lower) {
                out.push(format!("{FOLDER_MARKER}{name}"));
            }
        }
        for app in apps.apps() {
            let id_lower = app.desktop_id.to_lowercase();
            let id_base = id_lower.strip_suffix(".desktop").unwrap_or(&id_lower);
            if app.name.to_lowercase().contains(&lower) || id_base.contains(&lower) {
                out.push(app.desktop_id.clone());
            }
        }
        return out;
    }

    let mut out: Vec<String> = Vec::new();
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    for id in &config.launchpad_order {
        if let Some(name) = id.strip_prefix(FOLDER_MARKER) {
            if folder_names.iter().any(|n| n == name) && seen.insert(id.clone()) {
                out.push(id.clone());
            }
        } else if !folder_members.contains(id) && seen.insert(id.clone()) && apps.find(id).is_some() {
            out.push(id.clone());
        }
    }
    for app in apps.apps() {
        if !folder_members.contains(&app.desktop_id) && seen.insert(app.desktop_id.clone()) {
            out.push(app.desktop_id.clone());
        }
    }
    for name in &folder_names {
        let marker = format!("{FOLDER_MARKER}{name}");
        if seen.insert(marker.clone()) {
            out.push(marker);
        }
    }
    out
}

fn rebuild_pages(
    viewport: &gtk::Box,
    dots_box: &gtk::Box,
    config: &Config,
    search_text: String,
    ctx: &GridCtx,
    folder_popovers: &mut Vec<gtk::Popover>,
) {
    for popover in folder_popovers.drain(..) {
        popover.popdown();
        popover.unparent();
    }
    while let Some(child) = viewport.first_child() {
        viewport.remove(&child);
    }

    let filtered = ordered_ids(config, &ctx.apps, &search_text);
    if filtered.is_empty() {
        viewport.append(&empty_page("No matching applications"));
    } else {
        for (page_idx, chunk) in filtered.chunks(PAGE_SIZE).enumerate() {
            viewport.append(&app_grid_page(chunk, page_idx * PAGE_SIZE, ctx, folder_popovers));
        }
    }
    // Only the first page is visible after a rebuild.
    set_page_position(viewport, 0);

    while let Some(child) = dots_box.first_child() {
        dots_box.remove(&child);
    }
    for i in 0..page_count(viewport) {
        let dot = gtk::Button::new();
        dot.add_css_class("launchpad-page-dot");
        dot.add_css_class("launchpad-dot");
        if i == 0 {
            dot.add_css_class("active");
        }
        let viewport_c = viewport.clone();
        let dots_c = dots_box.clone();
        dot.connect_clicked(move |_| {
            set_page_position(&viewport_c, i);
            update_dots_from_viewport(&viewport_c, &dots_c);
        });
        dots_box.append(&dot);
    }
}

fn app_grid_page(
    ids: &[String],
    start_index: usize,
    ctx: &GridCtx,
    folder_popovers: &mut Vec<gtk::Popover>,
) -> gtk::Grid {
    let grid = gtk::Grid::new();
    grid.set_column_homogeneous(true);
    grid.set_row_homogeneous(true);
    grid.set_column_spacing(18);
    grid.set_row_spacing(18);
    grid.set_halign(gtk::Align::Center);
    grid.set_valign(gtk::Align::Center);

    for index in 0..PAGE_SIZE {
        let col = (index as i32) % PAGE_COLS;
        let row = (index as i32) / PAGE_COLS;
        let global_index = start_index + index;
        if let Some(id) = ids.get(index) {
            let widget: gtk::Widget = if let Some(name) = id.strip_prefix(FOLDER_MARKER) {
                folder_card(name, ctx, folder_popovers, global_index).upcast()
            } else if let Some(app) = ctx.apps.find(id) {
                app_tile(app, ctx, global_index).upcast()
            } else {
                drop_cell(ctx, global_index).upcast()
            };
            grid.attach(&widget, col, row, 1, 1);
        } else {
            let cell = drop_cell(ctx, global_index);
            grid.attach(&cell, col, row, 1, 1);
        }
    }
    grid
}

fn empty_page(message: &str) -> gtk::Grid {
    let grid = gtk::Grid::new();
    grid.set_column_homogeneous(true);
    grid.set_row_homogeneous(true);
    grid.set_halign(gtk::Align::Center);
    grid.set_valign(gtk::Align::Center);
    let label = gtk::Label::new(Some(message));
    label.add_css_class("launchpad-app-label");
    grid.attach(&label, 3, 2, 1, 1);
    grid
}

/// Empty drop cell used for drag-reordering into a specific grid slot.
fn drop_cell(ctx: &GridCtx, global_index: usize) -> gtk::Box {
    let cell = gtk::Box::new(gtk::Orientation::Vertical, 0);
    cell.add_css_class("launchpad-drop-cell");
    cell.set_size_request(112, 104);
    cell.set_halign(gtk::Align::Center);
    cell.set_valign(gtk::Align::Center);
    let target = gtk::DropTarget::new(gtk::glib::Type::STRING, gtk::gdk::DragAction::MOVE);
    let cell_enter = cell.clone();
    let ctx_enter = ctx.clone();
    target.connect_enter(move |_, _, _| {
        if !ctx_enter.edit_mode.get() {
            return gtk::gdk::DragAction::empty();
        }
        cell_enter.add_css_class("drag-hover");
        gtk::gdk::DragAction::MOVE
    });
    let cell_hover = cell.clone();
    target.connect_leave(move |_| {
        cell_hover.remove_css_class("drag-hover");
    });
    let ctx_drop = ctx.clone();
    let cell_drop = cell.clone();
    target.connect_drop(move |_, value, _, _| {
        cell_drop.remove_css_class("drag-hover");
        if !ctx_drop.edit_mode.get() {
            return false;
        }
        let Some(src) = value.get::<String>().ok() else { return false };
        let changed = {
            let mut s = ctx_drop.state.borrow_mut();
            reorder_item(&mut s.config, &src, global_index)
        };
        if changed {
            ctx_drop.save();
            ctx_drop.request_rebuild();
        }
        true
    });
    cell.add_controller(target);
    cell
}

/// Attach a drag source carrying `id` and drag-hover highlighting.
fn attach_drag_source(button: &gtk::Button, id: &str) {
    let drag = gtk::DragSource::new();
    drag.set_actions(gtk::gdk::DragAction::MOVE);
    let drag_id = id.to_string();
    drag.connect_prepare(move |_, _, _| {
        Some(gtk::gdk::ContentProvider::for_value(&drag_id.to_value()))
    });
    button.add_controller(drag);
}

fn attach_drop_target(
    button: &gtk::Button,
    target_id: &str,
    global_index: usize,
    is_folder: bool,
    ctx: &GridCtx,
) {
    let drop = gtk::DropTarget::new(gtk::glib::Type::STRING, gtk::gdk::DragAction::MOVE);
    let btn_enter = button.clone();
    drop.connect_enter(move |_, _, _| {
        btn_enter.add_css_class("drag-hover");
        gtk::gdk::DragAction::MOVE
    });
    let btn_leave = button.clone();
    drop.connect_leave(move |_| {
        btn_leave.remove_css_class("drag-hover");
    });
    let ctx_drop = ctx.clone();
    let dst = target_id.to_string();
    let btn_drop = button.clone();
    drop.connect_drop(move |_, value, _, _| {
        btn_drop.remove_css_class("drag-hover");
        let Some(src) = value.get::<String>().ok() else {
            return false;
        };
        if src == dst {
            return false;
        }
        let changed = {
            let mut s = ctx_drop.state.borrow_mut();
            if ctx_drop.edit_mode.get() {
                reorder_item(&mut s.config, &src, global_index)
            } else if is_folder {
                add_to_folder(&mut s.config, &dst, &src)
            } else {
                create_folder_from_drop(&mut s.config, &src, &dst)
            }
        };
        if changed {
            ctx_drop.save();
            ctx_drop.request_rebuild();
        }
        true
    });
    button.add_controller(drop);
}

/// An individual app tile: 64px full-color icon + single-line ellipsized label.
fn app_tile(app: &apps::DesktopApp, ctx: &GridCtx, global_index: usize) -> gtk::Button {
    let button = gtk::Button::new();
    button.add_css_class("launchpad-app-tile");
    button.add_css_class("launchpad-app-btn");
    button.set_valign(gtk::Align::Center);
    button.set_halign(gtk::Align::Center);
    button.set_size_request(112, 104);
    button.set_tooltip_text(Some(&app.name));

    let column = gtk::Box::new(gtk::Orientation::Vertical, 6);
    column.set_halign(gtk::Align::Center);
    column.set_valign(gtk::Align::Center);
    let image = apps::icon_widget(
        app.icon.as_deref().unwrap_or(""),
        &app.name,
        BASE_ICON_PX,
        &["application-x-executable", "application-x-desktop"],
    );
    column.append(&image);
    let label = gtk::Label::new(Some(&app.name));
    label.add_css_class("launchpad-app-label");
    label.set_wrap(false);
    label.set_ellipsize(gtk::pango::EllipsizeMode::End);
    label.set_max_width_chars(16);
    label.set_halign(gtk::Align::Center);
    column.append(&label);
    button.set_child(Some(&column));

    let desktop_id = app.desktop_id.clone();
    let app_name = app.name.clone();
    let apps_clone = ctx.apps.clone();
    let edit_click = ctx.edit_mode.clone();
    button.connect_clicked(move |btn| {
        if edit_click.get() {
            return;
        }
        if let Some(app) = apps_clone.find(&desktop_id) {
            apps::launch_desktop_app(app, None);
        }
        eprintln!("tackintosh-shell: launchpad launched {}", app_name);
        if let Some(win) = btn.root().and_downcast::<gtk::Window>() {
            hide_window(&win);
        }
    });

    // Long-press (~500ms) enters jiggle/edit mode.
    let long_press = gtk::GestureLongPress::new();
    long_press.set_delay_factor(1.0);
    let ctx_lp = ctx.clone();
    long_press.connect_pressed(move |_, _, _| {
        set_edit_mode(&ctx_lp, true);
    });
    button.add_controller(long_press);

    attach_drag_source(&button, &app.desktop_id);
    attach_drop_target(&button, &app.desktop_id, global_index, false, ctx);
    button
}

/// Rounded translucent folder card with mini app icons and an expanded
/// 3×3 frosted popover with an editable title.
fn folder_card(
    name: &str,
    ctx: &GridCtx,
    folder_popovers: &mut Vec<gtk::Popover>,
    global_index: usize,
) -> gtk::Button {
    let config = ctx.state.borrow().config.clone();
    let button = gtk::Button::new();
    button.add_css_class("launchpad-folder-card");
    button.add_css_class("launchpad-folder-icon");
    button.add_css_class("liquid-glass-card");
    apply_glass_classes(&button, &config);
    button.set_valign(gtk::Align::Center);
    button.set_halign(gtk::Align::Center);
    button.set_size_request(112, 104);
    button.set_tooltip_text(Some(name));

    let marker = format!("{FOLDER_MARKER}{name}");
    let folder_apps = folder_member_apps(&config, name, &ctx.apps);

    let column = gtk::Box::new(gtk::Orientation::Vertical, 6);
    column.set_halign(gtk::Align::Center);
    column.set_valign(gtk::Align::Center);
    let icons_row = gtk::Box::new(gtk::Orientation::Horizontal, 3);
    icons_row.set_halign(gtk::Align::Center);
    for app in folder_apps.iter().take(4) {
        let image = apps::icon_widget(
            app.icon.as_deref().unwrap_or(""),
            &app.name,
            20,
            &["application-x-executable", "application-x-desktop"],
        );
        icons_row.append(&image);
    }
    column.append(&icons_row);
    let label = gtk::Label::new(Some(name));
    label.add_css_class("launchpad-app-label");
    label.set_wrap(false);
    label.set_ellipsize(gtk::pango::EllipsizeMode::End);
    label.set_max_width_chars(14);
    label.set_halign(gtk::Align::Center);
    column.append(&label);
    button.set_child(Some(&column));

    // Expanded folder card (3x3 nested grid + editable title).
    let popover = gtk::Popover::new();
    popover.set_parent(&button);
    popover.set_position(gtk::PositionType::Bottom);
    popover.set_has_arrow(false);
    let popover_box = gtk::Box::new(gtk::Orientation::Vertical, 10);
    popover_box.add_css_class("launchpad-folder-popover");
    popover_box.add_css_class("launchpad-folder-expanded");
    popover_box.add_css_class("liquid-glass-card");
    apply_glass_classes(&popover_box, &config);

    let title_entry = gtk::Entry::new();
    title_entry.set_text(name);
    title_entry.set_halign(gtk::Align::Center);
    title_entry.set_width_chars(14);
    title_entry.add_css_class("launchpad-search");
    let old_name = name.to_string();
    let ctx_rename = ctx.clone();
    title_entry.connect_activate(move |e| {
        let new_name = e.text().trim().to_string();
        if new_name.is_empty() || new_name == old_name {
            return;
        }
        let changed = {
            let mut s = ctx_rename.state.borrow_mut();
            rename_folder(&mut s.config, &old_name, &new_name)
        };
        if changed {
            ctx_rename.save();
            ctx_rename.request_rebuild();
        }
    });
    popover_box.append(&title_entry);

    let popover_grid = gtk::Grid::new();
    popover_grid.set_column_spacing(10);
    popover_grid.set_row_spacing(10);
    popover_grid.set_halign(gtk::Align::Center);
    for (index, app) in folder_apps.iter().take(9).enumerate() {
        let tile = folder_app_tile(app, ctx);
        popover_grid.attach(&tile, (index % 3) as i32, (index / 3) as i32, 1, 1);
    }
    popover_box.append(&popover_grid);
    popover.set_child(Some(&popover_box));

    let popover_clone = popover.clone();
    let edit_popup = ctx.edit_mode.clone();
    button.connect_clicked(move |_| {
        if !edit_popup.get() {
            popover_clone.popup();
        }
    });
    folder_popovers.push(popover);

    attach_drag_source(&button, &marker);
    attach_drop_target(&button, &marker, global_index, true, ctx);
    button
}

fn folder_app_tile(app: &apps::DesktopApp, ctx: &GridCtx) -> gtk::Button {
    let button = gtk::Button::new();
    button.add_css_class("launchpad-app-tile");
    button.set_size_request(80, 84);
    button.set_tooltip_text(Some(&app.name));
    let column = gtk::Box::new(gtk::Orientation::Vertical, 4);
    column.set_halign(gtk::Align::Center);
    column.set_valign(gtk::Align::Center);
    column.append(&apps::icon_widget(
        app.icon.as_deref().unwrap_or(""),
        &app.name,
        48,
        &["application-x-executable", "application-x-desktop"],
    ));
    let label = gtk::Label::new(Some(&app.name));
    label.add_css_class("launchpad-app-label");
    label.set_wrap(false);
    label.set_ellipsize(gtk::pango::EllipsizeMode::End);
    label.set_max_width_chars(12);
    label.set_halign(gtk::Align::Center);
    column.append(&label);
    button.set_child(Some(&column));

    let desktop_id = app.desktop_id.clone();
    let apps_clone = ctx.apps.clone();
    button.connect_clicked(move |btn| {
        if let Some(app) = apps_clone.find(&desktop_id) {
            apps::launch_desktop_app(app, None);
        }
        if let Some(win) = btn.root().and_downcast::<gtk::Window>() {
            hide_window(&win);
        }
    });
    button
}

fn folder_member_apps(config: &Config, name: &str, apps: &AppRegistry) -> Vec<apps::DesktopApp> {
    config
        .launchpad_folders
        .iter()
        .find(|f| f.name == name)
        .map(|f| {
            f.desktop_ids
                .iter()
                .filter_map(|id| apps.find(id).cloned())
                .collect()
        })
        .unwrap_or_default()
}

/// Drop `src` onto `dst` (both loose apps): create a folder containing both.
fn create_folder_from_drop(config: &mut Config, src: &str, dst: &str) -> bool {
    let mut name = "Folder".to_string();
    let mut n = 1;
    while config.launchpad_folders.iter().any(|f| f.name == name) {
        n += 1;
        name = format!("Folder {n}");
    }
    let marker = format!("{FOLDER_MARKER}{name}");
    let dst_pos = config
        .launchpad_order
        .iter()
        .position(|id| id == dst)
        .unwrap_or(config.launchpad_order.len());
    config.launchpad_order.retain(|id| id != src && id != dst);
    let insert_at = dst_pos.min(config.launchpad_order.len());
    config.launchpad_order.insert(insert_at, marker.clone());
    config.launchpad_folders.push(LaunchpadFolder {
        name,
        desktop_ids: vec![dst.to_string(), src.to_string()],
    });
    true
}

/// Add `src` into an existing folder `marker`.
fn add_to_folder(config: &mut Config, marker: &str, src: &str) -> bool {
    let Some(name) = marker.strip_prefix(FOLDER_MARKER) else {
        return false;
    };
    let Some(folder) = config.launchpad_folders.iter_mut().find(|f| f.name == name) else {
        return false;
    };
    if folder.desktop_ids.iter().any(|id| id == src) {
        return false;
    }
    folder.desktop_ids.push(src.to_string());
    config.launchpad_order.retain(|id| id != src);
    true
}

/// Move `src` (app ID or folder marker) to slot `target_index` in the flat order.
fn reorder_item(config: &mut Config, src: &str, target_index: usize) -> bool {
    // Build a full flat order (loose apps + folder markers) so slot indices match the grid.
    let mut flat: Vec<String> = Vec::new();
    let mut members: std::collections::HashSet<String> = std::collections::HashSet::new();
    for f in &config.launchpad_folders {
        for id in &f.desktop_ids {
            members.insert(id.clone());
        }
    }
    let folder_names: Vec<String> = config.launchpad_folders.iter().map(|f| f.name.clone()).collect();
    for id in &config.launchpad_order {
        if let Some(name) = id.strip_prefix(FOLDER_MARKER) {
            if folder_names.iter().any(|n| n == name) && !flat.contains(id) {
                flat.push(id.clone());
            }
        } else if !members.contains(id) && !flat.contains(id) {
            flat.push(id.clone());
        }
    }
    for name in &folder_names {
        let marker = format!("{FOLDER_MARKER}{name}");
        if !flat.contains(&marker) {
            flat.push(marker);
        }
    }
    let Some(from) = flat.iter().position(|id| id == src) else {
        return false;
    };
    if from == target_index.min(flat.len().saturating_sub(1)) {
        return false;
    }
    let item = flat.remove(from);
    let insert = target_index.min(flat.len());
    flat.insert(insert, item);
    config.launchpad_order = flat;
    true
}

fn rename_folder(config: &mut Config, old: &str, new: &str) -> bool {
    if config.launchpad_folders.iter().any(|f| f.name == new) {
        return false;
    }
    let mut changed = false;
    if let Some(folder) = config.launchpad_folders.iter_mut().find(|f| f.name == old) {
        folder.name = new.to_string();
        changed = true;
    }
    let old_marker = format!("{FOLDER_MARKER}{old}");
    let new_marker = format!("{FOLDER_MARKER}{new}");
    for id in &mut config.launchpad_order {
        if *id == old_marker {
            *id = new_marker.clone();
            changed = true;
        }
    }
    changed
}
