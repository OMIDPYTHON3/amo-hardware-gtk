# Building amo-hardware

The project is a Cargo workspace with three Rust crates:

```text
amo-hardware/                     workspace root
├── src/                          amo-hardware          (hardware engine, no GUI deps)
├── gui/
│   ├── amo-hardware-gui-core/    amo-hardware-gui-core (GTK-free GUI logic, tested)
│   └── amo-hardware-gui/         amo-hardware-gui      (GTK4 + Libadwaita application)
├── gnome-shell-extension/        GNOME Shell indicator (JavaScript, shipped separately)
└── .github/workflows/            engine, GUI and release pipelines
```

## Requirements

| Component | Requirement |
|---|---|
| Rust | 1.85 or newer (edition 2021) |
| Linux kernel interfaces | `/proc`, `/sys` (see `HARDWARE_SUPPORT.md`) |
| GTK application | GTK 4.12+, Libadwaita 1.4+, a display server (GNOME Wayland or X11) |
| GNOME extension | GNOME Shell 45–49 (ESM extensions) |

No system package is needed for the engine or the GUI core.

### GTK development packages

Debian/Ubuntu:

```sh
sudo apt install libgtk-4-dev libadwaita-1-dev build-essential pkg-config
```

Fedora:

```sh
sudo dnf install gtk4-devel libadwaita-devel gcc pkgconf-pkg-config
```

Arch:

```sh
sudo pacman -S gtk4 libadwaita base-devel pkgconf
```

## Building

```sh
# Engine library + CLI
cargo build --release

# GUI core (no GTK required)
cargo build --release -p amo-hardware-gui-core

# GTK application (requires the GTK packages above)
cargo build --release -p amo-hardware-gui

# GNOME extension: nothing to compile, see GNOME_INTEGRATION.md
```

The GUI binary is `target/release/amo-hardware-gui`.

## Testing

```sh
cargo test                                   # engine + GUI core (workspace defaults)
cargo test -p amo-hardware                    # engine only
cargo test -p amo-hardware-gui-core           # GUI logic only (76 tests)
cargo clippy --all-targets -- -D warnings
cargo fmt --check

# Architecture checks for the engine
cargo check --target x86_64-unknown-linux-gnu
cargo check --target aarch64-unknown-linux-gnu
```

The GUI needs a display server to run, but it can be compiled and type-checked
on a headless machine as long as the GTK development packages are installed.

## Installing the desktop application

```sh
cargo install --path gui/amo-hardware-gui --locked
install -Dm644 gui/amo-hardware-gui/resources/dev.omid.AmoHardware.desktop \
  ~/.local/share/applications/dev.omid.AmoHardware.desktop
install -Dm644 gui/amo-hardware-gui/resources/dev.omid.AmoHardware.svg \
  ~/.local/share/icons/hicolor/scalable/apps/dev.omid.AmoHardware.svg
```

## Release binaries

GitHub Actions builds the GUI for both architectures on matching runners
(`ubuntu-latest` for amd64, `ubuntu-24.04-arm` for arm64) and attaches them to a
release when a `gui-v*` tag is pushed. The binaries are dynamically linked
against GTK4/Libadwaita, which every GNOME desktop provides; they are not static
because GTK cannot be statically linked in a supported way.

The engine CLI (`amo-hardware`) is released separately as a static musl binary
on `v*` tags.

## Verification status

In the environment where this project was developed (an ARM64 Linux sandbox
without GTK or a display), the following was verified:

- engine: unit, integration and doc tests; x86_64 and aarch64 `cargo check`;
- GUI core: 76 unit tests;
- GTK application: full `cargo check` type-checking against the real
  gtk4-rs/libadwaita-rs bindings, but **not linked or executed** (no GTK
  libraries or display server available);
- GNOME extension: reviewed against the GNOME 45+ ESM API, not executed.

The GUI and extension therefore need a final run on a GNOME desktop; the CI
workflow `gui.yml` builds the GTK application on both architectures.
