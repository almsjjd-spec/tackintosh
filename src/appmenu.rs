//! Live global menus via `com.canonical.AppMenu.Registrar` and
//! `com.canonical.dbusmenu`.

use crate::state::ShellCommand;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};

/// Registration details for a window that exports a DBusMenu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppMenuRegistration {
    pub service_name: String,
    pub menu_path: String,
}

/// A single DBusMenu entry (top-level menu or child item).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuEntry {
    pub id: i32,
    pub label: String,
    pub enabled: bool,
    pub visible: bool,
    pub is_separator: bool,
    pub children: Vec<MenuEntry>,
}

/// Requests sent from the GTK thread to the Tokio D-Bus thread.
#[derive(Debug, Clone)]
pub enum AppMenuRequest {
    FetchLayout {
        window_id: u32,
        service_name: String,
        menu_path: String,
    },
    Click {
        service_name: String,
        menu_path: String,
        item_id: i32,
    },
}

/// Implementation of `com.canonical.AppMenu.Registrar`.
pub struct AppMenuRegistrar {
    cmd_tx: async_channel::Sender<ShellCommand>,
    registry: Arc<Mutex<HashMap<u32, AppMenuRegistration>>>,
}

impl AppMenuRegistrar {
    pub fn new(
        cmd_tx: async_channel::Sender<ShellCommand>,
    ) -> (Self, Arc<Mutex<HashMap<u32, AppMenuRegistration>>>) {
        let registry = Arc::new(Mutex::new(HashMap::new()));
        (
            Self {
                cmd_tx,
                registry: registry.clone(),
            },
            registry,
        )
    }
}

#[zbus::interface(name = "com.canonical.AppMenu.Registrar")]
impl AppMenuRegistrar {
    async fn register_window(
        &self,
        window_id: u32,
        service_name: String,
        menu_object_path: OwnedObjectPath,
    ) -> zbus::fdo::Result<()> {
        let menu_path = menu_object_path.to_string();
        if let Ok(mut map) = self.registry.lock() {
            map.insert(
                window_id,
                AppMenuRegistration {
                    service_name: service_name.clone(),
                    menu_path: menu_path.clone(),
                },
            );
        }
        let _ = self
            .cmd_tx
            .send(ShellCommand::AppMenuRegistered {
                window_id,
                service_name,
                menu_path,
            })
            .await;
        Ok(())
    }

    async fn unregister_window(&self, window_id: u32) -> zbus::fdo::Result<()> {
        if let Ok(mut map) = self.registry.lock() {
            map.remove(&window_id);
        }
        let _ = self
            .cmd_tx
            .send(ShellCommand::AppMenuUnregistered { window_id })
            .await;
        Ok(())
    }

    async fn get_menu_for_window(
        &self,
        window_id: u32,
    ) -> zbus::fdo::Result<(String, OwnedObjectPath)> {
        let registration = self
            .registry
            .lock()
            .ok()
            .and_then(|map| map.get(&window_id).cloned());
        match registration {
            Some(reg) => {
                let path = OwnedObjectPath::try_from(reg.menu_path).map_err(|err| {
                    zbus::fdo::Error::Failed(format!("invalid menu object path: {err}"))
                })?;
                Ok((reg.service_name, path))
            }
            None => Err(zbus::fdo::Error::Failed(format!(
                "no menu registered for window {window_id}"
            ))),
        }
    }
}

/// Query `com.canonical.dbusmenu.GetLayout(0, 2, [])` and parse the menu tree.
pub async fn fetch_layout(
    connection: &zbus::Connection,
    service_name: &str,
    menu_path: &str,
) -> zbus::Result<Vec<MenuEntry>> {
    let proxy =
        zbus::Proxy::new(connection, service_name, menu_path, "com.canonical.dbusmenu").await?;
    let property_names: Vec<String> = Vec::new();
    let reply = proxy
        .call_method("GetLayout", &(0i32, 2i32, property_names))
        .await?;
    let (_revision, layout): (u32, OwnedValue) = reply.body().deserialize()?;
    let (root_id, children) = parse_layout(&layout)
        .ok_or_else(|| zbus::Error::Failure("invalid DBusMenu layout".to_string()))?;
    let _ = root_id;
    Ok(children)
}

/// Send `com.canonical.dbusmenu.Event(item_id, "clicked", <0>, 0)`.
pub async fn send_click_event(
    connection: &zbus::Connection,
    service_name: &str,
    menu_path: &str,
    item_id: i32,
) -> zbus::Result<()> {
    let proxy =
        zbus::Proxy::new(connection, service_name, menu_path, "com.canonical.dbusmenu").await?;
    let data = Value::new(0i32);
    proxy
        .call::<_, _, ()>("Event", &(item_id, "clicked", data, 0u32))
        .await
}

fn unwrap_variant<'a, 'b>(mut value: &'a Value<'b>) -> &'a Value<'b> {
    while let Value::Value(inner) = value {
        value = inner;
    }
    value
}

fn value_i32(value: &Value<'_>) -> Option<i32> {
    match unwrap_variant(value) {
        Value::I32(v) => Some(*v),
        Value::U32(v) => i32::try_from(*v).ok(),
        Value::I16(v) => Some(i32::from(*v)),
        Value::I64(v) => i32::try_from(*v).ok(),
        _ => None,
    }
}

fn parse_layout(value: &Value<'_>) -> Option<(i32, Vec<MenuEntry>)> {
    let value = unwrap_variant(value);
    let Value::Structure(structure) = value else {
        return None;
    };
    let fields = structure.fields();
    if fields.len() < 3 {
        return None;
    }
    let id = value_i32(&fields[0])?;
    let children = parse_children(&fields[2]);
    Some((id, children))
}

fn parse_children(value: &Value<'_>) -> Vec<MenuEntry> {
    match unwrap_variant(value) {
        Value::Array(array) => array.inner().iter().filter_map(parse_entry).collect(),
        _ => Vec::new(),
    }
}

fn parse_entry(value: &Value<'_>) -> Option<MenuEntry> {
    let value = unwrap_variant(value);
    let Value::Structure(structure) = value else {
        return None;
    };
    let fields = structure.fields();
    if fields.len() < 3 {
        return None;
    }
    let id = value_i32(&fields[0])?;
    let props = unwrap_variant(&fields[1]);
    let label = prop_str(props, "label").unwrap_or_default();
    let enabled = prop_bool(props, "enabled").unwrap_or(true);
    let visible = prop_bool(props, "visible").unwrap_or(true);
    let is_separator = prop_str(props, "type")
        .map(|kind| kind == "separator")
        .unwrap_or(false)
        || label == "-"
        || label == "---";
    let children = parse_children(&fields[2]);
    Some(MenuEntry {
        id,
        label: clean_label(&label),
        enabled,
        visible,
        is_separator,
        children,
    })
}

fn prop_value<'a, 'b>(props: &'a Value<'b>, key: &str) -> Option<&'a Value<'b>> {
    let Value::Dict(dict) = unwrap_variant(props) else {
        return None;
    };
    for (k, v) in dict.iter() {
        if let Value::Str(k) = unwrap_variant(k) {
            if k.as_str() == key {
                return Some(v);
            }
        }
    }
    None
}

fn prop_str(props: &Value<'_>, key: &str) -> Option<String> {
    let value = prop_value(props, key)?;
    match unwrap_variant(value) {
        Value::Str(s) => Some(s.as_str().to_string()),
        _ => None,
    }
}

fn prop_bool(props: &Value<'_>, key: &str) -> Option<bool> {
    let value = prop_value(props, key)?;
    match unwrap_variant(value) {
        Value::Bool(v) => Some(*v),
        _ => None,
    }
}

/// Remove DBusMenu mnemonic underscores (`_File` -> `File`), keeping doubled
/// underscores as literal underscores.
fn clean_label(label: &str) -> String {
    let mut out = String::with_capacity(label.len());
    let mut chars = label.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '_' {
            if chars.peek() == Some(&'_') {
                chars.next();
                out.push('_');
            }
        } else {
            out.push(ch);
        }
    }
    out
}
