//! Configuration persistence for tackintosh-shell.
//!
//! Loads and saves `~/.config/tackintosh-shell/config.toml` with sensible
//! defaults. The configuration is hot-reloadable via the
//! `org.tackintosh.Shell.ReloadConfig` D-Bus method.

use dirs::config_dir;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

pub const CONFIG_APP_NAME: &str = "tackintosh-shell";
pub const CONFIG_FILE_NAME: &str = "config.toml";

/// Folder groups stored in the config for the Launchpad.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LaunchpadFolder {
    pub name: String,
    pub desktop_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Config {
    pub theme: ThemeMode,
    pub wallpaper: Option<PathBuf>,
    pub pinned_dock: Vec<String>,
    pub launchpad_order: Vec<String>,
    pub launchpad_folders: Vec<LaunchpadFolder>,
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
            pinned_dock: Vec::new(),
            launchpad_order: Vec::new(),
            launchpad_folders: Vec::new(),
        }
    }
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
}
