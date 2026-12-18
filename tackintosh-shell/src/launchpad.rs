//! Full-screen blurred Launchpad app launcher (`Layer::Overlay`).

use crate::apps::{self, AppRegistry};
use crate::config::Config;
use crate::state::ShellState;
use gtk4::prelude::*;
use gtk4 as gtk;
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

/// Items per page: 7 columns × 5 rows.
const PAGE_COLS: i32 = 7;
const PAGE_ROWS: i32 = 5;
const PAGE_SIZE: usize = (PAGE_COLS * PAGE_ROWS) as usize;

pub struct Launchpad {
    pub window: gtk::Window,
    pub entry: gtk::Entry,
    viewport: gtk::Box,
    dots_box: gtk::Box,
    state: Rc<RefCell<ShellState>>,
    apps: AppRegistry,
    visible: bool,
}

impl Launchpad {
    pub fn new(
        display: &gtk::gdk::Display,
        monitor: &gtk::gdk::Monitor,
        state: Rc<RefCell<ShellState>>,
        apps: AppRegistry,
    ) -> Self {
        let window = gtk::Window::new();
        window.set_decorated(false);

        // Layer-shell MUST be initialised before present()/realize().
        window.init_layer_shell();
        window.set_layer(Layer::Overlay);
        window.set_anchor(Edge::Top, true);
        window.set_anchor(Edge::Bottom, true);
        window.set_anchor(Edge::Left, true);
        window.set_anchor(Edge::Right, true);
        // Exclusive only while visible; None when hidden.
        window.set_keyboard_mode(KeyboardMode::None);
        window.set_monitor(monitor);

        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        root.add_css_class("tackintosh-launchpad-overlay");
        root.set_hexpand(true);
        root.set_vexpand(true);
        window.set_child(Some(&root));

        // Top: centred search box.
        let search_row = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        search_row.set_halign(gtk::Align::Center);
        search_row.set_valign(gtk::Align::Start);
        search_row.set_margin_top(18);

        let entry = gtk::Entry::new();
        entry.set_placeholder_text(Some("Search applications"));
        entry.add_css_class("launchpad-search-box");
        entry.set_width_chars(42);
        entry.set_hexpand(false);
        search_row.append(&entry);
        root.append(&search_row);

        // The paginated app grid (one page visible at a time).
        let viewport = gtk::Box::new(gtk::Orientation::Vertical, 0);
        viewport.set_hexpand(true);
        viewport.set_vexpand(true);
        viewport.set_halign(gtk::Align::Center);
        viewport.set_valign(gtk::Align::Center);
        root.append(&viewport);

        let dots_box = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        dots_box.set_halign(gtk::Align::Center);
        dots_box.set_valign(gtk::Align::End);
        dots_box.set_margin_bottom(24);
        root.append(&dots_box);

        // Set up all controllers BEFORE moving window/viewport into the struct.
        let key_window = window.clone();
        let key_controller = gtk::EventControllerKey::new();
        key_controller.set_propagation_phase(gtk::PropagationPhase::Bubble);
        key_controller.connect_key_pressed(move |_, keyval, _, _| {
            if keyval == gtk::gdk::Key::Escape {
                hide_window(&key_window);
                gtk::glib::Propagation::Stop
            } else {
                gtk::glib::Propagation::Proceed
            }
        });
        window.add_controller(key_controller);

        let click_window = window.clone();
        let click_gesture = gtk::GestureClick::new();
        click_gesture.set_propagation_phase(gtk::PropagationPhase::Bubble);
        click_gesture.connect_pressed(move |_, _, _, _| {
            hide_window(&click_window);
        });
        window.add_controller(click_gesture);

        let scroll_viewport = viewport.clone();
        let scroll_dots = dots_box.clone();
        let scroll_controller = gtk::EventControllerScroll::new(
            gtk::EventControllerScrollFlags::VERTICAL
                | gtk::EventControllerScrollFlags::HORIZONTAL,
        );
        scroll_controller.set_propagation_phase(gtk::PropagationPhase::Bubble);
        scroll_controller.connect_scroll(move |_, dx, dy| {
            let n_pages = page_count(&scroll_viewport);
            if n_pages <= 1 {
                return gtk::glib::Propagation::Proceed;
            }
            let pos = page_position(&scroll_viewport);
            let target = if dy < -0.5 {
                pos.saturating_sub(1)
            } else if dy > 0.5 {
                (pos + 1).min(n_pages - 1)
            } else if dx < -0.5 {
                pos.saturating_sub(1)
            } else if dx > 0.5 {
                (pos + 1).min(n_pages - 1)
            } else {
                return gtk::glib::Propagation::Proceed;
            };
            set_page_position(&scroll_viewport, target);
            update_dots_from_viewport(&scroll_viewport, &scroll_dots);
            gtk::glib::Propagation::Stop
        });
        viewport.add_controller(scroll_controller);

        let launchpad = Self {
            window,
            entry,
            viewport,
            dots_box,
            state: state.clone(),
            apps,
            visible: false,
        };

        launchpad
    }

    pub fn is_visible(&self) -> bool {
        self.visible
    }

    pub fn show(&mut self) {
        self.window.set_keyboard_mode(KeyboardMode::Exclusive);
        self.window.present();
        self.visible = true;
        self.entry.grab_focus();
    }

    pub fn hide(&mut self) {
        hide_window(&self.window);
        self.visible = false;
        self.entry.set_text("");
    }

    pub fn toggle(&mut self) {
        if self.visible {
            self.hide();
        } else {
            self.show();
        }
    }

    /// Rebuild the paginated grid from the current config, app registry and
    /// search filter text.
    pub fn rebuild(&mut self) {
        let state = self.state.borrow();
        rebuild_pages(
            &self.viewport,
            &self.dots_box,
            &self.apps,
            &state.config,
            &self.entry.text().to_string(),
        );
        drop(state);
    }
}

fn hide_window(window: &gtk::Window) {
    window.set_keyboard_mode(KeyboardMode::None);
    window.set_visible(false);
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

/// Number of pages currently loaded in the viewport.
fn page_count(viewport: &gtk::Box) -> usize {
    box_children(viewport).len()
}

/// Index of the currently visible page.
fn page_position(viewport: &gtk::Box) -> usize {
    box_children(viewport)
        .into_iter()
        .position(|c| c.is_visible())
        .unwrap_or(0)
}

/// Show only the page at `position`.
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

fn rebuild_pages(
    viewport: &gtk::Box,
    dots_box: &gtk::Box,
    apps: &AppRegistry,
    config: &Config,
    search_text: &str,
) {
    // Remove all existing pages.
    while let Some(child) = viewport.first_child() {
        child.unparent();
    }

    let lower = search_text.to_lowercase();

    // Folder groups occupy one slot each, then the Launchpad order, then the
    // remaining applications in alphabetical order.
    let mut ordered: Vec<String> = Vec::new();
    let mut folder_members: HashSet<String> = HashSet::new();
    for folder in &config.launchpad_folders {
        ordered.push(format!("[folder] {}", folder.name));
        for id in &folder.desktop_ids {
            folder_members.insert(id.clone());
        }
    }
    for id in &config.launchpad_order {
        if !folder_members.contains(id) {
            ordered.push(id.clone());
        }
    }
    for app in apps.apps() {
        if !folder_members.contains(&app.desktop_id)
            && !ordered.contains(&app.desktop_id)
        {
            ordered.push(app.desktop_id.clone());
        }
    }

    let filtered: Vec<String> = if lower.is_empty() {
        ordered
    } else {
        ordered
            .iter()
            .filter(|id| {
                if id.starts_with("[folder] ") {
                    id[9..].to_lowercase().contains(&lower)
                } else {
                    apps.find(id)
                        .map(|a| a.name.to_lowercase().contains(&lower))
                        .unwrap_or(false)
                }
            })
            .cloned()
            .collect()
    };

    if filtered.is_empty() {
        viewport.append(&empty_page("No matching applications"));
    } else {
        for chunk in filtered.chunks(PAGE_SIZE) {
            viewport.append(&app_grid_page(chunk, apps));
        }
    }

    // Dot indicators.
    while let Some(child) = dots_box.first_child() {
        child.unparent();
    }
    let n_pages = box_children(viewport).len();
    for i in 0..n_pages {
        let dot = gtk::Button::new();
        dot.add_css_class("launchpad-page-dot");
        if i == 0 {
            dot.add_css_class("active");
        }
        let page = i;
        let viewport_c = viewport.clone();
        let dots_c = dots_box.clone();
        dot.connect_clicked(move |_| {
            set_page_position(&viewport_c, page);
            update_dots_from_viewport(&viewport_c, &dots_c);
        });
        dots_box.append(&dot);
    }
}

fn app_grid_page(ids: &[String], apps: &AppRegistry) -> gtk::Grid {
    let grid = gtk::Grid::new();
    grid.set_column_homogeneous(true);
    grid.set_row_homogeneous(true);
    grid.set_column_spacing(18);
    grid.set_row_spacing(18);
    grid.set_halign(gtk::Align::Center);
    grid.set_valign(gtk::Align::Center);

    let theme = gtk::IconTheme::for_display(
        &gtk::gdk::Display::default().expect("no gdk display"),
    );

    for (index, id) in ids.iter().enumerate() {
        let col = (index as i32) % PAGE_COLS;
        let row = (index as i32) / PAGE_COLS;
        if id.starts_with("[folder] ") {
            let name = &id[9..];
            grid.attach(&folder_card(name, apps, &theme), col, row, 1, 1);
            continue;
        }
        let app = match apps.find(id) {
            Some(a) => a,
            None => continue,
        };
        grid.attach(&app_tile(app, apps, &theme), col, row, 1, 1);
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
    grid.attach(&label, 3, 2, 1, 1);
    grid
}

fn app_tile(app: &apps::DesktopApp, apps: &AppRegistry, theme: &gtk::IconTheme) -> gtk::Button {
    let button = gtk::Button::new();
    button.add_css_class("launchpad-app-tile");
    button.set_valign(gtk::Align::Center);
    button.set_halign(gtk::Align::Center);

    let column = gtk::Box::new(gtk::Orientation::Vertical, 8);
    column.set_halign(gtk::Align::Center);
    column.set_valign(gtk::Align::Center);

    let image = gtk::Image::from_icon_name(&apps::icon_name(
        theme,
        app.icon.as_deref().unwrap_or(""),
        &["application-x-desktop"],
    ));
    image.set_pixel_size(32);
    column.append(&image);

    let label = gtk::Label::new(Some(&app.name));
    label.set_wrap(true);
    label.set_width_chars(10);
    label.set_halign(gtk::Align::Center);
    column.append(&label);

    button.set_child(Some(&column));

    let desktop_id = app.desktop_id.clone();
    let app_name_clone = app.name.clone();
    let apps_clone = apps.clone();
    button.connect_clicked(move |_| {
        if let Some(app) = apps_clone.find(&desktop_id) {
            apps::launch_desktop_app(app, None);
        }
        eprintln!("tackintosh-shell: launchpad launched {}", app_name_clone);
    });

    button
}

fn folder_card(name: &str, apps: &AppRegistry, theme: &gtk::IconTheme) -> gtk::Button {
    let button = gtk::Button::new();
    button.add_css_class("launchpad-folder-card");
    button.set_valign(gtk::Align::Center);
    button.set_halign(gtk::Align::Center);

    let column = gtk::Box::new(gtk::Orientation::Vertical, 6);
    column.set_halign(gtk::Align::Center);
    column.set_valign(gtk::Align::Center);

    let icons_row = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    icons_row.set_halign(gtk::Align::Center);
    let mut shown = 0;
    for app in apps.apps() {
        if shown >= 4 {
            break;
        }
        let image = gtk::Image::from_icon_name(&apps::icon_name(
            theme,
            app.icon.as_deref().unwrap_or(""),
            &["application-x-desktop"],
        ));
        image.set_pixel_size(16);
        icons_row.append(&image);
        shown += 1;
    }
    column.append(&icons_row);

    let label = gtk::Label::new(Some(name));
    label.set_wrap(true);
    label.set_width_chars(10);
    label.set_halign(gtk::Align::Center);
    column.append(&label);

    button.set_child(Some(&column));
    button
}
