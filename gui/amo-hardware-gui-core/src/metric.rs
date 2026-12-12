//! Metric catalog and binding: a stable, string-keyed identifier for every
//! hardware metric the engine can expose, plus direct extraction from a live
//! [`Snapshot`] into a [`Sample`] without any text conversion.
//!
//! Identifiers are plain Rust values (`MetricId`), not a serialization format.
//! The grammar is dotted / slash separated so it can also be stored in TOML
//! configuration, but values always come straight from the engine structs.

use amo_hardware::models::metric::{Availability, Metric, Unit};
use amo_hardware::models::telemetry::Snapshot;
use amo_hardware::util::parsers::human_bytes;
use serde::{Deserialize, Serialize};

/// Identifier of one hardware metric (e.g. `cpu.usage`, `gpu.0.temp`,
/// `sensor/hwmon0/temp1/value`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct MetricId(String);

/// A metric value with its unit and availability, extracted from a snapshot.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sample {
    /// Value, present only when available.
    pub value: Option<f64>,
    /// Unit.
    pub unit: Unit,
    /// Availability state (never fabricated).
    pub availability: Availability,
}

impl Sample {
    /// A present value.
    pub fn value(value: f64, unit: Unit) -> Self {
        Sample {
            value: Some(value),
            unit,
            availability: Availability::Supported,
        }
    }

    /// No value, with an explicit reason.
    pub fn missing(unit: Unit, availability: Availability) -> Self {
        Sample {
            value: None,
            unit,
            availability,
        }
    }

    /// Extract from an engine `Metric<u64>`.
    pub fn from_u64(metric: &Metric<u64>, unit: Unit) -> Self {
        Sample {
            value: metric.value.map(|v| v as f64),
            unit,
            availability: metric.availability,
        }
    }

    /// Extract from an engine `Metric<f64>`.
    pub fn from_f64(metric: &Metric<f64>, unit: Unit) -> Self {
        Sample {
            value: metric.value,
            unit,
            availability: metric.availability,
        }
    }

    /// Extract from a string metric (reported as missing; charts need numbers).
    pub fn from_state(metric: &Metric<String>) -> Self {
        Sample {
            value: None,
            unit: Unit::State,
            availability: metric.availability,
        }
    }

    /// True when a numeric value is present.
    pub fn is_available(&self) -> bool {
        self.value.is_some() && self.availability.has_value()
    }
}

/// Broad category used to group metrics in the UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum MetricCategory {
    /// CPU.
    Cpu,
    /// GPU.
    Gpu,
    /// Memory.
    Memory,
    /// Storage.
    Storage,
    /// Network.
    Network,
    /// Sensors.
    Sensors,
    /// Power.
    Power,
    /// System.
    System,
}

impl MetricCategory {
    /// Human readable name.
    pub fn label(self) -> &'static str {
        match self {
            MetricCategory::Cpu => "CPU",
            MetricCategory::Gpu => "GPU",
            MetricCategory::Memory => "Memory",
            MetricCategory::Storage => "Storage",
            MetricCategory::Network => "Network",
            MetricCategory::Sensors => "Sensors",
            MetricCategory::Power => "Power",
            MetricCategory::System => "System",
        }
    }
}

/// A catalog entry: metric id, readable label, category and unit.
#[derive(Debug, Clone, PartialEq)]
pub struct MetricDescriptor {
    /// Identifier.
    pub id: MetricId,
    /// Human readable label.
    pub label: String,
    /// Category.
    pub category: MetricCategory,
    /// Unit.
    pub unit: Unit,
}

impl MetricId {
    /// Build from any key.
    pub fn new(key: impl Into<String>) -> Self {
        MetricId(key.into())
    }

    /// Raw key.
    pub fn key(&self) -> &str {
        &self.0
    }

    /// CPU aggregate utilization.
    pub fn cpu_usage() -> Self {
        Self::new("cpu.usage")
    }
    /// CPU aggregate current frequency (maximum over cores).
    pub fn cpu_frequency() -> Self {
        Self::new("cpu.freq")
    }
    /// CPU package temperature.
    pub fn cpu_temperature() -> Self {
        Self::new("cpu.temp")
    }
    /// CPU package power.
    pub fn cpu_power() -> Self {
        Self::new("cpu.power")
    }
    /// CPU voltage.
    pub fn cpu_voltage() -> Self {
        Self::new("cpu.voltage")
    }
    /// Per-core metric (`usage`, `freq`, `temp`).
    pub fn cpu_core(core: u32, field: &str) -> Self {
        Self::new(format!("cpu.core.{core}.{field}"))
    }
    /// Memory metric.
    pub fn memory(field: &str) -> Self {
        Self::new(format!("mem.{field}"))
    }
    /// GPU metric by snapshot index.
    pub fn gpu(index: usize, field: &str) -> Self {
        Self::new(format!("gpu.{index}.{field}"))
    }
    /// Storage metric by kernel device name.
    pub fn storage(name: &str, field: &str) -> Self {
        Self::new(format!("storage/{name}/{field}"))
    }
    /// Network metric by interface name.
    pub fn network(iface: &str, field: &str) -> Self {
        Self::new(format!("net/{iface}/{field}"))
    }
    /// Sensor value by sensor id (may contain `/`).
    pub fn sensor(id: &str) -> Self {
        Self::new(format!("sensor/{id}/value"))
    }
    /// Power supply metric.
    pub fn power_supply(name: &str, field: &str) -> Self {
        Self::new(format!("power/{name}/{field}"))
    }
    /// Powercap domain metric.
    pub fn power_domain(name: &str, field: &str) -> Self {
        Self::new(format!("powercap/{name}/{field}"))
    }
    /// System uptime.
    pub fn uptime() -> Self {
        Self::new("system.uptime")
    }

    /// Category of the metric.
    pub fn category(&self) -> MetricCategory {
        let key = self.key();
        if key.starts_with("cpu.") {
            MetricCategory::Cpu
        } else if key.starts_with("gpu.") {
            MetricCategory::Gpu
        } else if key.starts_with("mem.") {
            MetricCategory::Memory
        } else if key.starts_with("storage/") {
            MetricCategory::Storage
        } else if key.starts_with("net/") {
            MetricCategory::Network
        } else if key.starts_with("sensor/") {
            MetricCategory::Sensors
        } else if key.starts_with("power/") || key.starts_with("powercap/") {
            MetricCategory::Power
        } else {
            MetricCategory::System
        }
    }

    /// Human readable label.
    pub fn label(&self) -> String {
        let key = self.key();
        if let Some(rest) = key.strip_prefix("cpu.core.") {
            if let Some((n, field)) = rest.split_once('.') {
                return format!("CPU Core {n} {}", title(field));
            }
        }
        if let Some(rest) = key.strip_prefix("gpu.") {
            if let Some((i, field)) = rest.split_once('.') {
                return format!("GPU {i} {}", title(&field.replace('.', " ")));
            }
        }
        if let Some(rest) = key.strip_prefix("storage/") {
            if let Some((name, field)) = rest.split_once('/') {
                return format!("{name} {}", title(field));
            }
        }
        if let Some(rest) = key.strip_prefix("net/") {
            if let Some((name, field)) = rest.rsplit_once('/') {
                return format!("{name} {}", title(field));
            }
        }
        if let Some(rest) = key.strip_prefix("sensor/") {
            if let Some(id) = rest.strip_suffix("/value") {
                return format!("Sensor {id}");
            }
        }
        if let Some(rest) = key.strip_prefix("power/") {
            if let Some((name, field)) = rest.rsplit_once('/') {
                return format!("{name} {}", title(field));
            }
        }
        if let Some(rest) = key.strip_prefix("powercap/") {
            if let Some((name, field)) = rest.rsplit_once('/') {
                return format!("Powercap {name} {}", title(field));
            }
        }
        match key {
            "cpu.usage" => "CPU Usage".into(),
            "cpu.freq" => "CPU Frequency".into(),
            "cpu.temp" => "CPU Temperature".into(),
            "cpu.power" => "CPU Package Power".into(),
            "cpu.power.package" => "CPU Package Power (RAPL)".into(),
            "cpu.power.core" => "CPU Core Power".into(),
            "cpu.power.uncore" => "CPU Uncore Power".into(),
            "cpu.power.dram" => "CPU DRAM Power".into(),
            "cpu.power.psys" => "CPU Platform Power".into(),
            "cpu.pl1" => "CPU PL1".into(),
            "cpu.pl2" => "CPU PL2".into(),
            "cpu.voltage" => "CPU Voltage".into(),
            "cpu.load1" => "Load 1m".into(),
            "cpu.load5" => "Load 5m".into(),
            "cpu.load15" => "Load 15m".into(),
            "mem.used" => "Memory Used".into(),
            "mem.available" => "Memory Available".into(),
            "mem.free" => "Memory Free".into(),
            "mem.cached" => "Memory Cached".into(),
            "mem.buffers" => "Memory Buffers".into(),
            "mem.swap.used" => "Swap Used".into(),
            "mem.used_pct" => "Memory Used %".into(),
            "system.uptime" => "Uptime".into(),
            other => title(&other.replace('.', " ")),
        }
    }

    /// True when the id contains a `*` wildcard segment.
    pub fn is_wildcard(&self) -> bool {
        self.0.contains('*')
    }

    /// Resolve a wildcard id against the metrics actually present in a
    /// snapshot (first match in catalog order). Non-wildcard ids resolve to
    /// themselves.
    pub fn expand(&self, snapshot: &Snapshot) -> Option<MetricId> {
        if !self.is_wildcard() {
            return Some(self.clone());
        }
        base_metric_ids(snapshot)
            .into_iter()
            .find(|candidate| glob_match(self.key(), candidate.key()))
    }

    /// Extract the current value from a live snapshot.
    ///
    /// Wildcard ids are resolved against the snapshot first; if nothing
    /// matches the sample is `hardware_not_detected`.
    pub fn sample(&self, snapshot: &Snapshot) -> Sample {
        let resolved;
        let this = if self.is_wildcard() {
            match self.expand(snapshot) {
                Some(id) => {
                    resolved = id;
                    &resolved
                }
                None => return Sample::missing(Unit::None, Availability::HardwareNotDetected),
            }
        } else {
            self
        };
        let key = this.key();
        match key {
            "cpu.usage" => Sample::from_f64(&snapshot.cpu.usage, Unit::Percent),
            "cpu.freq" => {
                let values: Vec<f64> = snapshot
                    .cpu
                    .cores
                    .iter()
                    .filter_map(|c| c.frequency.value)
                    .map(|v| v as f64)
                    .collect();
                if values.is_empty() {
                    Sample::missing(Unit::Megahertz, Availability::Unsupported)
                } else {
                    Sample::value(
                        values.iter().cloned().fold(f64::MIN, f64::max),
                        Unit::Megahertz,
                    )
                }
            }
            "cpu.temp" => Sample::from_f64(&snapshot.cpu.package_temperature, Unit::Celsius),
            "cpu.power" => Sample::from_f64(&snapshot.cpu.package_power, Unit::Watts),
            "cpu.power.package" => Sample::from_f64(&snapshot.cpu.rapl.package, Unit::Watts),
            "cpu.power.core" => Sample::from_f64(&snapshot.cpu.rapl.core, Unit::Watts),
            "cpu.power.uncore" => Sample::from_f64(&snapshot.cpu.rapl.uncore, Unit::Watts),
            "cpu.power.dram" => Sample::from_f64(&snapshot.cpu.rapl.dram, Unit::Watts),
            "cpu.power.psys" => Sample::from_f64(&snapshot.cpu.rapl.psys, Unit::Watts),
            "cpu.pl1" => Sample::from_f64(&snapshot.cpu.pl1, Unit::Watts),
            "cpu.pl2" => Sample::from_f64(&snapshot.cpu.pl2, Unit::Watts),
            "cpu.voltage" => Sample::from_f64(&snapshot.cpu.voltage, Unit::Volts),
            "cpu.load1" => load_sample(snapshot, 0),
            "cpu.load5" => load_sample(snapshot, 1),
            "cpu.load15" => load_sample(snapshot, 2),
            "mem.used" => Sample::from_u64(&snapshot.memory.used, Unit::Bytes),
            "mem.available" => Sample::from_u64(&snapshot.memory.available, Unit::Bytes),
            "mem.free" => Sample::from_u64(&snapshot.memory.free, Unit::Bytes),
            "mem.cached" => Sample::from_u64(&snapshot.memory.cached, Unit::Bytes),
            "mem.buffers" => Sample::from_u64(&snapshot.memory.buffers, Unit::Bytes),
            "mem.swap.used" => Sample::from_u64(&snapshot.memory.swap_used, Unit::Bytes),
            "mem.used_pct" => match (snapshot.memory.used.value, snapshot.memory.total.value) {
                (Some(used), Some(total)) if total > 0 => {
                    Sample::value(used as f64 / total as f64 * 100.0, Unit::Percent)
                }
                _ => Sample::missing(Unit::Percent, snapshot.memory.total.availability),
            },
            "system.uptime" => Sample::from_f64(&snapshot.system.uptime, Unit::Seconds),
            _ => this.sample_dynamic(snapshot),
        }
    }

    fn sample_dynamic(&self, snapshot: &Snapshot) -> Sample {
        let key = self.key();
        if let Some(rest) = key.strip_prefix("cpu.core.") {
            if let Some((n, field)) = rest.split_once('.') {
                let core = n
                    .parse::<u32>()
                    .ok()
                    .and_then(|id| snapshot.cpu.cores.iter().find(|c| c.id == id));
                return match (core, field) {
                    (Some(core), "usage") => Sample::from_f64(&core.usage, Unit::Percent),
                    (Some(core), "freq") => Sample::from_u64(&core.frequency, Unit::Megahertz),
                    (Some(core), "temp") => Sample::from_f64(&core.temperature, Unit::Celsius),
                    _ => Sample::missing(Unit::None, Availability::HardwareNotDetected),
                };
            }
        }
        if let Some(rest) = key.strip_prefix("gpu.") {
            if let Some((i, field)) = rest.split_once('.') {
                let gpu = i.parse::<usize>().ok().and_then(|i| snapshot.gpus.get(i));
                let Some(gpu) = gpu else {
                    return Sample::missing(Unit::None, Availability::HardwareNotDetected);
                };
                return match field {
                    "util" => Sample::from_f64(&gpu.utilization, Unit::Percent),
                    "mem_util" => Sample::from_f64(&gpu.memory_utilization, Unit::Percent),
                    "temp" => Sample::from_f64(&gpu.temperature, Unit::Celsius),
                    "power" => Sample::from_f64(&gpu.power, Unit::Watts),
                    "power_limit" => Sample::from_f64(&gpu.power_limit, Unit::Watts),
                    "vram.used" => Sample::from_u64(&gpu.vram_used, Unit::Bytes),
                    "vram.total" => Sample::from_u64(&gpu.vram_total, Unit::Bytes),
                    "vram.free" => Sample::from_u64(&gpu.vram_free, Unit::Bytes),
                    "clock.core" => Sample::from_u64(&gpu.core_clock, Unit::Megahertz),
                    "clock.mem" => Sample::from_u64(&gpu.memory_clock, Unit::Megahertz),
                    "fan.rpm" => Sample::from_u64(&gpu.fan_rpm, Unit::Rpm),
                    "fan.pct" => Sample::from_f64(&gpu.fan_percent, Unit::Percent),
                    _ => Sample::missing(Unit::None, Availability::Unsupported),
                };
            }
        }
        if let Some(rest) = key.strip_prefix("storage/") {
            if let Some((name, field)) = rest.split_once('/') {
                let dev = snapshot.storage.iter().find(|d| d.name == name);
                let Some(dev) = dev else {
                    return Sample::missing(Unit::None, Availability::HardwareNotDetected);
                };
                return match field {
                    "read" => Sample::from_f64(&dev.read_throughput, Unit::BytesPerSecond),
                    "write" => Sample::from_f64(&dev.write_throughput, Unit::BytesPerSecond),
                    "read_iops" => Sample::from_f64(&dev.read_iops, Unit::Count),
                    "write_iops" => Sample::from_f64(&dev.write_iops, Unit::Count),
                    "util" => Sample::from_f64(&dev.utilization, Unit::Percent),
                    "temp" => Sample::from_f64(&dev.temperature, Unit::Celsius),
                    "read_total" => Sample::from_u64(&dev.read_bytes, Unit::Bytes),
                    "write_total" => Sample::from_u64(&dev.write_bytes, Unit::Bytes),
                    "latency_read" => Sample::from_f64(&dev.read_latency, Unit::Milliseconds),
                    "latency_write" => Sample::from_f64(&dev.write_latency, Unit::Milliseconds),
                    _ => Sample::missing(Unit::None, Availability::Unsupported),
                };
            }
        }
        if let Some(rest) = key.strip_prefix("net/") {
            if let Some((name, field)) = rest.rsplit_once('/') {
                let iface = snapshot.network.iter().find(|n| n.name == name);
                let Some(iface) = iface else {
                    return Sample::missing(Unit::None, Availability::HardwareNotDetected);
                };
                return match field {
                    "down" => Sample::from_f64(&iface.download_rate, Unit::BytesPerSecond),
                    "up" => Sample::from_f64(&iface.upload_rate, Unit::BytesPerSecond),
                    "rx" => Sample::from_u64(&iface.rx_bytes, Unit::Bytes),
                    "tx" => Sample::from_u64(&iface.tx_bytes, Unit::Bytes),
                    "signal" => Sample::from_f64(&iface.signal, Unit::DecibelMilliwatt),
                    "latency" => Sample::from_f64(&iface.latency, Unit::Milliseconds),
                    "loss" => Sample::from_f64(&iface.packet_loss, Unit::Percent),
                    _ => Sample::missing(Unit::None, Availability::Unsupported),
                };
            }
        }
        if let Some(rest) = key.strip_prefix("sensor/") {
            if let Some(id) = rest.strip_suffix("/value") {
                let sensor = snapshot.sensors.iter().find(|s| s.id == id);
                return match sensor {
                    Some(s) => Sample::from_f64(&s.value, s.unit),
                    None => Sample::missing(Unit::None, Availability::HardwareNotDetected),
                };
            }
        }
        if let Some(rest) = key.strip_prefix("powercap/") {
            if let Some((name, field)) = rest.rsplit_once('/') {
                let domain = snapshot.power.domains.iter().find(|d| d.name == name);
                let Some(domain) = domain else {
                    return Sample::missing(Unit::None, Availability::HardwareNotDetected);
                };
                return match field {
                    "power" => Sample::from_f64(&domain.power, Unit::Watts),
                    "limit0" => Sample::from_f64(&domain.limit_0, Unit::Watts),
                    "limit1" => Sample::from_f64(&domain.limit_1, Unit::Watts),
                    "energy" => Sample::from_u64(&domain.energy, Unit::Joules),
                    _ => Sample::missing(Unit::None, Availability::Unsupported),
                };
            }
        }
        if let Some(rest) = key.strip_prefix("power/") {
            if let Some((name, field)) = rest.rsplit_once('/') {
                let supply = snapshot.power.supplies.iter().find(|s| s.name == name);
                let Some(supply) = supply else {
                    return Sample::missing(Unit::None, Availability::HardwareNotDetected);
                };
                return match field {
                    "capacity" => Sample::from_f64(&supply.capacity, Unit::Percent),
                    "power" => Sample::from_f64(&supply.power, Unit::Watts),
                    "voltage" => Sample::from_f64(&supply.voltage, Unit::Volts),
                    "current" => Sample::from_f64(&supply.current, Unit::Amperes),
                    "cycles" => Sample::from_u64(&supply.cycles, Unit::Count),
                    "health" => Sample::from_state(&supply.health),
                    "online" => Sample::missing(Unit::State, supply.online.availability),
                    _ => Sample::missing(Unit::None, Availability::Unsupported),
                };
            }
        }
        Sample::missing(Unit::None, Availability::Unsupported)
    }
}

/// Simple glob where `*` matches any run of characters (including separators).
fn glob_match(pattern: &str, value: &str) -> bool {
    let parts: Vec<&str> = pattern.split('*').collect();
    let mut rest = value;
    for (i, part) in parts.iter().enumerate() {
        if i == 0 {
            match rest.strip_prefix(part) {
                Some(r) => rest = r,
                None => return false,
            }
        } else if i == parts.len() - 1 {
            if !rest.ends_with(part) {
                return false;
            }
        } else {
            match rest.find(part) {
                Some(idx) => rest = &rest[idx + part.len()..],
                None => return false,
            }
        }
    }
    true
}

fn load_sample(snapshot: &Snapshot, index: usize) -> Sample {
    match snapshot
        .system
        .load_average
        .as_ref()
        .and_then(|l| l.get(index))
    {
        Some(v) => Sample::value(*v, Unit::Ratio),
        None => Sample::missing(Unit::Ratio, Availability::Unsupported),
    }
}

fn title(s: &str) -> String {
    s.split([' ', '_', '-'])
        .filter(|p| !p.is_empty())
        .map(|word| {
            let mut chars = word.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Every concrete metric id currently exposed by a snapshot (sorted, unique).
pub fn base_metric_ids(snapshot: &Snapshot) -> Vec<MetricId> {
    let mut ids: Vec<MetricId> = vec![
        MetricId::cpu_usage(),
        MetricId::cpu_frequency(),
        MetricId::cpu_temperature(),
        MetricId::cpu_power(),
        MetricId::new("cpu.power.package"),
        MetricId::new("cpu.power.core"),
        MetricId::new("cpu.power.uncore"),
        MetricId::new("cpu.power.dram"),
        MetricId::new("cpu.power.psys"),
        MetricId::new("cpu.pl1"),
        MetricId::new("cpu.pl2"),
        MetricId::new("cpu.voltage"),
        MetricId::new("cpu.load1"),
        MetricId::new("cpu.load5"),
        MetricId::new("cpu.load15"),
        MetricId::memory("used"),
        MetricId::memory("available"),
        MetricId::memory("free"),
        MetricId::memory("cached"),
        MetricId::memory("buffers"),
        MetricId::memory("swap.used"),
        MetricId::memory("used_pct"),
        MetricId::uptime(),
    ];
    for core in &snapshot.cpu.cores {
        ids.push(MetricId::cpu_core(core.id, "usage"));
        ids.push(MetricId::cpu_core(core.id, "freq"));
        ids.push(MetricId::cpu_core(core.id, "temp"));
    }
    for (i, _) in snapshot.gpus.iter().enumerate() {
        for field in [
            "util",
            "mem_util",
            "temp",
            "power",
            "power_limit",
            "vram.used",
            "vram.total",
            "vram.free",
            "clock.core",
            "clock.mem",
            "fan.rpm",
            "fan.pct",
        ] {
            ids.push(MetricId::gpu(i, field));
        }
    }
    for dev in &snapshot.storage {
        for field in [
            "read",
            "write",
            "read_iops",
            "write_iops",
            "util",
            "temp",
            "read_total",
            "write_total",
            "latency_read",
            "latency_write",
        ] {
            ids.push(MetricId::storage(&dev.name, field));
        }
    }
    for iface in &snapshot.network {
        for field in ["down", "up", "rx", "tx", "signal", "latency", "loss"] {
            ids.push(MetricId::network(&iface.name, field));
        }
    }
    for sensor in &snapshot.sensors {
        ids.push(MetricId::sensor(&sensor.id));
    }
    for supply in &snapshot.power.supplies {
        for field in [
            "capacity", "power", "voltage", "current", "cycles", "health", "online",
        ] {
            ids.push(MetricId::power_supply(&supply.name, field));
        }
    }
    for domain in &snapshot.power.domains {
        for field in ["power", "limit0", "limit1", "energy"] {
            ids.push(MetricId::power_domain(&domain.name, field));
        }
    }
    ids.sort();
    ids.dedup();
    ids
}

/// Enumerate every metric currently exposed by a snapshot, with labels and
/// units, grouped by category order when used together with
/// [`catalog_by_category`].
pub fn catalog(snapshot: &Snapshot) -> Vec<MetricDescriptor> {
    base_metric_ids(snapshot)
        .into_iter()
        .map(|id| {
            let sample = id.sample(snapshot);
            MetricDescriptor {
                label: id.label(),
                category: id.category(),
                unit: sample.unit,
                id,
            }
        })
        .collect()
}

/// Metrics grouped by category, preserving catalog order.
pub fn catalog_by_category(snapshot: &Snapshot) -> Vec<(MetricCategory, Vec<MetricDescriptor>)> {
    let mut out: Vec<(MetricCategory, Vec<MetricDescriptor>)> = Vec::new();
    for descriptor in catalog(snapshot) {
        match out.last_mut() {
            Some((cat, list)) if *cat == descriptor.category => list.push(descriptor),
            _ => out.push((descriptor.category, vec![descriptor])),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use amo_hardware::models::metric::Source;

    #[test]
    fn ids_are_stable_and_parseable() {
        assert_eq!(MetricId::cpu_core(3, "usage").key(), "cpu.core.3.usage");
        assert_eq!(MetricId::gpu(1, "temp").key(), "gpu.1.temp");
        assert_eq!(MetricId::network("eth0", "down").key(), "net/eth0/down");
        assert_eq!(
            MetricId::sensor("hwmon0/temp1").key(),
            "sensor/hwmon0/temp1/value"
        );
        assert_eq!(
            MetricId::sensor("hwmon0/temp1").category(),
            MetricCategory::Sensors
        );
        assert_eq!(MetricId::gpu(0, "util").category(), MetricCategory::Gpu);
    }

    #[test]
    fn labels_are_human_readable() {
        assert_eq!(MetricId::cpu_usage().label(), "CPU Usage");
        assert_eq!(MetricId::cpu_core(2, "temp").label(), "CPU Core 2 Temp");
        assert_eq!(MetricId::gpu(0, "vram.used").label(), "GPU 0 Vram Used");
        assert_eq!(MetricId::network("wlan0", "signal").label(), "wlan0 Signal");
        assert_eq!(
            MetricId::sensor("hwmon0/temp1").label(),
            "Sensor hwmon0/temp1"
        );
    }

    #[test]
    fn wildcards_resolve_against_available_metrics() {
        let mut snap = empty_snapshot();
        snap.network
            .push(crate::test_support::network("eth0", 10.0, 5.0));
        let wildcard = MetricId::network("*", "down");
        assert!(wildcard.is_wildcard());
        let resolved = wildcard.expand(&snap).unwrap();
        assert_eq!(resolved.key(), "net/eth0/down");
        assert_eq!(wildcard.sample(&snap).value, Some(10.0));
        let none = MetricId::storage("*", "util").sample(&snap);
        assert_eq!(none.value, None);
        assert_eq!(none.availability, Availability::HardwareNotDetected);
    }

    #[test]
    fn glob_matching() {
        assert!(glob_match("net/*/down", "net/eth0/down"));
        assert!(glob_match("net/*/down", "net/wlan0/down"));
        assert!(!glob_match("net/*/down", "net/eth0/up"));
        assert!(glob_match("cpu.core.*.usage", "cpu.core.3.usage"));
        assert!(!glob_match("cpu.core.*.usage", "cpu.cores.3.usage"));
    }

    #[test]
    fn missing_metrics_never_fabricate() {
        let sample = MetricId::gpu(9, "temp").sample(&empty_snapshot());
        assert_eq!(sample.value, None);
        assert_eq!(sample.availability, Availability::HardwareNotDetected);
        let sample = MetricId::network("eth9", "down").sample(&empty_snapshot());
        assert_eq!(sample.value, None);
    }

    fn empty_snapshot() -> Snapshot {
        use amo_hardware::models::*;
        Snapshot {
            captured_at: amo_hardware::util::time::Timestamp::from_unix_ms(0),
            system: system::SystemTelemetry {
                uptime: Metric::unsupported(Unit::Seconds, Source::derived("test")),
                idle: Metric::unsupported(Unit::Seconds, Source::derived("test")),
                load_average: None,
                processes: None,
                boot_time: None,
            },
            cpu: cpu::CpuTelemetry {
                usage: Metric::unsupported(Unit::Percent, Source::derived("test")),
                cores: Vec::new(),
                package_temperature: Metric::unsupported(Unit::Celsius, Source::derived("test")),
                package_power: Metric::unsupported(Unit::Watts, Source::derived("test")),
                pl1: Metric::unsupported(Unit::Watts, Source::derived("test")),
                pl2: Metric::unsupported(Unit::Watts, Source::derived("test")),
                rapl: cpu::RaplTelemetry::empty(),
                voltage: Metric::unsupported(Unit::Volts, Source::derived("test")),
                throttling: cpu::ThrottlingInfo {
                    thermal_events: Metric::unsupported(Unit::Count, Source::derived("test")),
                    power_events: Metric::unsupported(Unit::Count, Source::derived("test")),
                    core_events: Metric::unsupported(Unit::Count, Source::derived("test")),
                    turbo: Metric::unsupported(Unit::State, Source::derived("test")),
                    throttled: Metric::unsupported(Unit::State, Source::derived("test")),
                    scaling_driver: None,
                    governor: None,
                    energy_performance_preference: None,
                },
                context_switches: Metric::unsupported(Unit::Count, Source::derived("test")),
                processes_running: Metric::unsupported(Unit::Count, Source::derived("test")),
                processes_blocked: Metric::unsupported(Unit::Count, Source::derived("test")),
            },
            gpus: Vec::new(),
            memory: memory::MemoryTelemetry {
                total: Metric::unsupported(Unit::Bytes, Source::derived("test")),
                used: Metric::unsupported(Unit::Bytes, Source::derived("test")),
                available: Metric::unsupported(Unit::Bytes, Source::derived("test")),
                free: Metric::unsupported(Unit::Bytes, Source::derived("test")),
                buffers: Metric::unsupported(Unit::Bytes, Source::derived("test")),
                cached: Metric::unsupported(Unit::Bytes, Source::derived("test")),
                shared: Metric::unsupported(Unit::Bytes, Source::derived("test")),
                slab: Metric::unsupported(Unit::Bytes, Source::derived("test")),
                dirty: Metric::unsupported(Unit::Bytes, Source::derived("test")),
                swap_total: Metric::unsupported(Unit::Bytes, Source::derived("test")),
                swap_used: Metric::unsupported(Unit::Bytes, Source::derived("test")),
                swap_free: Metric::unsupported(Unit::Bytes, Source::derived("test")),
                committed: Metric::unsupported(Unit::Bytes, Source::derived("test")),
            },
            storage: Vec::new(),
            network: Vec::new(),
            sensors: Vec::new(),
            power: power::PowerTelemetry::default(),
            plugins: Vec::new(),
            errors: Vec::new(),
        }
    }
}

/// Format a sample for display, preserving unavailability information.
pub fn format_sample(sample: &Sample) -> String {
    match sample.value {
        Some(v) => format_value(v, sample.unit),
        None => format!("[{}]", sample.availability.as_str()),
    }
}

/// Format a numeric value with its unit.
pub fn format_value(value: f64, unit: Unit) -> String {
    match unit {
        Unit::Bytes => human_bytes(value.max(0.0) as u64),
        Unit::BytesPerSecond => format!("{}/s", human_bytes(value.max(0.0) as u64)),
        Unit::MegabitsPerSecond => format!("{value:.0} Mbit/s"),
        Unit::Percent => format!("{value:.1}%"),
        Unit::Celsius => format!("{value:.1} °C"),
        Unit::Megahertz => format!("{value:.0} MHz"),
        Unit::Hertz => format!("{value:.0} Hz"),
        Unit::Watts => format!("{value:.1} W"),
        Unit::Volts => format!("{value:.2} V"),
        Unit::Amperes => format!("{value:.2} A"),
        Unit::Rpm => format!("{value:.0} RPM"),
        Unit::Seconds => format!("{value:.0} s"),
        Unit::Milliseconds => format!("{value:.1} ms"),
        Unit::Joules => format!("{value:.1} J"),
        Unit::Microjoules => format!("{value:.0} µJ"),
        Unit::WattHours => format!("{value:.1} Wh"),
        Unit::AmpereHours => format!("{value:.2} Ah"),
        Unit::DecibelMilliwatt => format!("{value:.0} dBm"),
        Unit::None | Unit::Count | Unit::Ratio | Unit::State => format!("{value:.1}"),
    }
}

#[cfg(test)]
mod format_tests {
    use super::*;

    #[test]
    fn formats_units() {
        assert_eq!(format_value(1536.0, Unit::Bytes), "1.50 KiB");
        assert_eq!(format_value(42.5, Unit::Percent), "42.5%");
        assert_eq!(format_value(55.25, Unit::Celsius), "55.2 °C");
        assert_eq!(format_value(3200.0, Unit::Megahertz), "3200 MHz");
    }

    #[test]
    fn unavailable_samples_are_explicit() {
        let denied = Sample::missing(Unit::Celsius, Availability::PermissionDenied);
        assert_eq!(format_sample(&denied), "[permission_denied]");
        let value = Sample::value(12.0, Unit::Watts);
        assert_eq!(format_sample(&value), "12.0 W");
    }
}
