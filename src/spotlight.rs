//! Spotlight Search modal (`Layer::Overlay`).
//!
//! Centered search modal toggled by the TackMenu icon or D-Bus
//! `org.tackintosh.Shell.ToggleSpotlight`. Supports instant filtering of
//! `.desktop` apps, file search in `~/Documents` and `~/Downloads`, inline
//! math evaluation via `meval`, and full keyboard navigation
//! (`Up`/`Down`/`Enter`/`Escape`).

use crate::apps::{self, AppRegistry};
use crate::config::{apply_glass_classes, Config};
use crate::state::ShellState;
use gtk4::prelude::*;
use gtk4 as gtk;
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

pub struct Spotlight {
    pub window: gtk::Window,
    pub entry: gtk::Entry,
    modal: gtk::Box,
    list: gtk::ListBox,
    panes: gtk::Box,
    preview: gtk::Box,
    state: Rc<RefCell<ShellState>>,
    apps: AppRegistry,
    visible: Rc<Cell<bool>>,
}

impl Spotlight {
    pub fn new(
        _display: &gtk::gdk::Display,
        monitor: &gtk::gdk::Monitor,
        state: Rc<RefCell<ShellState>>,
        apps: AppRegistry,
    ) -> Self {
        let window = gtk::Window::new();
        window.set_decorated(false);
        window.init_layer_shell();
        window.set_layer(Layer::Overlay);
        window.set_anchor(Edge::Top, true);
        window.set_anchor(Edge::Bottom, true);
        window.set_anchor(Edge::Left, true);
        window.set_anchor(Edge::Right, true);
        window.set_keyboard_mode(KeyboardMode::None);
        window.set_monitor(monitor);
        window.set_default_size(700, 180);

        let config = state.borrow().config.clone();
        let vbox = gtk::Box::new(gtk::Orientation::Vertical, 8);
        vbox.add_css_class("tackintosh-spotlight");
        apply_glass_classes(&vbox, &config);
        vbox.set_halign(gtk::Align::Center);
        vbox.set_valign(gtk::Align::Start);
        vbox.set_margin_top((monitor.geometry().height() as f64 * 0.18).round() as i32);
        vbox.set_margin_bottom(36);
        vbox.set_margin_start(32);
        vbox.set_margin_end(32);
        vbox.set_width_request(720);
        vbox.set_size_request(720, 60);

        let search_row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        search_row.add_css_class("spotlight-search-row");
        search_row.add_css_class("spotlight-bar");
        search_row.set_height_request(60);
        search_row.set_halign(gtk::Align::Fill);
        search_row.set_valign(gtk::Align::Center);

        let search_icon = apps::bundled_icon_image("spotlight.svg", 20).unwrap_or_else(|| {
            let icon = gtk::Image::from_icon_name("system-search-symbolic");
            icon.set_pixel_size(20);
            icon
        });
        search_icon.add_css_class("spotlight-search-icon");
        search_icon.set_valign(gtk::Align::Center);
        search_row.append(&search_icon);

        let entry = gtk::Entry::new();
        entry.set_placeholder_text(Some("Spotlight Search"));
        entry.add_css_class("spotlight-entry");
        entry.set_valign(gtk::Align::Center);
        entry.set_hexpand(true);
        entry.set_has_frame(false);
        search_row.append(&entry);

        let divider = gtk::Separator::new(gtk::Orientation::Horizontal);
        divider.add_css_class("spotlight-divider");
        divider.set_visible(false);

        let panes = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        panes.add_css_class("spotlight-panes");
        panes.set_visible(false);

        let list = gtk::ListBox::new();
        list.add_css_class("spotlight-results");
        list.set_hexpand(true);
        list.set_size_request(400, -1);
        list.set_selection_mode(gtk::SelectionMode::Single);

        // Keep long file result lists compact and scrollable instead of letting
        // the Spotlight card grow past the bottom of the screen.
        let results_scroll = gtk::ScrolledWindow::new();
        results_scroll.add_css_class("spotlight-results-scroll");
        results_scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        results_scroll.set_propagate_natural_height(true);
        results_scroll.set_max_content_height(392);
        results_scroll.set_child(Some(&list));

        let preview = gtk::Box::new(gtk::Orientation::Vertical, 8);
        preview.add_css_class("spotlight-preview");
        preview.set_size_request(236, 150);
        preview.set_valign(gtk::Align::Start);
        let preview_hint = gtk::Label::new(Some("Select a result to preview"));
        preview_hint.add_css_class("notification-body");
        preview.append(&preview_hint);

        panes.append(&results_scroll);
        panes.append(&preview);

        let apps_c = apps.clone();
        let list_c = list.clone();
        let panes_c = panes.clone();
        let divider_c = divider.clone();
        let state_c = state.clone();
        entry.connect_changed(move |e| {
            let config = state_c.borrow().config.clone();
            let has_query = !e.text().trim().is_empty();
            divider_c.set_visible(has_query);
            panes_c.set_visible(has_query);
            spotlight_filter(&list_c, e.text().to_string(), &apps_c, &config);
        });

        // Update the right-hand preview pane when selection changes.
        let preview_c = preview.clone();
        let apps_p = apps.clone();
        list.connect_row_selected(move |_, row| {
            update_preview(&preview_c, row, &apps_p);
        });

        let visible_flag = Rc::new(Cell::new(false));

        let apps_a = apps.clone();
        let window_c = window.clone();
        let entry_c = entry.clone();
        let panes_a = panes.clone();
        let visible_a = Rc::clone(&visible_flag);
        list.connect_row_activated(move |_, row| {
            activate_spotlight_row(row, &apps_a);
            dismiss_spotlight(&window_c, &entry_c, &panes_a, &visible_a);
        });

        // Keyboard navigation: Up/Down move the result selection while the
        // search entry keeps focus, Return activates the selected result and
        // Escape dismisses. Capture phase prevents the entry from swallowing
        // Up/Down when results are open.
        let window_k = window.clone();
        let entry_k = entry.clone();
        let panes_k = panes.clone();
        let visible_k = Rc::clone(&visible_flag);
        let list_k = list.clone();
        let apps_k = apps.clone();
        let scroll_k = results_scroll.clone();
        let key_controller = gtk::EventControllerKey::new();
        key_controller.set_propagation_phase(gtk::PropagationPhase::Capture);
        key_controller.connect_key_pressed(move |_, keyval, _, _| {
            match keyval {
                gtk::gdk::Key::Escape => {
                    dismiss_spotlight(&window_k, &entry_k, &panes_k, &visible_k);
                    gtk::glib::Propagation::Stop
                }
                gtk::gdk::Key::Return | gtk::gdk::Key::KP_Enter => {
                    let Some(row) = list_k.selected_row() else {
                        return gtk::glib::Propagation::Proceed;
                    };
                    activate_spotlight_row(&row, &apps_k);
                    dismiss_spotlight(&window_k, &entry_k, &panes_k, &visible_k);
                    gtk::glib::Propagation::Stop
                }
                gtk::gdk::Key::Up | gtk::gdk::Key::KP_Up => {
                    if list_k.row_at_index(0).is_none() {
                        return gtk::glib::Propagation::Proceed;
                    }
                    let index = list_k
                        .selected_row()
                        .map(|row| row.index())
                        .unwrap_or(0)
                        .saturating_sub(1)
                        .max(0);
                    select_spotlight_row(&list_k, &scroll_k, index);
                    gtk::glib::Propagation::Stop
                }
                gtk::gdk::Key::Down | gtk::gdk::Key::KP_Down => {
                    if list_k.row_at_index(0).is_none() {
                        return gtk::glib::Propagation::Proceed;
                    }
                    let index = match list_k.selected_row() {
                        Some(row) => row.index() + 1,
                        None => 0,
                    };
                    if list_k.row_at_index(index).is_some() {
                        select_spotlight_row(&list_k, &scroll_k, index);
                    }
                    gtk::glib::Propagation::Stop
                }
                _ => gtk::glib::Propagation::Proceed,
            }
        });
        window.add_controller(key_controller);

        // Click outside the panel closes; clicks inside the panel (results,
        // preview, search field) must never dismiss Spotlight.
        let window_c2 = window.clone();
        let entry_c2 = entry.clone();
        let panes_c2 = panes.clone();
        let visible_c2 = Rc::clone(&visible_flag);
        let modal_c = vbox.clone();
        let gesture = gtk::GestureClick::new();
        gesture.set_propagation_phase(gtk::PropagationPhase::Capture);
        gesture.connect_pressed(move |_, _, x, y| {
            if let Some(bounds) = modal_c.compute_bounds(&window_c2) {
                let point = gtk::graphene::Point::new(x as f32, y as f32);
                if bounds.contains_point(&point) {
                    return;
                }
            }
            dismiss_spotlight(&window_c2, &entry_c2, &panes_c2, &visible_c2);
        });
        window.add_controller(gesture);

        window.set_child(Some(&vbox));
        vbox.append(&search_row);
        vbox.append(&divider);
        vbox.append(&panes);

        Self {
            window,
            entry,
            modal: vbox,
            list,
            panes,
            preview,
            state: state.clone(),
            apps,
            visible: visible_flag,
        }
    }

    pub fn is_visible(&self) -> bool {
        self.visible.get()
    }

    pub fn show(&mut self) {
        self.visible.set(true);
        self.window.set_keyboard_mode(KeyboardMode::Exclusive);
        self.window.present();
        self.entry.grab_focus();
        // Keep results compact until query text is entered.
        let has_query = !self.entry.text().trim().is_empty();
        self.panes.set_visible(has_query);
    }

    pub fn hide(&mut self) {
        dismiss_spotlight(
            &self.window,
            &self.entry,
            &self.panes,
            &self.visible,
        );
    }

    pub fn toggle(&mut self) {
        if self.is_visible() {
            self.hide();
        } else {
            self.show();
        }
    }

    /// Re-filter the list from the current entry text.
    pub fn rebuild(&mut self) {
        let text = self.entry.text().to_string();
        let apps = self.apps.clone();
        // row-activated stays connected to the ListBox for its lifetime;
        // replacing rows does not require reconnecting (reconnecting would
        // stack duplicate handlers and launch apps twice).
        let config = self.state.borrow().config.clone();
        apply_glass_classes(&self.modal, &config);
        spotlight_filter(&self.list, text.clone(), &apps, &config);
        if !text.trim().is_empty() {
            update_preview(&self.preview, self.list.selected_row().as_ref(), &apps);
        }
    }

    /// Re-apply glass theme classes after a config reload without filtering.
    pub fn apply_glass(&self, config: &Config) {
        apply_glass_classes(&self.modal, config);
        let mut child = self.list.first_child();
        while let Some(row) = child {
            apply_glass_classes(&row, config);
            child = row.next_sibling();
        }
    }
}

/// Close Spotlight and sync the shared visibility flag so toggling reopens it
/// on the very next invocation (Escape/click-outside/row activation included).
fn dismiss_spotlight(
    window: &gtk::Window,
    entry: &gtk::Entry,
    panes: &gtk::Box,
    visible: &Rc<Cell<bool>>,
) {
    window.set_keyboard_mode(KeyboardMode::None);
    window.set_visible(false);
    entry.set_text("");
    panes.set_visible(false);
    visible.set(false);
}

/// Launch/copy the result represented by a Spotlight row.
fn activate_spotlight_row(row: &gtk::ListBoxRow, apps: &AppRegistry) {
    let tooltip = row.tooltip_text().unwrap_or_default();
    if let Some(desktop_id) = tooltip.strip_prefix("app:") {
        if let Some(app) = apps.find(desktop_id) {
            apps::launch_desktop_app(app, None);
            eprintln!("tackintosh-shell: spotlight launched {}", app.desktop_id);
        }
    } else if let Some(path) = tooltip.strip_prefix("file:") {
        let path = path.to_string();
        std::thread::spawn(move || {
            let _ = std::process::Command::new("xdg-open").arg(&path).status();
        });
    } else if let Some(result) = tooltip.strip_prefix("math:") {
        if !result.is_empty() {
            if let Some(display) = gtk::gdk::Display::default() {
                display.clipboard().set_text(result);
                eprintln!("tackintosh-shell: spotlight copied result {result}");
            }
        }
    }
}

/// Select a result row and keep it visible inside the results scroller.
fn select_spotlight_row(list: &gtk::ListBox, scroll: &gtk::ScrolledWindow, index: i32) {
    let Some(row) = list.row_at_index(index) else {
        return;
    };
    list.select_row(Some(&row));
    let vadj = scroll.vadjustment();
    if let Some(bounds) = row.compute_bounds(list) {
        let top = bounds.y() as f64;
        let bottom = top + bounds.height() as f64;
        let view_top = vadj.value();
        let view_bottom = view_top + vadj.page_size();
        if top < view_top {
            vadj.set_value(top);
        } else if bottom > view_bottom {
            vadj.set_value((bottom - vadj.page_size()).max(0.0));
        }
    }
}

fn update_preview(preview: &gtk::Box, row: Option<&gtk::ListBoxRow>, apps: &AppRegistry) {
    while let Some(child) = preview.first_child() {
        preview.remove(&child);
    }
    let Some(row) = row else {
        let hint = gtk::Label::new(Some("Select a result to preview"));
        hint.add_css_class("notification-body");
        preview.append(&hint);
        return;
    };
    let tooltip = row.tooltip_text().unwrap_or_default();
    let (title, detail, icon) = if let Some(id) = tooltip.strip_prefix("app:") {
        match apps.find(id) {
            Some(app) => (
                app.name.clone(),
                format!("Application · {}", app.desktop_id),
                app.icon.as_deref().unwrap_or("application-x-executable").to_string(),
            ),
            None => ("Application".into(), id.to_string(), "application-x-executable".into()),
        }
    } else if let Some(path) = tooltip.strip_prefix("file:") {
        (
            PathBuf::from(path).file_name().unwrap_or_default().to_string_lossy().to_string(),
            path.to_string(),
            "text-x-generic-symbolic".into(),
        )
    } else if let Some(result) = tooltip.strip_prefix("math:") {
        (
            "Calculator".into(),
            format!("= {result} · Press Return to copy"),
            "accessories-calculator-symbolic".into(),
        )
    } else {
        (
            "Calculator".into(),
            "Press Return to copy the result".into(),
            "accessories-calculator-symbolic".into(),
        )
    };
    let image = gtk::Image::from_icon_name(&icon);
    image.set_pixel_size(48);
    image.set_halign(gtk::Align::Start);
    preview.append(&image);
    let name = gtk::Label::new(Some(&title));
    name.set_halign(gtk::Align::Start);
    name.set_wrap(true);
    name.add_css_class("notification-title");
    preview.append(&name);
    let sub = gtk::Label::new(Some(&detail));
    sub.set_halign(gtk::Align::Start);
    sub.set_wrap(true);
    sub.add_css_class("notification-body");
    preview.append(&sub);
}

/// Clear all children from a results container safely, then rebuild fresh.
fn clear_results(list: &gtk::ListBox) {
    list.unselect_all();
    while let Some(child) = list.first_child() {
        // Use remove() so GTK's internal child list stays consistent.
        // Never reuse or re-append a previously parented widget.
        list.remove(&child);
    }
}

fn make_spotlight_row(
    config: &Config,
    title: &str,
    subtitle: &str,
    icon_name: &str,
    tooltip: &str,
) -> gtk::ListBoxRow {
    let row = gtk::ListBoxRow::new();
    row.add_css_class("spotlight-result-item");
    apply_glass_classes(&row, config);
    row.set_tooltip_text(Some(tooltip));

    let hbox = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    hbox.set_margin_start(6);
    hbox.set_margin_end(6);
    hbox.set_margin_top(4);
    hbox.set_margin_bottom(4);

    let image = gtk::Image::from_icon_name(icon_name);
    image.set_pixel_size(36);
    hbox.append(&image);

    let text = gtk::Box::new(gtk::Orientation::Vertical, 2);
    text.set_valign(gtk::Align::Center);
    let label = gtk::Label::new(Some(title));
    label.set_halign(gtk::Align::Start);
    label.add_css_class("notification-title");
    text.append(&label);
    if !subtitle.is_empty() {
        let sub = gtk::Label::new(Some(subtitle));
        sub.set_halign(gtk::Align::Start);
        sub.add_css_class("notification-body");
        text.append(&sub);
    }
    hbox.append(&text);
    row.set_child(Some(&hbox));
    row
}

/// Score how well an app matches a lowercase query. Lower is better.
/// The generic `.desktop` suffix is ignored so single-letter queries don't
/// match every installed application.
fn app_match_score(name: &str, desktop_id: &str, lower: &str) -> Option<u8> {
    if lower.is_empty() {
        return None;
    }
    let name_lower = name.to_lowercase();
    let id_lower = desktop_id.to_lowercase();
    let id_base = id_lower.strip_suffix(".desktop").unwrap_or(&id_lower);
    if name_lower == lower {
        Some(0)
    } else if name_lower.starts_with(lower) {
        Some(1)
    } else if name_lower
        .split(|c: char| !c.is_alphanumeric())
        .any(|word| !word.is_empty() && word.starts_with(lower))
    {
        Some(2)
    } else if name_lower.contains(lower) {
        Some(3)
    } else if id_base == lower {
        Some(4)
    } else if id_base.starts_with(lower) {
        Some(5)
    } else if id_base.split('.').any(|part| part == lower) {
        Some(6)
    } else if id_base.contains(lower) {
        Some(7)
    } else {
        None
    }
}

fn spotlight_filter(
    list: &gtk::ListBox,
    text: String,
    apps: &AppRegistry,
    config: &Config,
) {
    let lower = text.trim().to_lowercase();

    clear_results(list);
    if lower.is_empty() {
        return;
    }

    // 1. Application matches, ranked by name relevance. The generic
    // ".desktop" suffix is stripped first so letters like "s", "t" or "e"
    // don't match every app's desktop ID.
    let mut matches: Vec<(u8, usize, String, String, Option<String>)> = Vec::new();
    for app in apps.apps() {
        let Some(score) = app_match_score(&app.name, &app.desktop_id, &lower) else {
            continue;
        };
        matches.push((
            score,
            app.name.chars().count(),
            app.name.clone(),
            app.desktop_id.clone(),
            app.icon.clone(),
        ));
    }
    matches.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then(a.1.cmp(&b.1))
            .then_with(|| a.2.to_lowercase().cmp(&b.2.to_lowercase()))
    });
    for (_, _, name, desktop_id, icon) in matches.into_iter().take(8) {
        let icon = icon.as_deref().unwrap_or("application-x-executable");
        let row = make_spotlight_row(
            config,
            &name,
            "Application",
            icon,
            &format!("app:{}", desktop_id),
        );
        list.append(&row);
    }

    // 2. Math evaluation (inline) — Return copies the evaluated result.
    if let Ok(result) = meval::eval_str(text.trim()) {
        let result_text = format!("{result}");
        let row = make_spotlight_row(
            config,
            &format!("= {result_text}"),
            "Calculator",
            "accessories-calculator-symbolic",
            &format!("math:{result_text}"),
        );
        list.prepend(&row);
    }

    // 3. File matches in ~/Documents and ~/Downloads
    if list.row_at_index(0).is_some() {
        list.select_row(list.row_at_index(0).as_ref());
    }

    if text.trim().len() >= 2 {
        let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("/home/alam"));
        for dir_name in ["Documents", "Downloads"] {
            let search_dir = home.join(dir_name);
            if let Ok(entries) = std::fs::read_dir(&search_dir) {
                let mut count = 0;
                for entry in entries.flatten() {
                    if count >= 12 || list.row_at_index(32).is_some() {
                        break;
                    }
                    let path = entry.path();
                    // Skip broken symlinks and non-files
                    if !path.is_file() {
                        continue;
                    }
                    // Skip hidden files
                    if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                        if name.starts_with('.') {
                            continue;
                        }
                        if name.to_lowercase().contains(&lower) {
                            let row = make_spotlight_row(
                                config,
                                name,
                                &format!("{} — {}", dir_name, path.display()),
                                "text-x-generic-symbolic",
                                &format!("file:{}", path.display()),
                            );
                            list.append(&row);
                            count += 1;
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::app_match_score;

    #[test]
    fn desktop_suffix_does_not_match_every_app() {
        assert_eq!(app_match_score("Ark", "org.kde.ark.desktop", "s"), None);
        assert_eq!(app_match_score("Dolphin", "org.kde.dolphin.desktop", "s"), None);
        assert!(app_match_score("Spectacle", "org.kde.spectacle.desktop", "s").is_some());
    }

    #[test]
    fn ranking_prefers_prefix_then_word_then_substring() {
        let prefix = app_match_score("Spectacle", "org.kde.spectacle.desktop", "s").unwrap();
        let word = app_match_score("tackintosh Settings Update", "tackintosh-settings.desktop", "s")
            .unwrap();
        let substr = app_match_score("Fastfetch", "fastfetch.desktop", "s").unwrap();
        assert!(prefix < word && word < substr);
        assert_eq!(app_match_score("Firefox", "firefox.desktop", "fire"), Some(1));
        assert_eq!(app_match_score("Firefox", "firefox.desktop", "firefox"), Some(0));
    }
}
