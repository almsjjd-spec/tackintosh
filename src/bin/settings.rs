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
    window.set_default_size(960, 660);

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

    // ---- Header bar ----
    let header = gtk::HeaderBar::new();
    let title_label = gtk::Label::new(Some("Tackintosh System Settings"));
    title_label.add_css_class("settings-title");
    header.set_title_widget(Some(&title_label));
    let reload = gtk::Button::with_label("Reload Shell Configuration");
    reload.add_css_class("suggested-action");
    let config_r = Arc::clone(&config);
    reload.connect_clicked(move |_| {
        let _ = config_r.lock().unwrap().save();
        reload_shell_config();
        eprintln!("tackintosh-settings: ReloadConfig dispatched");
    });
    header.pack_end(&reload);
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

    let stack = gtk::Stack::new();
    stack.set_hexpand(true);
    stack.set_vexpand(true);

    // ---- Pages ----
    let appearance_page = build_appearance_page(Arc::clone(&config), &window, &sidebar);
    stack.add_titled(&appearance_page, Some("appearance"), "Appearance");

    let dock_page = build_dock_page(Arc::clone(&config));
    stack.add_titled(&dock_page, Some("dock"), "Dock");

    let displays_page = build_displays_page();
    stack.add_titled(&displays_page, Some("displays"), "Displays");

    let network_page = build_network_page();
    stack.add_titled(&network_page, Some("network"), "Network");

    let bluetooth_page = build_bluetooth_page();
    stack.add_titled(&bluetooth_page, Some("bluetooth"), "Bluetooth");

    let keyboard_page = build_keyboard_page();
    stack.add_titled(&keyboard_page, Some("keyboard"), "Keyboard Shortcuts");

    let about_page = build_about_page();
    stack.add_titled(&about_page, Some("about"), "About This PC");

    let stack_scroll = gtk::ScrolledWindow::new();
    stack_scroll.set_child(Some(&stack));
    stack_scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);

    // ---- Sidebar rows (one button per category, with macOS 27 color icons) ----
    let entries: &[(&str, &str, &str)] = &[
        ("appearance", "Appearance", "settings-appearance.svg"),
        ("dock", "Dock", "settings-dock.svg"),
        ("displays", "Displays", "settings-displays.svg"),
        ("network", "Network", "settings-network.svg"),
        ("bluetooth", "Bluetooth", "settings-bluetooth.svg"),
        ("keyboard", "Keyboard Shortcuts", "settings-keyboard.svg"),
        ("about", "About This PC", "settings-about.svg"),
    ];
    let buttons = Rc::new(RefCell::new(Vec::<gtk::Button>::new()));
    let active_index = Rc::new(RefCell::new(0usize));

    for (idx, (name, label, icon_name)) in entries.iter().enumerate() {
        let btn = sidebar_button(label, icon_name);
        let buttons_for_click = Rc::clone(&buttons);
        let active_for_click = Rc::clone(&active_index);
        let stack_for_click = stack.clone();
        let page_name = name.to_string();
        btn.connect_clicked(move |_| {
            stack_for_click.set_visible_child_name(&page_name);
            *active_for_click.borrow_mut() = idx;
            let bs = buttons_for_click.borrow();
            for (i, b) in bs.iter().enumerate() {
                if i == idx {
                    b.add_css_class("active");
                } else {
                    b.remove_css_class("active");
                }
            }
        });
        sidebar.append(&btn);
        buttons.borrow_mut().push(btn);
    }

    // Show the first page by default.
    if let Some(first) = buttons.borrow().first() {
        first.add_css_class("active");
    }
    stack.set_visible_child_name("appearance");

    let sep = gtk::Separator::new(gtk::Orientation::Vertical);
    root.append(&sidebar);
    root.append(&sep);
    root.append(&stack_scroll);

    window.set_child(Some(&root));
    window.present();
}

fn sidebar_button(label: &str, icon_file: &str) -> gtk::Button {
    let btn = gtk::Button::new();
    btn.set_hexpand(true);
    btn.set_halign(gtk::Align::Fill);
    btn.add_css_class("sidebar-button");
    let inner = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    inner.set_hexpand(true);
    inner.set_margin_start(4);
    // macOS 27 Golden Gate sidebars use colorful rounded-square icons.
    // Prefer our bundled colorful assets and fall back to the theme icon.
    let icon = apps::bundled_icon_image(icon_file, 18).unwrap_or_else(|| {
        let fallback = gtk::Image::from_icon_name("preferences-system");
        fallback.set_pixel_size(18);
        fallback
    });
    icon.add_css_class("sidebar-icon");
    inner.append(&icon);
    let lbl = gtk::Label::new(Some(label));
    lbl.set_halign(gtk::Align::Start);
    lbl.set_hexpand(true);
    lbl.set_margin_end(12);
    lbl.set_margin_top(8);
    lbl.set_margin_bottom(8);
    inner.append(&lbl);
    btn.set_child(Some(&inner));
    btn
}

// ---------------------------------------------------------------------------
// Pages
// ---------------------------------------------------------------------------

fn build_appearance_page(
    config: Arc<Mutex<Config>>,
    window: &gtk::ApplicationWindow,
    sidebar: &gtk::Box,
) -> gtk::Box {
    let page = gtk::Box::new(gtk::Orientation::Vertical, 0);
    page.set_margin_top(24);
    page.set_margin_bottom(24);
    page.set_margin_start(24);
    page.set_margin_end(24);
    page.set_vexpand(true);

    // --- Theme mode ---
    let theme_frame = gtk::Frame::new(Some("Theme mode"));
    let theme_box = gtk::Box::new(gtk::Orientation::Vertical, 12);
    let theme_row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    let light = gtk::Button::with_label("Light");
    let dark = gtk::Button::with_label("Dark");
    light.add_css_class("theme-button");
    dark.add_css_class("theme-button");
    theme_row.append(&light);
    theme_row.append(&dark);
    theme_row.append(&gtk::Label::new(None)); // spacer
    theme_box.append(&theme_row);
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
    let lg_box = gtk::Box::new(gtk::Orientation::Vertical, 8);
    let lg_desc = gtk::Label::new(Some(
        "Adjust how clear or tinted Liquid Glass looks across the Dock, menus, Control Center, Spotlight, notifications, Launchpad, sidebars, and the tinted menu bar when enabled.",
    ));
    lg_desc.set_halign(gtk::Align::Start);
    lg_desc.set_wrap(true);
    lg_desc.set_xalign(0.0);
    lg_desc.set_max_width_chars(64);
    lg_desc.add_css_class("glass-level-hint");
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
    lg_box.append(&lg_desc);
    lg_box.append(&lg_scale);
    lg_box.append(&lg_endpoints);
    lg_frame.set_child(Some(&lg_box));
    page.append(&lg_frame);

    // --- Glass Style ---
    let glass_frame = gtk::Frame::new(Some("Glass Style"));
    let glass_box = gtk::Box::new(gtk::Orientation::Vertical, 0);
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
    glass_box.append(&glass_dropdown);
    glass_frame.set_child(Some(&glass_box));
    page.append(&glass_frame);

    // --- Chromatic Aberration (RGB Edge Dispersion) ---
    let chroma_frame = gtk::Frame::new(Some("Chromatic Aberration"));
    let chroma_box = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    let chroma_label = gtk::Label::new(Some("RGB edge dispersion (lens refraction tint)"));
    chroma_label.set_halign(gtk::Align::Start);
    chroma_label.set_hexpand(true);
    chroma_label.add_css_class("glass-level-hint");
    let chroma_switch = gtk::Switch::new();
    chroma_switch.set_active(config.lock().unwrap().chromatic_aberration);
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
    chroma_box.append(&chroma_label);
    chroma_box.append(&chroma_switch);
    chroma_frame.set_child(Some(&chroma_box));
    page.append(&chroma_frame);

    // --- Menu Bar background (macOS 27 floating adaptive bar) ---
    let mb_frame = gtk::Frame::new(Some("Menu Bar"));
    let mb_box = gtk::Box::new(gtk::Orientation::Vertical, 8);
    let mb_row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    let mb_label = gtk::Label::new(Some("Always show tinted menu bar background"));
    mb_label.set_halign(gtk::Align::Start);
    mb_label.set_hexpand(true);
    let mb_switch = gtk::Switch::new();
    mb_switch.set_active(config.lock().unwrap().menu_bar_background);
    mb_row.append(&mb_label);
    mb_row.append(&mb_switch);
    let mb_desc = gtk::Label::new(Some(
        "macOS 27 floats the menu bar over the wallpaper and adapts its text to the backdrop. Enable a tinted glass backing if you prefer a solid strip on busy wallpapers.",
    ));
    mb_desc.set_halign(gtk::Align::Start);
    mb_desc.set_wrap(true);
    mb_desc.set_xalign(0.0);
    mb_desc.set_max_width_chars(64);
    mb_desc.add_css_class("glass-level-hint");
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

    // --- Wallpaper ---
    let wp_frame = gtk::Frame::new(Some("Wallpaper"));
    let wp_box = gtk::Box::new(gtk::Orientation::Vertical, 12);
    let wp_label = gtk::Label::new(None);
    wp_label.set_halign(gtk::Align::Start);
    wp_label.set_hexpand(true);
    refresh_wallpaper_label(&wp_label, &config);
    let choose = gtk::Button::with_label("Choose Wallpaper...");
    let state_w = Arc::clone(&config);
    let lbl_w = wp_label.clone();
    let win = window.clone();
    choose.connect_clicked(move |_| {
        let dialog = gtk::FileDialog::new();
        let state_sel = Arc::clone(&state_w);
        let lbl = lbl_w.clone();
        dialog.open(
            Some(&win),
            None::<&gio::Cancellable>,
            move |result| {
                if let Ok(file) = result {
                    if let Some(path) = file.path() {
                        let mut s = state_sel.lock().unwrap();
                        s.wallpaper = Some(path);
                        let _ = s.save();
                        refresh_wallpaper_label(&lbl, &state_sel);
                        drop(s);
                        reload_shell_config();
                        eprintln!("tackintosh-settings: wallpaper set");
                    }
                }
            },
        );
    });
    wp_box.append(&wp_label);
    wp_box.append(&choose);
    wp_frame.set_child(Some(&wp_box));
    page.append(&wp_frame);

    page
}

fn build_dock_page(config: Arc<Mutex<Config>>) -> gtk::Box {
    let page = gtk::Box::new(gtk::Orientation::Vertical, 0);
    page.set_margin_top(24);
    page.set_margin_bottom(24);
    page.set_margin_start(24);
    page.set_margin_end(24);
    page.set_vexpand(true);

    let frame = gtk::Frame::new(Some("Dock"));
    let box_ = gtk::Box::new(gtk::Orientation::Vertical, 16);

    // --- Icon size ---
    let size_row = gtk::Box::new(gtk::Orientation::Vertical, 8);
    let size_label = gtk::Label::new(Some("Dock icon size"));
    size_label.set_halign(gtk::Align::Start);
    let initial_dock_size = config
        .lock()
        .unwrap()
        .dock_size
        .clamp(DOCK_SIZE_MIN, DOCK_SIZE_MAX);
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
    let value_lbl = gtk::Label::new(Some(&format!("{} px", initial_dock_size)));
    value_lbl.set_halign(gtk::Align::Start);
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
    size_row.append(&size_label);
    size_row.append(&scale);
    size_row.append(&value_lbl);
    box_.append(&size_row);

    // --- Auto-hide ---
    let ah_row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    let ah_switch = gtk::Switch::new();
    ah_switch.set_active(config.lock().unwrap().dock_auto_hide);
    let ah_label = gtk::Label::new(Some("Auto-hide dock when not in use"));
    ah_label.set_halign(gtk::Align::Start);
    ah_label.set_hexpand(true);
    ah_row.append(&ah_label);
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
    let page = gtk::Box::new(gtk::Orientation::Vertical, 0);
    page.set_margin_top(24);
    page.set_margin_bottom(24);
    page.set_margin_start(24);
    page.set_margin_end(24);
    page.set_vexpand(true);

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
    box_.append(&info_lbl);

    for i in 0..count {
        let lbl = gtk::Label::new(Some(&format!("Monitor {}", i + 1)));
        lbl.set_halign(gtk::Align::Start);
        lbl.set_margin_start(24);
        box_.append(&lbl);
    }

    frame.set_child(Some(&box_));
    page.append(&frame);
    page
}

fn build_network_page() -> gtk::Box {
    let page = gtk::Box::new(gtk::Orientation::Vertical, 0);
    page.set_margin_top(24);
    page.set_margin_bottom(24);
    page.set_margin_start(24);
    page.set_margin_end(24);
    page.set_vexpand(true);

    let frame = gtk::Frame::new(Some("Network"));
    let grid = gtk::Grid::new();
    grid.set_column_spacing(24);
    grid.set_row_spacing(8);
    grid.set_margin_start(12);
    grid.set_margin_top(8);
    for (col, h) in ["Interface", "Received", "Sent"].iter().enumerate() {
        let lbl = gtk::Label::new(Some(h));
        lbl.set_halign(gtk::Align::Start);
        lbl.set_hexpand(true);
        grid.attach(&lbl, col as i32, 0, 1, 1);
    }

    let mut row_idx = 1;
    for (name, rx, tx) in read_network_interfaces() {
        let r = row_idx;
        grid.attach(&gtk::Label::new(Some(&name)), 0, r, 1, 1);
        let rx_text = bytes_human(rx);
        grid.attach(&gtk::Label::new(Some(&rx_text)), 1, r, 1, 1);
        let tx_text = bytes_human(tx);
        grid.attach(&gtk::Label::new(Some(&tx_text)), 2, r, 1, 1);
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
    let page = gtk::Box::new(gtk::Orientation::Vertical, 0);
    page.set_margin_top(24);
    page.set_margin_bottom(24);
    page.set_margin_start(24);
    page.set_margin_end(24);
    page.set_vexpand(true);

    let frame = gtk::Frame::new(Some("Bluetooth"));
    let box_ = gtk::Box::new(gtk::Orientation::Vertical, 12);
    // Query BlueZ off the GTK thread: `bluetoothctl show` can block when
    // bluetoothd is absent (e.g. nested/test sessions), which must not delay
    // the first paint of the Settings window.
    let lbl = gtk::Label::new(Some("Bluetooth controller: checking…"));
    lbl.set_halign(gtk::Align::Start);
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
    let note = gtk::Label::new(Some(
        "Full Bluetooth pairing requires the BlueZ stack and a Bluetooth adapter.",
    ));
    note.set_halign(gtk::Align::Start);
    note.set_hexpand(true);
    note.set_wrap(true);
    box_.append(&note);
    frame.set_child(Some(&box_));
    page.append(&frame);
    page
}

fn build_keyboard_page() -> gtk::Box {
    let page = gtk::Box::new(gtk::Orientation::Vertical, 0);
    page.set_margin_top(24);
    page.set_margin_bottom(24);
    page.set_margin_start(24);
    page.set_margin_end(24);
    page.set_vexpand(true);

    let frame = gtk::Frame::new(Some("Keyboard Shortcuts"));
    let grid = gtk::Grid::new();
    grid.set_column_spacing(24);
    grid.set_row_spacing(8);
    grid.set_margin_start(12);
    grid.set_margin_top(8);
    grid.attach(&gtk::Label::new(Some("Shortcut")), 0, 0, 1, 1);
    grid.attach(&gtk::Label::new(Some("Action")), 1, 0, 1, 1);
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
        grid.attach(&s, 0, r, 1, 1);
        grid.attach(&a, 1, r, 1, 1);
    }
    frame.set_child(Some(&grid));
    page.append(&frame);
    page
}

fn build_about_page() -> gtk::Box {
    let page = gtk::Box::new(gtk::Orientation::Vertical, 0);
    page.set_margin_top(24);
    page.set_margin_bottom(24);
    page.set_margin_start(24);
    page.set_margin_end(24);
    page.set_vexpand(true);

    let frame = gtk::Frame::new(Some("About This PC"));
    let box_ = gtk::Box::new(gtk::Orientation::Vertical, 8);

    let push = |box_: &gtk::Box, label: &str, value: &str| {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        let l = gtk::Label::new(Some(label));
        l.set_halign(gtk::Align::Start);
        l.set_width_chars(20);
        let v = gtk::Label::new(Some(value));
        v.set_halign(gtk::Align::Start);
        v.set_hexpand(true);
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

fn refresh_wallpaper_label(label: &gtk::Label, config: &Arc<Mutex<Config>>) {
    let text = config
        .lock()
        .unwrap()
        .wallpaper
        .as_ref()
        .map(|p| format!("Wallpaper: {}", p.display()))
        .unwrap_or_else(|| "Wallpaper: none (default)".to_string());
    label.set_label(&text);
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
window.background { background-color: #24262c; color: #f5f5f7; }
scrolledwindow, viewport, stack { background-color: transparent; }
headerbar { background-image: none; background-color: #2c2f36; border: none; border-bottom: 1px solid rgba(0, 0, 0, 0.40); box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.08); min-height: 46px; }
headerbar .title { color: #f5f5f7; font-weight: 700; }
headerbar button.suggested-action { background-image: none; background-color: #0A84FF; color: #ffffff; border: 1px solid rgba(255, 255, 255, 0.24); border-radius: 10px; padding: 5px 12px; font-weight: 600; box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.28), 0 2px 6px rgba(0, 0, 0, 0.24); }
headerbar button.suggested-action:hover { background-color: #1A8FFF; }
frame { background-color: rgba(255, 255, 255, 0.045); border: 1px solid rgba(255, 255, 255, 0.10); border-radius: 12px; padding: 12px 14px; box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.06); }
frame > label { color: rgba(255, 255, 255, 0.92); font-weight: 600; font-size: 13px; }
frame button { background-image: none; background-color: rgba(255, 255, 255, 0.08); color: #f5f5f7; border: 1px solid rgba(255, 255, 255, 0.14); border-radius: 8px; padding: 5px 10px; box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.10); }
frame button:hover { background-color: rgba(255, 255, 255, 0.12); }
dropdown > button { background-image: none; background-color: rgba(255, 255, 255, 0.08); color: #f5f5f7; border: 1px solid rgba(255, 255, 255, 0.14); border-radius: 8px; padding: 5px 10px; box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.10); }
dropdown > button:hover { background-color: rgba(255, 255, 255, 0.12); }
.settings-sidebar { background-color: #202329; border-right: 1px solid rgba(255, 255, 255, 0.10); min-width: 220px; padding: 10px 0; border-radius: 0; color: #f5f5f7; }
.navigation-sidebar { min-width: 220px; }
.sidebar-button { background-image: none; background-color: transparent; border: none; border-radius: 9px; padding: 0; min-height: 34px; margin: 1px 6px; color: #f5f5f7; box-shadow: none; }
.sidebar-button label { color: inherit; }
.sidebar-button:hover { background-color: rgba(255, 255, 255, 0.08); }
.sidebar-button.active { background-color: rgba(10, 132, 255, 0.36); color: #ffffff; box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.24), inset 0 0 0 1px rgba(0, 0, 0, 0.12); }
.sidebar-button.active:hover { background-color: rgba(10, 132, 255, 0.46); }
.sidebar-icon { opacity: 1; }
.settings-title { font-weight: 700; font-size: 15px; }
.theme-button { background-image: none; border-radius: 10px; padding: 6px 14px; border: 1px solid rgba(255, 255, 255, 0.20); background-color: rgba(120, 120, 128, 0.18); color: inherit; box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.22); }
.theme-button:hover { background-color: rgba(120, 120, 128, 0.26); }
.theme-button.active { background-color: #0A84FF; color: #ffffff; border-color: rgba(140, 200, 255, 0.35); box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.30), 0 2px 6px rgba(0, 0, 0, 0.18); }
.glass-level-hint { font-size: 12px; opacity: 0.72; }
/* Neutral controls shared by every settings page (dark default, light below). */
scale > trough { min-height: 6px; border-radius: 999px; background-image: none; background-color: rgba(255, 255, 255, 0.18); box-shadow: inset 0 1px 2px rgba(0, 0, 0, 0.24); }
scale > trough > highlight,
scale > trough > fill { min-height: 6px; border-radius: 999px; background-image: none; background-color: #0A84FF; border-color: #0A84FF; }
scale > trough > slider { min-width: 18px; min-height: 18px; margin: -6px; border-radius: 999px; border: 1px solid rgba(0, 0, 0, 0.16); background-image: none; background-color: #ffffff; box-shadow: 0 2px 5px rgba(0, 0, 0, 0.26), inset 0 1px 0 rgba(255, 255, 255, 0.90); }
scale > trough > slider:hover,
scale > trough > slider:active { background-color: #ffffff; border-color: rgba(0, 0, 0, 0.22); box-shadow: 0 2px 7px rgba(0, 0, 0, 0.30), inset 0 1px 0 rgba(255, 255, 255, 0.95); }
switch { min-width: 42px; min-height: 24px; border-radius: 999px; background-image: none; background-color: rgba(120, 120, 128, 0.36); border: 1px solid rgba(255, 255, 255, 0.12); box-shadow: inset 0 1px 2px rgba(0, 0, 0, 0.22); }
switch:checked { background-color: #34C759; border-color: rgba(52, 199, 89, 0.72); }
switch > slider { min-width: 20px; min-height: 20px; border-radius: 999px; background-image: none; background-color: #ffffff; border: none; box-shadow: 0 1px 3px rgba(0, 0, 0, 0.28); }
.liquid-glass-scale { padding: 6px 0; margin-top: 2px; margin-bottom: 0; }
.liquid-glass-scale > trough { min-height: 8px; border-radius: 999px; background-image: none; background-color: rgba(120, 120, 128, 0.30); box-shadow: inset 0 1px 2px rgba(0, 0, 0, 0.24); }
.liquid-glass-scale > trough > highlight,
.liquid-glass-scale > trough > fill { min-height: 8px; border-radius: 999px; background-image: none; background-color: #0A84FF; border-color: #0A84FF; }
.liquid-glass-scale > trough > slider { min-width: 20px; min-height: 20px; margin: -6px; border-radius: 999px; border-style: solid; border-width: 1px; border-color: rgba(0, 0, 0, 0.16); background-image: none; background-color: #ffffff; box-shadow: 0 2px 5px rgba(0, 0, 0, 0.28), inset 0 1px 0 rgba(255, 255, 255, 0.90); }
.liquid-glass-scale > trough > slider:hover { background-color: #ffffff; border-color: rgba(0, 0, 0, 0.20); box-shadow: 0 2px 7px rgba(0, 0, 0, 0.32), inset 0 1px 0 rgba(255, 255, 255, 0.95); }
.liquid-glass-scale > trough > slider:active { background-color: #f7f7f9; border-color: rgba(0, 0, 0, 0.24); }

/* Light appearance for the Settings window and grouped cards. */
window.background.light { background-color: #f2f2f7; color: #1d1d1f; }
window.background.light headerbar { background-image: none; background-color: #f7f7fa; border-bottom: 1px solid rgba(0, 0, 0, 0.12); box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.85); }
window.background.light headerbar .title,
window.background.light .settings-title { color: #1d1d1f; }
window.background.light frame { background-color: rgba(255, 255, 255, 0.72); border-color: rgba(0, 0, 0, 0.10); box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.92), 0 1px 2px rgba(15, 23, 42, 0.04); }
window.background.light frame > label { color: rgba(29, 29, 31, 0.88); }
window.background.light frame button,
window.background.light dropdown > button { background-image: none; background-color: rgba(120, 120, 128, 0.12); color: #1d1d1f; border-color: rgba(0, 0, 0, 0.12); box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.72); }
window.background.light frame button:hover,
window.background.light dropdown > button:hover { background-color: rgba(120, 120, 128, 0.20); }
window.background.light .theme-button { background-image: none; background-color: rgba(120, 120, 128, 0.14); color: #1d1d1f; border-color: rgba(0, 0, 0, 0.12); box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.72); }
window.background.light .theme-button:hover { background-color: rgba(120, 120, 128, 0.22); }
window.background.light .theme-button.active { background-color: #0A84FF; color: #ffffff; border-color: rgba(10, 132, 255, 0.58); box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.34), 0 2px 6px rgba(10, 132, 255, 0.24); }
window.background.light .sidebar-button { color: #1d1d1f; }
window.background.light .sidebar-button:hover { background-color: rgba(0, 0, 0, 0.06); }
window.background.light .sidebar-button.active { background-color: #0A84FF; color: #ffffff; box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.30), 0 2px 6px rgba(10, 132, 255, 0.24); }
window.background.light .sidebar-button.active:hover { background-color: #1A8FFF; }
window.background.light separator { background-color: rgba(0, 0, 0, 0.10); min-width: 1px; }
.liquid-glass-scale > trough:disabled { background-color: rgba(120, 120, 128, 0.18); }
window.background.light .liquid-glass-scale > trough { background-color: rgba(120, 120, 128, 0.24); box-shadow: inset 0 1px 2px rgba(0, 0, 0, 0.16); }
window.background.light .settings-sidebar { background-color: #f2f2f7; color: #1d1d1f; border-right-color: rgba(0, 0, 0, 0.10); }
window.background.light scale > trough { background-color: rgba(120, 120, 128, 0.24); box-shadow: inset 0 1px 2px rgba(0, 0, 0, 0.14); }
window.background.light switch { background-color: rgba(120, 120, 128, 0.26); border-color: rgba(0, 0, 0, 0.08); box-shadow: inset 0 1px 2px rgba(0, 0, 0, 0.12); }
window.background.light switch:checked { background-color: #34C759; border-color: rgba(52, 199, 89, 0.72); }
window.background.light switch > slider { background-color: #ffffff; box-shadow: 0 1px 3px rgba(15, 23, 42, 0.22); }

/* macOS 27 Golden Gate Liquid Glass sidebars: edge-to-edge, darkened edge
 * and bright specular rim; the transparency level feeds the background color
 * from the dynamic Liquid Glass stylesheet. */
.settings-sidebar.liquid-glass,
.navigation-sidebar.liquid-glass {
  backdrop-filter: blur(30px) saturate(180%);
  background-image: linear-gradient(180deg, rgba(255, 255, 255, 0.09) 0%, rgba(255, 255, 255, 0.02) 28%, rgba(255, 255, 255, 0.0) 60%, rgba(255, 255, 255, 0.03) 100%);
  background-color: rgba(20, 23, 28, 0.44);
  color: #f5f5f7;
  border: none;
  border-right: 1px solid rgba(0, 0, 0, 0.34);
  border-radius: 0;
  box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.26), inset 0 0 0 1px rgba(0, 0, 0, 0.20), 4px 0 24px rgba(0, 0, 0, 0.24);
}
.settings-sidebar.liquid-glass.light,
.navigation-sidebar.liquid-glass.light {
  background-image: linear-gradient(180deg, rgba(255, 255, 255, 0.38) 0%, rgba(255, 255, 255, 0.08) 30%, rgba(255, 255, 255, 0.0) 62%, rgba(255, 255, 255, 0.14) 100%);
  background-color: rgba(250, 250, 252, 0.62);
  color: #1d1d1f;
  border-right: 1px solid rgba(0, 0, 0, 0.10);
  box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.85), inset 0 0 0 1px rgba(0, 0, 0, 0.04), 4px 0 22px rgba(15, 23, 42, 0.10);
}
.settings-sidebar.frosted-glass,
.navigation-sidebar.frosted-glass {
  backdrop-filter: blur(36px) saturate(160%);
  background-image: linear-gradient(180deg, rgba(255, 255, 255, 0.08) 0%, rgba(255, 255, 255, 0.02) 34%, rgba(255, 255, 255, 0.03) 100%);
  background-color: rgba(34, 37, 44, 0.68);
  color: #f5f5f7;
  border: none;
  border-right: 1px solid rgba(0, 0, 0, 0.34);
  border-radius: 0;
  box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.22), inset 0 0 0 1px rgba(0, 0, 0, 0.18);
}
.settings-sidebar.frosted-glass.light,
.navigation-sidebar.frosted-glass.light {
  background-image: linear-gradient(180deg, rgba(255, 255, 255, 0.42) 0%, rgba(255, 255, 255, 0.12) 34%, rgba(255, 255, 255, 0.16) 100%);
  background-color: rgba(250, 250, 252, 0.86);
  color: #1d1d1f;
  border-right: 1px solid rgba(0, 0, 0, 0.10);
  box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.85), inset 0 0 0 1px rgba(0, 0, 0, 0.04);
}
.settings-sidebar.reduced-transparency,
.navigation-sidebar.reduced-transparency {
  backdrop-filter: none;
  background-image: none;
  background-color: rgba(26, 27, 30, 0.98);
  color: #f5f5f7;
  border: none;
  border-right: 1px solid rgba(255, 255, 255, 0.10);
  border-radius: 0;
  box-shadow: none;
}
.settings-sidebar.reduced-transparency.light,
.navigation-sidebar.reduced-transparency.light {
  background-image: none;
  background-color: rgba(242, 242, 246, 0.98);
  color: #1d1d1f;
  border-right: 1px solid rgba(0, 0, 0, 0.10);
  box-shadow: none;
}
.settings-sidebar.chromatic-aberration,
.navigation-sidebar.chromatic-aberration {
  box-shadow: inset 1px 1px 0 rgba(105, 225, 255, 0.26), inset -1px -1px 0 rgba(255, 100, 155, 0.22), inset 0 1px 0 rgba(255, 255, 255, 0.26), inset 0 0 0 1px rgba(0, 0, 0, 0.20), 4px 0 24px rgba(0, 0, 0, 0.24);
}
.settings-sidebar.chromatic-aberration.light,
.navigation-sidebar.chromatic-aberration.light {
  box-shadow: inset 1px 1px 0 rgba(105, 225, 255, 0.24), inset -1px -1px 0 rgba(255, 100, 155, 0.20), inset 0 1px 0 rgba(255, 255, 255, 0.85), inset 0 0 0 1px rgba(0, 0, 0, 0.04), 4px 0 22px rgba(15, 23, 42, 0.10);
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
