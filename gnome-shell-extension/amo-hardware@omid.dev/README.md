# amo-hardware GNOME Shell extension

Panel indicator for the amo-hardware monitor.

- Shows aggregate CPU, memory and temperature.
- Menu: open monitor, show/hide dashboard, compact/normal mode, pin layout,
  always-on-top, preferences, quit.
- Talks to the GTK application over a Unix socket in `$XDG_RUNTIME_DIR`.
  It does not collect hardware data itself.

## Install

```sh
mkdir -p ~/.local/share/gnome-shell/extensions
cp -r amo-hardware@omid.dev ~/.local/share/gnome-shell/extensions/
gnome-extensions enable amo-hardware@omid.dev
```

GNOME Shell 45–49 (ESM). On Wayland log out/in after installing; on X11 use
Alt+F2 → `r`.

## Requirements

- The `amo-hardware-gui` application running (for live data).
- GNOME Shell with the standard `gi://` modules (`Gio`, `GLib`, `St`, `Clutter`).

## Notes

`metadata.json` is required by GNOME Shell and is the only JSON file in the
project; it is a static manifest, not a data format. IPC uses a line-based
`key=value` protocol, and all hardware data stays in Rust.
