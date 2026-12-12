//! Profiles: named sets of dashboards, with built-in presets and TOML
//! import/export.

use crate::dashboard::Dashboard;
use crate::error::{GuiError, Result};
use crate::metric::MetricId;
use crate::widget::{VisualizationKind, WidgetConfig, WidgetLayout};
use serde::{Deserialize, Serialize};

/// One saved profile.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    /// Unique name.
    pub name: String,
    /// Description shown in the UI.
    #[serde(default)]
    pub description: String,
    /// Dashboards belonging to the profile.
    pub dashboards: Vec<Dashboard>,
    /// Active dashboard index.
    #[serde(default)]
    pub active_dashboard: usize,
}

impl Profile {
    /// Create a profile with one empty dashboard.
    pub fn new(name: impl Into<String>) -> Self {
        let name = name.into();
        let mut dashboard = Dashboard::new("Main");
        dashboard.id = format!("{}-main", crate::dashboard::slug(&name));
        Profile {
            name,
            description: String::new(),
            dashboards: vec![dashboard],
            active_dashboard: 0,
        }
    }

    /// Active dashboard.
    pub fn dashboard(&self) -> Option<&Dashboard> {
        self.dashboards.get(self.active_dashboard)
    }

    /// Mutable active dashboard.
    pub fn dashboard_mut(&mut self) -> Option<&mut Dashboard> {
        self.dashboards.get_mut(self.active_dashboard)
    }

    /// Add a dashboard and make it active.
    pub fn add_dashboard(&mut self, name: impl Into<String>) {
        let mut dashboard = Dashboard::new(name);
        dashboard.id = format!(
            "{}-{}",
            crate::dashboard::slug(&self.name),
            self.dashboards.len()
        );
        self.dashboards.push(dashboard);
        self.active_dashboard = self.dashboards.len() - 1;
    }

    /// Remove a dashboard (never removes the last one).
    pub fn remove_dashboard(&mut self, index: usize) -> Result<()> {
        if self.dashboards.len() <= 1 {
            return Err(GuiError::Invalid(
                "a profile needs at least one dashboard".into(),
            ));
        }
        if index >= self.dashboards.len() {
            return Err(GuiError::NotFound(format!("dashboard {index}")));
        }
        self.dashboards.remove(index);
        self.active_dashboard = self.active_dashboard.min(self.dashboards.len() - 1);
        Ok(())
    }

    /// Validate all dashboards.
    pub fn validate(&mut self) {
        if self.dashboards.is_empty() {
            self.dashboards.push(Dashboard::new("Main"));
        }
        if self.active_dashboard >= self.dashboards.len() {
            self.active_dashboard = 0;
        }
        for d in &mut self.dashboards {
            d.validate();
        }
    }

    /// Serialize the profile to TOML.
    pub fn to_toml(&self) -> Result<String> {
        Ok(toml::to_string_pretty(self)?)
    }

    /// Parse a profile from TOML.
    pub fn from_toml(text: &str) -> Result<Profile> {
        let mut profile: Profile = toml::from_str(text)?;
        profile.validate();
        Ok(profile)
    }
}

/// All profiles plus the active one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProfileManager {
    /// Saved profiles.
    pub profiles: Vec<Profile>,
    /// Active profile name.
    pub active: String,
}

impl ProfileManager {
    /// Manager pre-populated with the built-in profiles.
    pub fn with_builtins() -> Self {
        ProfileManager {
            profiles: builtin_profiles(),
            active: "System Overview".into(),
        }
    }

    /// Names of all profiles.
    pub fn names(&self) -> Vec<String> {
        self.profiles.iter().map(|p| p.name.clone()).collect()
    }

    /// Profile by name.
    pub fn get(&self, name: &str) -> Option<&Profile> {
        self.profiles.iter().find(|p| p.name == name)
    }

    /// Mutable profile by name.
    pub fn get_mut(&mut self, name: &str) -> Option<&mut Profile> {
        self.profiles.iter_mut().find(|p| p.name == name)
    }

    /// Active profile.
    pub fn active(&self) -> Option<&Profile> {
        self.get(&self.active)
    }

    /// Mutable active profile.
    pub fn active_mut(&mut self) -> Option<&mut Profile> {
        let name = self.active.clone();
        self.get_mut(&name)
    }

    /// Activate a profile.
    pub fn set_active(&mut self, name: &str) -> Result<()> {
        if self.get(name).is_some() {
            self.active = name.to_string();
            Ok(())
        } else {
            Err(GuiError::NotFound(format!("profile {name}")))
        }
    }

    /// Create a new empty profile.
    pub fn create(&mut self, name: &str) -> Result<()> {
        let name = name.trim();
        if name.is_empty() {
            return Err(GuiError::Invalid("profile name must not be empty".into()));
        }
        if self.get(name).is_some() {
            return Err(GuiError::Invalid(format!("profile {name} already exists")));
        }
        self.profiles.push(Profile::new(name));
        Ok(())
    }

    /// Rename a profile.
    pub fn rename(&mut self, old: &str, new: &str) -> Result<()> {
        let new = new.trim();
        if new.is_empty() {
            return Err(GuiError::Invalid("profile name must not be empty".into()));
        }
        if old != new && self.get(new).is_some() {
            return Err(GuiError::Invalid(format!("profile {new} already exists")));
        }
        let profile = self
            .get_mut(old)
            .ok_or_else(|| GuiError::NotFound(format!("profile {old}")))?;
        profile.name = new.to_string();
        if self.active == old {
            self.active = new.to_string();
        }
        Ok(())
    }

    /// Duplicate a profile and return the new name.
    pub fn duplicate(&mut self, name: &str) -> Result<String> {
        let original = self
            .get(name)
            .ok_or_else(|| GuiError::NotFound(format!("profile {name}")))?
            .clone();
        let mut new_name = format!("{name} Copy");
        let mut n = 2;
        while self.get(&new_name).is_some() {
            new_name = format!("{name} Copy {n}");
            n += 1;
        }
        let mut copy = original;
        copy.name = new_name.clone();
        for d in &mut copy.dashboards {
            d.id = format!("{}-{}", crate::dashboard::slug(&new_name), d.id);
        }
        self.profiles.push(copy);
        Ok(new_name)
    }

    /// Delete a profile (never the last one).
    pub fn delete(&mut self, name: &str) -> Result<()> {
        if self.profiles.len() <= 1 {
            return Err(GuiError::Invalid("cannot delete the last profile".into()));
        }
        let index = self
            .profiles
            .iter()
            .position(|p| p.name == name)
            .ok_or_else(|| GuiError::NotFound(format!("profile {name}")))?;
        self.profiles.remove(index);
        if self.active == name {
            self.active = self.profiles[0].name.clone();
        }
        Ok(())
    }

    /// Export a profile as TOML.
    pub fn export(&self, name: &str) -> Result<String> {
        self.get(name)
            .ok_or_else(|| GuiError::NotFound(format!("profile {name}")))?
            .to_toml()
    }

    /// Import a profile from TOML (renaming on conflict) and return its name.
    pub fn import(&mut self, text: &str) -> Result<String> {
        let mut profile = Profile::from_toml(text)?;
        let original = profile.name.clone();
        let mut name = original.clone();
        let mut n = 2;
        while self.get(&name).is_some() {
            name = format!("{original} {n}");
            n += 1;
        }
        profile.name = name.clone();
        self.profiles.push(profile);
        Ok(name)
    }

    /// Validate every profile.
    pub fn validate(&mut self) {
        for p in &mut self.profiles {
            p.validate();
        }
        if self.get(&self.active).is_none() {
            if let Some(first) = self.profiles.first() {
                self.active = first.name.clone();
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn put(
    dash: &mut Dashboard,
    metric: MetricId,
    viz: VisualizationKind,
    title: &str,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) {
    let id = dash.allocate_id();
    let mut widget = WidgetConfig::new(id, metric)
        .with_visualization(viz)
        .with_title(title)
        .with_layout(WidgetLayout::new(x, y, w, h));
    widget.validate();
    dash.add_widget_config(widget);
}

fn profile(name: &str, description: &str, dashboard: Dashboard) -> Profile {
    Profile {
        name: name.into(),
        description: description.into(),
        dashboards: vec![dashboard],
        active_dashboard: 0,
    }
}

/// The built-in profiles.
pub fn builtin_profiles() -> Vec<Profile> {
    let mut out = Vec::new();

    // Minimal
    let mut d = Dashboard::new("Minimal");
    d.canvas_width = 360;
    d.canvas_height = 200;
    put(
        &mut d,
        MetricId::cpu_usage(),
        VisualizationKind::Numeric,
        "CPU",
        0,
        0,
        170,
        96,
    );
    put(
        &mut d,
        MetricId::cpu_temperature(),
        VisualizationKind::RadialGauge,
        "Temp",
        178,
        0,
        170,
        96,
    );
    put(
        &mut d,
        MetricId::memory("used_pct"),
        VisualizationKind::Percentage,
        "RAM",
        0,
        104,
        348,
        96,
    );
    out.push(profile("Minimal", "Three compact widgets.", d));

    // Full hardware monitor
    let mut d = Dashboard::new("Overview");
    d.canvas_width = 1200;
    d.canvas_height = 700;
    put(
        &mut d,
        MetricId::cpu_usage(),
        VisualizationKind::Line,
        "CPU Usage",
        0,
        0,
        380,
        200,
    );
    put(
        &mut d,
        MetricId::cpu_temperature(),
        VisualizationKind::RadialGauge,
        "CPU Temp",
        388,
        0,
        260,
        200,
    );
    put(
        &mut d,
        MetricId::cpu_power(),
        VisualizationKind::Bar,
        "CPU Power",
        656,
        0,
        260,
        200,
    );
    put(
        &mut d,
        MetricId::gpu(0, "util"),
        VisualizationKind::Line,
        "GPU Usage",
        924,
        0,
        276,
        200,
    );
    put(
        &mut d,
        MetricId::gpu(0, "temp"),
        VisualizationKind::RadialGauge,
        "GPU Temp",
        0,
        208,
        260,
        200,
    );
    put(
        &mut d,
        MetricId::gpu(0, "vram.used"),
        VisualizationKind::CircularProgress,
        "VRAM",
        268,
        208,
        260,
        200,
    );
    put(
        &mut d,
        MetricId::memory("used_pct"),
        VisualizationKind::CircularProgress,
        "RAM",
        536,
        208,
        260,
        200,
    );
    put(
        &mut d,
        MetricId::network("*", "down"),
        VisualizationKind::Area,
        "Network",
        804,
        208,
        396,
        200,
    );
    put(
        &mut d,
        MetricId::storage("*", "util"),
        VisualizationKind::ProgressBar,
        "Disk",
        0,
        416,
        380,
        120,
    );
    put(
        &mut d,
        MetricId::memory("used"),
        VisualizationKind::Line,
        "Memory",
        388,
        416,
        380,
        120,
    );
    put(
        &mut d,
        MetricId::cpu_frequency(),
        VisualizationKind::Sparkline,
        "CPU Freq",
        776,
        416,
        424,
        120,
    );
    put(
        &mut d,
        MetricId::uptime(),
        VisualizationKind::Numeric,
        "Uptime",
        0,
        544,
        380,
        120,
    );
    put(
        &mut d,
        MetricId::cpu_core(0, "usage"),
        VisualizationKind::Sparkline,
        "Core 0",
        388,
        544,
        380,
        120,
    );
    put(
        &mut d,
        MetricId::gpu(0, "power"),
        VisualizationKind::Bar,
        "GPU Power",
        776,
        544,
        424,
        120,
    );
    let mut sensors = Dashboard::new("Sensors");
    sensors.canvas_width = 1200;
    sensors.canvas_height = 700;
    put(
        &mut sensors,
        MetricId::cpu_temperature(),
        VisualizationKind::Speedometer,
        "CPU Temp",
        0,
        0,
        300,
        200,
    );
    put(
        &mut sensors,
        MetricId::gpu(0, "temp"),
        VisualizationKind::SemiGauge,
        "GPU Temp",
        308,
        0,
        300,
        200,
    );
    put(
        &mut sensors,
        MetricId::cpu_power(),
        VisualizationKind::Histogram,
        "CPU Power",
        616,
        0,
        300,
        200,
    );
    put(
        &mut sensors,
        MetricId::cpu_voltage(),
        VisualizationKind::Numeric,
        "CPU Voltage",
        924,
        0,
        276,
        200,
    );
    let mut full = profile(
        "Full Hardware Monitor",
        "Everything the engine exposes: CPU, GPU, memory, network, storage and sensors.",
        d,
    );
    full.dashboards.push(sensors);
    out.push(full);

    // CPU focus
    let mut d = Dashboard::new("CPU");
    d.canvas_width = 1100;
    d.canvas_height = 600;
    put(
        &mut d,
        MetricId::cpu_usage(),
        VisualizationKind::SmoothLine,
        "CPU Usage",
        0,
        0,
        540,
        220,
    );
    put(
        &mut d,
        MetricId::cpu_temperature(),
        VisualizationKind::Speedometer,
        "CPU Temp",
        548,
        0,
        270,
        220,
    );
    put(
        &mut d,
        MetricId::cpu_power(),
        VisualizationKind::Bar,
        "Package Power",
        826,
        0,
        274,
        220,
    );
    put(
        &mut d,
        MetricId::cpu_frequency(),
        VisualizationKind::Line,
        "Frequency",
        0,
        228,
        540,
        180,
    );
    put(
        &mut d,
        MetricId::new("cpu.pl1"),
        VisualizationKind::StatCard,
        "PL1",
        548,
        228,
        270,
        180,
    );
    put(
        &mut d,
        MetricId::new("cpu.pl2"),
        VisualizationKind::StatCard,
        "PL2",
        826,
        228,
        274,
        180,
    );
    for core in 0..4u32 {
        put(
            &mut d,
            MetricId::cpu_core(core, "usage"),
            VisualizationKind::PerCoreGraphs,
            &format!("Core {core}"),
            (core as i32 % 4) * 275,
            416,
            270,
            170,
        );
    }
    // RAPL domains are independent (overlapping) measurements, shown as such.
    put(
        &mut d,
        MetricId::new("cpu.power.package"),
        VisualizationKind::Bar,
        "Package Power",
        0,
        594,
        270,
        150,
    );
    put(
        &mut d,
        MetricId::new("cpu.power.core"),
        VisualizationKind::StatCard,
        "Core Power",
        275,
        594,
        270,
        150,
    );
    put(
        &mut d,
        MetricId::new("cpu.power.uncore"),
        VisualizationKind::StatCard,
        "Uncore Power",
        550,
        594,
        270,
        150,
    );
    put(
        &mut d,
        MetricId::new("cpu.power.dram"),
        VisualizationKind::StatCard,
        "DRAM Power",
        825,
        594,
        275,
        150,
    );
    d.canvas_height = 760;
    out.push(profile(
        "CPU Focus",
        "Aggregate, frequency, power limits, RAPL domains and per-core usage.",
        d,
    ));

    // GPU focus
    let mut d = Dashboard::new("GPU");
    d.canvas_width = 1100;
    d.canvas_height = 600;
    put(
        &mut d,
        MetricId::gpu(0, "util"),
        VisualizationKind::SmoothLine,
        "GPU Usage",
        0,
        0,
        540,
        220,
    );
    put(
        &mut d,
        MetricId::gpu(0, "temp"),
        VisualizationKind::RadialGauge,
        "GPU Temp",
        548,
        0,
        270,
        220,
    );
    put(
        &mut d,
        MetricId::gpu(0, "power"),
        VisualizationKind::Bar,
        "GPU Power",
        826,
        0,
        274,
        220,
    );
    put(
        &mut d,
        MetricId::gpu(0, "vram.used"),
        VisualizationKind::Donut,
        "VRAM",
        0,
        228,
        360,
        220,
    );
    put(
        &mut d,
        MetricId::gpu(0, "mem_util"),
        VisualizationKind::CircularProgress,
        "Memory Util",
        368,
        228,
        360,
        220,
    );
    put(
        &mut d,
        MetricId::gpu(0, "clock.core"),
        VisualizationKind::Line,
        "Core Clock",
        736,
        228,
        364,
        220,
    );
    put(
        &mut d,
        MetricId::gpu(0, "fan.rpm"),
        VisualizationKind::Numeric,
        "Fan RPM",
        0,
        456,
        360,
        140,
    );
    put(
        &mut d,
        MetricId::gpu(0, "fan.pct"),
        VisualizationKind::ProgressBar,
        "Fan %",
        368,
        456,
        360,
        140,
    );
    put(
        &mut d,
        MetricId::gpu(0, "power_limit"),
        VisualizationKind::MinMaxAvg,
        "Power Limit",
        736,
        456,
        364,
        140,
    );
    out.push(profile(
        "GPU Focus",
        "GPU utilization, memory, clocks, fan and power.",
        d,
    ));

    // Gaming
    let mut d = Dashboard::new("Gaming");
    d.canvas_width = 900;
    d.canvas_height = 500;
    put(
        &mut d,
        MetricId::cpu_usage(),
        VisualizationKind::Line,
        "CPU",
        0,
        0,
        290,
        160,
    );
    put(
        &mut d,
        MetricId::gpu(0, "util"),
        VisualizationKind::Line,
        "GPU",
        298,
        0,
        290,
        160,
    );
    put(
        &mut d,
        MetricId::memory("used_pct"),
        VisualizationKind::CircularProgress,
        "RAM",
        596,
        0,
        290,
        160,
    );
    put(
        &mut d,
        MetricId::cpu_temperature(),
        VisualizationKind::RadialGauge,
        "CPU Temp",
        0,
        168,
        290,
        160,
    );
    put(
        &mut d,
        MetricId::gpu(0, "temp"),
        VisualizationKind::RadialGauge,
        "GPU Temp",
        298,
        168,
        290,
        160,
    );
    put(
        &mut d,
        MetricId::gpu(0, "power"),
        VisualizationKind::Bar,
        "GPU Power",
        596,
        168,
        290,
        160,
    );
    put(
        &mut d,
        MetricId::network("*", "down"),
        VisualizationKind::Area,
        "Network",
        0,
        336,
        430,
        160,
    );
    put(
        &mut d,
        MetricId::storage("*", "util"),
        VisualizationKind::ProgressBar,
        "Disk",
        438,
        336,
        448,
        160,
    );
    out.push(profile(
        "Gaming",
        "CPU/GPU load, temperatures, memory, network and disk.",
        d,
    ));

    // System overview
    let mut d = Dashboard::new("System");
    d.canvas_width = 1000;
    d.canvas_height = 600;
    put(
        &mut d,
        MetricId::uptime(),
        VisualizationKind::Numeric,
        "Uptime",
        0,
        0,
        240,
        140,
    );
    put(
        &mut d,
        MetricId::cpu_usage(),
        VisualizationKind::Line,
        "CPU",
        248,
        0,
        360,
        140,
    );
    put(
        &mut d,
        MetricId::memory("used_pct"),
        VisualizationKind::CircularProgress,
        "RAM",
        616,
        0,
        384,
        140,
    );
    put(
        &mut d,
        MetricId::cpu_temperature(),
        VisualizationKind::SemiGauge,
        "CPU Temp",
        0,
        148,
        240,
        180,
    );
    put(
        &mut d,
        MetricId::gpu(0, "util"),
        VisualizationKind::Bar,
        "GPU",
        248,
        148,
        360,
        180,
    );
    put(
        &mut d,
        MetricId::storage("*", "util"),
        VisualizationKind::ProgressBar,
        "Disk",
        616,
        148,
        384,
        180,
    );
    put(
        &mut d,
        MetricId::network("*", "down"),
        VisualizationKind::Area,
        "Network",
        0,
        336,
        500,
        180,
    );
    put(
        &mut d,
        MetricId::memory("available"),
        VisualizationKind::Line,
        "Memory Available",
        508,
        336,
        492,
        180,
    );
    out.push(profile(
        "System Overview",
        "Balanced overview of the whole machine.",
        d,
    ));

    // Network monitor
    let mut d = Dashboard::new("Network");
    d.canvas_width = 1000;
    d.canvas_height = 520;
    put(
        &mut d,
        MetricId::network("*", "down"),
        VisualizationKind::Area,
        "Download",
        0,
        0,
        490,
        200,
    );
    put(
        &mut d,
        MetricId::network("*", "up"),
        VisualizationKind::Area,
        "Upload",
        498,
        0,
        490,
        200,
    );
    put(
        &mut d,
        MetricId::network("*", "signal"),
        VisualizationKind::RadialGauge,
        "Signal",
        0,
        208,
        240,
        180,
    );
    put(
        &mut d,
        MetricId::network("*", "latency"),
        VisualizationKind::MinMaxAvg,
        "Latency",
        248,
        208,
        240,
        180,
    );
    put(
        &mut d,
        MetricId::network("*", "loss"),
        VisualizationKind::Percentage,
        "Loss",
        496,
        208,
        240,
        180,
    );
    put(
        &mut d,
        MetricId::network("*", "rx"),
        VisualizationKind::Numeric,
        "RX Total",
        744,
        208,
        244,
        180,
    );
    out.push(profile(
        "Network Monitor",
        "Throughput, signal, latency and loss per interface.",
        d,
    ));

    // Storage monitor
    let mut d = Dashboard::new("Storage");
    d.canvas_width = 1000;
    d.canvas_height = 520;
    put(
        &mut d,
        MetricId::storage("*", "util"),
        VisualizationKind::ProgressBar,
        "Busy",
        0,
        0,
        490,
        120,
    );
    put(
        &mut d,
        MetricId::storage("*", "read"),
        VisualizationKind::Area,
        "Read",
        0,
        128,
        490,
        180,
    );
    put(
        &mut d,
        MetricId::storage("*", "write"),
        VisualizationKind::Area,
        "Write",
        498,
        128,
        490,
        180,
    );
    put(
        &mut d,
        MetricId::storage("*", "temp"),
        VisualizationKind::RadialGauge,
        "Drive Temp",
        0,
        316,
        240,
        180,
    );
    put(
        &mut d,
        MetricId::storage("*", "read_iops"),
        VisualizationKind::Bar,
        "Read IOPS",
        248,
        316,
        360,
        180,
    );
    put(
        &mut d,
        MetricId::storage("*", "latency_read"),
        VisualizationKind::StatCard,
        "Read Latency",
        616,
        316,
        372,
        180,
    );
    out.push(profile(
        "Storage Monitor",
        "Per-drive utilization, throughput, IOPS and latency.",
        d,
    ));

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtins_are_valid_and_unique() {
        let mut manager = ProfileManager::with_builtins();
        assert_eq!(manager.names().len(), 8);
        for name in manager.names() {
            assert!(manager.get(&name).is_some());
        }
        manager.validate();
        for p in &manager.profiles {
            assert!(!p.dashboards.is_empty());
            for d in &p.dashboards {
                assert!(!d.widgets.is_empty(), "{} has an empty dashboard", p.name);
            }
        }
    }

    #[test]
    fn lifecycle_operations() {
        let mut manager = ProfileManager::with_builtins();
        manager.create("Custom").unwrap();
        assert!(manager.create("Custom").is_err());
        manager.rename("Custom", "Renamed").unwrap();
        assert!(manager.get("Renamed").is_some());
        let copy = manager.duplicate("Renamed").unwrap();
        assert!(copy.starts_with("Renamed Copy"));
        manager.set_active(&copy).unwrap();
        assert_eq!(manager.active, copy);
        manager.delete(&copy).unwrap();
        assert_eq!(manager.active, manager.profiles[0].name);
        assert!(manager.delete(&manager.names()[0]).is_ok());
    }

    #[test]
    fn cannot_delete_last_profile() {
        let mut manager = ProfileManager::with_builtins();
        while manager.profiles.len() > 1 {
            let name = manager.profiles[0].name.clone();
            manager.delete(&name).unwrap();
        }
        let last = manager.profiles[0].name.clone();
        assert!(manager.delete(&last).is_err());
    }

    #[test]
    fn export_import_roundtrip() {
        let mut manager = ProfileManager::with_builtins();
        let toml = manager.export("CPU Focus").unwrap();
        let imported = manager.import(&toml).unwrap();
        assert_eq!(imported, "CPU Focus 2");
        assert_eq!(
            manager.get("CPU Focus").unwrap().dashboards.len(),
            manager.get("CPU Focus 2").unwrap().dashboards.len()
        );
    }

    #[test]
    fn manager_toml_roundtrip() {
        let manager = ProfileManager::with_builtins();
        let text = toml::to_string_pretty(&manager).unwrap();
        let back: ProfileManager = toml::from_str(&text).unwrap();
        assert_eq!(manager, back);
    }

    #[test]
    fn dashboard_management() {
        let mut p = Profile::new("Test");
        assert_eq!(p.dashboards.len(), 1);
        p.add_dashboard("Second");
        assert_eq!(p.dashboards.len(), 2);
        assert_eq!(p.active_dashboard, 1);
        p.remove_dashboard(1).unwrap();
        assert_eq!(p.dashboards.len(), 1);
        assert!(p.remove_dashboard(0).is_err());
    }
}
