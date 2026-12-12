//! Alert rules and evaluation with cooldowns (no notification spam).

use crate::metric::MetricId;
use amo_hardware::models::metric::{Availability, Unit};
use amo_hardware::models::storage::MountUsage;
use amo_hardware::models::telemetry::Snapshot;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// Kind of alert.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AlertKind {
    /// High CPU usage.
    CpuUsage,
    /// High GPU usage.
    GpuUsage,
    /// High memory usage.
    MemoryUsage,
    /// High temperature.
    Temperature,
    /// Low free storage.
    StorageSpace,
    /// Low battery.
    BatteryLow,
    /// A sensor reported an error.
    SensorFailure,
}

impl AlertKind {
    /// All kinds.
    pub const ALL: &'static [AlertKind] = &[
        AlertKind::CpuUsage,
        AlertKind::GpuUsage,
        AlertKind::MemoryUsage,
        AlertKind::Temperature,
        AlertKind::StorageSpace,
        AlertKind::BatteryLow,
        AlertKind::SensorFailure,
    ];

    /// Human readable name.
    pub fn label(self) -> &'static str {
        match self {
            AlertKind::CpuUsage => "High CPU usage",
            AlertKind::GpuUsage => "High GPU usage",
            AlertKind::MemoryUsage => "High memory usage",
            AlertKind::Temperature => "High temperature",
            AlertKind::StorageSpace => "Low storage space",
            AlertKind::BatteryLow => "Low battery",
            AlertKind::SensorFailure => "Sensor failure",
        }
    }

    /// Default threshold.
    pub fn default_threshold(self) -> f64 {
        match self {
            AlertKind::CpuUsage => 90.0,
            AlertKind::GpuUsage => 95.0,
            AlertKind::MemoryUsage => 90.0,
            AlertKind::Temperature => 90.0,
            AlertKind::StorageSpace => 10.0,
            AlertKind::BatteryLow => 15.0,
            AlertKind::SensorFailure => 0.0,
        }
    }

    /// Unit of the measured value.
    pub fn unit(self) -> Unit {
        match self {
            AlertKind::CpuUsage
            | AlertKind::GpuUsage
            | AlertKind::MemoryUsage
            | AlertKind::StorageSpace
            | AlertKind::BatteryLow => Unit::Percent,
            AlertKind::Temperature => Unit::Celsius,
            AlertKind::SensorFailure => Unit::Count,
        }
    }

    /// Whether a value triggers the rule.
    fn fires(self, value: f64, threshold: f64) -> bool {
        match self {
            // Low-resource rules trigger below the threshold.
            AlertKind::StorageSpace | AlertKind::BatteryLow => value <= threshold,
            // A failure count triggers only when it is strictly positive.
            AlertKind::SensorFailure => value > threshold,
            _ => value >= threshold,
        }
    }
}

/// Urgency of an alert.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AlertUrgency {
    /// Informational.
    Low,
    /// Standard notification.
    Normal,
    /// High priority.
    High,
    /// Critical.
    Critical,
}

/// One configurable rule.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AlertRule {
    /// What to watch.
    pub kind: AlertKind,
    /// Rule enabled.
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// Threshold value.
    pub threshold: f64,
    /// Minimum seconds between two notifications of this rule.
    #[serde(default = "default_cooldown")]
    pub cooldown_secs: u64,
    /// Custom metric overriding the default source.
    #[serde(default)]
    pub metric: Option<MetricId>,
}

fn default_true() -> bool {
    true
}
fn default_cooldown() -> u64 {
    120
}

impl AlertRule {
    /// Rule with the default threshold and cooldown.
    pub fn new(kind: AlertKind) -> Self {
        AlertRule {
            kind,
            enabled: true,
            threshold: kind.default_threshold(),
            cooldown_secs: default_cooldown(),
            metric: None,
        }
    }

    /// Rule with an explicit threshold.
    pub fn with_threshold(kind: AlertKind, threshold: f64) -> Self {
        AlertRule {
            threshold,
            ..Self::new(kind)
        }
    }

    /// Clamp values into supported ranges.
    pub fn validate(&mut self) {
        if !self.threshold.is_finite() {
            self.threshold = self.kind.default_threshold();
        }
        self.threshold = self.threshold.clamp(0.0, 1000.0);
        self.cooldown_secs = self.cooldown_secs.min(86_400);
    }
}

/// Default rule set.
pub fn default_rules() -> Vec<AlertRule> {
    AlertKind::ALL.iter().map(|k| AlertRule::new(*k)).collect()
}

/// An alert that fired.
#[derive(Debug, Clone, PartialEq)]
pub struct AlertEvent {
    /// Rule kind.
    pub kind: AlertKind,
    /// Notification title.
    pub title: String,
    /// Notification body.
    pub body: String,
    /// Observed value.
    pub value: f64,
    /// Compared threshold.
    pub threshold: f64,
    /// Urgency.
    pub urgency: AlertUrgency,
}

/// Evaluates rules against snapshots with per-rule cooldowns.
pub struct AlertEngine {
    rules: Vec<AlertRule>,
    enabled: bool,
    last_fired: HashMap<usize, Instant>,
}

impl AlertEngine {
    /// Build from rules.
    pub fn new(rules: Vec<AlertRule>) -> Self {
        AlertEngine {
            rules,
            enabled: true,
            last_fired: HashMap::new(),
        }
    }

    /// Enable or disable all alerts.
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    /// Replace the rule set (cooldowns are reset).
    pub fn set_rules(&mut self, rules: Vec<AlertRule>) {
        self.rules = rules;
        self.last_fired.clear();
    }

    /// Current rules.
    pub fn rules(&self) -> &[AlertRule] {
        &self.rules
    }

    /// Mutable rules.
    pub fn rules_mut(&mut self) -> &mut [AlertRule] {
        &mut self.rules
    }

    /// Evaluate all rules. `now` is injected for testability.
    pub fn evaluate(
        &mut self,
        snapshot: &Snapshot,
        mounts: &[MountUsage],
        now: Instant,
    ) -> Vec<AlertEvent> {
        if !self.enabled {
            return Vec::new();
        }
        let mut events = Vec::new();
        for (index, rule) in self.rules.iter().enumerate() {
            if !rule.enabled {
                continue;
            }
            let Some(value) = rule_value(rule, snapshot, mounts) else {
                continue;
            };
            if !rule.kind.fires(value, rule.threshold) {
                continue;
            }
            let cooldown = Duration::from_secs(rule.cooldown_secs);
            if let Some(last) = self.last_fired.get(&index) {
                if now.saturating_duration_since(*last) < cooldown {
                    continue;
                }
            }
            self.last_fired.insert(index, now);
            events.push(AlertEvent {
                kind: rule.kind,
                title: rule.kind.label().to_string(),
                body: body_for(rule, value),
                value,
                threshold: rule.threshold,
                urgency: urgency_for(rule.kind),
            });
        }
        events
    }
}

fn urgency_for(kind: AlertKind) -> AlertUrgency {
    match kind {
        AlertKind::StorageSpace | AlertKind::BatteryLow | AlertKind::SensorFailure => {
            AlertUrgency::High
        }
        AlertKind::Temperature => AlertUrgency::Normal,
        AlertKind::CpuUsage | AlertKind::GpuUsage | AlertKind::MemoryUsage => AlertUrgency::Low,
    }
}

fn body_for(rule: &AlertRule, value: f64) -> String {
    let unit = rule.kind.unit().as_str();
    match rule.kind {
        AlertKind::StorageSpace => {
            format!(
                "Only {value:.1}{unit} free (threshold {:.1}{unit})",
                rule.threshold
            )
        }
        AlertKind::BatteryLow => {
            format!(
                "Battery at {value:.1}{unit} (threshold {:.1}{unit})",
                rule.threshold
            )
        }
        AlertKind::SensorFailure => {
            format!("{value:.0} sensor(s) reported an error")
        }
        AlertKind::Temperature => {
            format!(
                "Temperature reached {value:.1} {unit} (threshold {:.1})",
                rule.threshold
            )
        }
        _ => format!("{value:.1}{unit} (threshold {:.1}{unit})", rule.threshold),
    }
}

fn rule_value(rule: &AlertRule, snapshot: &Snapshot, mounts: &[MountUsage]) -> Option<f64> {
    if let Some(metric) = &rule.metric {
        return metric.sample(snapshot).value;
    }
    match rule.kind {
        AlertKind::CpuUsage => snapshot.cpu.usage.value,
        AlertKind::GpuUsage => snapshot
            .gpus
            .iter()
            .filter_map(|g| g.utilization.value)
            .reduce(f64::max),
        AlertKind::MemoryUsage => match (snapshot.memory.used.value, snapshot.memory.total.value) {
            (Some(used), Some(total)) if total > 0 => Some(used as f64 / total as f64 * 100.0),
            _ => None,
        },
        AlertKind::Temperature => {
            let mut values: Vec<f64> = Vec::new();
            values.extend(snapshot.cpu.package_temperature.value);
            values.extend(snapshot.gpus.iter().filter_map(|g| g.temperature.value));
            values.extend(
                snapshot
                    .sensors
                    .iter()
                    .filter(|s| s.kind == amo_hardware::models::sensors::SensorKind::Temperature)
                    .filter_map(|s| s.value.value),
            );
            values.into_iter().reduce(f64::max)
        }
        AlertKind::StorageSpace => mounts
            .iter()
            .filter_map(|m| match (m.total.value, m.available.value) {
                (Some(total), Some(available)) if total > 0 => {
                    Some(available as f64 / total as f64 * 100.0)
                }
                _ => None,
            })
            .reduce(f64::min),
        AlertKind::BatteryLow => snapshot
            .power
            .supplies
            .iter()
            .filter_map(|s| s.capacity.value)
            .reduce(f64::min),
        AlertKind::SensorFailure => {
            let count = snapshot
                .sensors
                .iter()
                .filter(|s| s.value.availability == Availability::Error)
                .count();
            Some(count as f64)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{mount, SnapshotBuilder};

    #[test]
    fn fires_once_then_respects_cooldown() {
        let mut engine =
            AlertEngine::new(vec![AlertRule::with_threshold(AlertKind::CpuUsage, 80.0)]);
        let snap = SnapshotBuilder::new().cpu_usage(95.0).build();
        let t0 = Instant::now();
        assert_eq!(engine.evaluate(&snap, &[], t0).len(), 1);
        // Same instant: no spam.
        assert_eq!(engine.evaluate(&snap, &[], t0).len(), 0);
        // After the cooldown it may fire again.
        let later = t0 + Duration::from_secs(121);
        assert_eq!(engine.evaluate(&snap, &[], later).len(), 1);
    }

    #[test]
    fn below_threshold_does_not_fire() {
        let mut engine =
            AlertEngine::new(vec![AlertRule::with_threshold(AlertKind::CpuUsage, 90.0)]);
        let snap = SnapshotBuilder::new().cpu_usage(50.0).build();
        assert!(engine.evaluate(&snap, &[], Instant::now()).is_empty());
    }

    #[test]
    fn disabled_rules_do_not_fire() {
        let mut rule = AlertRule::with_threshold(AlertKind::CpuUsage, 10.0);
        rule.enabled = false;
        let mut engine = AlertEngine::new(vec![rule]);
        let snap = SnapshotBuilder::new().cpu_usage(95.0).build();
        assert!(engine.evaluate(&snap, &[], Instant::now()).is_empty());
    }

    #[test]
    fn storage_and_battery_are_low_thresholds() {
        let mut engine = AlertEngine::new(vec![
            AlertRule::with_threshold(AlertKind::StorageSpace, 10.0),
            AlertRule::with_threshold(AlertKind::BatteryLow, 15.0),
        ]);
        let snap = SnapshotBuilder::new().battery(8.0).build();
        let mounts = vec![mount("/", 1000, 50)]; // 5% free
        let events = engine.evaluate(&snap, &mounts, Instant::now());
        assert_eq!(events.len(), 2);
        assert!(events.iter().any(|e| e.kind == AlertKind::StorageSpace));
        assert!(events.iter().any(|e| e.kind == AlertKind::BatteryLow));
    }

    #[test]
    fn temperature_uses_the_hottest_source() {
        let mut engine = AlertEngine::new(vec![AlertRule::with_threshold(
            AlertKind::Temperature,
            85.0,
        )]);
        let snap = SnapshotBuilder::new()
            .cpu_temp(70.0)
            .gpu(10.0, 92.0)
            .sensor_temp(60.0)
            .build();
        let events = engine.evaluate(&snap, &[], Instant::now());
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].value, 92.0);
    }

    #[test]
    fn sensor_failure_counts_errors_only() {
        let mut engine = AlertEngine::new(vec![AlertRule::with_threshold(
            AlertKind::SensorFailure,
            0.0,
        )]);
        let healthy = SnapshotBuilder::new().sensor_temp(40.0).build();
        assert!(engine.evaluate(&healthy, &[], Instant::now()).is_empty());
        let broken = SnapshotBuilder::new().sensor_error().build();
        assert_eq!(engine.evaluate(&broken, &[], Instant::now()).len(), 1);
    }

    #[test]
    fn missing_metrics_do_not_alert() {
        let mut engine =
            AlertEngine::new(vec![AlertRule::with_threshold(AlertKind::GpuUsage, 1.0)]);
        let snap = SnapshotBuilder::new().build(); // no GPU at all
        assert!(engine.evaluate(&snap, &[], Instant::now()).is_empty());
    }

    #[test]
    fn custom_metric_override() {
        let mut rule = AlertRule::with_threshold(AlertKind::MemoryUsage, 50.0);
        rule.metric = Some(MetricId::memory("used_pct"));
        let mut engine = AlertEngine::new(vec![rule]);
        let snap = SnapshotBuilder::new().memory(900, 1000).build();
        assert_eq!(engine.evaluate(&snap, &[], Instant::now()).len(), 1);
    }

    #[test]
    fn master_switch_disables_everything() {
        let mut engine =
            AlertEngine::new(vec![AlertRule::with_threshold(AlertKind::CpuUsage, 10.0)]);
        engine.set_enabled(false);
        let snap = SnapshotBuilder::new().cpu_usage(99.0).build();
        assert!(engine.evaluate(&snap, &[], Instant::now()).is_empty());
    }
}
