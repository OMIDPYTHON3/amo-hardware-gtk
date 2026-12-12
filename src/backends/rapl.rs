//! RAPL (Running Average Power Limit) energy counters through powercap.
//!
//! The kernel exposes one directory per domain under `/sys/class/powercap`:
//!
//! ```text
//! /sys/class/powercap/intel-rapl:0        name = package-0, energy_uj, max_energy_range_uj
//! /sys/class/powercap/intel-rapl:0:0      name = core
//! /sys/class/powercap/intel-rapl:0:1      name = uncore
//! /sys/class/powercap/intel-rapl:0:2      name = dram
//! ```
//!
//! `energy_uj` is a monotonically increasing microjoule counter that wraps at
//! `max_energy_range_uj`. Power is the average over the sampling interval:
//!
//! ```text
//! watts = delta_microjoules / elapsed_microseconds
//! ```
//!
//! Domains overlap (core/uncore/dram are parts of package), so readings are
//! never summed. Everything here is read-only.

use crate::fs::ReadOnlyRoot;
use crate::models::metric::{MeasurementType, Metric, Source, Unit};
use crate::util::parsers::parse_u64;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Instant;

/// Classified RAPL domain.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum RaplDomainKind {
    /// Whole package (`package-N`).
    Package(u32),
    /// CPU cores.
    Core,
    /// Uncore (integrated GPU, ring, ...).
    Uncore,
    /// DRAM.
    Dram,
    /// Platform (psys).
    Psys,
    /// Anything else.
    Other,
}

impl RaplDomainKind {
    /// Classify a domain by its `name` attribute.
    pub fn from_name(name: &str) -> Self {
        if let Some(rest) = name.strip_prefix("package-") {
            return RaplDomainKind::Package(rest.parse().unwrap_or(0));
        }
        match name {
            "core" => RaplDomainKind::Core,
            "uncore" => RaplDomainKind::Uncore,
            "dram" => RaplDomainKind::Dram,
            "psys" => RaplDomainKind::Psys,
            _ => RaplDomainKind::Other,
        }
    }

    /// Short category name used in the public API.
    pub fn category(&self) -> &'static str {
        match self {
            RaplDomainKind::Package(_) => "package",
            RaplDomainKind::Core => "core",
            RaplDomainKind::Uncore => "uncore",
            RaplDomainKind::Dram => "dram",
            RaplDomainKind::Psys => "psys",
            RaplDomainKind::Other => "other",
        }
    }

    /// Sort rank so packages come first.
    fn rank(&self) -> u8 {
        match self {
            RaplDomainKind::Package(_) => 0,
            RaplDomainKind::Core => 1,
            RaplDomainKind::Uncore => 2,
            RaplDomainKind::Dram => 3,
            RaplDomainKind::Psys => 4,
            RaplDomainKind::Other => 5,
        }
    }
}

/// One discovered RAPL domain.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RaplDomain {
    /// sysfs directory name (`intel-rapl:0:0`).
    pub id: String,
    /// Kernel domain name (`package-0`, `core`, ...).
    pub name: String,
    /// Classification.
    pub kind: RaplDomainKind,
    /// sysfs directory.
    pub path: PathBuf,
    /// Maximum counter value before rollover.
    pub max_energy_range_uj: Option<u64>,
}

/// Previous counter value for one domain.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RaplCounter {
    /// Microjoule counter.
    pub energy_uj: u64,
    /// Rollover limit known at sample time (0 = unknown).
    pub max_energy_range_uj: u64,
    /// Sample instant.
    pub at: Instant,
}

/// One sampled domain.
#[derive(Debug, Clone, PartialEq)]
pub struct RaplReading {
    /// Domain id.
    pub id: String,
    /// Domain name.
    pub name: String,
    /// Classification.
    pub kind: RaplDomainKind,
    /// sysfs directory.
    pub path: PathBuf,
    /// Raw energy counter (microjoules).
    pub energy: Metric<u64>,
    /// Average power over the interval (watts).
    pub power: Metric<f64>,
    /// Sampling interval in microseconds, when a previous sample existed.
    pub interval_us: Option<u64>,
}

/// Discover every RAPL domain exposed by powercap.
///
/// `intel-rapl-mmio` duplicates are dropped when the MSR-backed domains exist,
/// because they describe the same physical counters.
pub fn discover(fs: &ReadOnlyRoot) -> Vec<RaplDomain> {
    let mut domains: Vec<RaplDomain> = fs
        .read_dir_opt(&fs.sys_path("class/powercap"))
        .into_iter()
        .filter_map(|dir| {
            let id = dir.file_name()?.to_str()?.to_string();
            let name = fs.read_trimmed(&dir.join("name"))?;
            let kind = RaplDomainKind::from_name(&name);
            Some(RaplDomain {
                max_energy_range_uj: fs.read_u64(&dir.join("max_energy_range_uj")),
                id,
                name,
                kind,
                path: dir,
            })
        })
        .collect();
    // Prefer the MSR interface over the MMIO mirror.
    if domains.iter().any(|d| !d.id.contains("-mmio")) {
        domains.retain(|d| !d.id.contains("-mmio"));
    }
    domains.sort_by(|a, b| (a.kind.rank(), &a.name, &a.id).cmp(&(b.kind.rank(), &b.name, &b.id)));
    domains
}

/// Compute average power in watts from two counter values.
///
/// `delta_microjoules / elapsed_microseconds` is exactly watts
/// (1 W = 1 J/s = 1 µJ/µs). Returns `None` for a zero interval or an
/// impossible rollover (counter decreased with no known range).
pub fn power_watts(
    previous_uj: u64,
    current_uj: u64,
    max_energy_range_uj: u64,
    elapsed_us: u64,
) -> Option<f64> {
    if elapsed_us == 0 {
        return None;
    }
    let delta = if current_uj >= previous_uj {
        current_uj - previous_uj
    } else {
        if max_energy_range_uj == 0 {
            return None;
        }
        max_energy_range_uj
            .saturating_sub(previous_uj)
            .saturating_add(current_uj)
    };
    Some(delta as f64 / elapsed_us as f64)
}

/// Sample all domains, updating the previous-counter map.
///
/// Domains that cannot be read still appear in the result with an explicit
/// availability (`permission_denied`, `unsupported`, `error`), never with a
/// fabricated value.
pub fn sample(
    fs: &ReadOnlyRoot,
    domains: &[RaplDomain],
    counters: &mut HashMap<String, RaplCounter>,
    now: Instant,
) -> Vec<RaplReading> {
    domains
        .iter()
        .map(|domain| {
            let energy_path = domain.path.join("energy_uj");
            let energy_source = Source::sysfs(energy_path.display().to_string());
            let energy: Metric<u64> = match fs.read_string(&energy_path) {
                Ok(text) => match parse_u64(&text) {
                    Some(value) => Metric::supported(value, Unit::Microjoules, energy_source)
                        .with_measurement(MeasurementType::Counter),
                    None => Metric::error(
                        "unparsable energy counter",
                        Unit::Microjoules,
                        energy_source,
                    ),
                },
                Err(e) => Metric::from_io_error(&e, Unit::Microjoules, energy_source)
                    .with_measurement(MeasurementType::Counter),
            };
            let max = domain
                .max_energy_range_uj
                .or_else(|| fs.read_u64(&domain.path.join("max_energy_range_uj")))
                .unwrap_or(0);
            let mut interval_us = None;
            let power = match energy.value {
                Some(value) => {
                    let previous = counters.get(&domain.id).copied();
                    counters.insert(
                        domain.id.clone(),
                        RaplCounter {
                            energy_uj: value,
                            max_energy_range_uj: max,
                            at: now,
                        },
                    );
                    match previous {
                        Some(previous) => {
                            let elapsed =
                                now.saturating_duration_since(previous.at)
                                    .as_micros()
                                    .min(u64::MAX as u128) as u64;
                            interval_us = Some(elapsed);
                            let range = if max > 0 {
                                max
                            } else {
                                previous.max_energy_range_uj
                            };
                            match power_watts(previous.energy_uj, value, range, elapsed) {
                                Some(watts) => Metric::supported(
                                    watts,
                                    Unit::Watts,
                                    Source::derived(format!("RAPL energy delta over {elapsed} us")),
                                )
                                .with_measurement(MeasurementType::Average),
                                None => Metric::unavailable(
                                    Unit::Watts,
                                    Source::derived("RAPL energy delta"),
                                )
                                .with_measurement(MeasurementType::Average),
                            }
                        }
                        None => {
                            Metric::unavailable(Unit::Watts, Source::derived("RAPL energy delta"))
                                .with_measurement(MeasurementType::Average)
                        }
                    }
                }
                None => {
                    // Keep the reason of the failed energy read
                    // (permission_denied, error, unsupported, ...).
                    let mut power =
                        Metric::unavailable(Unit::Watts, Source::derived("RAPL energy delta"))
                            .with_measurement(MeasurementType::Average);
                    power.availability = energy.availability;
                    power.permission = energy.permission;
                    power.error = energy.error.clone();
                    power
                }
            };
            RaplReading {
                id: domain.id.clone(),
                name: domain.name.clone(),
                kind: domain.kind.clone(),
                path: domain.path.clone(),
                energy,
                power,
                interval_us,
            }
        })
        .collect()
}

/// First reading of a given kind (packages are matched by index).
pub fn find<'a>(readings: &'a [RaplReading], kind: &RaplDomainKind) -> Option<&'a RaplReading> {
    readings.iter().find(|r| &r.kind == kind)
}

/// Primary package reading: `package-0`, or the first package.
pub fn package(readings: &[RaplReading]) -> Option<&RaplReading> {
    readings
        .iter()
        .find(|r| r.kind == RaplDomainKind::Package(0))
        .or_else(|| {
            readings
                .iter()
                .find(|r| matches!(r.kind, RaplDomainKind::Package(_)))
        })
}

/// Path of a package domain (for power limits).
pub fn package_path(fs: &ReadOnlyRoot, package: u32) -> Option<PathBuf> {
    discover(fs)
        .into_iter()
        .find(|d| d.kind == RaplDomainKind::Package(package))
        .map(|d| d.path)
}

/// True when the path belongs to a RAPL domain.
pub fn is_rapl_domain(path: &Path) -> bool {
    path.join("energy_uj").exists()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::access::AccessPolicy;
    use crate::fs::FsRoots;

    #[test]
    fn classifies_domain_names() {
        assert_eq!(
            RaplDomainKind::from_name("package-0"),
            RaplDomainKind::Package(0)
        );
        assert_eq!(
            RaplDomainKind::from_name("package-1"),
            RaplDomainKind::Package(1)
        );
        assert_eq!(RaplDomainKind::from_name("core"), RaplDomainKind::Core);
        assert_eq!(RaplDomainKind::from_name("uncore"), RaplDomainKind::Uncore);
        assert_eq!(RaplDomainKind::from_name("dram"), RaplDomainKind::Dram);
        assert_eq!(RaplDomainKind::from_name("psys"), RaplDomainKind::Psys);
        assert_eq!(RaplDomainKind::from_name("weird"), RaplDomainKind::Other);
        assert_eq!(RaplDomainKind::Package(0).category(), "package");
    }

    #[test]
    fn computes_average_power() {
        // 1 J over 1 s = 1 W.
        assert_eq!(
            power_watts(1_000_000, 2_000_000, 100_000_000, 1_000_000),
            Some(1.0)
        );
        // 2.46 W over a 2 s window.
        let delta = 4_920_000u64;
        assert!(
            (power_watts(10_000_000, 10_000_000 + delta, 100_000_000, 2_000_000).unwrap() - 2.46)
                .abs()
                < 1e-9
        );
        // No change is a real zero, not an error.
        assert_eq!(power_watts(5, 5, 100, 1000), Some(0.0));
    }

    #[test]
    fn handles_rollover() {
        // Counter wrapped: (1000 - 900) + 100 = 200 uj over 100 ms = 0.002 W.
        assert_eq!(power_watts(900, 100, 1000, 100_000), Some(0.002));
        // Decrease without a known range cannot be resolved.
        assert_eq!(power_watts(900, 100, 0, 100_000), None);
    }

    #[test]
    fn rejects_invalid_samples() {
        assert_eq!(power_watts(1, 2, 100, 0), None);
    }

    fn mock_tree() -> (tempfile::TempDir, ReadOnlyRoot) {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path();
        let write = |rel: &str, content: &str| {
            let path = base.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, content).unwrap();
        };
        write("sys/class/powercap/intel-rapl:0/name", "package-0\n");
        write("sys/class/powercap/intel-rapl:0/energy_uj", "1000000\n");
        write(
            "sys/class/powercap/intel-rapl:0/max_energy_range_uj",
            "262143328850\n",
        );
        write("sys/class/powercap/intel-rapl:0:0/name", "core\n");
        write("sys/class/powercap/intel-rapl:0:0/energy_uj", "300000\n");
        write(
            "sys/class/powercap/intel-rapl:0:0/max_energy_range_uj",
            "262143328850\n",
        );
        write("sys/class/powercap/intel-rapl:0:1/name", "uncore\n");
        write("sys/class/powercap/intel-rapl:0:1/energy_uj", "100000\n");
        write("sys/class/powercap/intel-rapl:0:2/name", "dram\n");
        write("sys/class/powercap/intel-rapl:0:2/energy_uj", "200000\n");
        // An MMIO mirror that must be ignored because MSR domains exist.
        write("sys/class/powercap/intel-rapl-mmio:0/name", "package-0\n");
        write("sys/class/powercap/intel-rapl-mmio:0/energy_uj", "999\n");
        let fs = ReadOnlyRoot::with_roots(FsRoots::under(base), AccessPolicy::elevated_read_only());
        (dir, fs)
    }

    #[test]
    fn discovers_domains_dynamically() {
        let (_dir, fs) = mock_tree();
        let domains = discover(&fs);
        let names: Vec<&str> = domains.iter().map(|d| d.name.as_str()).collect();
        assert_eq!(names, vec!["package-0", "core", "uncore", "dram"]);
        assert_eq!(domains[0].kind, RaplDomainKind::Package(0));
        assert_eq!(domains[0].max_energy_range_uj, Some(262143328850));
        assert!(package_path(&fs, 0).is_some());
    }

    #[test]
    fn samples_with_previous_counter() {
        let (_dir, fs) = mock_tree();
        let domains = discover(&fs);
        let mut counters = HashMap::new();
        let now = Instant::now();
        let first = sample(&fs, &domains, &mut counters, now);
        assert_eq!(first.len(), 4);
        assert!(first
            .iter()
            .all(|r| r.power.availability == crate::models::metric::Availability::Unavailable));
        assert_eq!(first[0].energy.value, Some(1_000_000));

        // 1 J package, 0.5 J core over the next interval.
        std::fs::write(
            fs.sys_path("class/powercap/intel-rapl:0/energy_uj"),
            "2000000\n",
        )
        .unwrap();
        std::fs::write(
            fs.sys_path("class/powercap/intel-rapl:0:0/energy_uj"),
            "800000\n",
        )
        .unwrap();
        let later = now + std::time::Duration::from_millis(1000);
        let second = sample(&fs, &domains, &mut counters, later);
        let package = package(&second).unwrap();
        assert_eq!(package.power.value, Some(1.0));
        assert_eq!(package.interval_us, Some(1_000_000));
        assert_eq!(package.power.measurement, MeasurementType::Average);
        let core = find(&second, &RaplDomainKind::Core).unwrap();
        assert_eq!(core.power.value, Some(0.5));
    }

    #[test]
    fn missing_energy_file_is_reported() {
        let (_dir, fs) = mock_tree();
        let domains = discover(&fs);
        let counters = &mut HashMap::new();
        let reading = &sample(&fs, &domains, counters, Instant::now())[0];
        assert!(reading.energy.value.is_some());
        // Remove a domain's energy file: the next sample reports unsupported.
        std::fs::remove_file(fs.sys_path("class/powercap/intel-rapl:0/energy_uj")).unwrap();
        let reading = &sample(
            &fs,
            &domains,
            counters,
            Instant::now() + std::time::Duration::from_secs(1),
        )[0];
        assert_eq!(
            reading.energy.availability,
            crate::models::metric::Availability::Unsupported
        );
        assert_eq!(
            reading.power.availability,
            crate::models::metric::Availability::Unsupported
        );
    }
}
