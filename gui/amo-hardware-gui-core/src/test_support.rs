//! Shared snapshot builders for unit tests (compiled only under `cfg(test)`).

use amo_hardware::models::cpu::{CoreTelemetry, CpuTelemetry, RaplTelemetry, ThrottlingInfo};
use amo_hardware::models::gpu::GpuTelemetry;
use amo_hardware::models::ids::GpuVendor;
use amo_hardware::models::memory::MemoryTelemetry;
use amo_hardware::models::metric::{Metric, Source, Unit};
use amo_hardware::models::network::NetworkTelemetry;
use amo_hardware::models::power::{PowerSupplyKind, PowerSupplyReading, PowerTelemetry};
use amo_hardware::models::sensors::{SensorKind, SensorReading};
use amo_hardware::models::system::SystemTelemetry;
use amo_hardware::models::telemetry::Snapshot;
use amo_hardware::util::time::Timestamp;

fn src() -> Source {
    Source::derived("test")
}

fn u(unit: Unit) -> Metric<u64> {
    Metric::unsupported(unit, src())
}

fn f(unit: Unit) -> Metric<f64> {
    Metric::unsupported(unit, src())
}

/// Snapshot with every field unsupported.
pub fn blank_snapshot() -> Snapshot {
    Snapshot {
        captured_at: Timestamp::from_unix_ms(1_700_000_000_000),
        system: SystemTelemetry {
            uptime: Metric::supported(1234.0, Unit::Seconds, src()),
            idle: Metric::supported(1000.0, Unit::Seconds, src()),
            load_average: Some([0.5, 0.4, 0.3]),
            processes: Some((2, 100)),
            boot_time: None,
        },
        cpu: CpuTelemetry {
            usage: f(Unit::Percent),
            cores: Vec::new(),
            package_temperature: f(Unit::Celsius),
            package_power: f(Unit::Watts),
            pl1: f(Unit::Watts),
            pl2: f(Unit::Watts),
            rapl: RaplTelemetry::empty(),
            voltage: f(Unit::Volts),
            throttling: ThrottlingInfo {
                thermal_events: u(Unit::Count),
                power_events: u(Unit::Count),
                core_events: u(Unit::Count),
                turbo: Metric::unsupported(Unit::State, src()),
                throttled: Metric::unsupported(Unit::State, src()),
                scaling_driver: None,
                governor: None,
                energy_performance_preference: None,
            },
            context_switches: u(Unit::Count),
            processes_running: u(Unit::Count),
            processes_blocked: u(Unit::Count),
        },
        gpus: Vec::new(),
        memory: MemoryTelemetry {
            total: u(Unit::Bytes),
            used: u(Unit::Bytes),
            available: u(Unit::Bytes),
            free: u(Unit::Bytes),
            buffers: u(Unit::Bytes),
            cached: u(Unit::Bytes),
            shared: u(Unit::Bytes),
            slab: u(Unit::Bytes),
            dirty: u(Unit::Bytes),
            swap_total: u(Unit::Bytes),
            swap_used: u(Unit::Bytes),
            swap_free: u(Unit::Bytes),
            committed: u(Unit::Bytes),
        },
        storage: Vec::new(),
        network: Vec::new(),
        sensors: Vec::new(),
        power: PowerTelemetry::default(),
        plugins: Vec::new(),
        errors: Vec::new(),
    }
}

fn gpu_telemetry(util: f64, temp: f64) -> GpuTelemetry {
    GpuTelemetry {
        id: "pci:0000:01:00.0".into(),
        vendor: GpuVendor::Nvidia,
        model: Some("Test GPU".into()),
        utilization: Metric::supported(util, Unit::Percent, src()),
        memory_utilization: f(Unit::Percent),
        vram_total: u(Unit::Bytes),
        vram_used: u(Unit::Bytes),
        vram_free: u(Unit::Bytes),
        core_clock: u(Unit::Megahertz),
        memory_clock: u(Unit::Megahertz),
        temperature: Metric::supported(temp, Unit::Celsius, src()),
        power: f(Unit::Watts),
        power_limit: f(Unit::Watts),
        fan_rpm: u(Unit::Rpm),
        fan_percent: f(Unit::Percent),
        performance_state: Metric::unsupported(Unit::State, src()),
        throttling: Metric::unsupported(Unit::State, src()),
        pcie: None,
    }
}

fn battery(capacity: f64) -> PowerSupplyReading {
    PowerSupplyReading {
        name: "BAT0".into(),
        kind: PowerSupplyKind::Battery,
        status: Some("Discharging".into()),
        capacity: Metric::supported(capacity, Unit::Percent, src()),
        health: Metric::unsupported(Unit::State, src()),
        cycles: u(Unit::Count),
        voltage: f(Unit::Volts),
        current: f(Unit::Amperes),
        power: f(Unit::Watts),
        energy_now: f(Unit::WattHours),
        energy_full: f(Unit::WattHours),
        energy_design: f(Unit::WattHours),
        charge_now: f(Unit::AmpereHours),
        charge_full: f(Unit::AmpereHours),
        temperature: f(Unit::Celsius),
        online: Metric::unsupported(Unit::State, src()),
    }
}

/// Fluent builder for test snapshots.
#[derive(Default)]
pub struct SnapshotBuilder {
    cpu_usage: Option<f64>,
    cpu_temp: Option<f64>,
    memory: Option<(u64, u64)>,
    gpu: Option<(f64, f64)>,
    sensor_temp: Option<f64>,
    sensor_error: bool,
    battery: Option<f64>,
}

impl SnapshotBuilder {
    /// Empty builder.
    pub fn new() -> Self {
        Self::default()
    }
    /// Set aggregate CPU usage.
    pub fn cpu_usage(mut self, v: f64) -> Self {
        self.cpu_usage = Some(v);
        self
    }
    /// Set CPU package temperature.
    pub fn cpu_temp(mut self, v: f64) -> Self {
        self.cpu_temp = Some(v);
        self
    }
    /// Set memory used/total in bytes.
    pub fn memory(mut self, used: u64, total: u64) -> Self {
        self.memory = Some((used, total));
        self
    }
    /// Add one GPU with utilization and temperature.
    pub fn gpu(mut self, util: f64, temp: f64) -> Self {
        self.gpu = Some((util, temp));
        self
    }
    /// Add a temperature sensor.
    pub fn sensor_temp(mut self, v: f64) -> Self {
        self.sensor_temp = Some(v);
        self
    }
    /// Add a sensor with an error state.
    pub fn sensor_error(mut self) -> Self {
        self.sensor_error = true;
        self
    }
    /// Add a battery with a capacity.
    pub fn battery(mut self, capacity: f64) -> Self {
        self.battery = Some(capacity);
        self
    }

    /// Build the snapshot.
    pub fn build(self) -> Snapshot {
        let mut snap = blank_snapshot();
        if let Some(v) = self.cpu_usage {
            snap.cpu.usage = Metric::supported(v, Unit::Percent, src());
        }
        if let Some(v) = self.cpu_temp {
            snap.cpu.package_temperature = Metric::supported(v, Unit::Celsius, src());
        }
        if let Some((used, total)) = self.memory {
            snap.memory.used = Metric::supported(used, Unit::Bytes, src());
            snap.memory.total = Metric::supported(total, Unit::Bytes, src());
            snap.memory.available =
                Metric::supported(total.saturating_sub(used), Unit::Bytes, src());
        }
        if let Some((util, temp)) = self.gpu {
            snap.gpus.push(gpu_telemetry(util, temp));
        }
        if let Some(v) = self.sensor_temp {
            snap.sensors.push(SensorReading {
                id: "hwmon0/temp1".into(),
                chip: "coretemp".into(),
                label: Some("Package".into()),
                kind: SensorKind::Temperature,
                value: Metric::supported(v, Unit::Celsius, src()),
                unit: Unit::Celsius,
            });
        }
        if self.sensor_error {
            snap.sensors.push(SensorReading {
                id: "hwmon0/fan1".into(),
                chip: "it87".into(),
                label: None,
                kind: SensorKind::Fan,
                value: Metric::error("read failed", Unit::Rpm, src()),
                unit: Unit::Rpm,
            });
        }
        if let Some(cap) = self.battery {
            snap.power.supplies.push(battery(cap));
        }
        if let Some(usage) = self.cpu_usage {
            snap.cpu.cores.push(CoreTelemetry {
                id: 0,
                usage: Metric::supported(usage, Unit::Percent, src()),
                frequency: Metric::supported(2000, Unit::Megahertz, src()),
                min_freq: u(Unit::Megahertz),
                max_freq: u(Unit::Megahertz),
                temperature: f(Unit::Celsius),
                governor: Some("schedutil".into()),
            });
        }
        snap
    }
}

/// Mount usage helper for storage alerts.
pub fn mount(point: &str, total: u64, available: u64) -> amo_hardware::models::storage::MountUsage {
    amo_hardware::models::storage::MountUsage {
        device: Some("/dev/sda1".into()),
        mount_point: point.into(),
        fs_type: "ext4".into(),
        total: Metric::supported(total, Unit::Bytes, src()),
        available: Metric::supported(available, Unit::Bytes, src()),
        used: Metric::supported(total.saturating_sub(available), Unit::Bytes, src()),
    }
}

/// Network telemetry helper.
pub fn network(name: &str, down: f64, up: f64) -> NetworkTelemetry {
    use amo_hardware::models::network::NetworkKind;
    NetworkTelemetry {
        name: name.into(),
        kind: NetworkKind::Ethernet,
        rx_bytes: u(Unit::Bytes),
        tx_bytes: u(Unit::Bytes),
        rx_packets: u(Unit::Bytes),
        tx_packets: u(Unit::Bytes),
        rx_errors: u(Unit::Count),
        tx_errors: u(Unit::Count),
        rx_dropped: u(Unit::Count),
        tx_dropped: u(Unit::Count),
        download_rate: Metric::supported(down, Unit::BytesPerSecond, src()),
        upload_rate: Metric::supported(up, Unit::BytesPerSecond, src()),
        rx_pps: f(Unit::Count),
        tx_pps: f(Unit::Count),
        signal: f(Unit::DecibelMilliwatt),
        link_quality: f(Unit::Percent),
        latency: f(Unit::Milliseconds),
        packet_loss: f(Unit::Percent),
    }
}
