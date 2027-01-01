//! Shared shell state and the `org.tackintosh.Shell` D-Bus command set.

use crate::appmenu::{AppMenuRegistration, AppMenuRequest, MenuEntry};
use crate::apps::AppRegistry;
use crate::config::Config;
use gtk4 as gtk;
use std::collections::HashMap;
use std::collections::HashSet;
use std::sync::mpsc::Sender as MpscSender;

/// The currently focused window, as reported by the KWin bridge.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ActiveWindowInfo {
    /// Desktop ID / app_id / resource class of the focused window.
    pub app_id: String,
    /// Window title / caption.
    pub title: String,
    /// Numeric window identifier (0 when unavailable).
    pub window_id: u32,
}

/// Shell overlays that must be mutually exclusive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlayKind {
    Spotlight,
    Launchpad,
    ControlCenter,
    Notifications,
    Menu,
}

/// Commands carried from the background D-Bus thread to the GTK main thread.
#[derive(Debug, Clone)]
pub enum ShellCommand {
    ToggleLaunchpad,
    ToggleSpotlight,
    OverlayOpened(OverlayKind),
    ReloadConfig,
    RebuildUI,
    AppMenuRegistered {
        window_id: u32,
        service_name: String,
        menu_path: String,
    },
    AppMenuUnregistered {
        window_id: u32,
    },
    AppMenuLayout {
        window_id: u32,
        entries: Vec<MenuEntry>,
    },
    ActiveWindowChanged {
        app_id: String,
        title: String,
        window_id: u32,
    },
    RunningAppsChanged {
        app_ids: Vec<String>,
    },
    /// KWin bridge geometry says an application window overlaps the dock zone.
    DockOcclusionChanged {
        occluded: bool,
    },
    /// A desktop notification received via org.freedesktop.Notifications.
    Notification {
        id: u32,
        replaces_id: u32,
        app_name: String,
        summary: String,
        body: String,
        icon: String,
        actions: Vec<(String, String)>,
        expire_timeout: i32,
    },
}

/// All mutable shell state. Accessed only from the GTK main thread through
/// `Rc<RefCell<>>`; the background D-Bus thread talks to it via
/// `ShellCommand` messages on an `async_channel`.
pub struct ShellState {
    pub config: Config,
    pub apps: AppRegistry,
    /// Desktop IDs of applications launched/tracked by the shell itself.
    pub running: HashSet<String>,
    /// Desktop IDs reported as running by the KWin window bridge.
    pub bridge_running: HashSet<String>,
    /// Desktop IDs detected by the `/proc` fallback scanner.
    pub proc_running: HashSet<String>,
    /// Notified when a tracked process exits.
    pub stopped_tx: MpscSender<String>,
    /// The currently active surface, for the global menu fallback actions.
    pub active_surface: Option<gtk::Window>,
    /// Registered global-menu windows (window id -> registration details).
    pub app_menus: HashMap<u32, AppMenuRegistration>,
    /// Currently focused window.
    pub active_window: Option<ActiveWindowInfo>,
    /// Live DBusMenu layout for the active window.
    pub menu_entries: Vec<MenuEntry>,
    /// Which window the current `menu_entries` layout belongs to.
    pub menu_window_id: Option<u32>,
    /// Channel used by the GTK thread to ask the D-Bus thread to fetch
    /// DBusMenu layouts or send menu events.
    pub menu_request_tx: Option<async_channel::Sender<AppMenuRequest>>,
    pub launchpad_visible: bool,
    pub spotlight_visible: bool,
}

impl ShellState {
    pub fn new(config: Config, apps: AppRegistry, stopped_tx: MpscSender<String>) -> Self {
        Self {
            config,
            apps,
            running: HashSet::new(),
            bridge_running: HashSet::new(),
            proc_running: HashSet::new(),
            stopped_tx,
            active_surface: None,
            app_menus: HashMap::new(),
            active_window: None,
            menu_entries: Vec::new(),
            menu_window_id: None,
            menu_request_tx: None,
            launchpad_visible: false,
            spotlight_visible: false,
        }
    }

    /// Whether `desktop_id` is considered running from any tracking source.
    pub fn is_running(&self, desktop_id: &str) -> bool {
        self.running.contains(desktop_id)
            || self.bridge_running.contains(desktop_id)
            || self.proc_running.contains(desktop_id)
    }
}
