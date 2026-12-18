//! Shared shell state and the `org.tackintosh.Shell` D-Bus command set.

use crate::apps::AppRegistry;
use crate::config::Config;
use gtk4 as gtk;
use std::collections::HashMap;
use std::collections::HashSet;
use std::sync::mpsc::Sender as MpscSender;

/// Commands carried from the background D-Bus thread to the GTK main thread.
#[derive(Debug, Clone)]
pub enum ShellCommand {
    ToggleLaunchpad,
    ToggleSpotlight,
    ReloadConfig,
    RebuildUI,
    AppMenuRegistered { window_id: u32 },
    AppMenuUnregistered { window_id: u32 },
}

/// All mutable shell state. Accessed only from the GTK main thread through
/// `Rc<RefCell<>>`; the background D-Bus thread talks to it via
/// `ShellCommand` messages on an `async_channel`.
pub struct ShellState {
    pub config: Config,
    pub apps: AppRegistry,
    /// Desktop IDs of applications currently tracked as running.
    pub running: HashSet<String>,
    /// Notified when a tracked process exits.
    pub stopped_tx: MpscSender<String>,
    /// The currently active surface, for the global menu fallback actions.
    pub active_surface: Option<gtk::Window>,
    /// Registered global-menu windows (window id -> menu object path).
    pub app_menus: HashMap<u32, String>,
    pub launchpad_visible: bool,
    pub spotlight_visible: bool,
}

impl ShellState {
    pub fn new(config: Config, apps: AppRegistry, stopped_tx: MpscSender<String>) -> Self {
        Self {
            config,
            apps,
            running: HashSet::new(),

            stopped_tx,
            active_surface: None,
            app_menus: HashMap::new(),
            launchpad_visible: false,
            spotlight_visible: false,
        }
    }
}
