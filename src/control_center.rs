//! Control Center popover (`Layer::Overlay`).
//!
//! Opens from the TackMenu top-right bar. Presents a 2x2 connectivity card
//! (Wi-Fi, Bluetooth, AirDrop), stacked Focus + Now Playing tiles, and
//! full-width pill sliders for Display Brightness and Sound Volume.
//! Backend commands (`nmcli`, `bluetoothctl`, `brightnessctl`, `wpctl`, MPRIS
//! via `busctl`/`dbus-send`) run on background threads so the GTK main thread
//! never blocks.

use crate::config::{apply_glass_classes, Config};
use gtk4 as gtk;
use gtk4::prelude::*;
use std::cell::{Cell, RefCell};
use std::process::{Command, Stdio};
use std::rc::Rc;

pub struct ControlCenter {
    pub popover: gtk::Popover,
    root: gtk::Box,
    glass_children: Vec<gtk::Widget>,
}

impl ControlCenter {
    pub fn new(parent: &impl IsA<gtk::Widget>, config: &Config) -> Self {
        let popover = popover_with_parent(parent);
        popover.set_position(gtk::PositionType::Bottom);

        let root = gtk::Box::new(gtk::Orientation::Vertical, 10);
        root.set_margin_top(8);
        root.set_margin_bottom(8);
        root.set_margin_start(8);
        root.set_margin_end(8);
        root.set_width_request(310);
        root.add_css_class("tackintosh-popover");
        root.add_css_class("glass-popover");
        root.add_css_class("control-center");
        apply_glass_classes(&root, config);
        let mut glass_children: Vec<gtk::Widget> = Vec::new();

        // --- Top row: 150px connectivity card + 150px right column ---
        let top = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        top.set_hexpand(true);

        let conn_grid = gtk::Grid::new();
        conn_grid.add_css_class("cc-connectivity-grid");
        conn_grid.set_column_spacing(8);
        conn_grid.set_row_spacing(8);
        conn_grid.set_column_homogeneous(true);
        conn_grid.set_row_homogeneous(true);
        conn_grid.set_size_request(150, 150);
        conn_grid.set_hexpand(false);
        conn_grid.set_halign(gtk::Align::Start);
        conn_grid.set_valign(gtk::Align::Start);

        let wifi = connectivity_tile("Wi-Fi", "network-wireless-symbolic", false, config);
        let bt = connectivity_tile("Bluetooth", "bluetooth-symbolic", false, config);
        let airdrop =
            connectivity_tile("AirDrop", "network-transmit-receive-symbolic", true, config);
        conn_grid.attach(&wifi, 0, 0, 1, 1);
        conn_grid.attach(&bt, 1, 0, 1, 1);
        conn_grid.attach(&airdrop, 0, 1, 2, 1);

        let right_stack = gtk::Box::new(gtk::Orientation::Vertical, 10);
        right_stack.add_css_class("cc-right-stack");
        right_stack.set_size_request(150, 150);
        right_stack.set_hexpand(false);
        right_stack.set_valign(gtk::Align::Fill);

        let focus = simple_tile("Focus", "weather-clear-night-symbolic", config);
        focus.set_size_request(-1, 54);
        right_stack.append(&focus);
        let media = media_card(config);
        media.card.set_vexpand(true);
        right_stack.append(&media.card);

        // --- Full-width pill sliders ---
        let (brightness_row, brightness_scale) = slider_tile_row(
            "Display Brightness",
            "display-brightness-symbolic",
            &["display-brightness-low-symbolic", "display-brightness-symbolic"],
            &["display-brightness-high-symbolic", "display-brightness-symbolic"],
            config,
        );
        let (volume_row, volume_scale) = slider_tile_row(
            "Sound Volume",
            "audio-volume-high-symbolic",
            &[
                "audio-volume-low-symbolic",
                "audio-volume-medium-symbolic",
                "audio-volume-high-symbolic",
            ],
            &["audio-volume-high-symbolic"],
            config,
        );

        // --- Initial backend state (marshalled back to the GTK thread) ---
        let (tx, rx) = std::sync::mpsc::channel::<(u8, String)>();
        spawn_capture_async("timeout 2 nmcli -t -f WIFI radio wifi 2>/dev/null", 0, tx.clone());
        spawn_capture_async("timeout 2 bluetoothctl show 2>/dev/null", 1, tx.clone());
        spawn_capture_async("timeout 2 brightnessctl get 2>/dev/null", 2, tx.clone());
        spawn_capture_async("timeout 2 brightnessctl max 2>/dev/null", 3, tx.clone());
        spawn_capture_async(
            "timeout 2 wpctl get-volume @DEFAULT_AUDIO_SINK@ 2>/dev/null",
            4,
            tx,
        );

        // Guards prevent the initial programmatic slider values from firing
        // `value_changed` and writing the values back to the backend.
        let brightness_syncing = Rc::new(Cell::new(false));
        let volume_syncing = Rc::new(Cell::new(false));

        let wifi_state = wifi.clone();
        let bt_state = bt.clone();
        let brightness_state = brightness_scale.clone();
        let volume_state = volume_scale.clone();
        let brightness_sync_timer = Rc::clone(&brightness_syncing);
        let volume_sync_timer = Rc::clone(&volume_syncing);
        let mut max_brightness: Option<f64> = None;
        let mut cur_brightness: Option<f64> = None;
        let mut initial_volume: Option<f64> = None;
        let mut received = 0u32;
        let mut ticks = 0u32;
        gtk::glib::timeout_add_local(std::time::Duration::from_millis(120), move || {
            while let Ok((kind, out)) = rx.try_recv() {
                received += 1;
                match kind {
                    0 => wifi_state.set_active_class(out.trim() == "enabled"),
                    1 => bt_state.set_active_class(out.contains("Powered: yes")),
                    2 => {
                        if let Ok(cur) = out.trim().parse::<f64>() {
                            cur_brightness = Some(cur);
                        }
                    }
                    3 => {
                        if let Ok(max) = out.trim().parse::<f64>() {
                            if max > 0.0 {
                                max_brightness = Some(max);
                            }
                        }
                    }
                    4 => {
                        let pct: f64 = out
                            .split_whitespace()
                            .nth(1)
                            .and_then(|v| v.parse().ok())
                            .unwrap_or(0.5);
                        initial_volume = Some((pct * 100.0).clamp(0.0, 100.0));
                    }
                    _ => {}
                }
            }
            if let (Some(cur), Some(max)) = (cur_brightness, max_brightness) {
                brightness_sync_timer.set(true);
                brightness_state.set_value((cur / max * 100.0).clamp(0.0, 100.0));
                brightness_sync_timer.set(false);
                cur_brightness = None;
                max_brightness = None;
            }
            if let Some(vol) = initial_volume {
                volume_sync_timer.set(true);
                volume_state.set_value(vol);
                volume_sync_timer.set(false);
                initial_volume = None;
            }
            ticks += 1;
            // Stop once every initial query has returned (or after ~4.8s).
            if (received >= 5 && cur_brightness.is_none() && initial_volume.is_none()) || ticks > 40 {
                gtk::glib::ControlFlow::Break
            } else {
                gtk::glib::ControlFlow::Continue
            }
        });

        airdrop.set_active_class(true);

        let wifi_toggle = wifi.clone();
        wifi.connect_clicked(move |_| {
            let now_on = !wifi_toggle.has_active_class();
            wifi_toggle.set_active_class(now_on);
            spawn_detached(if now_on {
                "nmcli radio wifi on"
            } else {
                "nmcli radio wifi off"
            });
        });
        let bt_toggle = bt.clone();
        bt.connect_clicked(move |_| {
            let now_on = !bt_toggle.has_active_class();
            bt_toggle.set_active_class(now_on);
            spawn_detached(if now_on {
                "bluetoothctl power on"
            } else {
                "bluetoothctl power off"
            });
        });
        let ad_toggle = airdrop.clone();
        airdrop.connect_clicked(move |_| {
            ad_toggle.set_active_class(!ad_toggle.has_active_class());
        });
        let focus_toggle = focus.clone();
        focus.set_tooltip_text(Some("Focus — silence notification banners"));
        focus.connect_clicked(move |_| {
            let now_on = !focus_toggle.has_active_class();
            focus_toggle.set_active_class(now_on);
            crate::notifications::set_focus_mode(now_on);
        });

        top.append(&conn_grid);
        top.append(&right_stack);
        root.append(&top);
        root.append(&brightness_row);
        root.append(&volume_row);

        // Debounced slider writes so dragging does not spawn a process per tick.
        let bright_debounce = Rc::new(RefCell::new(0u64));
        let bright_debounce_scale = Rc::clone(&bright_debounce);
        let bright_guard = Rc::clone(&brightness_syncing);
        brightness_scale.connect_value_changed(move |scale| {
            if bright_guard.get() {
                return;
            }
            let pct = scale.value().round() as i32;
            let generation = {
                let mut g = bright_debounce_scale.borrow_mut();
                *g += 1;
                *g
            };
            let generation_check = Rc::clone(&bright_debounce_scale);
            gtk::glib::timeout_add_local_once(
                std::time::Duration::from_millis(70),
                move || {
                    if *generation_check.borrow() == generation {
                        spawn_detached(&format!("brightnessctl set {pct}%"));
                    }
                },
            );
        });

        let vol_debounce = Rc::new(RefCell::new(0u64));
        let vol_debounce_scale = Rc::clone(&vol_debounce);
        let vol_guard = Rc::clone(&volume_syncing);
        volume_scale.connect_value_changed(move |scale| {
            if vol_guard.get() {
                return;
            }
            let pct = scale.value().round() as i32;
            let generation = {
                let mut g = vol_debounce_scale.borrow_mut();
                *g += 1;
                *g
            };
            let generation_check = Rc::clone(&vol_debounce_scale);
            gtk::glib::timeout_add_local_once(
                std::time::Duration::from_millis(70),
                move || {
                    if *generation_check.borrow() == generation {
                        spawn_detached(&format!(
                            "wpctl set-volume @DEFAULT_AUDIO_SINK@ {pct}%"
                        ));
                    }
                },
            );
        });

        // Keep the Now Playing card current with whichever MPRIS player is
        // active (updates every 3 seconds; harmless when no player is running).
        wire_media_refresh(&media);

        // Module cards are updated on ReloadConfig; inner labels/buttons are
        // styled via descendant selectors from the root's light/glass classes.
        for child in [
            wifi.clone().upcast(),
            bt.clone().upcast(),
            airdrop.clone().upcast(),
            brightness_row.clone().upcast(),
            volume_row.clone().upcast(),
            focus.upcast(),
            media.card.clone().upcast(),
        ] {
            glass_children.push(child);
        }

        popover.set_child(Some(&root));

        Self {
            popover,
            root,
            glass_children,
        }
    }

    /// Re-apply the active glass mode and chromatic aberration classes.
    pub fn apply_glass(&self, config: &Config) {
        apply_glass_classes(&self.root, config);
        for child in &self.glass_children {
            apply_glass_classes(child, config);
        }
    }

    pub fn is_visible(&self) -> bool {
        self.popover.is_visible()
    }

    pub fn show(&mut self) {
        self.popover.popup();
    }

    pub fn hide(&mut self) {
        self.popover.popdown();
    }

    pub fn toggle(&mut self) {
        // Query the real popover state: clicking outside / Escape closes the
        // popover through GTK without calling `hide()`, so a cached bool would
        // make the next click a no-op requiring two clicks to reopen.
        if self.popover.is_visible() {
            self.hide();
        } else {
            self.show();
        }
    }
}

fn popover_with_parent(parent: &impl IsA<gtk::Widget>) -> gtk::Popover {
    let popover = gtk::Popover::new();
    popover.set_parent(parent);
    popover.set_has_arrow(false);
    popover
}

/// Circular icon badge shared by connectivity tiles and Focus.
fn icon_badge(icon: &str) -> gtk::Box {
    let badge = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    badge.add_css_class("cc-toggle-circle");
    badge.set_halign(gtk::Align::Center);
    badge.set_valign(gtk::Align::Center);
    badge.set_size_request(28, 28);
    let image = gtk::Image::from_icon_name(icon);
    image.set_pixel_size(14);
    image.set_halign(gtk::Align::Center);
    image.set_valign(gtk::Align::Center);
    image.set_hexpand(true);
    image.set_vexpand(true);
    badge.append(&image);
    badge
}

/// Connectivity tile (Wi-Fi / Bluetooth / wide AirDrop) with a circular
/// icon badge and caption.
fn connectivity_tile(
    title: &str,
    icon: &str,
    wide: bool,
    config: &Config,
) -> gtk::ToggleButton {
    let button = gtk::ToggleButton::new();
    button.add_css_class("cc-connectivity-item");
    button.add_css_class("liquid-glass-card");
    button.set_hexpand(true);
    button.set_vexpand(true);
    button.set_halign(gtk::Align::Fill);
    button.set_valign(gtk::Align::Fill);
    apply_glass_classes(&button, config);
    let badge = icon_badge(icon);
    let label = gtk::Label::new(Some(title));
    label.add_css_class("cc-connectivity-label");
    if wide {
        button.add_css_class("cc-connectivity-wide");
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        row.set_halign(gtk::Align::Center);
        row.set_valign(gtk::Align::Center);
        row.append(&badge);
        row.append(&label);
        button.set_child(Some(&row));
    } else {
        let column = gtk::Box::new(gtk::Orientation::Vertical, 4);
        column.set_halign(gtk::Align::Center);
        column.set_valign(gtk::Align::Center);
        column.append(&badge);
        column.append(&label);
        button.set_child(Some(&column));
    }
    button
}

trait ActiveClass {
    fn set_active_class(&self, on: bool);
    fn has_active_class(&self) -> bool;
}

impl ActiveClass for gtk::ToggleButton {
    fn set_active_class(&self, on: bool) {
        self.set_active(on);
        if on {
            self.add_css_class("active");
        } else {
            self.remove_css_class("active");
        }
        if let Some(child) = self.child() {
            let mut node = Some(child);
            while let Some(w) = node {
                if w.has_css_class("cc-toggle-circle") {
                    if on {
                        w.add_css_class("active");
                    } else {
                        w.remove_css_class("active");
                    }
                    return;
                }
                node = w.first_child();
            }
        }
    }

    fn has_active_class(&self) -> bool {
        self.has_css_class("active")
    }
}

/// Compact stacked tile (Focus).
fn simple_tile(title: &str, icon: &str, config: &Config) -> gtk::ToggleButton {
    let button = gtk::ToggleButton::new();
    button.add_css_class("cc-module");
    button.add_css_class("liquid-glass-card");
    button.set_hexpand(true);
    button.set_vexpand(false);
    button.set_halign(gtk::Align::Fill);
    button.set_valign(gtk::Align::Fill);
    apply_glass_classes(&button, config);
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    row.set_halign(gtk::Align::Center);
    row.set_valign(gtk::Align::Center);
    row.append(&icon_badge(icon));
    let label = gtk::Label::new(Some(title));
    label.add_css_class("cc-title");
    label.set_valign(gtk::Align::Center);
    row.append(&label);
    button.set_child(Some(&row));
    button
}

/// Pick the first icon available in the active icon theme, falling back to
/// the last name in the list.
fn preferred_icon_image(names: &[&str]) -> gtk::Image {
    if let Some(display) = gtk::gdk::Display::default() {
        let theme = gtk::IconTheme::for_display(&display);
        for name in names {
            if theme.has_icon(name) {
                return gtk::Image::from_icon_name(name);
            }
        }
    }
    gtk::Image::from_icon_name(names.last().copied().unwrap_or("image-missing"))
}

/// Full-width glass card with a header and a thin Liquid Glass slider flanked
/// by small/large endpoint glyphs.
fn slider_tile_row(
    title: &str,
    icon: &str,
    low_icons: &[&str],
    high_icons: &[&str],
    config: &Config,
) -> (gtk::Box, gtk::Scale) {
    let row = gtk::Box::new(gtk::Orientation::Vertical, 7);
    row.add_css_class("cc-module");
    row.add_css_class("cc-slider-module");
    row.add_css_class("liquid-glass-card");
    row.set_hexpand(true);
    apply_glass_classes(&row, config);

    let header = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let image = gtk::Image::from_icon_name(icon);
    image.set_pixel_size(15);
    header.append(&image);
    let label = gtk::Label::new(Some(title));
    label.add_css_class("cc-title");
    label.set_halign(gtk::Align::Start);
    header.append(&label);
    row.append(&header);

    let slider_row = gtk::Box::new(gtk::Orientation::Horizontal, 9);
    slider_row.add_css_class("cc-slider-row");
    let low = preferred_icon_image(low_icons);
    low.set_pixel_size(12);
    low.add_css_class("cc-slider-endpoint");
    low.add_css_class("cc-slider-low");
    slider_row.append(&low);

    let adjustment = gtk::Adjustment::new(50.0, 0.0, 100.0, 1.0, 10.0, 0.0);
    let slider = gtk::Scale::new(gtk::Orientation::Horizontal, Some(&adjustment));
    slider.add_css_class("cc-pill-slider");
    slider.set_hexpand(true);
    slider.set_draw_value(false);
    slider.set_valign(gtk::Align::Center);
    slider_row.append(&slider);

    let high = preferred_icon_image(high_icons);
    high.set_pixel_size(13);
    high.add_css_class("cc-slider-endpoint");
    slider_row.append(&high);
    row.append(&slider_row);
    (row, slider)
}

struct MediaWidgets {
    card: gtk::Box,
    title: gtk::Label,
    subtitle: gtk::Label,
    play_icon: gtk::Image,
}

#[derive(Debug, Clone, Default)]
struct MprisInfo {
    status: String,
    title: Option<String>,
    artist: Option<String>,
}

/// MPRIS2 Now Playing card with wired transport controls.
fn media_card(config: &Config) -> MediaWidgets {
    let card = gtk::Box::new(gtk::Orientation::Vertical, 3);
    card.add_css_class("cc-module");
    card.add_css_class("cc-media-module");
    card.add_css_class("liquid-glass-card");
    card.set_hexpand(true);
    card.set_vexpand(true);
    card.set_valign(gtk::Align::Fill);
    apply_glass_classes(&card, config);

    let header = gtk::Box::new(gtk::Orientation::Horizontal, 7);
    header.set_halign(gtk::Align::Fill);
    header.set_valign(gtk::Align::Center);
    let art = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    art.add_css_class("cc-media-art");
    art.set_size_request(26, 26);
    art.set_halign(gtk::Align::Center);
    art.set_valign(gtk::Align::Center);
    let art_icon = preferred_icon_image(&[
        "audio-x-generic-symbolic",
        "audio-volume-high-symbolic",
    ]);
    art_icon.set_pixel_size(14);
    art.append(&art_icon);
    header.append(&art);

    let text = gtk::Box::new(gtk::Orientation::Vertical, 0);
    text.set_valign(gtk::Align::Center);
    text.set_hexpand(true);
    let title = gtk::Label::new(Some("Now Playing"));
    title.set_halign(gtk::Align::Start);
    title.set_hexpand(true);
    title.set_ellipsize(gtk::pango::EllipsizeMode::End);
    title.set_max_width_chars(14);
    title.add_css_class("cc-title");
    text.append(&title);
    let subtitle = gtk::Label::new(Some("Nothing playing"));
    subtitle.set_halign(gtk::Align::Start);
    subtitle.set_hexpand(true);
    subtitle.set_ellipsize(gtk::pango::EllipsizeMode::End);
    subtitle.set_max_width_chars(16);
    subtitle.add_css_class("cc-subtitle");
    text.append(&subtitle);
    header.append(&text);
    card.append(&header);

    let controls = gtk::Box::new(gtk::Orientation::Horizontal, 9);
    controls.set_halign(gtk::Align::Center);
    controls.set_valign(gtk::Align::End);
    controls.set_vexpand(true);

    let prev = icon_button("media-skip-backward-symbolic", "Previous");
    prev.connect_clicked(|_| spawn_mpris_command("Previous"));
    let play_icon = gtk::Image::from_icon_name("media-playback-start-symbolic");
    play_icon.set_pixel_size(12);
    let play = gtk::Button::new();
    play.add_css_class("cc-media-button");
    play.set_size_request(26, 26);
    play.set_tooltip_text(Some("Play / Pause"));
    play.set_child(Some(&play_icon));
    play.connect_clicked(|_| spawn_mpris_command("PlayPause"));
    let next = icon_button("media-skip-forward-symbolic", "Next");
    next.connect_clicked(|_| spawn_mpris_command("Next"));

    controls.append(&prev);
    controls.append(&play);
    controls.append(&next);
    card.append(&controls);

    MediaWidgets {
        card,
        title,
        subtitle,
        play_icon,
    }
}

fn wire_media_refresh(media: &MediaWidgets) {
    let (tx, rx) = std::sync::mpsc::channel::<MprisInfo>();
    spawn_mpris_query(tx.clone());

    let title = media.title.clone();
    let subtitle = media.subtitle.clone();
    let play_icon = media.play_icon.clone();
    gtk::glib::timeout_add_seconds_local(3, move || {
        while let Ok(info) = rx.try_recv() {
            apply_mpris_info(&title, &subtitle, &play_icon, &info);
        }
        spawn_mpris_query(tx.clone());
        gtk::glib::ControlFlow::Continue
    });
}

fn apply_mpris_info(
    title: &gtk::Label,
    subtitle: &gtk::Label,
    play_icon: &gtk::Image,
    info: &MprisInfo,
) {
    let has_player = !info.status.is_empty()
        || info.title.is_some()
        || info.artist.is_some();
    if !has_player {
        title.set_label("Now Playing");
        subtitle.set_label("Nothing playing");
        play_icon.set_icon_name(Some("media-playback-start-symbolic"));
        return;
    }
    title.set_label(info.title.as_deref().unwrap_or("Unknown track"));
    let playing = info.status.eq_ignore_ascii_case("playing");
    let fallback = match info.status.as_str() {
        "Paused" => "Paused",
        "Stopped" => "Stopped",
        _ => "Playing",
    };
    subtitle.set_label(info.artist.as_deref().unwrap_or(fallback));
    play_icon.set_icon_name(Some(if playing {
        "media-playback-pause-symbolic"
    } else {
        "media-playback-start-symbolic"
    }));
}

fn spawn_mpris_query(tx: std::sync::mpsc::Sender<MprisInfo>) {
    std::thread::spawn(move || {
        let script = r#"name=$(busctl --user --no-pager --no-legend list 2>/dev/null | awk '$1 ~ /^org\.mpris\.MediaPlayer2\./ {print $1; exit}')
if [ -n "$name" ]; then
  status=$(busctl --user get-property "$name" /org/mpris/MediaPlayer2 org.mpris.MediaPlayer2.Player PlaybackStatus 2>/dev/null)
  meta=$(busctl --user --json=short get-property "$name" /org/mpris/MediaPlayer2 org.mpris.MediaPlayer2.Player Metadata 2>/dev/null)
  printf '%s\n%s\n' "$status" "$meta"
fi"#;
        let Ok(out) = Command::new("sh")
            .arg("-c")
            .arg(script)
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .output()
        else {
            return;
        };
        let stdout = String::from_utf8_lossy(&out.stdout);
        let mut lines = stdout.lines();
        let status_raw = lines.next().unwrap_or("").trim().to_string();
        let meta_raw = lines.next().unwrap_or("").trim().to_string();
        if status_raw.is_empty() && meta_raw.is_empty() {
            let _ = tx.send(MprisInfo::default());
            return;
        }
        // PlaybackStatus is a D-Bus string; accept both busctl's `s "Playing"`
        // and JSON `"Playing"` forms.
        let status = status_raw
            .trim_start_matches("s ")
            .trim_matches('"')
            .to_string();
        let meta: serde_json::Value =
            serde_json::from_str(&meta_raw).unwrap_or(serde_json::Value::Null);
        let title = json_find_string(&meta, "xesam:title");
        let artist = json_find_string(&meta, "xesam:artist");
        let _ = tx.send(MprisInfo {
            status,
            title,
            artist,
        });
    });
}

fn json_find_string(value: &serde_json::Value, key: &str) -> Option<String> {
    match value {
        serde_json::Value::Object(map) => {
            if let Some(found) = map.get(key).and_then(json_leaf_string) {
                return Some(found);
            }
            map.values().find_map(|v| json_find_string(v, key))
        }
        serde_json::Value::Array(items) => items.iter().find_map(|v| json_find_string(v, key)),
        _ => None,
    }
}

fn json_leaf_string(value: &serde_json::Value) -> Option<String> {
    match value {
        serde_json::Value::String(s) => Some(s.clone()),
        serde_json::Value::Array(items) => items.iter().find_map(json_leaf_string),
        serde_json::Value::Object(map) => map
            .get("data")
            .and_then(json_leaf_string)
            .or_else(|| map.values().find_map(json_leaf_string)),
        _ => None,
    }
}

fn spawn_mpris_command(method: &str) {
    let script = format!(
        "name=$(busctl --user --no-pager --no-legend list 2>/dev/null | awk '$1 ~ /^org\\.mpris\\.MediaPlayer2\\./ {{print $1; exit}}'); \
         [ -z \"$name\" ] || dbus-send --session --type=method_call --dest=\"$name\" /org/mpris/MediaPlayer2 org.mpris.MediaPlayer2.Player.{method} >/dev/null 2>&1"
    );
    spawn_detached(&script);
}

fn icon_button(icon_name: &str, tooltip: &str) -> gtk::Button {
    let button = gtk::Button::new();
    button.add_css_class("cc-media-button");
    button.set_size_request(26, 26);
    button.set_tooltip_text(Some(tooltip));
    let image = gtk::Image::from_icon_name(icon_name);
    image.set_pixel_size(12);
    image.set_halign(gtk::Align::Center);
    image.set_valign(gtk::Align::Center);
    button.set_child(Some(&image));
    button
}

fn spawn_capture_async(
    script: &'static str,
    kind: u8,
    tx: std::sync::mpsc::Sender<(u8, String)>,
) {
    std::thread::spawn(move || {
        if let Ok(out) = Command::new("sh")
            .arg("-c")
            .arg(script)
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .output()
        {
            let _ = tx.send((kind, String::from_utf8_lossy(&out.stdout).to_string()));
        }
    });
}

fn spawn_detached(script: &str) {
    let script = script.to_string();
    std::thread::spawn(move || {
        let _ = Command::new("sh")
            .arg("-c")
            .arg(&script)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    });
}
