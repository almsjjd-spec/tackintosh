//! tackintosh-settings: macOS 27 Golden Gate System Settings for tackintosh-shell.
//!
//! Reads and writes `~/.config/tackintosh-shell/config.toml` and asks the
//! running shell to reload its configuration via the
//! `org.tackintosh.Shell.ReloadConfig` D-Bus method.

use gtk4 as gtk;
use gtk4::gio;
use gtk4::prelude::*;
use std::cell::{Cell, RefCell};
use std::fs;
use std::path::PathBuf;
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum ThemeChoice {
    Light,
    Dark,
    Auto,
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
    window.set_default_size(764, 720);
    window.set_decorated(false);
    window.add_css_class("settings-window");

    // Arc<Mutex> (rather than Rc<RefCell>) because Switch property
    // notifications require a `Send + Sync` closure.
    let config = Arc::new(Mutex::new(Config::load()));
    {
        let cfg = config.lock().unwrap().clone();
        apply_liquid_glass_css(&cfg);
        if matches!(cfg.theme, ThemeMode::Light) {
            window.add_css_class("light");
        }
    }

    // Outer transparent frame leaves room for the macOS-style window shadow.
    let outer = gtk::Box::new(gtk::Orientation::Vertical, 0);
    outer.add_css_class("settings-outer");
    let shell = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    shell.add_css_class("settings-shell");

    // ---- Sidebar ----
    let sidebar = gtk::Box::new(gtk::Orientation::Vertical, 0);
    sidebar.add_css_class("settings-sidebar");
    {
        let cfg = config.lock().unwrap();
        apply_glass_classes(&sidebar, &cfg);
    }
    sidebar.set_hexpand(false);
    sidebar.set_vexpand(true);
    sidebar.set_size_request(232, -1);

    // Draggable top strip with macOS traffic lights.
    let top_strip = gtk::Overlay::new();
    top_strip.add_css_class("settings-sidebar-top");
    top_strip.set_size_request(-1, 46);
    let handle = gtk::WindowHandle::new();
    let handle_fill = gtk::Box::new(gtk::Orientation::Vertical, 0);
    handle_fill.set_hexpand(true);
    handle_fill.set_vexpand(true);
    handle.set_child(Some(&handle_fill));
    top_strip.set_child(Some(&handle));

    let lights = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    lights.add_css_class("traffic-lights");
    lights.set_halign(gtk::Align::Start);
    lights.set_valign(gtk::Align::Center);
    lights.set_margin_start(18);

    let close_btn = gtk::Button::new();
    close_btn.add_css_class("traffic-light");
    close_btn.add_css_class("traffic-red");
    close_btn.set_tooltip_text(Some("Close"));
    let win_close = window.clone();
    close_btn.connect_clicked(move |_| win_close.close());
    lights.append(&close_btn);

    let min_btn = gtk::Button::new();
    min_btn.add_css_class("traffic-light");
    min_btn.add_css_class("traffic-yellow");
    min_btn.set_tooltip_text(Some("Minimize"));
    let win_min = window.clone();
    min_btn.connect_clicked(move |_| win_min.minimize());
    lights.append(&min_btn);

    let max_btn = gtk::Button::new();
    max_btn.add_css_class("traffic-light");
    max_btn.add_css_class("traffic-green");
    max_btn.set_tooltip_text(Some("Zoom"));
    let win_max = window.clone();
    max_btn.connect_clicked(move |_| {
        if win_max.is_maximized() {
            win_max.unmaximize();
        } else {
            win_max.maximize();
        }
    });
    lights.append(&max_btn);
    top_strip.add_overlay(&lights);
    sidebar.append(&top_strip);

    // ---- Search field ----
    let search_wrap = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    search_wrap.add_css_class("settings-search-wrap");
    let search = gtk::SearchEntry::new();
    search.add_css_class("settings-search");
    search.set_placeholder_text(Some("Search"));
    search.set_hexpand(true);
    search_wrap.append(&search);
    sidebar.append(&search_wrap);

    // ---- Account header ----
    sidebar.append(&build_account_header());

    // ---- Pages ----
    let stack = gtk::Stack::new();
    stack.set_hexpand(true);
    stack.set_vexpand(true);
    stack.set_transition_type(gtk::StackTransitionType::Crossfade);
    stack.set_transition_duration(140);

    let pages: Vec<(&'static str, gtk::Box)> = vec![
        ("wifi", build_wifi_page()),
        ("bluetooth", build_bluetooth_page()),
        ("network", build_network_page()),
        ("vpn", build_vpn_page()),
        ("battery", build_battery_page()),
        ("general", build_general_page()),
        ("accessibility", build_accessibility_page()),
        (
            "appearance",
            build_appearance_page(Arc::clone(&config), &window, &sidebar),
        ),
        ("dock", build_desktop_dock_page(Arc::clone(&config))),
        ("displays", build_displays_page()),
        ("menu_bar", build_menu_bar_page(Arc::clone(&config))),
        ("siri", build_siri_page()),
        ("spotlight", build_spotlight_page()),
        (
            "wallpaper",
            build_wallpaper_page(Arc::clone(&config), &window),
        ),
        ("notifications", build_notifications_page()),
        ("sound", build_sound_page()),
    ];
    for (id, page) in &pages {
        stack.add_named(page, Some(id));
    }

    // ---- Content pane ----
    let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
    content.add_css_class("settings-content");
    content.set_hexpand(true);
    content.set_vexpand(true);

    let page_header = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    page_header.add_css_class("settings-page-header");

    let nav_pill = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    nav_pill.add_css_class("settings-nav-pill");
    nav_pill.set_valign(gtk::Align::Center);
    let back = nav_arrow_button("go-previous-symbolic", "Back");
    let nav_divider = gtk::Separator::new(gtk::Orientation::Vertical);
    nav_divider.add_css_class("settings-nav-divider");
    nav_divider.set_margin_top(6);
    nav_divider.set_margin_bottom(6);
    let forward = nav_arrow_button("go-next-symbolic", "Forward");
    nav_pill.append(&back);
    nav_pill.append(&nav_divider);
    nav_pill.append(&forward);
    page_header.append(&nav_pill);

    let page_title = gtk::Label::new(Some("Appearance"));
    page_title.add_css_class("settings-page-title");
    page_title.set_halign(gtk::Align::Start);
    page_title.set_hexpand(true);
    page_header.append(&page_title);

    let stack_scroll = gtk::ScrolledWindow::new();
    stack_scroll.set_child(Some(&stack));
    stack_scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    stack_scroll.set_vexpand(true);
    stack_scroll.add_css_class("settings-scroll");

    content.append(&page_header);
    content.append(&stack_scroll);

    // ---- Sidebar navigation, grouped exactly like macOS 27 System Settings ----
    let groups: &[&[NavItem]] = &[
        &[
            NavItem {
                id: "wifi",
                label: "Wi-Fi",
                icon: "settings-wifi.svg",
                keywords: &["wifi", "wi-fi", "wireless", "networks"],
            },
            NavItem {
                id: "bluetooth",
                label: "Bluetooth",
                icon: "settings-bluetooth.svg",
                keywords: &["bluez", "devices", "wireless"],
            },
            NavItem {
                id: "network",
                label: "Network",
                icon: "settings-network.svg",
                keywords: &["ethernet", "interfaces", "ip", "traffic", "firewall"],
            },
            NavItem {
                id: "vpn",
                label: "VPN",
                icon: "settings-vpn.svg",
                keywords: &["tunnel", "wireguard", "openvpn", "private network"],
            },
            NavItem {
                id: "battery",
                label: "Battery",
                icon: "settings-battery.svg",
                keywords: &["power", "charging", "energy"],
            },
        ],
        &[
            NavItem {
                id: "general",
                label: "General",
                icon: "settings-general.svg",
                keywords: &["about", "software", "update", "storage", "system", "airdrop"],
            },
            NavItem {
                id: "accessibility",
                label: "Accessibility",
                icon: "settings-accessibility.svg",
                keywords: &["vision", "hearing", "voiceover", "zoom", "pointer"],
            },
            NavItem {
                id: "appearance",
                label: "Appearance",
                icon: "settings-appearance.svg",
                keywords: &[
                    "theme", "light", "dark", "auto", "liquid", "glass", "transparency",
                    "chromatic", "aberration", "color", "accent", "icon", "widget", "folder",
                ],
            },
            NavItem {
                id: "dock",
                label: "Desktop & Dock",
                icon: "settings-dock.svg",
                keywords: &[
                    "dock", "size", "magnification", "auto hide", "autohide", "desktop",
                    "stage manager", "genie", "wallpaper click",
                ],
            },
            NavItem {
                id: "displays",
                label: "Displays",
                icon: "settings-displays.svg",
                keywords: &["monitor", "screen", "resolution", "night shift", "true tone"],
            },
            NavItem {
                id: "menu_bar",
                label: "Menu Bar",
                icon: "settings-menubar.svg",
                keywords: &["menubar", "top bar", "background", "tint", "clock"],
            },
            NavItem {
                id: "siri",
                label: "Siri",
                icon: "settings-siri.svg",
                keywords: &["assistant", "voice", "apple intelligence"],
            },
            NavItem {
                id: "spotlight",
                label: "Spotlight",
                icon: "settings-spotlight.svg",
                keywords: &["search", "shortcuts", "index", "finder"],
            },
            NavItem {
                id: "wallpaper",
                label: "Wallpaper",
                icon: "settings-wallpaper.svg",
                keywords: &["background", "desktop", "picture", "image", "dynamic", "screen saver"],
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
                id: "sound",
                label: "Sound",
                icon: "settings-sound.svg",
                keywords: &["audio", "volume", "speaker", "alert", "output"],
            },
        ],
    ];

    let nav_scroll = gtk::ScrolledWindow::new();
    nav_scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    nav_scroll.set_vexpand(true);
    let nav_box = gtk::Box::new(gtk::Orientation::Vertical, 0);
    nav_box.add_css_class("settings-nav");
    nav_box.set_margin_start(10);
    nav_box.set_margin_end(10);
    nav_box.set_margin_bottom(14);

    let rows = Rc::new(RefCell::new(Vec::<NavRow>::new()));
    let initial_page = match std::env::var("TACKINTOSH_SETTINGS_PAGE").ok().as_deref() {
        Some("dock") => "dock",
        Some("wallpaper") => "wallpaper",
        _ => "appearance",
    };
    let history = Rc::new(RefCell::new(NavHistory {
        entries: vec![initial_page],
        index: 0,
    }));

    for (group_idx, group) in groups.iter().enumerate() {
        if group_idx > 0 {
            let gap = gtk::Box::new(gtk::Orientation::Vertical, 0);
            gap.add_css_class("settings-nav-gap");
            gap.set_size_request(-1, 14);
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
        initial_page,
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

    shell.append(&sidebar);
    shell.append(&content);
    outer.append(&shell);
    window.set_child(Some(&outer));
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
    let raw_name = if !real.is_empty() && real != "Unknown" {
        real
    } else if !user.is_empty() {
        user
    } else {
        "Local User".to_string()
    };
    let mut chars = raw_name.chars();
    let display_name = match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => "Local User".to_string(),
    };

    let account = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    account.add_css_class("settings-account");

    let avatar = bundled_image("settings-avatar.svg", Some(40));
    avatar.add_css_class("settings-avatar-img");
    account.append(&avatar);

    let text = gtk::Box::new(gtk::Orientation::Vertical, 0);
    text.set_hexpand(true);
    text.set_valign(gtk::Align::Center);
    let name = gtk::Label::new(Some(&display_name));
    name.add_css_class("settings-account-name");
    name.set_halign(gtk::Align::Start);
    let sub = gtk::Label::new(Some("Apple Account"));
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
    btn.add_css_class("settings-nav-button");
    let inner = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    inner.set_hexpand(true);
    inner.set_valign(gtk::Align::Center);
    let icon = bundled_image(icon_file, Some(22));
    icon.add_css_class("sidebar-icon");
    inner.append(&icon);
    let lbl = gtk::Label::new(Some(label));
    lbl.add_css_class("settings-nav-label");
    lbl.set_halign(gtk::Align::Start);
    lbl.set_hexpand(true);
    lbl.set_valign(gtk::Align::Center);
    lbl.set_ellipsize(gtk::pango::EllipsizeMode::End);
    inner.append(&lbl);
    btn.set_child(Some(&inner));
    btn
}

// ---------------------------------------------------------------------------
// Shared macOS 27 settings building blocks
// ---------------------------------------------------------------------------

fn bundled_image(file_name: &str, pixel_size: Option<i32>) -> gtk::Image {
    if let Some(path) = apps::bundled_icon_path(file_name) {
        let image = gtk::Image::from_file(path.to_string_lossy().as_ref());
        if let Some(size) = pixel_size {
            image.set_pixel_size(size);
        }
        image
    } else {
        let image = gtk::Image::from_icon_name("image-missing");
        if let Some(size) = pixel_size {
            image.set_pixel_size(size);
        }
        image
    }
}

fn asset_path(file_name: &str) -> PathBuf {
    apps::bundled_icon_path(file_name).unwrap_or_else(|| PathBuf::from("assets/icons").join(file_name))
}

fn asset_picture(file_name: &str, width: i32, height: i32) -> gtk::Picture {
    let pic = gtk::Picture::new();
    pic.add_css_class("settings-asset-picture");
    pic.set_content_fit(gtk::ContentFit::Cover);
    pic.set_can_shrink(true);
    pic.set_size_request(width, height);
    if let Some(path) = apps::bundled_icon_path(file_name) {
        pic.set_filename(Some(path.as_path()));
    }
    pic
}

fn page_root() -> gtk::Box {
    let page = gtk::Box::new(gtk::Orientation::Vertical, 10);
    page.set_margin_top(10);
    page.set_margin_bottom(28);
    page.set_margin_start(22);
    page.set_margin_end(22);
    page.set_vexpand(true);
    page
}

fn section_title(text: &str) -> gtk::Label {
    let lbl = gtk::Label::new(Some(text));
    lbl.add_css_class("settings-section-title");
    lbl.set_halign(gtk::Align::Start);
    lbl.set_margin_start(10);
    lbl
}

fn settings_card() -> gtk::Box {
    let card = gtk::Box::new(gtk::Orientation::Vertical, 0);
    card.add_css_class("settings-card");
    card
}

fn card_push<W: IsA<gtk::Widget>>(card: &gtk::Box, row: &W, index: &mut usize) {
    if *index > 0 {
        let sep = gtk::Separator::new(gtk::Orientation::Horizontal);
        sep.add_css_class("settings-card-separator");
        sep.set_margin_start(10);
        sep.set_margin_end(10);
        card.append(&sep);
    }
    card.append(row);
    *index += 1;
}

fn row_text(title: &str, subtitle: Option<&str>) -> gtk::Box {
    let text = gtk::Box::new(gtk::Orientation::Vertical, 2);
    text.set_hexpand(true);
    text.set_valign(gtk::Align::Center);
    let title_lbl = gtk::Label::new(Some(title));
    title_lbl.set_halign(gtk::Align::Start);
    title_lbl.add_css_class("settings-row-title");
    text.append(&title_lbl);
    if let Some(sub) = subtitle {
        let sub_lbl = gtk::Label::new(Some(sub));
        sub_lbl.set_halign(gtk::Align::Start);
        sub_lbl.set_wrap(true);
        sub_lbl.set_wrap_mode(gtk::pango::WrapMode::WordChar);
        sub_lbl.set_xalign(0.0);
        sub_lbl.set_max_width_chars(58);
        sub_lbl.add_css_class("settings-row-subtitle");
        text.append(&sub_lbl);
    }
    text
}

fn settings_row<W: IsA<gtk::Widget>>(
    title: &str,
    subtitle: Option<&str>,
    control: &W,
) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    row.add_css_class("settings-row");
    row.append(&row_text(title, subtitle));
    let control_widget = control.as_ref();
    control_widget.set_valign(gtk::Align::Center);
    row.append(control_widget);
    row
}

fn settings_switch(active: bool) -> gtk::Switch {
    let sw = gtk::Switch::new();
    sw.add_css_class("settings-switch");
    sw.set_active(active);
    sw.set_valign(gtk::Align::Center);
    sw
}

fn stepper_button() -> gtk::Button {
    let btn = gtk::Button::new();
    btn.add_css_class("settings-stepper");
    btn.set_valign(gtk::Align::Center);
    let arrows = gtk::Box::new(gtk::Orientation::Vertical, 0);
    arrows.set_halign(gtk::Align::Center);
    arrows.set_valign(gtk::Align::Center);
    let up = gtk::Image::from_icon_name("go-up-symbolic");
    up.set_pixel_size(8);
    let down = gtk::Image::from_icon_name("go-down-symbolic");
    down.set_pixel_size(8);
    arrows.append(&up);
    arrows.append(&down);
    btn.set_child(Some(&arrows));
    btn
}

fn option_row(
    title: &str,
    subtitle: Option<&str>,
    options: &'static [&'static str],
    initial: usize,
) -> gtk::Box {
    let initial = initial.min(options.len().saturating_sub(1));
    let value = gtk::Label::new(Some(options[initial]));
    value.add_css_class("settings-value");
    let step = stepper_button();
    let idx = Rc::new(Cell::new(initial));
    let value_c = value.clone();
    step.connect_clicked(move |_| {
        let next = (idx.get() + 1) % options.len();
        idx.set(next);
        value_c.set_label(options[next]);
    });
    let right = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    right.set_valign(gtk::Align::Center);
    right.append(&value);
    right.append(&step);
    settings_row(title, subtitle, &right)
}

fn option_row_value(
    title: &str,
    value_text: &str,
    options: &'static [&'static str],
    initial: usize,
) -> gtk::Box {
    let value = gtk::Label::new(Some(if value_text.is_empty() {
        options[initial]
    } else {
        value_text
    }));
    value.add_css_class("settings-value");
    let step = stepper_button();
    let idx = Rc::new(Cell::new(initial));
    let value_c = value.clone();
    step.connect_clicked(move |_| {
        let next = (idx.get() + 1) % options.len();
        idx.set(next);
        value_c.set_label(options[next]);
    });
    let right = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    right.set_valign(gtk::Align::Center);
    right.append(&value);
    right.append(&step);
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    row.add_css_class("settings-row");
    let lbl = gtk::Label::new(Some(title));
    lbl.add_css_class("settings-row-title");
    lbl.set_halign(gtk::Align::Start);
    lbl.set_hexpand(true);
    row.append(&lbl);
    row.append(&right);
    row
}

fn settings_slider(
    min: f64,
    max: f64,
    step: f64,
    value: f64,
) -> (gtk::Scale, gtk::Adjustment) {
    let adj = gtk::Adjustment::new(value, min, max, step, step * 4.0, 0.0);
    let scale = gtk::Scale::new(gtk::Orientation::Horizontal, Some(&adj));
    scale.add_css_class("settings-scale");
    scale.set_draw_value(false);
    scale.set_hexpand(true);
    (scale, adj)
}

fn pill_button(label: &str) -> gtk::Button {
    let btn = gtk::Button::with_label(label);
    btn.add_css_class("settings-pill-button");
    btn
}

fn apply_theme_choice(
    choice: ThemeChoice,
    config: &Arc<Mutex<Config>>,
    window: &gtk::ApplicationWindow,
    sidebar: &gtk::Box,
    light_btn: &gtk::Button,
    dark_btn: &gtk::Button,
    auto_btn: &gtk::Button,
) {
    use chrono::Timelike;
    let effective = match choice {
        ThemeChoice::Light => ThemeMode::Light,
        ThemeChoice::Dark => ThemeMode::Dark,
        ThemeChoice::Auto => {
            let hour = chrono::Local::now().hour();
            if (7..19).contains(&hour) {
                ThemeMode::Light
            } else {
                ThemeMode::Dark
            }
        }
    };
    let snapshot = {
        let mut s = config.lock().unwrap();
        s.theme = effective;
        let _ = s.save();
        s.clone()
    };
    if matches!(effective, ThemeMode::Light) {
        window.add_css_class("light");
    } else {
        window.remove_css_class("light");
    }
    apply_liquid_glass_css(&snapshot);
    apply_glass_classes(sidebar, &snapshot);
    for (btn, c) in [
        (light_btn, ThemeChoice::Light),
        (dark_btn, ThemeChoice::Dark),
        (auto_btn, ThemeChoice::Auto),
    ] {
        if c == choice {
            btn.add_css_class("active");
        } else {
            btn.remove_css_class("active");
        }
    }
    reload_shell_config();
    eprintln!("tackintosh-settings: theme set to {effective:?}");
}

fn build_appearance_page(
    config: Arc<Mutex<Config>>,
    window: &gtk::ApplicationWindow,
    sidebar: &gtk::Box,
) -> gtk::Box {
    let page = page_root();

    // === Card 1: Appearance + Liquid Glass ===
    let card = settings_card();
    let mut idx = 0usize;

    // Appearance tiles (Light / Dark / Auto)
    let app_row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    app_row.add_css_class("settings-row");
    app_row.add_css_class("settings-row-appearance");
    let app_lbl = gtk::Label::new(Some("Appearance"));
    app_lbl.add_css_class("settings-row-title");
    app_lbl.set_halign(gtk::Align::Start);
    app_lbl.set_valign(gtk::Align::Start);
    app_lbl.set_hexpand(true);
    app_row.append(&app_lbl);

    let tiles = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    tiles.set_valign(gtk::Align::Start);
    let light = appearance_choice("Light", "settings-tile-light.svg");
    let dark = appearance_choice("Dark", "settings-tile-dark.svg");
    let auto = appearance_choice("Auto", "settings-tile-auto.svg");
    match config.lock().unwrap().theme {
        ThemeMode::Light => light.add_css_class("active"),
        ThemeMode::Dark => dark.add_css_class("active"),
    }
    tiles.append(&light);
    tiles.append(&dark);
    tiles.append(&auto);
    app_row.append(&tiles);
    card_push(&card, &app_row, &mut idx);

    let l_cfg = Arc::clone(&config);
    let l_win = window.clone();
    let l_side = sidebar.clone();
    let (l_b, d_b, a_b) = (light.clone(), dark.clone(), auto.clone());
    light.connect_clicked(move |_| {
        apply_theme_choice(
            ThemeChoice::Light,
            &l_cfg,
            &l_win,
            &l_side,
            &l_b,
            &d_b,
            &a_b,
        );
    });
    let d_cfg = Arc::clone(&config);
    let d_win = window.clone();
    let d_side = sidebar.clone();
    let (l_b, d_b, a_b) = (light.clone(), dark.clone(), auto.clone());
    dark.connect_clicked(move |_| {
        apply_theme_choice(
            ThemeChoice::Dark,
            &d_cfg,
            &d_win,
            &d_side,
            &l_b,
            &d_b,
            &a_b,
        );
    });
    let a_cfg = Arc::clone(&config);
    let a_win = window.clone();
    let a_side = sidebar.clone();
    let (l_b, d_b, a_b) = (light.clone(), dark.clone(), auto.clone());
    auto.connect_clicked(move |_| {
        apply_theme_choice(
            ThemeChoice::Auto,
            &a_cfg,
            &a_win,
            &a_side,
            &l_b,
            &d_b,
            &a_b,
        );
    });

    // Liquid Glass preview + slider
    let lg_row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    lg_row.add_css_class("settings-row");
    lg_row.add_css_class("settings-row-lg");
    let lg_lbl = gtk::Label::new(Some("Liquid Glass"));
    lg_lbl.add_css_class("settings-row-title");
    lg_lbl.set_halign(gtk::Align::Start);
    lg_lbl.set_valign(gtk::Align::Start);
    lg_lbl.set_hexpand(true);
    lg_row.append(&lg_lbl);

    let lg_right = gtk::Box::new(gtk::Orientation::Vertical, 17);
    lg_right.set_size_request(264, -1);

    let lg_preview = gtk::Overlay::new();
    lg_preview.add_css_class("settings-lg-preview");
    lg_preview.set_size_request(264, 169);
    lg_preview.set_overflow(gtk::Overflow::Hidden);
    let lg_pic = gtk::Picture::new();
    lg_pic.add_css_class("settings-lg-picture");
    lg_pic.set_content_fit(gtk::ContentFit::Cover);
    lg_pic.set_can_shrink(true);
    lg_pic.set_hexpand(true);
    lg_pic.set_vexpand(true);
    if let Some(p) = apps::bundled_icon_path("settings-liquid-preview.svg") {
        lg_pic.set_filename(Some(p.as_path()));
    }
    lg_preview.set_child(Some(&lg_pic));

    let toolbar = gtk::Box::new(gtk::Orientation::Horizontal, 5);
    toolbar.add_css_class("settings-lg-toolbar");
    toolbar.set_halign(gtk::Align::Fill);
    toolbar.set_valign(gtk::Align::Start);
    toolbar.set_margin_top(8);
    toolbar.set_margin_start(8);
    toolbar.set_margin_end(8);
    toolbar.append(&lg_chip_icon("settings-share.svg"));
    toolbar.append(&lg_chip_icon("settings-ellipsis.svg"));
    toolbar.append(&lg_chip_icon("settings-copy.svg"));
    let search_chip = gtk::Box::new(gtk::Orientation::Horizontal, 7);
    search_chip.add_css_class("settings-lg-search-chip");
    search_chip.set_hexpand(true);
    let mag = bundled_image("settings-magnifier.svg", Some(16));
    search_chip.append(&mag);
    let search_lbl = gtk::Label::new(Some("Search"));
    search_lbl.add_css_class("settings-lg-search-label");
    search_chip.append(&search_lbl);
    toolbar.append(&search_chip);
    lg_preview.add_overlay(&toolbar);

    let caption = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    caption.add_css_class("settings-lg-caption");
    caption.set_valign(gtk::Align::End);
    caption.set_halign(gtk::Align::Fill);
    let caption_lbl = gtk::Label::new(Some("Welcome to Apple Park"));
    caption_lbl.add_css_class("settings-lg-caption-label");
    caption_lbl.set_halign(gtk::Align::Start);
    caption_lbl.set_hexpand(true);
    caption_lbl.set_margin_start(14);
    caption.append(&caption_lbl);
    lg_preview.add_overlay(&caption);
    lg_right.append(&lg_preview);

    let slider_row = gtk::Box::new(gtk::Orientation::Horizontal, 7);
    slider_row.set_valign(gtk::Align::Center);
    let left_end = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    left_end.add_css_class("settings-glass-end");
    left_end.add_css_class("settings-glass-end-light");
    left_end.set_size_request(24, 18);
    let right_end = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    right_end.add_css_class("settings-glass-end");
    right_end.add_css_class("settings-glass-end-dark");
    right_end.set_size_request(24, 18);
    slider_row.set_size_request(-1, 22);
    let lg_scale = gtk::Scale::with_range(
        gtk::Orientation::Horizontal,
        LIQUID_GLASS_LEVEL_MIN as f64,
        LIQUID_GLASS_LEVEL_MAX as f64,
        1.0,
    );
    lg_scale.add_css_class("liquid-glass-scale");
    lg_scale.set_draw_value(false);
    lg_scale.set_hexpand(true);
    lg_scale.set_valign(gtk::Align::Center);
    lg_scale.set_value(config.lock().unwrap().liquid_glass_level_clamped() as f64);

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
        gtk::glib::timeout_add_local_once(std::time::Duration::from_millis(120), move || {
            if *generation_check.borrow() == generation {
                reload_shell_config();
                eprintln!("tackintosh-settings: Liquid Glass level applied");
            }
        });
    });
    slider_row.append(&left_end);
    slider_row.append(&lg_scale);
    slider_row.append(&right_end);
    lg_right.append(&slider_row);
    lg_row.append(&lg_right);
    card_push(&card, &lg_row, &mut idx);
    page.append(&card);

    // === Theme ===
    let theme_title = section_title("Theme");
    theme_title.set_margin_top(18);
    page.append(&theme_title);
    let theme_card = settings_card();
    let mut tidx = 0usize;

    // Color swatches row
    let color_row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    color_row.add_css_class("settings-row");
    color_row.add_css_class("settings-color-row");
    let color_lbl = gtk::Label::new(Some("Color"));
    color_lbl.add_css_class("settings-row-title");
    color_lbl.set_halign(gtk::Align::Start);
    color_lbl.set_valign(gtk::Align::Start);
    color_lbl.set_margin_top(8);
    color_lbl.set_hexpand(true);
    color_row.append(&color_lbl);

    const SWATCHES: &[(&str, &str)] = &[
        ("Multicolor", "swatch-multi"),
        ("Blue", "swatch-blue"),
        ("Purple", "swatch-purple"),
        ("Pink", "swatch-pink"),
        ("Red", "swatch-red"),
        ("Orange", "swatch-orange"),
        ("Yellow", "swatch-yellow"),
        ("Green", "swatch-green"),
        ("Graphite", "swatch-graphite"),
        ("Violet", "swatch-violet"),
    ];
    let swatch_bar = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    swatch_bar.set_valign(gtk::Align::Center);
    let swatch_label = gtk::Label::new(Some("Multicolor"));
    swatch_label.add_css_class("settings-swatch-label");
    let mut swatch_entries: Vec<(gtk::Button, &'static str)> = Vec::new();
    for (i, (name, class)) in SWATCHES.iter().copied().enumerate() {
        let btn = gtk::Button::new();
        btn.add_css_class("settings-swatch");
        if i == 0 {
            let img = bundled_image("settings-multicolor.svg", Some(27));
            btn.set_child(Some(&img));
            btn.add_css_class("active");
        } else {
            let dot = gtk::Box::new(gtk::Orientation::Horizontal, 0);
            dot.add_css_class("settings-swatch-dot");
            dot.add_css_class(class);
            dot.set_size_request(25, 25);
            dot.set_halign(gtk::Align::Center);
            dot.set_valign(gtk::Align::Center);
            btn.set_child(Some(&dot));
        }
        btn.set_tooltip_text(Some(name));
        swatch_entries.push((btn.clone(), name));
        if i == 0 {
            let first = gtk::Box::new(gtk::Orientation::Vertical, 2);
            first.set_valign(gtk::Align::Center);
            first.append(&btn);
            first.append(&swatch_label);
            swatch_bar.append(&first);
        } else {
            btn.set_valign(gtk::Align::Start);
            btn.set_margin_top(2);
            swatch_bar.append(&btn);
        }
    }
    let swatch_list = Rc::new(swatch_entries);
    for (btn, name) in swatch_list.iter() {
        let all = Rc::clone(&swatch_list);
        let lbl = swatch_label.clone();
        let name = *name;
        btn.connect_clicked(move |clicked| {
            for (other, _) in all.iter() {
                if other == clicked {
                    other.add_css_class("active");
                } else {
                    other.remove_css_class("active");
                }
            }
            lbl.set_label(name);
        });
    }
    color_row.append(&swatch_bar);
    card_push(&theme_card, &color_row, &mut tidx);

    // Text highlight color
    let highlight_right = gtk::Box::new(gtk::Orientation::Horizontal, 7);
    highlight_right.set_valign(gtk::Align::Center);
    let grad_dot = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    grad_dot.add_css_class("settings-grad-dot");
    grad_dot.set_size_request(16, 16);
    highlight_right.append(&grad_dot);
    let auto_lbl = gtk::Label::new(Some("Automatic"));
    auto_lbl.add_css_class("settings-value");
    highlight_right.append(&auto_lbl);
    highlight_right.append(&stepper_button());
    let hl_row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    hl_row.add_css_class("settings-row");
    let hl_lbl = gtk::Label::new(Some("Text highlight color"));
    hl_lbl.add_css_class("settings-row-title");
    hl_lbl.set_halign(gtk::Align::Start);
    hl_lbl.set_hexpand(true);
    hl_row.append(&hl_lbl);
    hl_row.append(&highlight_right);
    card_push(&theme_card, &hl_row, &mut tidx);
    page.append(&theme_card);

    // Icon & widget style card
    let style_card = settings_card();
    let mut sidx = 0usize;
    let style_row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    style_row.add_css_class("settings-row");
    style_row.add_css_class("settings-style-row");
    let style_lbl = gtk::Label::new(Some("Icon & widget style"));
    style_lbl.add_css_class("settings-row-title");
    style_lbl.set_halign(gtk::Align::Start);
    style_lbl.set_valign(gtk::Align::Center);
    style_lbl.set_hexpand(true);
    style_row.append(&style_lbl);

    let style_tiles = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    style_tiles.set_valign(gtk::Align::Center);
    let mut style_buttons: Vec<(gtk::Button, &'static str)> = Vec::new();
    for (i, (label, asset)) in [
        ("Default", "settings-iconstyle-default.svg"),
        ("Dark", "settings-iconstyle-dark.svg"),
        ("Clear", "settings-iconstyle-clear.svg"),
        ("Tinted", "settings-iconstyle-tinted.svg"),
    ]
    .iter()
    .copied()
    .enumerate()
    {
        let btn = gtk::Button::new();
        btn.add_css_class("settings-style-tile");
        if i == 0 {
            btn.add_css_class("active");
        }
        let col = gtk::Box::new(gtk::Orientation::Vertical, 4);
        col.set_halign(gtk::Align::Center);
        let frame = gtk::Box::new(gtk::Orientation::Vertical, 0);
        frame.add_css_class("settings-style-frame");
        let img = asset_picture(asset, 32, 32);
        frame.append(&img);
        col.append(&frame);
        let lbl = gtk::Label::new(Some(label));
        lbl.add_css_class("settings-tile-label");
        col.append(&lbl);
        btn.set_child(Some(&col));
        style_tiles.append(&btn);
        style_buttons.push((btn, label));
    }
    let style_list = Rc::new(style_buttons);
    for (btn, _) in style_list.iter() {
        let all = Rc::clone(&style_list);
        btn.connect_clicked(move |clicked| {
            for (other, _) in all.iter() {
                if other == clicked {
                    other.add_css_class("active");
                } else {
                    other.remove_css_class("active");
                }
            }
        });
    }
    style_row.append(&style_tiles);
    card_push(&style_card, &style_row, &mut sidx);

    // Folder color row
    let folder_right = gtk::Box::new(gtk::Orientation::Horizontal, 7);
    folder_right.set_valign(gtk::Align::Center);
    let folder_dot = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    folder_dot.add_css_class("settings-folder-dot");
    folder_dot.set_size_request(14, 14);
    folder_right.append(&folder_dot);
    let folder_lbl = gtk::Label::new(Some("Automatic"));
    folder_lbl.add_css_class("settings-value");
    folder_right.append(&folder_lbl);
    folder_right.append(&stepper_button());
    let folder_row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    folder_row.add_css_class("settings-row");
    let folder_title = gtk::Label::new(Some("Folder color"));
    folder_title.add_css_class("settings-row-title");
    folder_title.set_halign(gtk::Align::Start);
    folder_title.set_hexpand(true);
    folder_row.append(&folder_title);
    folder_row.append(&folder_right);
    card_push(&style_card, &folder_row, &mut sidx);
    page.append(&style_card);

    // === Below-the-fold shell controls ===
    page.append(&section_title("Glass & Effects"));
    let glass_card = settings_card();
    let mut gidx = 0usize;

    // Glass style cycle
    let glass_value = gtk::Label::new(None);
    glass_value.add_css_class("settings-value");
    let glass_step = stepper_button();
    let glass_modes: &'static [(&'static str, &'static str)] = &[
        ("Liquid Glass", GLASS_MODE_LIQUID),
        ("Frosted Glass", GLASS_MODE_FROSTED),
        ("Reduced Transparency", GLASS_MODE_REDUCED),
    ];
    let current_glass = config.lock().unwrap().glass_mode.clone();
    let initial_idx = glass_modes
        .iter()
        .position(|(_, id)| *id == current_glass)
        .unwrap_or(0);
    glass_value.set_label(glass_modes[initial_idx].0);
    let glass_idx = Rc::new(Cell::new(initial_idx));
    let state_glass = Arc::clone(&config);
    let sidebar_glass = sidebar.clone();
    let glass_value_c = glass_value.clone();
    glass_step.connect_clicked(move |_| {
        let next = (glass_idx.get() + 1) % glass_modes.len();
        glass_idx.set(next);
        glass_value_c.set_label(glass_modes[next].0);
        let mode = glass_modes[next].1;
        let snapshot = {
            let mut s = state_glass.lock().unwrap();
            s.glass_mode = mode.to_string();
            let _ = s.save();
            s.clone()
        };
        apply_liquid_glass_css(&snapshot);
        apply_glass_classes(&sidebar_glass, &snapshot);
        reload_shell_config();
        eprintln!("tackintosh-settings: glass mode set to {mode}");
    });
    let glass_right = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    glass_right.set_valign(gtk::Align::Center);
    glass_right.append(&glass_value);
    glass_right.append(&glass_step);
    let glass_row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    glass_row.add_css_class("settings-row");
    let glass_lbl = gtk::Label::new(Some("Glass style"));
    glass_lbl.add_css_class("settings-row-title");
    glass_lbl.set_halign(gtk::Align::Start);
    glass_lbl.set_hexpand(true);
    glass_row.append(&glass_lbl);
    glass_row.append(&glass_right);
    card_push(&glass_card, &glass_row, &mut gidx);

    let chroma_sw = settings_switch(config.lock().unwrap().chromatic_aberration);
    let state_chroma = Arc::clone(&config);
    chroma_sw.connect_notify(Some("active"), move |sw, _| {
        let snapshot = {
            let mut s = state_chroma.lock().unwrap();
            s.chromatic_aberration = sw.is_active();
            let _ = s.save();
            s.clone()
        };
        apply_liquid_glass_css(&snapshot);
        reload_shell_config();
        eprintln!(
            "tackintosh-settings: chromatic aberration set to {}",
            sw.is_active()
        );
    });
    let chroma_row = settings_row(
        "RGB edge dispersion",
        Some("Lens refraction tint along Liquid Glass edges"),
        &chroma_sw,
    );
    card_push(&glass_card, &chroma_row, &mut gidx);
    page.append(&glass_card);

    page
}

fn appearance_choice(label: &str, asset: &str) -> gtk::Button {
    let btn = gtk::Button::new();
    btn.add_css_class("settings-tile-button");
    let content = gtk::Box::new(gtk::Orientation::Vertical, 4);
    content.set_halign(gtk::Align::Center);
    let frame = gtk::Box::new(gtk::Orientation::Vertical, 0);
    frame.add_css_class("settings-tile-frame");
    let img = asset_picture(asset, 73, 43);
    frame.append(&img);
    content.append(&frame);
    let lbl = gtk::Label::new(Some(label));
    lbl.add_css_class("settings-tile-label");
    content.append(&lbl);
    btn.set_child(Some(&content));
    btn
}

fn lg_chip_icon(asset: &str) -> gtk::Box {
    let chip = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    chip.add_css_class("settings-lg-chip");
    chip.set_valign(gtk::Align::Center);
    let img = bundled_image(asset, Some(16));
    img.set_halign(gtk::Align::Center);
    img.set_valign(gtk::Align::Center);
    chip.append(&img);
    chip
}

fn build_desktop_dock_page(config: Arc<Mutex<Config>>) -> gtk::Box {
    let page = page_root();
    page.set_spacing(6);
    page.append(&section_title("Dock"));

    // === Size / Magnification sliders ===
    let slider_card = settings_card();
    let sliders = gtk::Box::new(gtk::Orientation::Horizontal, 22);
    sliders.add_css_class("settings-dock-sliders");

    // Size column
    let size_col = gtk::Box::new(gtk::Orientation::Vertical, 0);
    size_col.set_hexpand(true);
    let size_title = gtk::Label::new(Some("Size"));
    size_title.add_css_class("settings-row-title");
    size_title.set_halign(gtk::Align::Start);
    size_col.append(&size_title);
    let initial_dock_size = config
        .lock()
        .unwrap()
        .dock_size
        .clamp(DOCK_SIZE_MIN, DOCK_SIZE_MAX);
    let (size_scale, size_adj) = settings_slider(
        DOCK_SIZE_MIN as f64,
        DOCK_SIZE_MAX as f64,
        1.0,
        initial_dock_size as f64,
    );
    let state_ds = Arc::clone(&config);
    let dock_debounce = Rc::new(RefCell::new(0u64));
    let dock_debounce_adj = Rc::clone(&dock_debounce);
    size_adj.connect_value_changed(move |adj| {
        let v = adj.value().round() as i32;
        {
            let mut s = state_ds.lock().unwrap();
            if s.dock_size == v {
                return;
            }
            s.dock_size = v;
            let _ = s.save();
        }
        let generation = {
            let mut g = dock_debounce_adj.borrow_mut();
            *g += 1;
            *g
        };
        let generation_check = Rc::clone(&dock_debounce_adj);
        gtk::glib::timeout_add_local_once(std::time::Duration::from_millis(140), move || {
            if *generation_check.borrow() == generation {
                reload_shell_config();
                eprintln!("tackintosh-settings: dock size applied");
            }
        });
    });
    size_col.append(&size_scale);
    let size_ends = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    let small_lbl = gtk::Label::new(Some("Small"));
    small_lbl.add_css_class("settings-slider-end");
    small_lbl.set_halign(gtk::Align::Start);
    small_lbl.set_hexpand(true);
    let large_lbl = gtk::Label::new(Some("Large"));
    large_lbl.add_css_class("settings-slider-end");
    large_lbl.set_halign(gtk::Align::End);
    size_ends.append(&small_lbl);
    size_ends.append(&large_lbl);
    size_col.append(&size_ends);
    sliders.append(&size_col);

    // Magnification column
    let mag_col = gtk::Box::new(gtk::Orientation::Vertical, 0);
    mag_col.set_hexpand(true);
    let mag_title = gtk::Label::new(Some("Magnification"));
    mag_title.add_css_class("settings-row-title");
    mag_title.set_halign(gtk::Align::Start);
    mag_col.append(&mag_title);
    let (mag_scale, _mag_adj) = settings_slider(0.0, 100.0, 1.0, 0.0);
    mag_col.append(&mag_scale);
    let mag_ends = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    let off_lbl = gtk::Label::new(Some("Off"));
    off_lbl.add_css_class("settings-slider-end");
    let mag_small = gtk::Label::new(Some("Small"));
    mag_small.add_css_class("settings-slider-end");
    mag_small.set_margin_start(22);
    let gap = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    gap.set_hexpand(true);
    let mag_large = gtk::Label::new(Some("Large"));
    mag_large.add_css_class("settings-slider-end");
    mag_ends.append(&off_lbl);
    mag_ends.append(&mag_small);
    mag_ends.append(&gap);
    mag_ends.append(&mag_large);
    mag_col.append(&mag_ends);
    sliders.append(&mag_col);
    slider_card.append(&sliders);
    page.append(&slider_card);

    // === Dock options ===
    let options_card = settings_card();
    options_card.set_margin_top(4);
    let mut idx = 0usize;
    card_push(
        &options_card,
        &option_row(
            "Dock position on screen",
            None,
            &["Bottom", "Left", "Right"],
            0,
        ),
        &mut idx,
    );
    card_push(
        &options_card,
        &option_row(
            "Minimized window animation",
            None,
            &["Genie Effect", "Scale Effect", "Suck Effect"],
            0,
        ),
        &mut idx,
    );
    card_push(
        &options_card,
        &option_row(
            "Window title bar double-click action",
            None,
            &["Zoom", "Minimize", "Do Nothing"],
            0,
        ),
        &mut idx,
    );
    let min_icon_sw = settings_switch(false);
    let min_icon_row = settings_row("Minimize windows into application icon", None, &min_icon_sw);
    card_push(&options_card, &min_icon_row, &mut idx);
    page.append(&options_card);

    // === Toggles ===
    let toggles_card = settings_card();
    toggles_card.set_margin_top(4);
    let mut tidx = 0usize;
    let autohide_sw = settings_switch(config.lock().unwrap().dock_auto_hide);
    let state_ah = Arc::clone(&config);
    autohide_sw.connect_notify(Some("active"), move |sw, _| {
        {
            let mut s = state_ah.lock().unwrap();
            s.dock_auto_hide = sw.is_active();
            let _ = s.save();
        }
        reload_shell_config();
        eprintln!(
            "tackintosh-settings: dock auto-hide set to {}",
            sw.is_active()
        );
    });
    let autohide_row = settings_row("Automatically hide and show the Dock", None, &autohide_sw);
    card_push(&toggles_card, &autohide_row, &mut tidx);

    for label in [
        "Animate opening applications",
        "Show indicators for open applications",
        "Show suggested and recent apps in Dock",
    ] {
        let sw = settings_switch(true);
        let row = settings_row(label, None, &sw);
        card_push(&toggles_card, &row, &mut tidx);
    }
    page.append(&toggles_card);

    // === Desktop & Stage Manager ===
    let stage_heading = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    stage_heading.set_margin_top(25);
    stage_heading.append(&section_title("Desktop & Stage Manager"));
    page.append(&stage_heading);

    let desktop_card = settings_card();
    desktop_card.set_margin_top(4);
    let mut didx = 0usize;
    let show_row = gtk::Box::new(gtk::Orientation::Horizontal, 14);
    show_row.add_css_class("settings-row");
    let show_lbl = gtk::Label::new(Some("Show items"));
    show_lbl.add_css_class("settings-row-title");
    show_lbl.set_halign(gtk::Align::Start);
    show_lbl.set_hexpand(true);
    show_row.append(&show_lbl);
    let on_desktop = gtk::CheckButton::with_label("On Desktop");
    on_desktop.add_css_class("settings-check");
    on_desktop.set_active(true);
    let in_stage = gtk::CheckButton::with_label("In Stage Manager");
    in_stage.add_css_class("settings-check");
    in_stage.set_active(false);
    show_row.append(&on_desktop);
    show_row.append(&in_stage);
    card_push(&desktop_card, &show_row, &mut didx);

    let click_row = option_row(
        "Click wallpaper to show desktop",
        Some("Click wallpaper to move windows out of the way, revealing your desktop items and widgets."),
        &["Always", "Only in Stage Manager", "Never"],
        0,
    );
    card_push(&desktop_card, &click_row, &mut didx);
    page.append(&desktop_card);

    let stage_card = settings_card();
    stage_card.set_margin_top(4);
    let mut stidx = 0usize;
    let stage_sw = settings_switch(false);
    let stage_row = settings_row(
        "Stage Manager",
        Some("Stage Manager arranges your recent windows into a single strip for reduced clutter."),
        &stage_sw,
    );
    card_push(&stage_card, &stage_row, &mut stidx);
    page.append(&stage_card);

    page
}

// ---------------------------------------------------------------------------
// Wallpaper
// ---------------------------------------------------------------------------

fn wallpaper_tile_button(
    title: &'static str,
    asset: &'static str,
    left_badge: Option<&'static str>,
    right_badge: Option<&'static str>,
    badge_kind: &'static str,
) -> gtk::Button {
    let btn = gtk::Button::new();
    btn.add_css_class("settings-wp-tile");
    let col = gtk::Box::new(gtk::Orientation::Vertical, 5);
    col.set_halign(gtk::Align::Center);
    let frame = gtk::Box::new(gtk::Orientation::Vertical, 0);
    frame.add_css_class("settings-wp-frame");
    let overlay = gtk::Overlay::new();
    overlay.add_css_class("settings-wp-thumb");
    overlay.set_size_request(104, 68);
    overlay.set_overflow(gtk::Overflow::Hidden);
    let img = bundled_image(asset, None);
    img.set_hexpand(true);
    img.set_vexpand(true);
    overlay.set_child(Some(&img));
    if let Some(sym) = left_badge {
        let badge = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        badge.add_css_class("settings-wp-badge");
        if badge_kind == "play" {
            badge.add_css_class("settings-wp-badge-play");
        }
        let lbl = gtk::Label::new(Some(sym));
        lbl.add_css_class("settings-wp-badge-label");
        badge.append(&lbl);
        badge.set_halign(gtk::Align::Start);
        badge.set_valign(gtk::Align::End);
        badge.set_margin_start(4);
        badge.set_margin_bottom(4);
        overlay.add_overlay(&badge);
    }
    if let Some(sym) = right_badge {
        let badge = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        badge.add_css_class("settings-wp-badge");
        let lbl = gtk::Label::new(Some(sym));
        lbl.add_css_class("settings-wp-badge-label");
        badge.append(&lbl);
        badge.set_halign(gtk::Align::End);
        badge.set_valign(gtk::Align::End);
        badge.set_margin_end(4);
        badge.set_margin_bottom(4);
        overlay.add_overlay(&badge);
    }
    frame.append(&overlay);
    col.append(&frame);
    let lbl = gtk::Label::new(Some(title));
    lbl.add_css_class("settings-wp-label");
    col.append(&lbl);
    btn.set_child(Some(&col));
    btn
}

fn wallpaper_more_heading(title: &str, more: &str) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    row.add_css_class("settings-wp-heading");
    let lbl = gtk::Label::new(Some(title));
    lbl.add_css_class("settings-section-title");
    lbl.set_halign(gtk::Align::Start);
    lbl.set_hexpand(true);
    let more_lbl = gtk::Label::new(Some(more));
    more_lbl.add_css_class("settings-show-all");
    more_lbl.set_halign(gtk::Align::End);
    row.append(&lbl);
    row.append(&more_lbl);
    row
}

fn select_wallpaper_tile(
    clicked: &gtk::Button,
    title: &'static str,
    asset: &'static str,
    all_buttons: &Rc<RefCell<Vec<gtk::Button>>>,
    preview: &gtk::Picture,
    title_label: &gtk::Label,
    config: &Arc<Mutex<Config>>,
) {
    for btn in all_buttons.borrow().iter() {
        if btn == clicked {
            btn.add_css_class("active");
        } else {
            btn.remove_css_class("active");
        }
    }
    if let Some(path) = apps::bundled_icon_path(asset) {
        preview.set_filename(Some(path.as_path()));
    }
    title_label.set_label(title);
    if asset == "wallpaper-golden-gate.svg" {
        let mut s = config.lock().unwrap();
        s.wallpaper = None;
        let _ = s.save();
        drop(s);
        reload_shell_config();
    }
}

fn build_wallpaper_page(config: Arc<Mutex<Config>>, window: &gtk::ApplicationWindow) -> gtk::Box {
    let page = page_root();
    page.set_margin_top(10);

    // --- Current wallpaper header ---
    let top = gtk::Box::new(gtk::Orientation::Horizontal, 16);
    let preview_wrap = gtk::Box::new(gtk::Orientation::Vertical, 0);
    preview_wrap.add_css_class("settings-wallpaper-preview");
    preview_wrap.set_size_request(164, 110);
    preview_wrap.set_overflow(gtk::Overflow::Hidden);
    let preview_pic = gtk::Picture::new();
    preview_pic.add_css_class("settings-wallpaper-prebic");
    preview_pic.set_content_fit(gtk::ContentFit::Cover);
    preview_pic.set_can_shrink(true);
    preview_pic.set_hexpand(true);
    preview_pic.set_vexpand(true);
    preview_wrap.append(&preview_pic);

    let initial_wallpaper = config
        .lock()
        .unwrap()
        .wallpaper
        .clone()
        .filter(|p| p.is_file());
    let initial_title = initial_wallpaper
        .as_ref()
        .and_then(|p| p.file_stem())
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "Golden Gate".to_string());
    let initial_asset = asset_path("wallpaper-golden-gate.svg");
    let initial_path = initial_wallpaper.unwrap_or(initial_asset);
    preview_pic.set_filename(Some(initial_path.as_path()));
    top.append(&preview_wrap);

    let right = gtk::Box::new(gtk::Orientation::Vertical, 8);
    right.set_hexpand(true);
    let info_card = settings_card();
    let mut iidx = 0usize;

    let wp_title_lbl = gtk::Label::new(Some(&initial_title));
    wp_title_lbl.add_css_class("settings-row-title");
    wp_title_lbl.set_halign(gtk::Align::Start);
    wp_title_lbl.set_hexpand(true);
    wp_title_lbl.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
    let variant = match config.lock().unwrap().theme {
        ThemeMode::Light => "Light",
        ThemeMode::Dark => "Dark",
    };
    let variant_lbl = gtk::Label::new(Some(variant));
    variant_lbl.add_css_class("settings-value");
    let variant_step = stepper_button();
    let var_opts: &'static [&'static str] = &["Light", "Dark", "Auto"];
    let var_idx = Rc::new(Cell::new(match variant {
        "Dark" => 1,
        _ => 0,
    }));
    let variant_c = variant_lbl.clone();
    variant_step.connect_clicked(move |_| {
        let next = (var_idx.get() + 1) % var_opts.len();
        var_idx.set(next);
        variant_c.set_label(var_opts[next]);
    });
    let variant_right = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    variant_right.set_valign(gtk::Align::Center);
    variant_right.append(&variant_lbl);
    variant_right.append(&variant_step);
    let row1 = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    row1.add_css_class("settings-row");
    row1.append(&wp_title_lbl);
    row1.append(&variant_right);
    card_push(&info_card, &row1, &mut iidx);

    let show_spaces = settings_switch(true);
    let row2 = settings_row("Show on all Spaces", None, &show_spaces);
    card_push(&info_card, &row2, &mut iidx);
    right.append(&info_card);

    let actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    actions.set_halign(gtk::Align::End);
    let screen_saver = pill_button("Screen Saver...");
    let clock_appearance = pill_button("Clock Appearance...");
    actions.append(&screen_saver);
    actions.append(&clock_appearance);
    right.append(&actions);
    top.append(&right);
    page.append(&top);

    let divider = gtk::Separator::new(gtk::Orientation::Horizontal);
    divider.add_css_class("settings-section-divider");
    page.append(&divider);

    let all_tiles: Rc<RefCell<Vec<gtk::Button>>> = Rc::new(RefCell::new(Vec::new()));

    // --- Dynamic Wallpapers ---
    page.append(&wallpaper_more_heading("Dynamic Wallpapers", "Show All (35)"));
    let dyn_row = gtk::Box::new(gtk::Orientation::Horizontal, 14);
    for (title, asset, lb, rb) in [
        ("Golden Gate", "wallpaper-golden-gate.svg", Some("↓"), None),
        ("Tahoe", "wallpaper-tahoe.svg", Some("▷"), Some("↓")),
        ("Sequoia", "wallpaper-sequoia.svg", Some("◉"), Some("↓")),
        ("Macintosh", "wallpaper-macintosh.svg", Some("▷"), None),
    ] {
        let btn = wallpaper_tile_button(title, asset, lb, rb, "round");
        if asset == "wallpaper-golden-gate.svg" && initial_title == "Golden Gate" {
            btn.add_css_class("active");
        }
        all_tiles.borrow_mut().push(btn.clone());
        let all_c = Rc::clone(&all_tiles);
        let prev_c = preview_pic.clone();
        let title_c = wp_title_lbl.clone();
        let cfg_c = Arc::clone(&config);
        btn.connect_clicked(move |clicked| {
            select_wallpaper_tile(
                clicked, title, asset, &all_c, &prev_c, &title_c, &cfg_c,
            );
        });
        dyn_row.append(&btn);
    }
    page.append(&dyn_row);

    // --- Your Photos ---
    let photos_title = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    photos_title.add_css_class("settings-wp-heading");
    photos_title.append(&section_title("Your Photos"));
    page.append(&photos_title);
    let add_btn = gtk::Button::new();
    add_btn.add_css_class("settings-add-photo");
    let add_col = gtk::Box::new(gtk::Orientation::Vertical, 8);
    add_col.set_halign(gtk::Align::Center);
    add_col.set_valign(gtk::Align::Center);
    let add_img = bundled_image("settings-add-photo.svg", Some(38));
    add_col.append(&add_img);
    let add_lbl = gtk::Label::new(Some("Add Photo..."));
    add_lbl.add_css_class("settings-add-photo-label");
    add_col.append(&add_lbl);
    add_btn.set_child(Some(&add_col));
    let add_row = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    add_row.append(&add_btn);
    page.append(&add_row);

    let cfg_dialog = Arc::clone(&config);
    let win_dialog = window.clone();
    let prev_dialog = preview_pic.clone();
    let title_dialog = wp_title_lbl.clone();
    let tiles_dialog = Rc::clone(&all_tiles);
    add_btn.connect_clicked(move |_| {
        let dialog = gtk::FileDialog::new();
        let state_sel = Arc::clone(&cfg_dialog);
        let prev = prev_dialog.clone();
        let title_lbl = title_dialog.clone();
        let tiles = Rc::clone(&tiles_dialog);
        dialog.open(
            Some(&win_dialog),
            None::<&gio::Cancellable>,
            move |result| {
                if let Ok(file) = result {
                    if let Some(path) = file.path() {
                        {
                            let mut s = state_sel.lock().unwrap();
                            s.wallpaper = Some(path.clone());
                            let _ = s.save();
                        }
                        prev.set_filename(Some(path.as_path()));
                        let name = path
                            .file_stem()
                            .map(|s| s.to_string_lossy().to_string())
                            .unwrap_or_else(|| "Wallpaper".to_string());
                        title_lbl.set_label(&name);
                        for btn in tiles.borrow().iter() {
                            btn.remove_css_class("active");
                        }
                        reload_shell_config();
                        eprintln!("tackintosh-settings: wallpaper set");
                    }
                }
            },
        );
    });

    // --- Landscape ---
    let landscape_heading = wallpaper_more_heading("Landscape", "Show All (83)");
    landscape_heading.set_margin_top(8);
    page.append(&landscape_heading);
    let land_row = gtk::Box::new(gtk::Orientation::Horizontal, 14);
    for (title, asset) in [
        ("Golden Gate Sunset", "wallpaper-golden-gate-sunset.svg"),
        ("Tahoe Day", "wallpaper-tahoe-day.svg"),
        ("Sequoia Sunrise", "wallpaper-sequoia-sunrise.svg"),
        ("Sonoma Horizon", "wallpaper-sonoma-horizon.svg"),
    ] {
        let btn = wallpaper_tile_button(title, asset, Some("▶"), Some("↓"), "play");
        all_tiles.borrow_mut().push(btn.clone());
        let all_c = Rc::clone(&all_tiles);
        let prev_c = preview_pic.clone();
        let title_c = wp_title_lbl.clone();
        let cfg_c = Arc::clone(&config);
        btn.connect_clicked(move |clicked| {
            select_wallpaper_tile(
                clicked, title, asset, &all_c, &prev_c, &title_c, &cfg_c,
            );
        });
        land_row.append(&btn);
    }
    page.append(&land_row);

    // --- Cityscape ---
    let city_heading = wallpaper_more_heading("Cityscape", "Show All (30)");
    city_heading.set_margin_top(8);
    page.append(&city_heading);
    let city_row = gtk::Box::new(gtk::Orientation::Horizontal, 14);
    for (title, asset) in [
        ("San Francisco", "wallpaper-city-pink.svg"),
        ("Golden Gate Bridge", "wallpaper-city-bridge.svg"),
        ("Los Angeles", "wallpaper-city-gold.svg"),
        ("New York", "wallpaper-city-neon.svg"),
    ] {
        let btn = wallpaper_tile_button(title, asset, Some("▶"), None, "play");
        all_tiles.borrow_mut().push(btn.clone());
        let all_c = Rc::clone(&all_tiles);
        let prev_c = preview_pic.clone();
        let title_c = wp_title_lbl.clone();
        let cfg_c = Arc::clone(&config);
        btn.connect_clicked(move |clicked| {
            select_wallpaper_tile(
                clicked, title, asset, &all_c, &prev_c, &title_c, &cfg_c,
            );
        });
        city_row.append(&btn);
    }
    page.append(&city_row);

    page
}

// ---------------------------------------------------------------------------
// Other System Settings pages
// ---------------------------------------------------------------------------

fn build_wifi_page() -> gtk::Box {
    let page = page_root();
    page.append(&section_title("Wi-Fi"));
    let card = settings_card();
    let mut idx = 0usize;
    let sw = settings_switch(true);
    card_push(
        &card,
        &settings_row(
            "Wi-Fi",
            Some("Connected to tackintosh-net"),
            &sw,
        ),
        &mut idx,
    );
    card_push(
        &card,
        &option_row("Ask to join networks", Some("Known networks will be joined automatically."), &["Ask", "Notify", "Never"], 0),
        &mut idx,
    );
    page.append(&card);

    page.append(&section_title("Known Networks"));
    let known = settings_card();
    let mut kidx = 0usize;
    let joined = option_row_value("tackintosh-net", "Automatic", &["Automatic", "Private", "Public"], 0);
    card_push(&known, &joined, &mut kidx);
    page.append(&known);
    page
}

fn build_bluetooth_page() -> gtk::Box {
    let page = page_root();
    page.append(&section_title("Bluetooth"));
    let card = settings_card();
    let mut idx = 0usize;
    let sw = settings_switch(true);
    card_push(&card, &settings_row("Bluetooth", None, &sw), &mut idx);
    page.append(&card);

    let devices = settings_card();
    let mut didx = 0usize;
    let lbl = gtk::Label::new(Some("Bluetooth controller: checking…"));
    lbl.add_css_class("settings-row-subtitle");
    lbl.set_halign(gtk::Align::Start);
    lbl.set_hexpand(true);
    let status_row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    status_row.add_css_class("settings-row");
    status_row.add_css_class("settings-row-tall");
    status_row.append(&lbl);
    card_push(&devices, &status_row, &mut didx);
    let note = option_row_value(
        "Discoverable as",
        "Tackintosh",
        &["Tackintosh", "Not Discoverable"],
        0,
    );
    card_push(&devices, &note, &mut didx);

    let lbl_update = lbl;
    let (tx, rx) = async_channel::bounded::<String>(1);
    std::thread::spawn(move || {
        let _ = tx.send_blocking(bluetooth_powered());
    });
    let _ = gtk::glib::spawn_future_local(async move {
        if let Ok(powered) = rx.recv().await {
            lbl_update.set_label(&format!("Bluetooth controller: {powered}"));
        }
    });
    page.append(&devices);
    page
}

fn build_network_page() -> gtk::Box {
    let page = page_root();
    page.append(&section_title("Network"));
    let card = settings_card();
    let mut idx = 0usize;
    let mut rows: Vec<(String, String, String)> = Vec::new();
    for (name, rx, tx) in read_network_interfaces() {
        rows.push((name, bytes_human(rx), bytes_human(tx)));
    }
    if rows.is_empty() {
        rows.push(("No network interfaces".to_string(), "—".to_string(), "—".to_string()));
    }
    for (name, rx, tx) in rows {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        row.add_css_class("settings-row");
        let name_lbl = gtk::Label::new(Some(&name));
        name_lbl.add_css_class("settings-row-title");
        name_lbl.set_halign(gtk::Align::Start);
        name_lbl.set_hexpand(true);
        let stats = gtk::Label::new(Some(&format!("↓ {rx}   ↑ {tx}")));
        stats.add_css_class("settings-value");
        stats.set_halign(gtk::Align::End);
        row.append(&name_lbl);
        row.append(&stats);
        card_push(&card, &row, &mut idx);
    }
    page.append(&card);
    page
}

fn build_vpn_page() -> gtk::Box {
    let page = page_root();
    page.append(&section_title("VPN"));
    let card = settings_card();
    let mut idx = 0usize;
    let sw = settings_switch(false);
    card_push(
        &card,
        &settings_row("VPN", Some("No VPN configurations"), &sw),
        &mut idx,
    );
    page.append(&card);
    page.append(&section_title("VPN Configurations"));
    let configs = settings_card();
    let mut cidx = 0usize;
    card_push(
        &configs,
        &option_row("Add VPN Configuration...", None, &["Add VPN Configuration...", "IKEv2", "WireGuard"], 0),
        &mut cidx,
    );
    page.append(&configs);
    page
}

fn build_battery_page() -> gtk::Box {
    let page = page_root();
    page.append(&section_title("Battery"));
    let card = settings_card();
    let mut idx = 0usize;
    let level = read_battery_percent();
    let (title, value) = match level {
        Some(p) => ("Battery Level", format!("{p}%")),
        None => ("Battery", "No battery detected".to_string()),
    };
    let lbl = gtk::Label::new(Some(&value));
    lbl.add_css_class("settings-value");
    card_push(&card, &settings_row(title, None, &lbl), &mut idx);
    let health = gtk::Label::new(Some("Normal"));
    health.add_css_class("settings-value");
    card_push(&card, &settings_row("Battery Health", None, &health), &mut idx);
    page.append(&card);

    page.append(&section_title("Low Power Mode"));
    let lpm = settings_card();
    let mut lidx = 0usize;
    let sw = settings_switch(false);
    card_push(&lpm, &settings_row("Low Power Mode", Some("Reduce energy usage to extend battery life."), &sw), &mut lidx);
    card_push(&lpm, &option_row("On battery power", None, &["Never", "Always", "Only in Low Power Mode"], 0), &mut lidx);
    page.append(&lpm);
    page
}

fn build_general_page() -> gtk::Box {
    let page = page_root();
    page.append(&section_title("About"));
    let card = settings_card();
    let mut idx = 0usize;
    for (label, value) in [
        ("Operating System", read_os_pretty_name()),
        ("Kernel", read_kernel()),
        ("Processor", read_cpu_model()),
        ("Memory", read_mem_total()),
    ] {
        let v = gtk::Label::new(Some(&value));
        v.add_css_class("settings-value");
        v.set_ellipsize(gtk::pango::EllipsizeMode::End);
        v.set_max_width_chars(34);
        card_push(&card, &settings_row(label, None, &v), &mut idx);
    }
    page.append(&card);

    page.append(&section_title("System"));
    let sys = settings_card();
    let mut sidx = 0usize;
    card_push(&sys, &option_row("Software Update", None, &["Automatic", "Check Daily", "Manual"], 0), &mut sidx);
    card_push(&sys, &option_row("Storage", Some("Desktop shell configuration and bundled assets."), &["Manage...", "Optimize Storage", "Show in Finder"], 0), &mut sidx);
    page.append(&sys);
    page
}

fn build_accessibility_page() -> gtk::Box {
    let page = page_root();
    page.append(&section_title("Vision"));
    let card = settings_card();
    let mut idx = 0usize;
    let voiceover = settings_switch(false);
    card_push(&card, &settings_row("VoiceOver", None, &voiceover), &mut idx);
    let zoom = settings_switch(false);
    card_push(&card, &settings_row("Zoom", None, &zoom), &mut idx);
    let contrast = settings_switch(false);
    card_push(&card, &settings_row("Increase contrast", None, &contrast), &mut idx);
    let motion = settings_switch(false);
    card_push(&card, &settings_row("Reduce motion", None, &motion), &mut idx);
    page.append(&card);

    page.append(&section_title("Hearing"));
    let hearing = settings_card();
    let mut hidx = 0usize;
    let mono = settings_switch(false);
    card_push(&hearing, &settings_row("Mono Audio", None, &mono), &mut hidx);
    let flash = settings_switch(false);
    card_push(&hearing, &settings_row("Flash the screen for alerts", None, &flash), &mut hidx);
    page.append(&hearing);
    page
}

fn build_displays_page() -> gtk::Box {
    let page = page_root();
    let count = gtk::gdk::Display::default()
        .map(|display| display.monitors().n_items())
        .unwrap_or(0);
    page.append(&section_title("Displays"));
    let card = settings_card();
    let mut idx = 0usize;
    let info = if count == 0 {
        "No displays detected".to_string()
    } else {
        format!("{count} display(s) detected")
    };
    let info_lbl = gtk::Label::new(Some(&info));
    info_lbl.add_css_class("settings-value");
    card_push(&card, &settings_row("Displays", None, &info_lbl), &mut idx);
    card_push(&card, &option_row_value("Resolution", "Default", &["Default", "1440 × 900", "1920 × 1080"], 0), &mut idx);
    card_push(&card, &option_row("Refresh rate", None, &["60 Hz", "75 Hz", "120 Hz"], 0), &mut idx);
    page.append(&card);

    page.append(&section_title("Color"));
    let color = settings_card();
    let mut cidx = 0usize;
    let truetone = settings_switch(true);
    card_push(&color, &settings_row("True Tone", None, &truetone), &mut cidx);
    let night = settings_switch(false);
    card_push(&color, &settings_row("Night Shift", None, &night), &mut cidx);
    card_push(&color, &option_row("Night Shift schedule", None, &["Off", "Sunset to Sunrise", "Custom"], 0), &mut cidx);
    page.append(&color);
    page
}

fn build_menu_bar_page(config: Arc<Mutex<Config>>) -> gtk::Box {
    let page = page_root();
    page.append(&section_title("Menu Bar"));
    let card = settings_card();
    let mut idx = 0usize;
    let mb_sw = settings_switch(config.lock().unwrap().menu_bar_background);
    let state_mb = Arc::clone(&config);
    mb_sw.connect_notify(Some("active"), move |sw, _| {
        {
            let mut s = state_mb.lock().unwrap();
            s.menu_bar_background = sw.is_active();
            let _ = s.save();
        }
        reload_shell_config();
        eprintln!(
            "tackintosh-settings: menu bar background set to {}",
            sw.is_active()
        );
    });
    card_push(
        &card,
        &settings_row(
            "Always show tinted menu bar background",
            Some("macOS 27 floats the menu bar over the wallpaper and adapts its text to the backdrop."),
            &mb_sw,
        ),
        &mut idx,
    );
    page.append(&card);

    page.append(&section_title("Menu Bar Items"));
    let items = settings_card();
    let mut iidx = 0usize;
    card_push(&items, &option_row("Clock", None, &["Show date and time", "Show time only", "Show date only"], 0), &mut iidx);
    card_push(&items, &option_row("Battery", None, &["Show percentage", "Show icon", "Hide"], 0), &mut iidx);
    let auto_hide = settings_switch(false);
    card_push(&items, &settings_row("Automatically hide and show the menu bar", None, &auto_hide), &mut iidx);
    page.append(&items);

    page.append(&section_title("Liquid Glass"));
    let glass = settings_card();
    let mut gidx = 0usize;
    card_push(&glass, &option_row("Menu bar tint", None, &["Automatic", "Clear", "Tinted"], 0), &mut gidx);
    page.append(&glass);
    page
}

fn build_siri_page() -> gtk::Box {
    let page = page_root();
    page.append(&section_title("Siri"));
    let card = settings_card();
    let mut idx = 0usize;
    let ask = settings_switch(false);
    card_push(&card, &settings_row("Ask Siri", Some("Siri helps you get things done with your voice."), &ask), &mut idx);
    page.append(&card);

    page.append(&section_title("Siri Suggestions"));
    let sugg = settings_card();
    let mut sidx = 0usize;
    let suggestions = settings_switch(true);
    card_push(&sugg, &settings_row("Show suggestions in Spotlight", None, &suggestions), &mut sidx);
    let share = settings_switch(true);
    card_push(&sugg, &settings_row("Suggestions from Apple", None, &share), &mut sidx);
    card_push(&sugg, &option_row("Siri Voice", None, &["System Default", "American", "British"], 0), &mut sidx);
    page.append(&sugg);
    page
}

fn build_spotlight_page() -> gtk::Box {
    let page = page_root();
    page.append(&section_title("Spotlight Search"));
    let card = settings_card();
    let mut idx = 0usize;
    let search = settings_switch(true);
    card_push(&card, &settings_row("Spotlight Search", Some("Search apps, files, and calculations."), &search), &mut idx);
    page.append(&card);

    page.append(&section_title("Search Results"));
    let results = settings_card();
    let mut ridx = 0usize;
    for label in ["Applications", "Calculator", "Documents", "Folders", "System Settings"] {
        let sw = settings_switch(true);
        card_push(&results, &settings_row(label, None, &sw), &mut ridx);
    }
    page.append(&results);

    page.append(&section_title("Keyboard Shortcuts"));
    let shortcuts = settings_card();
    let mut kidx = 0usize;
    card_push(&shortcuts, &settings_row("Show Spotlight search", None, &keycap_label("⌘ Space")), &mut kidx);
    card_push(&shortcuts, &settings_row("Open Launchpad", None, &keycap_label("⌘ A")), &mut kidx);
    card_push(&shortcuts, &settings_row("Close overlays", None, &keycap_label("Esc")), &mut kidx);
    page.append(&shortcuts);
    page
}

fn keycap_label(text: &str) -> gtk::Label {
    let lbl = gtk::Label::new(Some(text));
    lbl.add_css_class("settings-keycap");
    lbl
}

fn build_notifications_page() -> gtk::Box {
    let page = page_root();
    page.append(&section_title("Notification Center"));
    let card = settings_card();
    let mut idx = 0usize;
    let status = gtk::Label::new(Some("On"));
    status.add_css_class("settings-value");
    card_push(&card, &settings_row("Allow notifications", Some("Provided by tackintosh-shell"), &status), &mut idx);
    let banner = settings_switch(true);
    card_push(&card, &settings_row("Show banners", None, &banner), &mut idx);
    let sounds = settings_switch(true);
    card_push(&card, &settings_row("Play sound for notifications", None, &sounds), &mut idx);
    page.append(&card);

    page.append(&section_title("Banner Behavior"));
    let behavior = settings_card();
    let mut bidx = 0usize;
    card_push(&behavior, &option_row("Banner duration", None, &["5 seconds", "10 seconds", "Until dismissed"], 0), &mut bidx);
    card_push(&behavior, &option_row("Banner position", None, &["Top right, below the menu bar", "Top left", "Bottom right"], 0), &mut bidx);
    card_push(&behavior, &option_row("Notification Center", None, &["Slides in from the right edge"], 0), &mut bidx);
    page.append(&behavior);
    page
}

fn build_sound_page() -> gtk::Box {
    let page = page_root();
    page.append(&section_title("Output & Input"));
    let card = settings_card();
    let mut idx = 0usize;
    let output = option_row_value("Output device", "Built-in Audio", &["Built-in Audio", "HDMI Audio", "Line Out"], 0);
    card_push(&card, &output, &mut idx);
    let input = option_row_value("Input device", "Internal Microphone", &["Internal Microphone", "Line In", "None"], 0);
    card_push(&card, &input, &mut idx);
    page.append(&card);

    page.append(&section_title("Output Volume"));
    let vol_card = settings_card();
    let vol_row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    vol_row.add_css_class("settings-row");
    vol_row.add_css_class("settings-row-tall");
    let vol_lbl = gtk::Label::new(Some("Volume"));
    vol_lbl.add_css_class("settings-row-title");
    vol_lbl.set_halign(gtk::Align::Start);
    vol_lbl.set_valign(gtk::Align::Center);
    vol_lbl.set_hexpand(true);
    vol_row.append(&vol_lbl);
    let (vol_scale, _vol_adj) = settings_slider(0.0, 100.0, 1.0, 64.0);
    vol_scale.set_size_request(240, -1);
    vol_row.append(&vol_scale);
    card_push(&vol_card, &vol_row, &mut idx);
    page.append(&vol_card);

    page.append(&section_title("Sound Effects"));
    let effects = settings_card();
    let mut eidx = 0usize;
    let alert = settings_switch(true);
    card_push(&effects, &settings_row("Play sound effects", None, &alert), &mut eidx);
    card_push(&effects, &option_row("Alert sound", None, &["Boop", "Breeze", "Bubble", "Submarine"], 0), &mut eidx);
    let startup = settings_switch(true);
    card_push(&effects, &settings_row("Play sound on startup", None, &startup), &mut eidx);
    page.append(&effects);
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

fn read_battery_percent() -> Option<u8> {
    for name in ["BAT0", "BAT1", "BAT2"] {
        let path = format!("/sys/class/power_supply/{name}/capacity");
        if let Ok(text) = fs::read_to_string(path) {
            if let Ok(value) = text.trim().parse::<u8>() {
                return Some(value.min(100));
            }
        }
    }
    None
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
// Config reload & styling
// ---------------------------------------------------------------------------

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
        other => eprintln!("tackintosh-settings: ReloadConfig dispatch failed: {other:?}"),
    }
}

const SETTINGS_CSS: &str = include_str!("../../assets/settings.css");

fn load_settings_css() {
    let provider = gtk::CssProvider::new();
    provider.load_from_string(SETTINGS_CSS);
    if let Some(display) = gtk::gdk::Display::default() {
        // Load above ~/.config/gtk-4.0/gtk.css and above the shell's dynamic
        // Liquid Glass stylesheet so the macOS 27 settings palette stays exact.
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_USER + 300,
        );
    }
}
