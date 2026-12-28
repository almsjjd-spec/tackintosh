# AGENTS.md — Tackintosh Shell (`tackintosh-shell`)

Arch Linux macOS-inspired desktop shell in Rust (`gtk4` + `gtk4-layer-shell` + `tokio`) running on `kwin_wayland`.

## 0. Product Vision & Engineering Direction

`tackintosh` is building a complete, cohesive macOS-inspired Linux desktop environment—not merely a Rust Dock or a collection of independent GTK applications. The Rust shell is the foundation of the future tackintosh desktop experience.

- **Unified experience:** Dock, Launchpad, Spotlight, top menu bar, Control Center, notifications, wallpaper/desktop, settings, and window/app integration must behave and feel like parts of one desktop environment. Share state and interaction patterns where appropriate; avoid disconnected implementations.
- **Clear system responsibilities:** Rust/GTK4 owns the shell UI and its application-level behavior. KWin remains the authority for Wayland compositing, window management, effects, and compositor-level behavior. Integrate with KWin instead of reimplementing its responsibilities.
- **Product quality over isolated features:** Prioritize architectural consistency, reliable lifecycle and state management, accessibility, persistence, multi-monitor behavior, performance, and coherent interaction. A feature is not complete merely because its basic UI appears.
- **Preserve the working desktop:** Make the Rust shell a dependable replacement path while keeping the existing tackintosh experience stable. Avoid breaking established behavior or introducing parallel implementations without a deliberate migration plan.
- **Think across the whole system:** Before implementing a task, consider how it affects the rest of the desktop, existing D-Bus contracts, configuration, packaging, upgrades, and user workflows. Prefer shared foundations over one-off fixes.

Treat this section as the enduring product direction. Individual GitHub issues define the immediate task; they do not override this wider objective unless the project direction is deliberately changed.

## 1. Environment & Commands

- **Toolchain:** Rust `1.100.1` (`~/.cargo`), `gtk4` `4.24.2`, `gtk4-layer-shell` `1.3.0` (`gtk4-layer-shell-0.pc`), `wayland`, `dbus`.
- **Build (no custom env vars or `~/.local` overrides):**
  ```bash
  cargo build --release 2>&1 | tail -n 25
  ```
- **Nested Test Session (MUST use `dbus-run-session`):**
  ```bash
  WAYLAND_DISPLAY=wayland-nested dbus-run-session -- kwin_wayland --xwayland \
    --exit-with-session=./target/release/tackintosh-shell
  ```
- **Install KWin Theme/Effect/Bridge (safe D-Bus reload):** `./scripts/install-tackintosh-theme.sh`
- **Build Arch Package:** `makepkg -si`

## 2. Hard Guardrails (Zero Exceptions)

1. **NEVER crash the host compositor:** Never run `kwin_wayland --xwayland --exit-with-session=...` without `WAYLAND_DISPLAY=wayland-nested` on an active desktop session.
2. **NEVER block the GTK main thread:** Offload all D-Bus calls, network I/O, and `/proc` or filesystem scans to Tokio tasks; communicate back to GTK exclusively via `async_channel` + `ShellCommand`.
3. **NEVER pass `.parent(...)` to `gtk4::Popover::builder()`:** `parent` is not a writable construct property and panics at runtime. Always instantiate via `popover_with_parent()` (`gtk::Popover::new()` + `popover.set_parent(&widget)`).
4. **NEVER call `child.unparent()` to clear a `gtk4::ListBox`:** It corrupts GTK's internal linked list (`gtk_widget_insert_after` crash). Always call `container.unselect_all()`, disconnect `row-activated` handlers during rebuilds, and remove items via `container.remove(&child)` in a `while let Some(child) = container.first_child()` loop.
5. **NEVER call `present()` before `init_layer_shell()`:** Every layer-shell surface must initialize layer-shell properties before presenting. Creation order: `wallpaper` → `tackmenu` → `dock` → hidden overlays (`launchpad`, `spotlight`, `notifications`).
6. **NEVER bloat `AGENTS.md`:** Do not write changelogs, task histories, or status logs into this file. Update only if architecture, commands, or invariants change.
7. **ALWAYS commit and push completed work to GitHub:** After verifying a clean release build (`cargo build --release`), stage, commit, and push changes to `origin feat/rust-shell`.

## 3. Code & Token Discipline

- **Surgical reads:** Read only the structs/functions needed for the active edit (`src/state.rs` and `src/config.rs` are shared core hubs—read them freely). Avoid unnecessary edits to stable modules (`src/apps.rs`, `src/wallpaper.rs`).
- **Compact terminal output:** Pipe verbose `cargo` or search output through `tail -n 25`. Do not run exploratory `cargo search` or `/usr/lib/pkgconfig` dumps.
- **Minimal, concrete Rust:** Keep modules flat. Prefer concrete structs over premature traits/abstractions, zero dead code, and concise comments only where non-obvious.
- **60fps+ UI animations:** Use GTK4 CSS transitions, `gtk4::Revealer`, or `Widget::add_tick_callback`—avoid `glib::timeout_add` loops for animations.
- **Clean builds:** Zero new warnings in `src/main.rs` and `src/bin/settings.rs`.

## 4. Architecture & Module Map

Export any new library module in `src/lib.rs`.

| Path | Responsibility |
|------|----------------|
| `src/main.rs` | GTK4 + Tokio entrypoint, CSS loader, KWin Wayland blur (`org_kde_kwin_blur_manager`), `org.tackintosh.Shell` D-Bus server |
| `src/bin/settings.rs` | `tackintosh-settings` GUI app; persists `config.toml` and calls D-Bus `ReloadConfig` |
| `src/state.rs` | Shared `ShellState`, `ShellCommand`, active window & running app sets, D-Bus menu state |
| `src/config.rs` | `~/.config/tackintosh-shell/config.toml` load/save; `apply_glass_classes()` theme helper |
| `src/apps.rs` | `.desktop` parser (`/usr/share/applications` + `~/.local/share/applications`) with safe icon fallbacks |
| `src/wallpaper.rs` | Per-monitor `Layer::Background` wallpaper + clickable `~/Desktop` shortcuts |
| `src/tackmenu.rs` | 28px `Layer::Top` bar: system menu, bold active app (`Finder` default), live DBusMenu + static fallback, status/clock |
| `src/dock.rs` | Centered `Layer::Top` dock: Launchpad, pinned & running apps, live running dots, hover zoom, auto-hide |
| `src/launchpad.rs` | `Layer::Overlay` paginated app grid, search, folders, keyboard/scroll/swipe navigation |
| `src/spotlight.rs` | `Layer::Overlay` search modal (apps, files, `meval` math), keyboard navigation |
| `src/control_center.rs` | `Layer::Overlay` popover (Wi-Fi, Bluetooth, Brightness, Volume, MPRIS2 media) |
| `src/notifications.rs` | `org.freedesktop.Notifications` server, 5s toast banners, slide-in drawer |
| `src/appmenu.rs` | `com.canonical.AppMenu.Registrar` server + `com.canonical.dbusmenu` client |
| `src/window_tracker.rs` | Maps window `app_id`/classes to desktop IDs; `/proc` fallback scanner |
| `assets/style.css` | GTK4 CSS for Light/Dark themes, Liquid/Frosted/Reduced glass, and Chromatic Aberration |
| `kwin-effect-chromatic-glass/` | KWin 6 refraction + RGB edge dispersion shader effect (`chromatic-glass`) |
| `scripts/install-tackintosh-theme.sh` | Idempotent `kwinrc` setup; installs `chromatic-glass` effect & `kwin-window-bridge`; D-Bus `reconfigure` |
| `scripts/start-session.sh` | Session launcher (`XDG_CURRENT_DESKTOP=KDE`, `GTK_MODULES=appmenu-gtk-module`) |
| `PKGBUILD` & `*.desktop` | Arch Linux packaging and desktop entries |

## 5. System Invariants & D-Bus Contracts

- **Glass Styling:** Always apply surface styles via `config::apply_glass_classes()` (strips stale glass classes before applying current `glass_mode`, `chromatic_aberration`, and `.light`). Invoke both at widget construction and inside `main.rs::reload_config()`.
- **KWin Blur & Bridge:** `main.rs` binds `org_kde_kwin_blur_manager` via `Backend::from_foreign_display` on `connect_realize` (graceful no-op if unsupported). `kwin-window-bridge` pushes focus/window events via `callDBus` using string-typed `*Joined` methods because KWin JS serializes numbers/arrays incompatibly with `u`/`as`.
- **`org.tackintosh.Shell`** (`/org/tackintosh/Shell`):
  - `ToggleLaunchpad()`, `ToggleSpotlight()`, `ReloadConfig()`
  - `NotifyActiveWindow(app_id, title, window_id)` & `NotifyActiveWindowJoined(app_id, title, window_id_str)`
  - `NotifyRunningApps(app_ids)` & `NotifyRunningAppsJoined(delimited_str)`
- **`com.canonical.AppMenu.Registrar`** (`/com/canonical/AppMenu/Registrar`):
  - `RegisterWindow(window_id, service_name, menu_object_path)`, `UnregisterWindow(window_id)`, `GetMenuForWindow(window_id)`
- **`com.canonical.dbusmenu`** (client): `GetLayout(0, 2, [])`, `Event(item_id, "clicked", <0>, 0)`
- **`org.freedesktop.Notifications`** (`/org/freedesktop/Notifications`):
  - `Notify(...)`, `CloseNotification(id)`, `GetCapabilities()`, `GetServerInformation()`
