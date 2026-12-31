//! Configuration persistence for tackintosh-shell.
//!
//! Loads and saves `~/.config/tackintosh-shell/config.toml` with sensible
//! defaults. The configuration is hot-reloadable via the
//! `org.tackintosh.Shell.ReloadConfig` D-Bus method.

use dirs::config_dir;
use gtk4 as gtk;
use gtk4::prelude::*;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::fs;
use std::path::PathBuf;

pub const CONFIG_APP_NAME: &str = "tackintosh-shell";
pub const CONFIG_FILE_NAME: &str = "config.toml";

/// Supported glass appearance modes.
pub const GLASS_MODE_LIQUID: &str = "liquid";
pub const GLASS_MODE_FROSTED: &str = "frosted";
pub const GLASS_MODE_REDUCED: &str = "reduced";

fn default_glass_mode() -> String {
    GLASS_MODE_LIQUID.to_string()
}

fn default_chromatic_aberration() -> bool {
    true
}

/// macOS 27 Golden Gate Liquid Glass slider bounds (0 = Clear, 100 = Tinted).
pub const LIQUID_GLASS_LEVEL_MIN: u8 = 0;
pub const LIQUID_GLASS_LEVEL_MAX: u8 = 100;
pub const LIQUID_GLASS_LEVEL_DEFAULT: u8 = 50;

/// Dock icon size bounds shared by Settings and the dock surface.
pub const DOCK_SIZE_MIN: i32 = 32;
pub const DOCK_SIZE_MAX: i32 = 80;
pub const DOCK_SIZE_DEFAULT: i32 = 48;

fn default_liquid_glass_level() -> u8 {
    LIQUID_GLASS_LEVEL_DEFAULT
}

/// Folder groups stored in the config for the Launchpad.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LaunchpadFolder {
    pub name: String,
    pub desktop_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Config {
    pub theme: ThemeMode,
    pub wallpaper: Option<PathBuf>,
    pub pinned_dock: Vec<String>,
    pub launchpad_order: Vec<String>,
    pub launchpad_folders: Vec<LaunchpadFolder>,
    /// Preferred dock icon size in pixels.
    pub dock_size: i32,
    /// Whether the dock auto-hides when not in use.
    pub dock_auto_hide: bool,
    /// Glass appearance mode: "liquid", "frosted", or "reduced".
    #[serde(default = "default_glass_mode")]
    pub glass_mode: String,
    /// Whether RGB edge dispersion / chromatic aberration is enabled.
    #[serde(default = "default_chromatic_aberration")]
    pub chromatic_aberration: bool,
    /// macOS 27 Liquid Glass transparency slider: 0 = most clear,
    /// 100 = most tinted/opaque. Applies across every Liquid Glass surface.
    #[serde(default = "default_liquid_glass_level")]
    pub liquid_glass_level: u8,
    /// Whether the menu bar keeps a tinted glass backing. macOS 27 floats the
    /// menu bar directly over the wallpaper by default and adapts its text to
    /// the wallpaper behind it.
    #[serde(default)]
    pub menu_bar_background: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    #[default]
    Light,
    Dark,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            theme: ThemeMode::default(),
            wallpaper: None,
            pinned_dock: default_pinned_dock(),
            launchpad_order: Vec::new(),
            launchpad_folders: Vec::new(),
            dock_size: DOCK_SIZE_DEFAULT,
            dock_auto_hide: true,
            glass_mode: default_glass_mode(),
            chromatic_aberration: default_chromatic_aberration(),
            liquid_glass_level: default_liquid_glass_level(),
            menu_bar_background: false,
        }
    }
}

fn default_pinned_dock() -> Vec<String> {
    // Empty by default: the dock auto-detects one representative app per
    // macOS-like role (Finder, Browser, Terminal, OpenCode, System Settings)
    // and appends any user-pinned IDs on top.
    Vec::new()
}

impl Config {
    /// Return the config directory, creating it if necessary.
    pub fn config_dir() -> PathBuf {
        config_dir()
            .unwrap_or_else(|| PathBuf::from("/home/alam/.config"))
            .join(CONFIG_APP_NAME)
    }

    /// Return the full path to the TOML config file.
    pub fn config_path() -> PathBuf {
        Self::config_dir().join(CONFIG_FILE_NAME)
    }

    /// Load config from disk, falling back to sensible defaults when the file
    /// is missing or invalid.
    pub fn load() -> Self {
        let path = Self::config_path();
        match fs::read_to_string(&path) {
            Ok(content) => match toml::from_str(&content) {
                Ok(config) => config,
                Err(err) => {
                    eprintln!(
                        "tackintosh-shell: failed to parse {:?}: {}, using defaults",
                        path, err
                    );
                    Config::default()
                }
            },
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Config::default(),
            Err(err) => {
                eprintln!(
                    "tackintosh-shell: failed to read {:?}: {}, using defaults",
                    path, err
                );
                Config::default()
            }
        }
    }

    /// Save the config to disk, creating the config directory as needed.
    pub fn save(&self) -> std::io::Result<()> {
        let path = Self::config_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let content = toml::to_string_pretty(self).unwrap();
        fs::write(&path, content)?;
        eprintln!("tackintosh-shell: config saved to {:?}", path);
        Ok(())
    }

    /// Is a dark theme requested?
    pub fn is_dark(&self) -> bool {
        matches!(self.theme, ThemeMode::Dark)
    }

    /// Is the configured glass mode one of the supported values?
    pub fn is_valid_glass_mode(mode: &str) -> bool {
        matches!(
            mode,
            GLASS_MODE_LIQUID | GLASS_MODE_FROSTED | GLASS_MODE_REDUCED
        )
    }

    /// CSS class for the active glass mode.
    pub fn glass_mode_class(&self) -> &'static str {
        match self.glass_mode.as_str() {
            GLASS_MODE_FROSTED => "frosted-glass",
            GLASS_MODE_REDUCED => "reduced-transparency",
            _ => "liquid-glass",
        }
    }

    /// CSS classes that should be applied to every glass surface.
    pub fn glass_css_classes(&self) -> Vec<&'static str> {
        let mut classes = vec![self.glass_mode_class()];
        if self.chromatic_aberration {
            classes.push("chromatic-aberration");
        }
        classes
    }

    /// Liquid Glass slider level clamped to its supported 0..=100 range.
    pub fn liquid_glass_level_clamped(&self) -> u8 {
        self.liquid_glass_level.min(LIQUID_GLASS_LEVEL_MAX)
    }

    /// Normalized slider position (0.0 = Clear, 1.0 = Tinted).
    pub fn liquid_glass_t(&self) -> f64 {
        self.liquid_glass_level_clamped() as f64 / LIQUID_GLASS_LEVEL_MAX as f64
    }
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

/// Candidate fallback wallpapers used when the user has not chosen one.
fn fallback_wallpaper_path() -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = vec![
        PathBuf::from("/usr/share/backgrounds/tackintosh/tackintosh.jpg"),
        PathBuf::from("/usr/share/backgrounds/tackintosh/tackintosh-alt.jpg"),
        PathBuf::from("/usr/share/tackintosh-shell/wallpapers/tackintosh.jpg"),
        PathBuf::from("/usr/share/tackintosh-shell/wallpapers/golden-gate.svg"),
        PathBuf::from("assets/wallpapers/tackintosh.jpg"),
        PathBuf::from("assets/wallpapers/tackintosh-alt.jpg"),
        PathBuf::from("assets/wallpapers/golden-gate.svg"),
    ];
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("../share/tackintosh-shell/wallpapers/tackintosh.jpg"));
            candidates.push(dir.join("../../assets/wallpapers/tackintosh.jpg"));
        }
    }
    candidates.into_iter().find(|p| p.is_file())
}

thread_local! {
    /// Cache of (path, modified, byte length, luma) so the menu bar's 10s
    /// refresh never re-decodes a 2560x1440 wallpaper on every tick.
    static WALLPAPER_LUMA_CACHE:
        RefCell<Option<(PathBuf, Option<std::time::SystemTime>, u64, f64)>> =
        const { RefCell::new(None) };
}

/// Average luminance (0.0–1.0) of the wallpaper strip directly behind the
/// menu bar. Used by macOS 27's wallpaper-adaptive menu bar text/icons.
pub fn wallpaper_top_luma(config: &Config) -> Option<f64> {
    let path = resolve_wallpaper(config).or_else(fallback_wallpaper_path)?;
    let meta = fs::metadata(&path).ok();
    let modified = meta.as_ref().and_then(|m| m.modified().ok());
    let len = meta.as_ref().map(|m| m.len()).unwrap_or(0);

    if let Some(luma) = WALLPAPER_LUMA_CACHE.with(|cell| {
        cell.borrow().as_ref().and_then(|(p, m, l, value)| {
            if p == &path && *m == modified && *l == len {
                Some(*value)
            } else {
                None
            }
        })
    }) {
        return Some(luma);
    }

    let texture = gtk::gdk::Texture::from_filename(&path).ok()?;
    let width = texture.width();
    let height = texture.height();
    if width <= 0 || height <= 0 {
        return None;
    }
    let stride = width as usize * 4;
    let mut data = vec![0u8; stride * height as usize];
    texture.download(&mut data, stride);

    // Sample roughly the top menu-bar band (about 32 logical px) across the
    // full width; step horizontally to keep this cheap for large photos.
    let rows = ((height as f64 * 0.035).ceil() as i32).clamp(1, height);
    let step_x = (width / 112).max(1) as usize;
    let mut sum = 0.0f64;
    let mut count = 0u64;
    for y in 0..rows {
        let row = y as usize * stride;
        for x in (0..width as usize).step_by(step_x) {
            let i = row + x * 4;
            // gdk_texture_download yields premultiplied Cairo ARGB32 (BGRA on LE).
            let b = data[i] as f64;
            let g = data[i + 1] as f64;
            let r = data[i + 2] as f64;
            sum += 0.2126 * r + 0.7152 * g + 0.0722 * b;
            count += 1;
        }
    }
    if count == 0 {
        None
    } else {
        let luma = (sum / count as f64 / 255.0).clamp(0.0, 1.0);
        WALLPAPER_LUMA_CACHE.with(|cell| {
            *cell.borrow_mut() = Some((path, modified, len, luma));
        });
        Some(luma)
    }
}

/// Decide whether the menu bar should use dark text/icons. With the macOS 27
/// floating transparent bar this follows the wallpaper behind it; when a
/// tinted bar background is requested (or transparency is reduced) it follows
/// the selected Light/Dark appearance instead.
pub fn bar_text_is_light(config: &Config, luma: Option<f64>) -> bool {
    if config.menu_bar_background || config.glass_mode == GLASS_MODE_REDUCED {
        matches!(config.theme, ThemeMode::Light)
    } else {
        luma.map(|l| l > 0.56).unwrap_or(false)
    }
}

/// Build the macOS 27 Golden Gate Liquid Glass slider stylesheet. The slider
/// maps one continuous transparency/tint level across the menu bar (when its
/// tinted background is on), Dock, menus, Control Center, Spotlight,
/// Notification Center, Launchpad backdrop and sidebars (dark and light).
pub fn liquid_glass_css(config: &Config) -> String {
    let t = config.liquid_glass_t();
    // Dark appearance (cool sheer glass, dark edge + bright specular rim).
    let bar_dark = lerp(0.30, 0.52, t);
    let dock_dark = lerp(0.24, 0.48, t);
    let panel_dark = lerp(0.30, 0.58, t);
    let overlay_dark = lerp(0.14, 0.40, t);
    let sidebar_dark = lerp(0.78, 0.96, t);
    let tile_dark = lerp(0.06, 0.12, t);
    let folder_dark = lerp(0.10, 0.16, t);
    // Light appearance (bright frosted glass, soft dark contour).
    let bar_light = lerp(0.42, 0.68, t);
    let dock_light = lerp(0.34, 0.62, t);
    let panel_light = lerp(0.50, 0.82, t);
    let overlay_light = lerp(0.24, 0.54, t);
    let sidebar_light = lerp(0.88, 0.98, t);
    let tile_light = lerp(0.30, 0.42, t);
    let folder_light = lerp(0.34, 0.48, t);

    format!(
        "/* macOS 27 Golden Gate Liquid Glass slider level {level}/100 */\n\
.tackmenu.bar-tinted.liquid-glass {{ background-color: rgba(18, 21, 26, {bar_dark:.3}); }}\n\
.tackmenu.bar-tinted.liquid-glass.light {{ background-color: rgba(250, 250, 252, {bar_light:.3}); }}\n\
.tackintosh-dock-container.liquid-glass {{ background-color: rgba(24, 24, 27, {dock_dark:.3}); }}\n\
.tackintosh-dock-container.liquid-glass.light {{ background-color: rgba(255, 255, 255, {dock_light:.3}); }}\n\
.liquid-glass.liquid-glass-card,\n\
.liquid-glass.glass-popover,\n\
.liquid-glass.tackintosh-popover,\n\
.liquid-glass.tackintosh-notification-card {{ background-color: rgba(22, 24, 29, {panel_dark:.3}); }}\n\
.liquid-glass.liquid-glass-card.light,\n\
.liquid-glass.glass-popover.light,\n\
.liquid-glass.tackintosh-popover.light,\n\
.liquid-glass.tackintosh-notification-card.light {{ background-color: rgba(250, 250, 252, {panel_light:.3}); }}\n\
.liquid-glass.liquid-glass-card.cc-module {{ background-color: rgba(255, 255, 255, {tile_dark:.3}); }}\n\
.liquid-glass.liquid-glass-card.cc-module.light {{ background-color: rgba(255, 255, 255, {tile_light:.3}); }}\n\
.liquid-glass.liquid-glass-card.cc-connectivity-item {{ background-color: rgba(255, 255, 255, {tile_dark:.3}); }}\n\
.liquid-glass.liquid-glass-card.cc-connectivity-item.light {{ background-color: rgba(255, 255, 255, {tile_light:.3}); }}\n\
.liquid-glass.liquid-glass-card.cc-module.active,\n\
.liquid-glass.liquid-glass-card.cc-connectivity-item.active {{ background-color: rgba(10, 132, 255, 0.18); }}\n\
.liquid-glass.liquid-glass-card.cc-module.light.active,\n\
.liquid-glass.liquid-glass-card.cc-connectivity-item.light.active {{ background-color: rgba(10, 132, 255, 0.16); }}\n\
.launchpad-folder-card.liquid-glass {{ background-color: rgba(255, 255, 255, {folder_dark:.3}); }}\n\
.launchpad-folder-card.liquid-glass.light {{ background-color: rgba(255, 255, 255, {folder_light:.3}); }}\n\
.launchpad-folder-popover.liquid-glass,\n\
.launchpad-folder-expanded.liquid-glass {{ background-color: rgba(22, 24, 29, {panel_dark:.3}); }}\n\
.launchpad-folder-popover.liquid-glass.light,\n\
.launchpad-folder-expanded.liquid-glass.light {{ background-color: rgba(250, 250, 252, {panel_light:.3}); }}\n\
.tackintosh-spotlight.liquid-glass .spotlight-bar,\n\
.tackintosh-spotlight.liquid-glass .spotlight-results-panel {{ background-color: rgba(22, 24, 29, {panel_dark:.3}); }}\n\
.tackintosh-spotlight.liquid-glass.light .spotlight-bar,\n\
.tackintosh-spotlight.liquid-glass.light .spotlight-results-panel {{ background-color: rgba(250, 250, 252, {panel_light:.3}); }}\n\
.tackintosh-launchpad-overlay.liquid-glass {{ background-color: rgba(8, 10, 14, {overlay_dark:.3}); }}\n\
.tackintosh-launchpad-overlay.liquid-glass.light {{ background-color: rgba(244, 246, 250, {overlay_light:.3}); }}\n\
.settings-sidebar.liquid-glass,\n\
.navigation-sidebar.liquid-glass {{ background-color: rgba(44, 44, 48, {sidebar_dark:.3}); }}\n\
.settings-sidebar.liquid-glass.light,\n\
.navigation-sidebar.liquid-glass.light {{ background-color: rgba(232, 232, 235, {sidebar_light:.3}); }}\n",
        level = config.liquid_glass_level_clamped()
    )
}

thread_local! {
    static LIQUID_GLASS_PROVIDER: RefCell<Option<gtk::CssProvider>> = const { RefCell::new(None) };
}

/// Install or update the dynamic Liquid Glass slider stylesheet. Safe to call
/// repeatedly on startup and after configuration reloads.
pub fn apply_liquid_glass_css(config: &Config) {
    let css = liquid_glass_css(config);
    LIQUID_GLASS_PROVIDER.with(|cell| {
        let mut slot = cell.borrow_mut();
        if slot.is_none() {
            let provider = gtk::CssProvider::new();
            if let Some(display) = gtk::gdk::Display::default() {
                gtk::style_context_add_provider_for_display(
                    &display,
                    &provider,
                    gtk::STYLE_PROVIDER_PRIORITY_USER + 200,
                );
            }
            *slot = Some(provider);
        }
        if let Some(provider) = slot.as_ref() {
            provider.load_from_string(&css);
        }
    });
}

/// Apply the active glass mode, chromatic aberration, and light/dark theme
/// classes to a GTK widget. Removes stale mode classes first so this can be
/// called repeatedly from `ReloadConfig`.
pub fn apply_glass_classes<W>(widget: &W, config: &Config)
where
    W: IsA<gtk::Widget>,
{
    let widget = widget.upcast_ref::<gtk::Widget>();
    for class in [
        "liquid-glass",
        "frosted-glass",
        "reduced-transparency",
        "chromatic-aberration",
    ] {
        widget.remove_css_class(class);
    }
    for class in config.glass_css_classes() {
        widget.add_css_class(class);
    }
    if matches!(config.theme, ThemeMode::Light) {
        widget.add_css_class("light");
    } else {
        widget.remove_css_class("light");
    }
}

/// Resolve a wallpaper path: configured path if it exists, otherwise None so
/// callers can paint a default background.
pub fn resolve_wallpaper(config: &Config) -> Option<PathBuf> {
    config
        .wallpaper
        .as_ref()
        .filter(|p| p.is_file())
        .cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_theme_is_dark_false() {
        assert!(!Config::default().is_dark());
    }

    #[test]
    fn config_round_trip() {
        let mut config = Config::default();
        config.theme = ThemeMode::Dark;
        config.pinned_dock = vec!["org.kde.dolphin.desktop".to_string()];
        let toml = toml::to_string(&config).unwrap();
        let back: Config = toml::from_str(&toml).unwrap();
        assert_eq!(config, back);
    }

    #[test]
    fn glass_fields_default_for_legacy_config() {
        let legacy = r#"
theme = "dark"
wallpaper = "/tmp/wall.png"
pinned_dock = ["org.kde.dolphin.desktop"]
launchpad_order = []
launchpad_folders = []
dock_size = 60
dock_auto_hide = true
"#;
        let config: Config = toml::from_str(legacy).unwrap();
        assert_eq!(config.glass_mode, GLASS_MODE_LIQUID);
        assert!(config.chromatic_aberration);
        assert_eq!(config.liquid_glass_level, LIQUID_GLASS_LEVEL_DEFAULT);
        assert_eq!(config.liquid_glass_level_clamped(), 50);
        assert_eq!(config.glass_mode_class(), "liquid-glass");
        assert_eq!(
            config.glass_css_classes(),
            vec!["liquid-glass", "chromatic-aberration"]
        );
        assert!(Config::is_valid_glass_mode(&config.glass_mode));
        assert!(!config.menu_bar_background);
    }

    #[test]
    fn menu_bar_text_and_bar_css_follow_wallpaper_and_theme() {
        let mut config = Config::default();
        config.theme = ThemeMode::Dark;
        // Floating bar adapts to the wallpaper behind it regardless of theme.
        assert!(bar_text_is_light(&config, Some(0.72)));
        assert!(!bar_text_is_light(&config, Some(0.20)));
        // Tinted (or reduced) bar follows the selected appearance.
        config.menu_bar_background = true;
        assert!(!bar_text_is_light(&config, Some(0.72)));
        config.theme = ThemeMode::Light;
        assert!(bar_text_is_light(&config, Some(0.20)));
        // The slider stylesheet only tints the menu bar when its tint is on,
        // so the default floating bar stays transparent.
        config.menu_bar_background = false;
        config.liquid_glass_level = 60;
        let css = liquid_glass_css(&config);
        assert!(css.contains(".tackmenu.bar-tinted.liquid-glass"));
        assert!(!css.contains(".tackmenu.liquid-glass {"));
    }

    #[test]
    fn liquid_glass_css_tracks_slider_continuously() {
        let mut clear = Config::default();
        clear.liquid_glass_level = 0;
        let mut tinted = Config::default();
        tinted.liquid_glass_level = 100;
        assert_ne!(liquid_glass_css(&clear), liquid_glass_css(&tinted));
        assert!(liquid_glass_css(&clear).contains("rgba(250, 250, 252,"));
        let mut clamped = Config::default();
        clamped.liquid_glass_level = 255;
        assert_eq!(clamped.liquid_glass_level_clamped(), 100);
    }
}
