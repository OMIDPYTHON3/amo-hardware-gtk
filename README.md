# amo-hardware

**Professional, read-only Linux hardware detection & monitoring engine.**

`amo-hardware` is a reusable Rust library that discovers as much as the Linux
kernel and its drivers expose about the machine, and streams live telemetry from
the same sources. It has no UI of any kind: applications embed it and render the
data however they want.

It is built around three rules:

1. **Strictly read-only.** Every kernel access goes through a filesystem layer
   that has no write API. The only device ioctl is the NVMe *Get Log Page*
   command, issued on a file opened `O_RDONLY`. External tools are disabled by
   default and restricted to an allow-list with fixed arguments, a timeout and
   no shell. There is no privilege escalation anywhere: the engine never asks
   for root.
2. **Never fabricate.** Every measurement is a `Metric<T>` carrying its unit,
   source, timestamp, measurement semantics, permission requirement and an
   availability state (`supported`, `unsupported`, `unavailable`,
   `permission_denied`, `temporarily_unavailable`, `hardware_not_detected`,
   `error`). An unreadable value is `None`, never `0`.
3. **Maximum practical coverage.** Native `/proc` + `/sys` collectors for CPU,
   memory, storage, network, sensors, power, motherboard and firmware; NVML,
   amdgpu/KFD, i915/xe, Mali devfreq and Adreno KGSL backends for GPUs; raw
   SMBIOS and EDID parsers; optional `sysinfo`, `procfs` and `nvml-wrapper`
   integrations.

## Quick start

```rust
use amo_hardware::HardwareEngine;

fn main() -> amo_hardware::Result<()> {
    let engine = HardwareEngine::new();

    let inventory = engine.discover()?;  // static hardware inventory
    let snapshot = engine.collect()?;    // live telemetry

    println!("{} {}", inventory.cpu.architecture, snapshot.cpu.usage.availability.as_str());
    Ok(())
}
```

The data stays in native Rust structures – no serialization step:

```rust
use amo_hardware::HardwareEngine;

fn main() -> amo_hardware::Result<()> {
    let engine = HardwareEngine::new();
    let inventory = engine.discover()?;

    println!("{} CPU cores", inventory.cpu.physical_cores.unwrap_or(0));
    for gpu in &inventory.gpus {
        println!("{} {:?}", gpu.vendor.as_str(), gpu.vram_total.value);
    }
    for chip in &inventory.sensors.hwmon {
        for sensor in &chip.sensors {
            println!("{} {} {:?}", sensor.id, sensor.label.clone().unwrap_or_default(), sensor.kind);
        }
    }
    Ok(())
}
```

Continuous monitoring:

```rust
use amo_hardware::HardwareEngine;
use std::time::Duration;

fn main() -> amo_hardware::Result<()> {
    let engine = HardwareEngine::new();
    let monitor = engine.monitor(Duration::from_secs(1));
    for _ in 0..3 {
        let snapshot = monitor.recv()?;
        println!("cpu {:?}%", snapshot.cpu.usage.value);
    }
    Ok(())
}
```

## GNOME monitor application

The `gui/` workspace members add a full GTK4 / Libadwaita desktop application:

- customizable dashboard with freely movable, resizable, duplicable widgets;
- 28 visualization types (line, smooth line, area, stacked area, bar variants,
  gauges, donut/pie, heatmap, histogram, sparkline, tables, per-core and
  per-interface views, ...);
- 18 built-in themes plus a custom theme editor with safe GTK CSS generation;
- multiple dashboards and profiles, persisted as TOML;
- normal, floating-widget and compact-panel window modes, frameless,
  transparent, pinned layout and click-through;
- native desktop notifications with thresholds and cooldowns;
- a GNOME Shell panel extension connected over a local Unix socket.

Hardware data flows from the engine to the UI as native Rust structs: there is
no JSON or serialization layer anywhere. See [BUILD.md](BUILD.md) to build it.

## CLI

A thin text front-end ships as `amo-hardware`:

```text
amo-hardware inventory        # static inventory report
amo-hardware snapshot         # one telemetry report
amo-hardware capabilities     # kernel interfaces & backends
amo-hardware monitor --interval 2
```

Flags: `--elevated-readonly` (read root-only kernel files, still read-only),
`--external-tools` (allow-listed read-only tools), `--verbose` (dump the native
Rust structures with `Debug`).

## Feature flags

| Feature | Default | Effect |
|---|---|---|
| `nvidia` | yes | NVML backend through `nvml-wrapper` (runtime-loaded, compiles everywhere) |
| `sysinfo-backend` | yes | `sysinfo` crate as a secondary memory source |
| `procfs-backend` | yes | `procfs` crate as a secondary `/proc/meminfo` parser |
| `full` | no | All of the above |

Disabling all features keeps the pure native implementation, with no optional
libraries.

## Platform support

- Linux only (x86_64, aarch64).
- Raspberry Pi 4 and newer are first-class targets (device-tree driven).
- Intel, AMD, NVIDIA, ARM Mali, Qualcomm Adreno and Broadcom V3D GPUs.
- Distribution independent: only kernel ABIs are used, plus optional
  `pci.ids`/`usb.ids` name databases when installed.

## Documentation

- [ARCHITECTURE.md](ARCHITECTURE.md) – how the engine is built
- [HARDWARE_SUPPORT.md](HARDWARE_SUPPORT.md) – honest capability matrix
- [API.md](API.md) – public native Rust API
- [GUI_ARCHITECTURE.md](GUI_ARCHITECTURE.md) – GTK application architecture
- [WIDGETS.md](WIDGETS.md) – widget system and visualizations
- [THEMES.md](THEMES.md) – themes and appearance customization
- [GNOME_INTEGRATION.md](GNOME_INTEGRATION.md) – Shell extension and IPC
- [BUILD.md](BUILD.md) – dependencies and build instructions
- [SECURITY.md](SECURITY.md) – read-only guarantees and threat model
- [CONTRIBUTING.md](CONTRIBUTING.md) – development workflow

## Building and testing

```sh
cargo build --release
cargo test                    # unit + integration tests (no hardware required)
cargo check --target x86_64-unknown-linux-gnu
cargo check --target aarch64-unknown-linux-gnu
cargo bench                   # discovery/snapshot timing
```

Tests use mocked `/proc`/`/sys` trees, so they run on any Linux host, including
CI containers without access to real hardware.

## License

MIT.
