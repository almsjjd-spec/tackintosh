//! tackintosh-settings: full System Settings application for tackintosh-shell.
//!
//! Reads and writes `~/.config/tackintosh-shell/config.toml` and asks the
//! running shell to reload its configuration via the
//! `org.tackintosh.Shell.ReloadConfig` D-Bus method.

use gtk4 as gtk;
use gtk4::gio;
use gtk4::prelude::*;
use std::cell::RefCell;
use std::fs;
use std::process::Command;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use tackintosh_shell::apps;
use tackintosh_shell::config::{
    apply_glass_classes, apply_liquid_glass_css, Config, ThemeMode, DOCK_SIZE_MAX,
    DOCK_SIZE_MIN, GLASS_MODE_FROSTED, GLASS_MODE_LIQUID, GLASS_MODE_REDUCED,
    LIQUID_GLASS_LEVEL_MAX, LIQUID_GLASS_LEVEL_MIN,
};

const APP_ID: &str = "org.tackintosh.Settings";

#[derive(Clone, Copy)]
struct NavItem {
    id: &'static str,
    label: &'static str,
    icon: &'static str,
    keywords: &'static [&'static str],
}

struct NavRow {
    item: NavItem,
    button: gtk::Button,
}

struct NavHistory {
    entries: Vec<&'static str>,
    index: usize,
}

fn main() {
    let app = gtk::Application::new(Some(APP_ID), Default::default());
    app.connect_startup(|_| {
        load_settings_css();
    });
    app.connect_activate(build_ui);
    app.run();
}

fn build_ui(app: &gtk::Application) {
    let window = gtk::ApplicationWindow::new(app);
    window.set_title(Some("Tackintosh System Settings"));
    window.set_default_size(1040, 700);

    // Arc<Mutex> (rather than Rc<RefCell>) because the Switch "active"
    // property notification requires a `Send + Sync` closure.
    let config = Arc::new(Mutex::new(Config::load()));
    {
        let cfg = config.lock().unwrap().clone();
        apply_liquid_glass_css(&cfg);
        if matches!(cfg.theme, ThemeMode::Light) {
            window.add_css_class("light");
        }
    }

    // ---- Window titlebar (compact, content header lives inside the stack) ----
    let header = gtk::HeaderBar::new();
    header.add_css_class("settings-titlebar");
    let title_spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    header.set_title_widget(Some(&title_spacer));
    window.set_titlebar(Some(&header));

    // ---- Root layout: sidebar | content ----
    let root = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    root.set_hexpand(true);
    root.set_vexpand(true);

    let sidebar = gtk::Box::new(gtk::Orientation::Vertical, 0);
    sidebar.add_css_class("settings-sidebar");
    sidebar.add_css_class("navigation-sidebar");
    {
        let cfg = config.lock().unwrap();
        apply_glass_classes(&sidebar, &cfg);
    }
    // macOS 27 Golden Gate sidebars are edge-to-edge with colorful icons.
    sidebar.set_hexpand(false);
    sidebar.set_vexpand(true);
    sidebar.set_valign(gtk::Align::Fill);
    sidebar.set_size_request(268, -1);

    // ---- Search field ----
    let search_wrap = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    search_wrap.add_css_class("settings-search-wrap");
    let search = gtk::SearchEntry::new();
    search.add_css_class("settings-search");
    search.set_placeholder_text(Some("Search"));
    search.set_hexpand(true);
    search_wrap.append(&search);
    sidebar.append(&search_wrap);

    // ---- Local account header ----
    sidebar.append(&build_account_header());

    // ---- Pages ----
    let stack = gtk::Stack::new();
    stack.set_hexpand(true);
    stack.set_vexpand(true);
    stack.set_transition_type(gtk::StackTransitionType::Crossfade);
    stack.set_transition_duration(160);

    let appearance_page = build_appearance_page(Arc::clone(&config), &window, &sidebar);
    stack.add_named(&appearance_page, Some("appearance"));

    let dock_page = build_desktop_dock_page(Arc::clone(&config));
    stack.add_named(&dock_page, Some("dock"));

    let displays_page = build_displays_page();
    stack.add_named(&displays_page, Some("displays"));

    let menu_bar_page = build_menu_bar_page(Arc::clone(&config));
    stack.add_named(&menu_bar_page, Some("menu_bar"));

    let wallpaper_page = build_wallpaper_page(Arc::clone(&config), &window);
    stack.add_named(&wallpaper_page, Some("wallpaper"));

    let notifications_page = build_notifications_page();
    stack.add_named(&notifications_page, Some("notifications"));

    let network_page = build_network_page();
    stack.add_named(&network_page, Some("network"));

    let bluetooth_page = build_bluetooth_page();
    stack.add_named(&bluetooth_page, Some("bluetooth"));

    let keyboard_page = build_keyboard_page();
    stack.add_named(&keyboard_page, Some("keyboard"));

    let about_page = build_about_page();
    stack.add_named(&about_page, Some("about"));

    // ---- Content pane ----
    let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
    content.add_css_class("settings-content");
    content.set_hexpand(true);
    content.set_vexpand(true);

    let page_header = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    page_header.add_css_class("settings-page-header");

    let nav_pill = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    nav_pill.add_css_class("settings-nav-pill");
    let back = nav_arrow_button("go-previous-symbolic", "Back");
    let forward = nav_arrow_button("go-next-symbolic", "Forward");
    nav_pill.append(&back);
    nav_pill.append(&forward);
    page_header.append(&nav_pill);

    let page_title = gtk::Label::new(Some("Appearance"));
    page_title.add_css_class("settings-page-title");
    page_title.set_halign(gtk::Align::Start);
    page_title.set_hexpand(true);
    page_header.append(&page_title);

    let reload = gtk::Button::new();
    reload.add_css_class("reload-button");
    reload.set_tooltip_text(Some("Reload Shell Configuration"));
    let reload_icon = gtk::Image::from_icon_name("view-refresh-symbolic");
    reload_icon.set_pixel_size(16);
    reload.set_child(Some(&reload_icon));
    let config_r = Arc::clone(&config);
    reload.connect_clicked(move |_| {
        let _ = config_r.lock().unwrap().save();
        reload_shell_config();
        eprintln!("tackintosh-settings: ReloadConfig dispatched");
    });
    page_header.append(&reload);

    let stack_scroll = gtk::ScrolledWindow::new();
    stack_scroll.set_child(Some(&stack));
    stack_scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    stack_scroll.set_vexpand(true);
    stack_scroll.add_css_class("settings-scroll");

    content.append(&page_header);
    content.append(&stack_scroll);

    // ---- Sidebar navigation rows, grouped like macOS System Settings ----
    let groups: &[&[NavItem]] = &[
        &[
            NavItem {
                id: "network",
                label: "Network",
                icon: "settings-network.svg",
                keywords: &["wifi", "wi-fi", "ethernet", "interfaces", "ip", "traffic"],
            },
            NavItem {
                id: "bluetooth",
                label: "Bluetooth",
                icon: "settings-bluetooth.svg",
                keywords: &["bluez", "devices", "wireless"],
            },
        ],
        &[
            NavItem {
                id: "appearance",
                label: "Appearance",
                icon: "settings-appearance.svg",
                keywords: &[
                    "theme", "light", "dark", "liquid", "glass", "transparency", "chromatic",
                    "aberration",
                ],
            },
            NavItem {
                id: "dock",
                label: "Desktop & Dock",
                icon: "settings-dock.svg",
                keywords: &["dock", "size", "auto hide", "autohide", "desktop"],
            },
            NavItem {
                id: "displays",
                label: "Displays",
                icon: "settings-displays.svg",
                keywords: &["monitor", "screen", "resolution"],
            },
            NavItem {
                id: "menu_bar",
                label: "Menu Bar",
                icon: "settings-menubar.svg",
                keywords: &["menubar", "top bar", "background", "tint"],
            },
            NavItem {
                id: "wallpaper",
                label: "Wallpaper",
                icon: "settings-wallpaper.svg",
                keywords: &["background", "desktop", "picture", "image"],
            },
        ],
        &[
            NavItem {
                id: "notifications",
                label: "Notifications",
                icon: "settings-notifications.svg",
                keywords: &["alerts", "banners", "notification center", "toast"],
            },
            NavItem {
                id: "keyboard",
                label: "Keyboard Shortcuts",
                icon: "settings-keyboard.svg",
                keywords: &["keys", "hotkeys", "shortcuts"],
            },
        ],
        &[NavItem {
            id: "about",
            label: "About This PC",
            icon: "settings-about.svg",
            keywords: &["system", "hardware", "os", "kernel", "memory", "cpu"],
        }],
    ];

    let nav_scroll = gtk::ScrolledWindow::new();
    nav_scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    nav_scroll.set_vexpand(true);
    let nav_box = gtk::Box::new(gtk::Orientation::Vertical, 0);
    nav_box.add_css_class("settings-nav");
    nav_box.set_margin_start(10);
    nav_box.set_margin_end(10);
    nav_box.set_margin_bottom(12);

    let rows = Rc::new(RefCell::new(Vec::<NavRow>::new()));
    let history = Rc::new(RefCell::new(NavHistory {
        entries: vec!["appearance"],
        index: 0,
    }));

    for (group_idx, group) in groups.iter().enumerate() {
        if group_idx > 0 {
            let gap = gtk::Box::new(gtk::Orientation::Vertical, 0);
            gap.set_size_request(-1, 10);
            nav_box.append(&gap);
        }
        for item in group.iter().copied() {
            let button = sidebar_button(item.label, item.icon);
            let stack_c = stack.clone();
            let title_c = page_title.clone();
            let rows_c = Rc::clone(&rows);
            let history_c = Rc::clone(&history);
            let back_c = back.clone();
            let forward_c = forward.clone();
            let id = item.id;
            button.connect_clicked(move |_| {
                activate_page(
                    id,
                    true,
                    &stack_c,
                    &title_c,
                    &rows_c,
                    &history_c,
                    &back_c,
                    &forward_c,
                );
            });
            nav_box.append(&button);
            rows.borrow_mut().push(NavRow { item, button });
        }
    }

    // Search filters navigation items by label and setting keywords.
    let empty_label = gtk::Label::new(Some("No Results"));
    empty_label.add_css_class("settings-empty-search");
    empty_label.set_visible(false);
    nav_box.append(&empty_label);

    let search_rows = Rc::clone(&rows);
    let search_empty = empty_label.clone();
    search.connect_search_changed(move |entry| {
        let query = entry.text().to_lowercase();
        let mut any = false;
        for row in search_rows.borrow().iter() {
            let matches = query.is_empty()
                || row.item.label.to_lowercase().contains(&query)
                || row
                    .item
                    .keywords
                    .iter()
                    .any(|keyword| keyword.contains(query.as_str()));
            row.button.set_visible(matches);
            if matches {
                any = true;
            }
        }
        search_empty.set_visible(!any);
    });

    let activate_rows = Rc::clone(&rows);
    let activate_stack = stack.clone();
    let activate_title = page_title.clone();
    let activate_history = Rc::clone(&history);
    let activate_back = back.clone();
    let activate_forward = forward.clone();
    search.connect_activate(move |_| {
        let first = activate_rows
            .borrow()
            .iter()
            .find(|row| row.button.is_visible())
            .map(|row| row.item.id);
        if let Some(id) = first {
            activate_page(
                id,
                true,
                &activate_stack,
                &activate_title,
                &activate_rows,
                &activate_history,
                &activate_back,
                &activate_forward,
            );
        }
    });

    // Back / forward buttons traverse visited pages.
    let back_history = Rc::clone(&history);
    let back_stack = stack.clone();
    let back_title = page_title.clone();
    let back_rows = Rc::clone(&rows);
    let forward_c = forward.clone();
    let back_self = back.clone();
    back.connect_clicked(move |_| {
        let id = {
            let mut h = back_history.borrow_mut();
            if h.index == 0 {
                return;
            }
            h.index -= 1;
            h.entries[h.index]
        };
        activate_page(
            id,
            false,
            &back_stack,
            &back_title,
            &back_rows,
            &back_history,
            &back_self,
            &forward_c,
        );
    });

    let forward_history = Rc::clone(&history);
    let forward_stack = stack.clone();
    let forward_title = page_title.clone();
    let forward_rows = Rc::clone(&rows);
    let back_c = back.clone();
    let forward_self = forward.clone();
    forward.connect_clicked(move |_| {
        let id = {
            let mut h = forward_history.borrow_mut();
            if h.index + 1 >= h.entries.len() {
                return;
            }
            h.index += 1;
            h.entries[h.index]
        };
        activate_page(
            id,
            false,
            &forward_stack,
            &forward_title,
            &forward_rows,
            &forward_history,
            &back_c,
            &forward_self,
        );
    });

    activate_page(
        "appearance",
        false,
        &stack,
        &page_title,
        &rows,
        &history,
        &back,
        &forward,
    );

    nav_scroll.set_child(Some(&nav_box));
    sidebar.append(&nav_scroll);

    root.append(&sidebar);
    root.append(&content);

    window.set_child(Some(&root));
    window.present();
}

fn activate_page(
    id: &'static str,
    push: bool,
    stack: &gtk::Stack,
    page_title: &gtk::Label,
    nav_rows: &Rc<RefCell<Vec<NavRow>>>,
    history: &Rc<RefCell<NavHistory>>,
    back: &gtk::Button,
    forward: &gtk::Button,
) {
    if push {
        let mut h = history.borrow_mut();
        if h.entries.get(h.index).copied() != Some(id) {
            let next_index = h.index + 1;
            h.entries.truncate(next_index);
            h.entries.push(id);
            h.index = h.entries.len() - 1;
        }
    }
    stack.set_visible_child_name(id);
    let rows = nav_rows.borrow();
    let mut title = None;
    for row in rows.iter() {
        if row.item.id == id {
            row.button.add_css_class("active");
            title = Some(row.item.label);
        } else {
            row.button.remove_css_class("active");
        }
    }
    if let Some(label) = title {
        page_title.set_label(label);
    }
    let h = history.borrow();
    back.set_sensitive(h.index > 0);
    forward.set_sensitive(h.index + 1 < h.entries.len());
}

fn nav_arrow_button(icon_name: &str, tooltip: &str) -> gtk::Button {
    let btn = gtk::Button::new();
    btn.add_css_class("settings-nav-arrow");
    btn.set_tooltip_text(Some(tooltip));
    let icon = gtk::Image::from_icon_name(icon_name);
    icon.set_pixel_size(16);
    btn.set_child(Some(&icon));
    btn
}

fn build_account_header() -> gtk::Box {
    let user = gtk::glib::user_name().to_string_lossy().trim().to_string();
    let real = gtk::glib::real_name().to_string_lossy().trim().to_string();
    let display_name = if !real.is_empty() && real != "Unknown" {
        real
    } else if !user.is_empty() {
        user
    } else {
        "Local User".to_string()
    };
    let initial = display_name
        .chars()
        .next()
        .map(|c| c.to_uppercase().collect::<String>())
        .unwrap_or_else(|| "U".to_string());

    let account = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    account.add_css_class("settings-account");

    let avatar = gtk::Label::new(Some(&initial));
    avatar.add_css_class("settings-avatar");
    avatar.set_size_request(40, 40);
    avatar.set_halign(gtk::Align::Center);
    avatar.set_valign(gtk::Align::Center);
    account.append(&avatar);

    let text = gtk::Box::new(gtk::Orientation::Vertical, 1);
    text.set_hexpand(true);
    let name = gtk::Label::new(Some(&display_name));
    name.add_css_class("settings-account-name");
    name.set_halign(gtk::Align::Start);
    let sub = gtk::Label::new(Some("Local Account"));
    sub.add_css_class("settings-account-sub");
    sub.set_halign(gtk::Align::Start);
    text.append(&name);
    text.append(&sub);
    account.append(&text);
    account
}

fn sidebar_button(label: &str, icon_file: &str) -> gtk::Button {
    let btn = gtk::Button::new();
    btn.set_hexpand(true);
    btn.set_halign(gtk::Align::Fill);
    btn.add_css_class("sidebar-button");
    let inner = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    inner.set_hexpand(true);
    inner.set_valign(gtk::Align::Center);
    // macOS 27 Golden Gate sidebars use colorful rounded-square icons.
    // Prefer our bundled colorful assets and fall back to the theme icon.
    let icon = apps::bundled_icon_image(icon_file, 24).unwrap_or_else(|| {
        let fallback = gtk::Image::from_icon_name("preferences-system");
        fallback.set_pixel_size(24);
        fallback
    });
    icon.add_css_class("sidebar-icon");
    inner.append(&icon);
    let lbl = gtk::Label::new(Some(label));
    lbl.set_halign(gtk::Align::Start);
    lbl.set_hexpand(true);
    lbl.set_valign(gtk::Align::Center);
    lbl.set_ellipsize(gtk::pango::EllipsizeMode::End);
    inner.append(&lbl);
    btn.set_child(Some(&inner));
    btn
}

fn page_root() -> gtk::Box {
    let page = gtk::Box::new(gtk::Orientation::Vertical, 16);
    page.set_margin_top(22);
    page.set_margin_bottom(28);
    page.set_margin_start(26);
    page.set_margin_end(26);
    page.set_vexpand(true);
    page
}

fn hint_label(text: &str) -> gtk::Label {
    let hint = gtk::Label::new(Some(text));
    hint.set_halign(gtk::Align::Start);
    hint.set_wrap(true);
    hint.set_xalign(0.0);
    hint.set_max_width_chars(72);
    hint.add_css_class("glass-level-hint");
    hint
}

fn row_title(title: &str, subtitle: Option<&str>) -> gtk::Box {
    let text = gtk::Box::new(gtk::Orientation::Vertical, 2);
    text.set_hexpand(true);
    let title_lbl = gtk::Label::new(Some(title));
    title_lbl.set_halign(gtk::Align::Start);
    title_lbl.add_css_class("settings-row-title");
    text.append(&title_lbl);
    if let Some(sub) = subtitle {
        let sub_lbl = hint_label(sub);
        text.append(&sub_lbl);
    }
    text
}

// ---------------------------------------------------------------------------
// Pages
// ---------------------------------------------------------------------------

fn build_appearance_page(
    config: Arc<Mutex<Config>>,
    window: &gtk::ApplicationWindow,
    sidebar: &gtk::Box,
) -> gtk::Box {
    let page = page_root();

    // --- Appearance tiles (Light / Dark) ---
    let theme_frame = gtk::Frame::new(Some("Appearance"));
    let theme_box = gtk::Box::new(gtk::Orientation::Horizontal, 22);
    theme_box.set_halign(gtk::Align::Center);
    theme_box.set_margin_top(4);
    theme_box.set_margin_bottom(4);
    let light = appearance_tile("Light", true);
    let dark = appearance_tile("Dark", false);
    theme_box.append(&light);
    theme_box.append(&dark);
    theme_frame.set_child(Some(&theme_box));
    page.append(&theme_frame);

    if config.lock().unwrap().theme == ThemeMode::Light {
        light.add_css_class("active");
    } else {
        dark.add_css_class("active");
    }

    let state_l = Arc::clone(&config);
    let light_b = light.clone();
    let dark_b = dark.clone();
    let sidebar_l = sidebar.clone();
    let window_l = window.clone();
    light.connect_clicked(move |_| {
        let mut s = state_l.lock().unwrap();
        s.theme = ThemeMode::Light;
        let _ = s.save();
        let snapshot = s.clone();
        drop(s);
        window_l.add_css_class("light");
        light_b.add_css_class("active");
        dark_b.remove_css_class("active");
        apply_liquid_glass_css(&snapshot);
        apply_glass_classes(&sidebar_l, &snapshot);
        reload_shell_config();
        eprintln!("tackintosh-settings: theme set to light");
    });

    let state_d = Arc::clone(&config);
    let light_d = light.clone();
    let dark_d = dark.clone();
    let sidebar_d = sidebar.clone();
    let window_d = window.clone();
    dark.connect_clicked(move |_| {
        let mut s = state_d.lock().unwrap();
        s.theme = ThemeMode::Dark;
        let _ = s.save();
        let snapshot = s.clone();
        drop(s);
        window_d.remove_css_class("light");
        dark_d.add_css_class("active");
        light_d.remove_css_class("active");
        apply_liquid_glass_css(&snapshot);
        apply_glass_classes(&sidebar_d, &snapshot);
        reload_shell_config();
        eprintln!("tackintosh-settings: theme set to dark");
    });

    // --- Liquid Glass transparency slider (macOS 27 Golden Gate) ---
    let lg_frame = gtk::Frame::new(Some("Liquid Glass"));
    let lg_box = gtk::Box::new(gtk::Orientation::Vertical, 10);

    let preview = gtk::Overlay::new();
    preview.add_css_class("settings-glass-preview");
    preview.set_size_request(-1, 132);
    let preview_bg = gtk::Box::new(gtk::Orientation::Vertical, 0);
    preview_bg.add_css_class("settings-glass-preview-bg");
    preview_bg.set_size_request(-1, 132);
    preview.set_child(Some(&preview_bg));
    let search_pill = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    search_pill.add_css_class("settings-glass-preview-pill");
    search_pill.set_halign(gtk::Align::Center);
    search_pill.set_valign(gtk::Align::Start);
    search_pill.set_margin_top(18);
    let search_icon = gtk::Image::from_icon_name("edit-find-symbolic");
    search_icon.set_pixel_size(14);
    let search_label = gtk::Label::new(Some("Search"));
    search_pill.append(&search_icon);
    search_pill.append(&search_label);
    let preview_caption = gtk::Label::new(Some("Welcome to Golden Gate"));
    preview_caption.add_css_class("settings-glass-preview-caption");
    preview_caption.set_halign(gtk::Align::Start);
    preview_caption.set_valign(gtk::Align::End);
    preview_caption.set_margin_start(16);
    preview_caption.set_margin_bottom(14);
    preview.add_overlay(&search_pill);
    preview.add_overlay(&preview_caption);
    lg_box.append(&preview);

    lg_box.append(&hint_label(
        "Adjust how clear or tinted Liquid Glass looks across the Dock, menus, Control Center, Spotlight, notifications, Launchpad, sidebars, and the tinted menu bar when enabled.",
    ));

    let lg_scale = gtk::Scale::with_range(
        gtk::Orientation::Horizontal,
        LIQUID_GLASS_LEVEL_MIN as f64,
        LIQUID_GLASS_LEVEL_MAX as f64,
        1.0,
    );
    lg_scale.add_css_class("liquid-glass-scale");
    lg_scale.set_draw_value(false);
    lg_scale.set_hexpand(true);
    lg_scale.set_value(config.lock().unwrap().liquid_glass_level_clamped() as f64);
    let lg_endpoints = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    let clear_lbl = gtk::Label::new(Some("Clear"));
    clear_lbl.set_halign(gtk::Align::Start);
    clear_lbl.set_hexpand(true);
    clear_lbl.add_css_class("glass-level-hint");
    let mid_lbl = gtk::Label::new(Some("Medium"));
    mid_lbl.set_halign(gtk::Align::Center);
    mid_lbl.set_hexpand(true);
    mid_lbl.add_css_class("glass-level-hint");
    let tint_lbl = gtk::Label::new(Some("Tinted"));
    tint_lbl.set_halign(gtk::Align::End);
    tint_lbl.set_hexpand(true);
    tint_lbl.add_css_class("glass-level-hint");
    lg_endpoints.append(&clear_lbl);
    lg_endpoints.append(&mid_lbl);
    lg_endpoints.append(&tint_lbl);

    let state_lg = Arc::clone(&config);
    let sidebar_lg = sidebar.clone();
    let debounce_gen = Rc::new(RefCell::new(0u64));
    let debounce_gen_scale = Rc::clone(&debounce_gen);
    lg_scale.connect_value_changed(move |scale| {
        let level = scale.value().round().clamp(
            LIQUID_GLASS_LEVEL_MIN as f64,
            LIQUID_GLASS_LEVEL_MAX as f64,
        ) as u8;
        let snapshot = {
            let mut s = state_lg.lock().unwrap();
            if s.liquid_glass_level == level {
                return;
            }
            s.liquid_glass_level = level;
            let _ = s.save();
            s.clone()
        };
        apply_liquid_glass_css(&snapshot);
        apply_glass_classes(&sidebar_lg, &snapshot);
        let generation = {
            let mut g = debounce_gen_scale.borrow_mut();
            *g += 1;
            *g
        };
        let generation_check = Rc::clone(&debounce_gen_scale);
        gtk::glib::timeout_add_local_once(
            std::time::Duration::from_millis(120),
            move || {
                if *generation_check.borrow() == generation {
                    reload_shell_config();
                    eprintln!("tackintosh-settings: Liquid Glass level applied");
                }
            },
        );
    });
    lg_box.append(&lg_scale);
    lg_box.append(&lg_endpoints);
    lg_frame.set_child(Some(&lg_box));
    page.append(&lg_frame);

    // --- Glass Style ---
    let glass_frame = gtk::Frame::new(Some("Glass Style"));
    let glass_box = gtk::Box::new(gtk::Orientation::Vertical, 8);
    let glass_dropdown = gtk::DropDown::from_strings(&[
        "Liquid Glass",
        "Frosted Glass",
        "Reduced Transparency",
    ]);
    let current_glass = config.lock().unwrap().glass_mode.clone();
    let glass_index = match current_glass.as_str() {
        GLASS_MODE_FROSTED => 1,
        GLASS_MODE_REDUCED => 2,
        _ => 0,
    };
    glass_dropdown.set_selected(glass_index);
    let state_glass = Arc::clone(&config);
    let sidebar_glass = sidebar.clone();
    glass_dropdown.connect_selected_notify(move |dropdown| {
        let mode = match dropdown.selected() {
            1 => GLASS_MODE_FROSTED,
            2 => GLASS_MODE_REDUCED,
            _ => GLASS_MODE_LIQUID,
        };
        let mut s = state_glass.lock().unwrap();
        s.glass_mode = mode.to_string();
        let _ = s.save();
        let snapshot = s.clone();
        drop(s);
        apply_liquid_glass_css(&snapshot);
        apply_glass_classes(&sidebar_glass, &snapshot);
        reload_shell_config();
        eprintln!("tackintosh-settings: glass mode set to {mode}");
    });
    glass_box.append(&hint_label(
        "Choose how translucent surfaces look across the desktop shell.",
    ));
    glass_box.append(&glass_dropdown);
    glass_frame.set_child(Some(&glass_box));
    page.append(&glass_frame);

    // --- Chromatic Aberration (RGB Edge Dispersion) ---
    let chroma_frame = gtk::Frame::new(Some("Chromatic Aberration"));
    let chroma_box = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    chroma_box.append(&row_title(
        "RGB edge dispersion",
        Some("Lens refraction tint along glass edges"),
    ));
    let chroma_switch = gtk::Switch::new();
    chroma_switch.set_active(config.lock().unwrap().chromatic_aberration);
    chroma_switch.set_valign(gtk::Align::Center);
    let state_chroma = Arc::clone(&config);
    let sidebar_chroma = sidebar.clone();
    chroma_switch.connect_active_notify(move |sw| {
        let mut s = state_chroma.lock().unwrap();
        s.chromatic_aberration = sw.is_active();
        let _ = s.save();
        let snapshot = s.clone();
        drop(s);
        apply_liquid_glass_css(&snapshot);
        apply_glass_classes(&sidebar_chroma, &snapshot);
        reload_shell_config();
        eprintln!(
            "tackintosh-settings: chromatic aberration set to {}",
            sw.is_active()
        );
    });
    chroma_box.append(&chroma_switch);
    chroma_frame.set_child(Some(&chroma_box));
    page.append(&chroma_frame);

    page
}

fn appearance_tile(label: &str, light: bool) -> gtk::Button {
    let btn = gtk::Button::new();
    btn.add_css_class("appearance-tile");
    if light {
        btn.add_css_class("light-tile");
    } else {
        btn.add_css_class("dark-tile");
    }
    let content = gtk::Box::new(gtk::Orientation::Vertical, 7);
    content.set_halign(gtk::Align::Center);

    let preview = gtk::Box::new(gtk::Orientation::Vertical, 0);
    preview.add_css_class("appearance-preview");
    if light {
        preview.add_css_class("light");
    } else {
        preview.add_css_class("dark");
    }
    preview.set_size_request(150, 92);
    preview.set_overflow(gtk::Overflow::Hidden);

    let mini = gtk::Box::new(gtk::Orientation::Vertical, 0);
    mini.add_css_class("appearance-mini-window");
    mini.set_size_request(116, 58);
    mini.set_halign(gtk::Align::Center);
    mini.set_valign(gtk::Align::End);
    mini.set_margin_bottom(8);

    let titlebar = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    titlebar.add_css_class("appearance-mini-titlebar");
    for dot_class in ["mini-red", "mini-yellow", "mini-green"] {
        let dot = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        dot.add_css_class("appearance-mini-dot");
        dot.add_css_class(dot_class);
        dot.set_size_request(5, 5);
        titlebar.append(&dot);
    }
    mini.append(&titlebar);

    let body = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    body.add_css_class("appearance-mini-body");
    let side = gtk::Box::new(gtk::Orientation::Vertical, 0);
    side.add_css_class("appearance-mini-sidebar");
    side.set_size_request(26, 40);
    let main = gtk::Box::new(gtk::Orientation::Vertical, 0);
    main.add_css_class("appearance-mini-content");
    main.set_hexpand(true);
    body.append(&side);
    body.append(&main);
    mini.append(&body);

    preview.append(&mini);
    content.append(&preview);

    let lbl = gtk::Label::new(Some(label));
    lbl.add_css_class("appearance-tile-label");
    content.append(&lbl);
    btn.set_child(Some(&content));
    btn
}

fn build_desktop_dock_page(config: Arc<Mutex<Config>>) -> gtk::Box {
    let page = page_root();

    let frame = gtk::Frame::new(Some("Dock"));
    let box_ = gtk::Box::new(gtk::Orientation::Vertical, 14);

    // --- Icon size ---
    let size_row = gtk::Box::new(gtk::Orientation::Vertical, 6);
    let size_header = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    let size_label = gtk::Label::new(Some("Size"));
    size_label.add_css_class("settings-row-title");
    size_label.set_halign(gtk::Align::Start);
    size_header.append(&size_label);
    let size_spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    size_spacer.set_hexpand(true);
    size_header.append(&size_spacer);
    let initial_dock_size = config
        .lock()
        .unwrap()
        .dock_size
        .clamp(DOCK_SIZE_MIN, DOCK_SIZE_MAX);
    let value_lbl = gtk::Label::new(Some(&format!("{} px", initial_dock_size)));
    value_lbl.set_halign(gtk::Align::End);
    value_lbl.add_css_class("glass-level-hint");
    size_header.append(&value_lbl);
    size_row.append(&size_header);

    let adj = gtk::Adjustment::new(
        initial_dock_size as f64,
        DOCK_SIZE_MIN as f64,
        DOCK_SIZE_MAX as f64,
        2.0,
        8.0,
        0.0,
    );
    let scale = gtk::Scale::new(gtk::Orientation::Horizontal, Some(&adj));
    scale.set_draw_value(false);
    scale.set_hexpand(true);
    let state_ds = Arc::clone(&config);
    let vl = value_lbl.clone();
    let dock_debounce = Rc::new(RefCell::new(0u64));
    let dock_debounce_adj = Rc::clone(&dock_debounce);
    adj.connect_value_changed(move |adj| {
        let v = adj.value().round() as i32;
        vl.set_label(&format!("{} px", v));
        let snapshot = {
            let mut s = state_ds.lock().unwrap();
            if s.dock_size == v {
                return;
            }
            s.dock_size = v;
            let _ = s.save();
            s.clone()
        };
        let _ = snapshot;
        let generation = {
            let mut g = dock_debounce_adj.borrow_mut();
            *g += 1;
            *g
        };
        let generation_check = Rc::clone(&dock_debounce_adj);
        gtk::glib::timeout_add_local_once(
            std::time::Duration::from_millis(140),
            move || {
                if *generation_check.borrow() == generation {
                    reload_shell_config();
                    eprintln!("tackintosh-settings: dock size applied");
                }
            },
        );
    });
    size_row.append(&scale);

    let endpoints = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    let small_lbl = gtk::Label::new(Some("Small"));
    small_lbl.set_halign(gtk::Align::Start);
    small_lbl.set_hexpand(true);
    small_lbl.add_css_class("glass-level-hint");
    let large_lbl = gtk::Label::new(Some("Large"));
    large_lbl.set_halign(gtk::Align::End);
    large_lbl.add_css_class("glass-level-hint");
    endpoints.append(&small_lbl);
    endpoints.append(&large_lbl);
    size_row.append(&endpoints);
    box_.append(&size_row);

    // --- Auto-hide ---
    let ah_row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    let ah_text = row_title(
        "Automatically hide and show the Dock",
        Some("Hide when a window covers the dock zone and reveal from the bottom edge"),
    );
    ah_row.append(&ah_text);
    let ah_switch = gtk::Switch::new();
    ah_switch.set_active(config.lock().unwrap().dock_auto_hide);
    ah_switch.set_valign(gtk::Align::Center);
    ah_row.append(&ah_switch);
    let state_ah = Arc::clone(&config);
    ah_switch.connect_notify(Some("active"), move |sw, _| {
        let mut s = state_ah.lock().unwrap();
        s.dock_auto_hide = sw.is_active();
        let _ = s.save();
        drop(s);
        reload_shell_config();
        eprintln!(
            "tackintosh-settings: dock auto-hide set to {}",
            sw.is_active()
        );
    });
    box_.append(&ah_row);

    frame.set_child(Some(&box_));
    page.append(&frame);
    page
}

fn build_displays_page() -> gtk::Box {
    let page = page_root();

    let frame = gtk::Frame::new(Some("Displays"));
    let box_ = gtk::Box::new(gtk::Orientation::Vertical, 8);

    let count = gtk::gdk::Display::default()
        .map(|display| display.monitors().n_items())
        .unwrap_or(0);
    let info = if count == 0 {
        "No monitors detected.".to_string()
    } else {
        format!("{count} monitor(s) detected")
    };
    let info_lbl = gtk::Label::new(Some(&info));
    info_lbl.set_halign(gtk::Align::Start);
    info_lbl.add_css_class("settings-row-title");
    box_.append(&info_lbl);

    for i in 0..count {
        let lbl = gtk::Label::new(Some(&format!("Monitor {}", i + 1)));
        lbl.set_halign(gtk::Align::Start);
        lbl.add_css_class("glass-level-hint");
        box_.append(&lbl);
    }

    frame.set_child(Some(&box_));
    page.append(&frame);
    page
}

fn build_menu_bar_page(config: Arc<Mutex<Config>>) -> gtk::Box {
    let page = page_root();

    let mb_frame = gtk::Frame::new(Some("Menu Bar"));
    let mb_box = gtk::Box::new(gtk::Orientation::Vertical, 8);
    let mb_row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    let mb_label = gtk::Label::new(Some("Always show tinted menu bar background"));
    mb_label.add_css_class("settings-row-title");
    mb_label.set_halign(gtk::Align::Start);
    mb_label.set_hexpand(true);
    let mb_switch = gtk::Switch::new();
    mb_switch.set_active(config.lock().unwrap().menu_bar_background);
    mb_switch.set_valign(gtk::Align::Center);
    mb_row.append(&mb_label);
    mb_row.append(&mb_switch);
    let mb_desc = hint_label(
        "macOS 27 floats the menu bar over the wallpaper and adapts its text to the backdrop. Enable a tinted glass backing if you prefer a solid strip on busy wallpapers.",
    );
    let state_mb = Arc::clone(&config);
    mb_switch.connect_active_notify(move |sw| {
        let mut s = state_mb.lock().unwrap();
        s.menu_bar_background = sw.is_active();
        let _ = s.save();
        drop(s);
        reload_shell_config();
        eprintln!(
            "tackintosh-settings: menu bar background set to {}",
            sw.is_active()
        );
    });
    mb_box.append(&mb_row);
    mb_box.append(&mb_desc);
    mb_frame.set_child(Some(&mb_box));
    page.append(&mb_frame);
    page
}

fn build_wallpaper_page(config: Arc<Mutex<Config>>, window: &gtk::ApplicationWindow) -> gtk::Box {
    let page = page_root();

    let wp_frame = gtk::Frame::new(Some("Wallpaper"));
    let wp_box = gtk::Box::new(gtk::Orientation::Vertical, 12);

    let preview_stack = gtk::Stack::new();
    preview_stack.add_css_class("settings-wallpaper-preview");
    preview_stack.set_size_request(-1, 190);

    let empty = gtk::Box::new(gtk::Orientation::Vertical, 0);
    empty.add_css_class("settings-wallpaper-empty");
    let empty_label = gtk::Label::new(Some("Tackintosh default wallpaper"));
    empty_label.set_halign(gtk::Align::Center);
    empty_label.set_valign(gtk::Align::Center);
    empty_label.set_vexpand(true);
    empty.append(&empty_label);
    preview_stack.add_named(&empty, Some("empty"));

    let picture = gtk::Picture::new();
    picture.set_content_fit(gtk::ContentFit::Cover);
    picture.set_can_shrink(true);
    preview_stack.add_named(&picture, Some("picture"));
    wp_box.append(&preview_stack);

    let wp_label = gtk::Label::new(None);
    wp_label.set_halign(gtk::Align::Start);
    wp_label.set_hexpand(true);
    wp_label.add_css_class("glass-level-hint");
    let choose = gtk::Button::with_label("Choose Wallpaper...");
    let choose_row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    choose_row.append(&wp_label);
    choose_row.append(&choose);
    wp_box.append(&choose_row);

    refresh_wallpaper_ui(&wp_label, &picture, &preview_stack, &config);

    let state_w = Arc::clone(&config);
    let lbl_w = wp_label.clone();
    let pic_w = picture.clone();
    let stack_w = preview_stack.clone();
    let win = window.clone();
    choose.connect_clicked(move |_| {
        let dialog = gtk::FileDialog::new();
        let state_sel = Arc::clone(&state_w);
        let lbl = lbl_w.clone();
        let pic = pic_w.clone();
        let st = stack_w.clone();
        dialog.open(
            Some(&win),
            None::<&gio::Cancellable>,
            move |result| {
                if let Ok(file) = result {
                    if let Some(path) = file.path() {
                        {
                            let mut s = state_sel.lock().unwrap();
                            s.wallpaper = Some(path);
                            let _ = s.save();
                        }
                        refresh_wallpaper_ui(&lbl, &pic, &st, &state_sel);
                        reload_shell_config();
                        eprintln!("tackintosh-settings: wallpaper set");
                    }
                }
            },
        );
    });

    wp_frame.set_child(Some(&wp_box));
    page.append(&wp_frame);
    page
}

fn build_notifications_page() -> gtk::Box {
    let page = page_root();

    let frame = gtk::Frame::new(Some("Notification Center"));
    let box_ = gtk::Box::new(gtk::Orientation::Vertical, 10);

    let status_row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    status_row.append(&row_title("Notifications", Some("Provided by tackintosh-shell")));
    let status = gtk::Label::new(Some("On"));
    status.add_css_class("settings-value-label");
    status_row.append(&status);
    box_.append(&status_row);

    let info = [
        ("Banner duration", "5 seconds"),
        ("Banner position", "Top right, below the menu bar"),
        ("Dismiss button", "Appears on hover"),
        ("Notification Center", "Slides in from the right edge"),
    ];
    for (label, value) in info {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        let l = gtk::Label::new(Some(label));
        l.add_css_class("settings-row-title");
        l.set_halign(gtk::Align::Start);
        l.set_hexpand(true);
        let v = gtk::Label::new(Some(value));
        v.add_css_class("glass-level-hint");
        v.set_halign(gtk::Align::End);
        row.append(&l);
        row.append(&v);
        box_.append(&row);
    }

    frame.set_child(Some(&box_));
    page.append(&frame);
    page
}

fn build_network_page() -> gtk::Box {
    let page = page_root();

    let frame = gtk::Frame::new(Some("Network"));
    let grid = gtk::Grid::new();
    grid.set_column_spacing(24);
    grid.set_row_spacing(8);
    grid.set_margin_start(2);
    grid.set_margin_top(4);
    for (col, h) in ["Interface", "Received", "Sent"].iter().enumerate() {
        let lbl = gtk::Label::new(Some(h));
        lbl.set_halign(gtk::Align::Start);
        lbl.set_hexpand(true);
        lbl.add_css_class("settings-row-title");
        grid.attach(&lbl, col as i32, 0, 1, 1);
    }

    let mut row_idx = 1;
    for (name, rx, tx) in read_network_interfaces() {
        let r = row_idx;
        for (col, text) in [(0, name), (1, bytes_human(rx)), (2, bytes_human(tx))] {
            let lbl = gtk::Label::new(Some(&text));
            lbl.set_halign(gtk::Align::Start);
            if col > 0 {
                lbl.add_css_class("glass-level-hint");
            }
            grid.attach(&lbl, col, r, 1, 1);
        }
        row_idx += 1;
    }
    if row_idx == 1 {
        let lbl = gtk::Label::new(Some("No network interfaces found."));
        lbl.set_halign(gtk::Align::Start);
        grid.attach(&lbl, 0, 1, 3, 1);
    }
    frame.set_child(Some(&grid));
    page.append(&frame);
    page
}

fn build_bluetooth_page() -> gtk::Box {
    let page = page_root();

    let frame = gtk::Frame::new(Some("Bluetooth"));
    let box_ = gtk::Box::new(gtk::Orientation::Vertical, 12);
    // Query BlueZ off the GTK thread: `bluetoothctl show` can block when
    // bluetoothd is absent (e.g. nested/test sessions), which must not delay
    // the first paint of the Settings window.
    let lbl = gtk::Label::new(Some("Bluetooth controller: checking…"));
    lbl.set_halign(gtk::Align::Start);
    lbl.add_css_class("settings-row-title");
    box_.append(&lbl);
    let lbl_update = lbl.clone();
    let (tx, rx) = async_channel::bounded::<String>(1);
    std::thread::spawn(move || {
        let _ = tx.send_blocking(bluetooth_powered());
    });
    let _ = gtk::glib::spawn_future_local(async move {
        if let Ok(powered) = rx.recv().await {
            lbl_update.set_label(&format!("Bluetooth controller: {powered}"));
        }
    });
    let note = hint_label(
        "Full Bluetooth pairing requires the BlueZ stack and a Bluetooth adapter.",
    );
    box_.append(&note);
    frame.set_child(Some(&box_));
    page.append(&frame);
    page
}

fn build_keyboard_page() -> gtk::Box {
    let page = page_root();

    let frame = gtk::Frame::new(Some("Keyboard Shortcuts"));
    let grid = gtk::Grid::new();
    grid.set_column_spacing(24);
    grid.set_row_spacing(8);
    grid.set_margin_start(2);
    grid.set_margin_top(4);
    let h0 = gtk::Label::new(Some("Shortcut"));
    h0.set_halign(gtk::Align::Start);
    h0.add_css_class("settings-row-title");
    let h1 = gtk::Label::new(Some("Action"));
    h1.set_halign(gtk::Align::Start);
    h1.add_css_class("settings-row-title");
    grid.attach(&h0, 0, 0, 1, 1);
    grid.attach(&h1, 1, 0, 1, 1);
    let shortcuts = [
        ("Meta + Space", "Open Spotlight Search"),
        ("Launchpad icon / Meta + A", "Open Launchpad"),
        ("Escape", "Close Launchpad / Spotlight / popovers"),
        ("Click outside", "Dismiss popovers and modals"),
    ];
    for (row_idx, (shortcut, action)) in shortcuts.iter().enumerate() {
        let r = (row_idx + 1) as i32;
        let s = gtk::Label::new(Some(*shortcut));
        s.set_halign(gtk::Align::Start);
        s.set_hexpand(true);
        let a = gtk::Label::new(Some(*action));
        a.set_halign(gtk::Align::Start);
        a.set_hexpand(true);
        a.add_css_class("glass-level-hint");
        grid.attach(&s, 0, r, 1, 1);
        grid.attach(&a, 1, r, 1, 1);
    }
    frame.set_child(Some(&grid));
    page.append(&frame);
    page
}

fn build_about_page() -> gtk::Box {
    let page = page_root();

    let frame = gtk::Frame::new(Some("About This PC"));
    let box_ = gtk::Box::new(gtk::Orientation::Vertical, 8);

    let push = |box_: &gtk::Box, label: &str, value: &str| {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        let l = gtk::Label::new(Some(label));
        l.set_halign(gtk::Align::Start);
        l.set_width_chars(20);
        l.add_css_class("settings-row-title");
        let v = gtk::Label::new(Some(value));
        v.set_halign(gtk::Align::Start);
        v.set_hexpand(true);
        v.add_css_class("glass-level-hint");
        row.append(&l);
        row.append(&v);
        box_.append(&row);
    };

    push(&box_, "Operating System", &read_os_pretty_name());
    push(&box_, "Kernel", &read_kernel());
    push(&box_, "Processor", &read_cpu_model());
    push(&box_, "Memory", &read_mem_total());

    frame.set_child(Some(&box_));
    page.append(&frame);
    page
}

// ---------------------------------------------------------------------------
// System info helpers
// ---------------------------------------------------------------------------

fn read_os_pretty_name() -> String {
    fs::read_to_string("/etc/os-release")
        .ok()
        .and_then(|content| {
            content
                .lines()
                .find_map(|line| line.strip_prefix("PRETTY_NAME="))
                .map(|rest| rest.trim_matches('"').to_string())
        })
        .unwrap_or_else(|| "Unknown".to_string())
}

fn read_cpu_model() -> String {
    fs::read_to_string("/proc/cpuinfo")
        .ok()
        .and_then(|content| {
            content.lines().find_map(|line| {
                line.strip_prefix("model name").and_then(|rest| {
                    rest.split(':').nth(1).map(|s| s.trim().to_string())
                })
            })
        })
        .unwrap_or_else(|| "Unknown".to_string())
}

fn read_mem_total() -> String {
    fs::read_to_string("/proc/meminfo")
        .ok()
        .and_then(|content| {
            content.lines().find_map(|line| {
                line.strip_prefix("MemTotal:").and_then(|rest| {
                    rest.split_whitespace()
                        .next()
                        .and_then(|kb| kb.parse::<f64>().ok())
                        .map(|kb| format!("{:.1} GB", kb / 1024.0 / 1024.0))
                })
            })
        })
        .unwrap_or_else(|| "Unknown".to_string())
}

fn read_kernel() -> String {
    Command::new("uname")
        .arg("-r")
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|| "Unknown".to_string())
}

fn read_network_interfaces() -> Vec<(String, u64, u64)> {
    // /proc/net/dev fields: iface, rx_bytes, ..., tx_bytes (index 9).
    fs::read_to_string("/proc/net/dev")
        .ok()
        .map(|content| {
            let mut out = Vec::new();
            for line in content.lines().skip(2) {
                let parts: Vec<&str> = line.split_whitespace().collect();
                if parts.len() >= 10 {
                    let iface = parts[0].trim_end_matches(':');
                    if iface == "lo" || iface.is_empty() {
                        continue;
                    }
                    let rx = parts[1].parse::<u64>().unwrap_or(0);
                    let tx = parts[9].parse::<u64>().unwrap_or(0);
                    out.push((iface.to_string(), rx, tx));
                }
            }
            out
        })
        .unwrap_or_default()
}

fn bluetooth_powered() -> String {
    Command::new("timeout")
        .args(["4", "bluetoothctl", "show"])
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .and_then(|out| {
            out.lines().find_map(|line| {
                line.trim_start()
                    .strip_prefix("Powered:")
                    .map(|r| r.trim().to_string())
            })
        })
        .unwrap_or_else(|| "not available".to_string())
}

fn bytes_human(bytes: u64) -> String {
    const UNITS: &[&str] = &["B", "KB", "MB", "GB", "TB"];
    let mut size = bytes as f64;
    let mut idx = 0;
    while size >= 1024.0 && idx < UNITS.len() - 1 {
        size /= 1024.0;
        idx += 1;
    }
    format!("{:.1} {}", size, UNITS[idx])
}

// ---------------------------------------------------------------------------
// Config persistence & D-Bus reload
// ---------------------------------------------------------------------------

fn refresh_wallpaper_ui(
    label: &gtk::Label,
    picture: &gtk::Picture,
    stack: &gtk::Stack,
    config: &Arc<Mutex<Config>>,
) {
    let cfg = config.lock().unwrap();
    let path = cfg.wallpaper.as_ref().filter(|p| p.is_file());
    match path {
        Some(path) => {
            picture.set_filename(Some(path));
            stack.set_visible_child_name("picture");
            label.set_label(&format!("Wallpaper: {}", path.display()));
        }
        None => {
            picture.set_filename(None::<&std::path::Path>);
            stack.set_visible_child_name("empty");
            label.set_label("Wallpaper: none (default)");
        }
    }
}

fn reload_shell_config() {
    let status = Command::new("dbus-send")
        .args([
            "--session",
            "--dest=org.tackintosh.Shell",
            "/org/tackintosh/Shell",
            "org.tackintosh.Shell.ReloadConfig",
        ])
        .status();
    match status {
        Ok(s) if s.success() => eprintln!("tackintosh-settings: ReloadConfig dispatched"),
        other => eprintln!(
            "tackintosh-settings: ReloadConfig dispatch failed: {other:?}"
        ),
    }
}

// ---------------------------------------------------------------------------
// Styling
// ---------------------------------------------------------------------------

fn load_settings_css() {
    let provider = gtk::CssProvider::new();
    provider.load_from_string(
        r#"
window.background { background-color: #1E1E20; color: #FFFFFF; }
scrolledwindow, viewport, stack { background-color: transparent; }
headerbar.settings-titlebar { background-image: none; background-color: #1E1E20; border: none; border-bottom: none; box-shadow: none; min-height: 32px; padding: 0 8px; }
headerbar.settings-titlebar windowcontrols button { background: transparent; border: none; box-shadow: none; }
headerbar.settings-titlebar .title { color: transparent; font-size: 1px; }
headerbar button.suggested-action { background-image: none; background-color: #0A84FF; color: #FFFFFF; border: 1px solid rgba(255, 255, 255, 0.16); border-radius: 8px; padding: 5px 12px; font-weight: 600; box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.22); }
headerbar button.suggested-action:hover { background-color: #1A8FFF; }
frame { background-color: #2A2A2D; border: 1px solid rgba(255, 255, 255, 0.05); border-radius: 14px; padding: 14px 16px; box-shadow: none; }
frame > label { color: #FFFFFF; font-weight: 700; font-size: 13px; }
frame button { background-image: none; background-color: rgba(255, 255, 255, 0.08); color: #FFFFFF; border: 1px solid rgba(255, 255, 255, 0.10); border-radius: 8px; padding: 5px 10px; box-shadow: none; }
frame button:hover { background-color: rgba(255, 255, 255, 0.14); }
dropdown > button { background-image: none; background-color: rgba(255, 255, 255, 0.08); color: #FFFFFF; border: 1px solid rgba(255, 255, 255, 0.10); border-radius: 9px; padding: 6px 10px; box-shadow: none; }
dropdown > button:hover { background-color: rgba(255, 255, 255, 0.14); }
.settings-content { background-color: #1E1E20; }
.settings-page-header { padding: 12px 26px 10px 26px; min-height: 32px; }
.settings-page-title { font-weight: 700; font-size: 19px; color: #FFFFFF; }
.settings-nav-pill { background-color: rgba(255, 255, 255, 0.08); border: 1px solid rgba(255, 255, 255, 0.06); border-radius: 999px; padding: 2px; }
.settings-nav-arrow { background-image: none; background-color: transparent; color: rgba(255, 255, 255, 0.92); border: none; box-shadow: none; padding: 4px 8px; min-height: 24px; min-width: 26px; border-radius: 999px; }
.settings-nav-arrow:hover { background-color: rgba(255, 255, 255, 0.12); }
.settings-nav-arrow:disabled { color: rgba(255, 255, 255, 0.28); }
.reload-button { background-image: none; background-color: rgba(255, 255, 255, 0.08); color: #FFFFFF; border: 1px solid rgba(255, 255, 255, 0.08); border-radius: 999px; padding: 6px; min-width: 20px; min-height: 20px; box-shadow: none; }
.reload-button:hover { background-color: rgba(255, 255, 255, 0.16); }
.settings-sidebar { background-color: #2A2A2D; border-right: 1px solid rgba(255, 255, 255, 0.07); min-width: 268px; padding: 0; border-radius: 0; color: #FFFFFF; }
.navigation-sidebar { min-width: 268px; }
.settings-search-wrap { padding: 12px 12px 4px 12px; }
.settings-search { background-image: none; background-color: rgba(255, 255, 255, 0.08); color: #FFFFFF; border: 1px solid rgba(255, 255, 255, 0.08); border-radius: 999px; min-height: 30px; padding: 2px 10px; box-shadow: none; }
.settings-search:focus { border-color: rgba(10, 132, 255, 0.75); background-color: rgba(255, 255, 255, 0.10); }
.settings-search text { color: #FFFFFF; }
.settings-search placeholder { color: rgba(255, 255, 255, 0.46); }
.settings-search image { color: rgba(255, 255, 255, 0.55); }
.settings-account { padding: 10px 14px 12px 14px; }
.settings-avatar { border-radius: 999px; background-image: linear-gradient(180deg, #7BD4FF 0%, #0A84FF 55%, #4B5CF6 100%); color: #FFFFFF; font-weight: 700; font-size: 16px; }
.settings-account-name { font-weight: 700; font-size: 13px; color: #FFFFFF; }
.settings-account-sub { font-size: 11px; color: rgba(255, 255, 255, 0.48); }
.settings-nav { padding-top: 2px; }
.settings-empty-search { font-size: 12px; color: rgba(255, 255, 255, 0.48); padding: 18px 8px; }
.sidebar-button { background-image: none; background-color: transparent; border: none; border-radius: 10px; padding: 0 8px; min-height: 34px; margin: 1px 0; color: #FFFFFF; box-shadow: none; }
.sidebar-button label { color: inherit; font-weight: 500; }
.sidebar-button:hover { background-color: rgba(255, 255, 255, 0.07); }
.sidebar-button.active { background-color: #0A84FF; color: #FFFFFF; box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.20); }
.sidebar-button.active label { font-weight: 700; }
.sidebar-button.active:hover { background-color: #1A8FFF; }
.sidebar-icon { opacity: 1; }
.settings-title { font-weight: 700; font-size: 15px; }
.settings-row-title { font-weight: 600; font-size: 13px; }
.settings-value-label { font-size: 13px; color: rgba(255, 255, 255, 0.72); }
.settings-tile-label { font-size: 13px; }
.appearance-tile { background-image: none; background-color: transparent; border: none; border-radius: 14px; padding: 4px; box-shadow: none; color: #FFFFFF; }
.appearance-tile:hover { background-color: rgba(255, 255, 255, 0.05); }
.appearance-tile.active { box-shadow: 0 0 0 2px #0A84FF; }
.appearance-preview { border-radius: 9px; border: 1px solid rgba(255, 255, 255, 0.18); }
.appearance-preview.light { background-image: linear-gradient(135deg, #BCE3FF 0%, #F3D4E7 48%, #FFE6C4 100%); }
.appearance-preview.dark { background-image: linear-gradient(135deg, #172234 0%, #3B2056 50%, #9B3F58 100%); }
.appearance-mini-window { border-radius: 7px 7px 0 0; border: 1px solid rgba(0, 0, 0, 0.18); border-bottom: none; box-shadow: 0 -2px 10px rgba(0, 0, 0, 0.18); }
.appearance-mini-titlebar { padding: 5px 6px; min-height: 9px; border-radius: 6px 6px 0 0; }
.appearance-preview.light .appearance-mini-window { background-color: #FFFFFF; }
.appearance-preview.light .appearance-mini-titlebar { background-color: #ECECF0; }
.appearance-preview.dark .appearance-mini-window { background-color: #262629; }
.appearance-preview.dark .appearance-mini-titlebar { background-color: #343438; }
.appearance-mini-dot.mini-red { background-color: #FF5F57; border-radius: 999px; }
.appearance-mini-dot.mini-yellow { background-color: #FEBC2E; border-radius: 999px; }
.appearance-mini-dot.mini-green { background-color: #28C840; border-radius: 999px; }
.appearance-mini-body { min-height: 40px; }
.appearance-preview.light .appearance-mini-sidebar { background-color: #E8E8ED; border-radius: 0 0 0 6px; }
.appearance-preview.dark .appearance-mini-sidebar { background-color: #1C1C1F; border-radius: 0 0 0 6px; }
.appearance-preview.light .appearance-mini-content { background-color: #FFFFFF; border-radius: 0 0 6px 0; }
.appearance-preview.dark .appearance-mini-content { background-color: #2A2A2E; border-radius: 0 0 6px 0; }
.appearance-tile-label { color: rgba(255, 255, 255, 0.62); }
.appearance-tile.active .appearance-tile-label { color: #FFFFFF; font-weight: 700; }
.settings-glass-preview { border-radius: 12px; border: 1px solid rgba(255, 255, 255, 0.10); }
.settings-glass-preview-bg { border-radius: 12px; background-image: linear-gradient(120deg, #5E8B7E 0%, #7FA6B8 38%, #A7C7E7 62%, #D9B8C9 100%); }
.settings-glass-preview-pill { background-color: rgba(255, 255, 255, 0.28); border: 1px solid rgba(255, 255, 255, 0.55); border-radius: 999px; padding: 7px 22px; color: #FFFFFF; box-shadow: 0 6px 18px rgba(0, 0, 0, 0.14); }
.settings-glass-preview-caption { color: #FFFFFF; font-weight: 700; font-size: 15px; text-shadow: 0 1px 4px rgba(0, 0, 0, 0.35); }
.settings-wallpaper-preview { border-radius: 12px; border: 1px solid rgba(255, 255, 255, 0.08); }
.settings-wallpaper-empty { background-image: linear-gradient(135deg, #2B5876 0%, #4E4376 100%); color: rgba(255, 255, 255, 0.9); border-radius: 12px; }
.theme-button { background-image: none; border-radius: 8px; padding: 6px 16px; border: 1px solid rgba(255, 255, 255, 0.10); background-color: rgba(255, 255, 255, 0.08); color: inherit; box-shadow: none; }
.theme-button:hover { background-color: rgba(255, 255, 255, 0.14); }
.theme-button.active { background-color: #0A84FF; color: #FFFFFF; border-color: transparent; box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.22); }
.glass-level-hint { font-size: 12px; opacity: 0.62; }
/* Neutral controls shared by every settings page (dark default, light below). */
scale > trough { min-height: 6px; border-radius: 999px; background-image: none; background-color: rgba(255, 255, 255, 0.14); box-shadow: none; }
scale > trough > highlight,
scale > trough > fill { min-height: 6px; border-radius: 999px; background-image: none; background-color: #0A84FF; border-color: #0A84FF; }
scale > trough > slider { min-width: 18px; min-height: 18px; margin: -6px; border-radius: 999px; border: none; background-image: none; background-color: #FFFFFF; box-shadow: 0 1px 4px rgba(0, 0, 0, 0.28), 0 0 0 0.5px rgba(0, 0, 0, 0.10); }
scale > trough > slider:hover,
scale > trough > slider:active { background-color: #FFFFFF; box-shadow: 0 2px 6px rgba(0, 0, 0, 0.34), 0 0 0 0.5px rgba(0, 0, 0, 0.12); }
switch { min-width: 42px; min-height: 24px; border-radius: 999px; background-image: none; background-color: rgba(120, 120, 128, 0.32); border: none; box-shadow: none; }
switch:checked { background-color: #0A84FF; border-color: transparent; }
switch > slider { min-width: 20px; min-height: 20px; border-radius: 999px; background-image: none; background-color: #FFFFFF; border: none; box-shadow: 0 1px 3px rgba(0, 0, 0, 0.26); }
.liquid-glass-scale { padding: 6px 0; margin-top: 2px; margin-bottom: 0; }
.liquid-glass-scale > trough { min-height: 6px; border-radius: 999px; background-image: none; background-color: rgba(120, 120, 128, 0.30); box-shadow: none; }
.liquid-glass-scale > trough > highlight,
.liquid-glass-scale > trough > fill { min-height: 6px; border-radius: 999px; background-image: none; background-color: #0A84FF; border-color: #0A84FF; }
.liquid-glass-scale > trough > slider { min-width: 18px; min-height: 18px; margin: -6px; border-radius: 999px; border: none; background-image: none; background-color: #FFFFFF; box-shadow: 0 1px 4px rgba(0, 0, 0, 0.28), 0 0 0 0.5px rgba(0, 0, 0, 0.10); }
.liquid-glass-scale > trough > slider:hover { background-color: #FFFFFF; box-shadow: 0 2px 6px rgba(0, 0, 0, 0.34), 0 0 0 0.5px rgba(0, 0, 0, 0.12); }
.liquid-glass-scale > trough > slider:active { background-color: #F7F7F9; }

/* Light appearance for the Settings window and grouped cards. */
window.background.light { background-color: #FFFFFF; color: rgba(0, 0, 0, 0.85); }
window.background.light headerbar.settings-titlebar { background-image: none; background-color: #FFFFFF; border-bottom: none; box-shadow: none; }
window.background.light .settings-content { background-color: #FFFFFF; }
window.background.light .settings-page-title { color: rgba(0, 0, 0, 0.88); }
window.background.light .settings-nav-pill { background-color: rgba(0, 0, 0, 0.05); border-color: rgba(0, 0, 0, 0.05); }
window.background.light .settings-nav-arrow { color: rgba(0, 0, 0, 0.80); }
window.background.light .settings-nav-arrow:hover { background-color: rgba(0, 0, 0, 0.07); }
window.background.light .settings-nav-arrow:disabled { color: rgba(0, 0, 0, 0.25); }
window.background.light .reload-button { background-color: rgba(0, 0, 0, 0.06); color: rgba(0, 0, 0, 0.82); border-color: rgba(0, 0, 0, 0.05); }
window.background.light .reload-button:hover { background-color: rgba(0, 0, 0, 0.11); }
window.background.light frame { background-color: #F2F2F5; border-color: transparent; box-shadow: none; }
window.background.light frame > label { color: rgba(0, 0, 0, 0.85); }
window.background.light frame button,
window.background.light dropdown > button { background-image: none; background-color: rgba(0, 0, 0, 0.06); color: rgba(0, 0, 0, 0.85); border-color: rgba(0, 0, 0, 0.05); box-shadow: none; }
window.background.light frame button:hover,
window.background.light dropdown > button:hover { background-color: rgba(0, 0, 0, 0.11); }
window.background.light .appearance-tile { color: rgba(0, 0, 0, 0.85); }
window.background.light .appearance-tile:hover { background-color: rgba(0, 0, 0, 0.04); }
window.background.light .appearance-tile-label { color: rgba(0, 0, 0, 0.58); }
window.background.light .appearance-tile.active .appearance-tile-label { color: rgba(0, 0, 0, 0.88); }
window.background.light .theme-button { background-image: none; background-color: rgba(0, 0, 0, 0.06); color: rgba(0, 0, 0, 0.85); border-color: rgba(0, 0, 0, 0.05); box-shadow: none; }
window.background.light .theme-button:hover { background-color: rgba(0, 0, 0, 0.11); }
window.background.light .theme-button.active { background-color: #0A84FF; color: #FFFFFF; border-color: transparent; box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.24); }
window.background.light .sidebar-button { color: rgba(0, 0, 0, 0.85); }
window.background.light .sidebar-button:hover { background-color: rgba(0, 0, 0, 0.05); }
window.background.light .sidebar-button.active { background-color: #0A84FF; color: #FFFFFF; box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.24); }
window.background.light .sidebar-button.active:hover { background-color: #1A8FFF; }
window.background.light .settings-account-name { color: rgba(0, 0, 0, 0.88); }
window.background.light .settings-account-sub { color: rgba(0, 0, 0, 0.46); }
window.background.light .settings-search { background-color: rgba(0, 0, 0, 0.06); color: rgba(0, 0, 0, 0.88); border-color: rgba(0, 0, 0, 0.06); }
window.background.light .settings-search:focus { background-color: rgba(0, 0, 0, 0.08); border-color: rgba(10, 132, 255, 0.65); }
window.background.light .settings-search text { color: rgba(0, 0, 0, 0.88); }
window.background.light .settings-search placeholder { color: rgba(0, 0, 0, 0.42); }
window.background.light .settings-search image { color: rgba(0, 0, 0, 0.45); }
window.background.light .settings-empty-search { color: rgba(0, 0, 0, 0.46); }
window.background.light .settings-row-title { color: rgba(0, 0, 0, 0.86); }
window.background.light .settings-value-label { color: rgba(0, 0, 0, 0.62); }
window.background.light separator { background-color: rgba(0, 0, 0, 0.08); min-width: 1px; }
separator { background-color: rgba(255, 255, 255, 0.08); min-width: 1px; }
.liquid-glass-scale > trough:disabled { background-color: rgba(120, 120, 128, 0.18); }
window.background.light .liquid-glass-scale > trough { background-color: rgba(120, 120, 128, 0.22); box-shadow: none; }
window.background.light .settings-sidebar { background-color: #E8E8EA; color: rgba(0, 0, 0, 0.85); border-right-color: rgba(0, 0, 0, 0.07); }
window.background.light scale > trough { background-color: rgba(120, 120, 128, 0.22); box-shadow: none; }
window.background.light switch { background-color: rgba(120, 120, 128, 0.26); border-color: transparent; box-shadow: none; }
window.background.light switch:checked { background-color: #0A84FF; border-color: transparent; }
window.background.light switch > slider { background-color: #FFFFFF; box-shadow: 0 1px 3px rgba(0, 0, 0, 0.22); }

/* macOS 27 Golden Gate sidebars: edge-to-edge, colorful icons, bold active
 * row on the accent pill; the transparency level feeds the tint from the
 * dynamic Liquid Glass stylesheet in liquid mode. */
.settings-sidebar.liquid-glass,
.navigation-sidebar.liquid-glass {
  backdrop-filter: none;
  background-image: none;
  background-color: #2A2A2D;
  color: #FFFFFF;
  border: none;
  border-right: 1px solid rgba(255, 255, 255, 0.08);
  border-radius: 0;
  box-shadow: none;
}
.settings-sidebar.liquid-glass.light,
.navigation-sidebar.liquid-glass.light {
  background-image: none;
  background-color: #E8E8EA;
  color: rgba(0, 0, 0, 0.85);
  border-right: 1px solid rgba(0, 0, 0, 0.08);
  box-shadow: none;
}
.settings-sidebar.frosted-glass,
.navigation-sidebar.frosted-glass {
  backdrop-filter: none;
  background-image: none;
  background-color: #2C2C2E;
  color: #FFFFFF;
  border: none;
  border-right: 1px solid rgba(255, 255, 255, 0.08);
  border-radius: 0;
  box-shadow: none;
}
.settings-sidebar.frosted-glass.light,
.navigation-sidebar.frosted-glass.light {
  background-image: none;
  background-color: #E2E2E5;
  color: rgba(0, 0, 0, 0.85);
  border-right: 1px solid rgba(0, 0, 0, 0.08);
  box-shadow: none;
}
.settings-sidebar.reduced-transparency,
.navigation-sidebar.reduced-transparency {
  backdrop-filter: none;
  background-image: none;
  background-color: #2A2A2D;
  color: #FFFFFF;
  border: none;
  border-right: 1px solid rgba(255, 255, 255, 0.08);
  border-radius: 0;
  box-shadow: none;
}
.settings-sidebar.reduced-transparency.light,
.navigation-sidebar.reduced-transparency.light {
  background-image: none;
  background-color: #E8E8EA;
  color: rgba(0, 0, 0, 0.85);
  border-right: 1px solid rgba(0, 0, 0, 0.08);
  box-shadow: none;
}
.settings-sidebar.chromatic-aberration,
.navigation-sidebar.chromatic-aberration {
  box-shadow: inset 1px 1px 0 rgba(105, 225, 255, 0.22), inset -1px -1px 0 rgba(255, 100, 155, 0.18);
}
.settings-sidebar.chromatic-aberration.light,
.navigation-sidebar.chromatic-aberration.light {
  box-shadow: inset 1px 1px 0 rgba(105, 225, 255, 0.20), inset -1px -1px 0 rgba(255, 100, 155, 0.16);
}
.settings-sidebar.reduced-transparency.chromatic-aberration,
.navigation-sidebar.reduced-transparency.chromatic-aberration {
  box-shadow: inset 1px 1px 0 rgba(105, 225, 255, 0.16), inset -1px -1px 0 rgba(255, 100, 155, 0.14);
}
.settings-sidebar.reduced-transparency.chromatic-aberration.light,
.navigation-sidebar.reduced-transparency.chromatic-aberration.light {
  box-shadow: inset 1px 1px 0 rgba(105, 225, 255, 0.14), inset -1px -1px 0 rgba(255, 100, 155, 0.12);
}
"#,
    );
    if let Some(display) = gtk::gdk::Display::default() {
        // Load above ~/.config/gtk-4.0/gtk.css (STYLE_PROVIDER_PRIORITY_USER =
        // 800) so the macOS 27 settings look wins over the generic user theme.
        // config::apply_liquid_glass_css() runs at USER + 200 to override the
        // glass background colors dynamically.
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_USER + 100,
        );
    }
}
