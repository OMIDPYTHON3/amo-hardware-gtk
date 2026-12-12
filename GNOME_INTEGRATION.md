# GNOME integration

The GNOME integration has two parts: the GTK4/Libadwaita application and a
GNOME Shell extension that adds a panel indicator.

## Components

```text
┌────────────────────────────┐        Unix socket        ┌─────────────────────────┐
│ amo-hardware-gui (GTK)     │  $XDG_RUNTIME_DIR/…sock   │ Shell extension (GJS)   │
│ engine → AppState → UI     │ ◀──────────────────────▶ │ panel label + menu      │
│ IPC server (Rust thread)   │   line protocol (no JSON) │ Gio.SocketClient        │
└────────────────────────────┘                          └─────────────────────────┘
```

The extension never collects hardware itself: it displays the aggregate line
sent by the application.

## IPC protocol

Line based, UTF-8, `key=value` fields (no JSON):

- server greeting: `HELLO 1`
- telemetry: `T <unix_ms> cpu=12.50 mem=44.20 gpu=7.00 temp=45.00 net_rx=1024.00 net_tx=512.00`
  (unavailable fields are omitted)
- commands: `CMD show`, `CMD hide`, `CMD toggle`, `CMD mode normal|floating|compact`,
  `CMD pin 0|1`, `CMD clickthrough 0|1`, `CMD subscribe`, `CMD ping`, `CMD quit`
- replies: `OK <command>` / `ERR <reason>`

The socket lives in the user's runtime directory (`0700`), so only the same
user can connect. Maximum 8 clients; telemetry is sent at most twice per second.

## Installing the extension

```sh
mkdir -p ~/.local/share/gnome-shell/extensions
cp -r gnome-shell-extension/amo-hardware@omid.dev \
  ~/.local/share/gnome-shell/extensions/
gnome-extensions enable amo-hardware@omid.dev
```

On Wayland log out and back in (or restart the Shell); on X11 press Alt+F2 and
type `r`. The extension supports GNOME Shell 45–49 (ESM extension format).

## Features

- Panel indicator with aggregate CPU, memory and temperature.
- Menu: open monitor, show/hide dashboard, compact/normal mode, pin layout,
  always-on-top, extension preferences, quit monitor.
- Automatic reconnect when the application starts or stops.
- Quick access to the GTK application.

## GNOME / Wayland limitations

| Feature | Status | Explanation |
|---|---|---|
| Panel indicator | Supported | `PanelMenu.Button` in the Shell (no system tray is assumed). |
| Always on top | Supported via extension | GTK4 has no API to set it; the extension calls `Meta.Window.make_above()` on the app window. On Wayland this is the only supported path. |
| Window position restore | Not supported | Wayland forbids applications positioning toplevels; GTK4 does not expose window moves. The app remembers its size only. |
| Window size changes at runtime | Composed by the compositor | `set_default_size` is a request; the user/compositor may override it. |
| Click-through | Supported where the compositor honours input regions | Implemented with `gdk_surface_set_input_region`; GNOME Wayland supports input regions. Use Ctrl+Shift+C to disable it again. |
| Transparency | Supported on GNOME | The compositor is always compositing; CSS alpha colors are used. |
| Frameless window | Supported | Client-side decorations are removed. |
| Traditional tray icon | Not available | GNOME has no tray; the extension is the supported mechanism. |
| Extension ↔ app IPC | Supported | Unix socket in the runtime directory. |

## Portal and D-Bus warnings

On minimal sessions (containers, headless rigs, systems without a portal) GTK /
Libadwaita may log:

```text
Cannot get portal org.freedesktop.portal.Desktop
Cannot get portal org.freedesktop.portal.Inhibit
DBus.Error.NameHasNoOwner
```

They come from the toolkit trying to reach the XDG desktop portal, not from
amo-hardware (the project contains no portal calls). On a normal GNOME desktop
`xdg-desktop-portal` and `xdg-desktop-portal-gnome` are already running; in a
container they usually are not. If portal-backed features matter, install and
start the portal services, otherwise the messages can be ignored. Missing
portal services cannot crash the application.

## Runtime dependencies

- GTK 4.12 or newer (`gtk4` crate 0.9, feature `v4_12`).
- Libadwaita 1.0 or newer (`libadwaita` crate 0.7; 1.4+ recommended).
- A Wayland or X11 display server.

The `AdwApplicationWindow` content must be set with
`adw_application_window_set_content()` (`set_content` in Rust), never with
`gtk_window_set_child()`; Libadwaita rejects the latter at runtime.

## metadata.json

GNOME Shell requires `metadata.json` in the extension directory. It is the only
JSON file in the project, contains only the extension manifest (uuid, name,
shell versions), and is mandated by the GNOME extension API. No hardware data or
configuration is ever encoded as JSON.

## Development notes

- The extension is written in JavaScript only where the GNOME Shell API
  requires it (GJS). All hardware work stays in Rust.
- GNOME Shell extension APIs are not stable; the code targets the GNOME 45+
  ESM API (`resource:///org/gnome/shell/extensions/extension.js`).
- Test on a GNOME desktop: `gnome-extensions enable`, open the app, check the
  panel label, try each menu action.
