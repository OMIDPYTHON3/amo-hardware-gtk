//! Shared application state (GTK main thread only).

use amo_hardware::models::inventory::Inventory;
use amo_hardware::models::telemetry::Snapshot;
use amo_hardware_gui_core::alerts::{AlertEngine, AlertEvent};
use amo_hardware_gui_core::dashboard::Dashboard;
use amo_hardware_gui_core::history::MetricHistory;
use amo_hardware_gui_core::ipc::TelemetryLine;
use amo_hardware_gui_core::metric::MetricId;
use amo_hardware_gui_core::profile::ProfileManager;
use amo_hardware_gui_core::settings::AppSettings;
use amo_hardware_gui_core::store::ConfigStore;
use amo_hardware_gui_core::theme::ThemeManager;
use amo_hardware_gui_core::widget::WidgetId;
use amo_hardware_gui_core::Sample;
use std::collections::{HashMap, HashSet};

/// Everything the UI needs, owned by the main thread.
pub struct AppState {
    /// Persistent settings.
    pub settings: AppSettings,
    /// Saved profiles and dashboards.
    pub profiles: ProfileManager,
    /// Themes (built-in + custom).
    pub themes: ThemeManager,
    /// TOML persistence.
    pub store: ConfigStore,
    /// Bounded metric history.
    pub history: MetricHistory,
    /// Latest sample per referenced metric.
    pub latest: HashMap<MetricId, Sample>,
    /// Last static inventory.
    pub inventory: Option<Inventory>,
    /// Last live snapshot.
    pub snapshot: Option<Snapshot>,
    /// Alert evaluator (keeps cooldowns).
    pub alert_engine: AlertEngine,
    /// Selected widget in the editor.
    pub selected: Option<WidgetId>,
    /// Dashboard edit mode (drag handles visible).
    pub edit_mode: bool,
    /// Latest aggregate line for the Shell extension.
    pub telemetry_line: Option<TelemetryLine>,
    /// Last notification-worthy events.
    pub last_alerts: Vec<AlertEvent>,
}

impl AppState {
    /// Load settings, profiles and themes from disk (falling back to
    /// defaults when files are missing or invalid).
    pub fn load() -> Self {
        let store = ConfigStore::default_location();
        let settings = store.load_settings().unwrap_or_default();
        let profiles = store
            .load_profiles()
            .unwrap_or_else(|_| ProfileManager::with_builtins());
        let mut themes = ThemeManager::new(settings.active_theme.clone());
        if let Ok(custom) = store.load_themes() {
            themes.set_custom(custom);
        }
        let alert_engine = AlertEngine::new(settings.alerts.clone());
        AppState {
            history: MetricHistory::new(settings.history_len),
            latest: HashMap::new(),
            inventory: None,
            snapshot: None,
            alert_engine,
            selected: None,
            edit_mode: false,
            telemetry_line: None,
            last_alerts: Vec::new(),
            settings,
            profiles,
            themes,
            store,
        }
    }

    /// Active dashboard of the active profile.
    pub fn active_dashboard(&self) -> Option<&Dashboard> {
        self.profiles.active().and_then(|p| p.dashboard())
    }

    /// Mutable active dashboard.
    pub fn active_dashboard_mut(&mut self) -> Option<&mut Dashboard> {
        self.profiles.active_mut().and_then(|p| p.dashboard_mut())
    }

    /// Persist settings.
    pub fn save_settings(&self) {
        let _ = self.store.save_settings(&self.settings);
    }

    /// Persist profiles.
    pub fn save_profiles(&self) {
        let _ = self.store.save_profiles(&self.profiles);
    }

    /// Persist everything.
    pub fn save_all(&self) {
        self.save_settings();
        self.save_profiles();
    }

    /// Update the static inventory.
    pub fn set_inventory(&mut self, inventory: Inventory) {
        self.inventory = Some(inventory);
    }

    /// Ingest a live snapshot: update history, latest samples, IPC aggregate
    /// and evaluate alerts. Returns the alerts that fired.
    pub fn push_snapshot(&mut self, snapshot: Snapshot) -> Vec<AlertEvent> {
        let ids = self.referenced_metrics();
        for id in &ids {
            let sample = id.sample(&snapshot);
            self.latest.insert(id.clone(), sample);
            if let Some(value) = sample.value {
                self.history.push(id.clone(), Some(value));
            }
        }
        self.history.prune(&ids);
        self.telemetry_line = Some(TelemetryLine::from_snapshot(&snapshot));
        let mounts = self
            .inventory
            .as_ref()
            .map(|i| i.storage.mounts.clone())
            .unwrap_or_default();
        let events = self
            .alert_engine
            .evaluate(&snapshot, &mounts, std::time::Instant::now());
        if self.settings.alerts_enabled {
            self.last_alerts = events.clone();
        } else {
            self.last_alerts.clear();
        }
        self.snapshot = Some(snapshot);
        events
    }

    /// Metrics referenced by the active profile's dashboards.
    pub fn referenced_metrics(&self) -> HashSet<MetricId> {
        let mut set = HashSet::new();
        if let Some(profile) = self.profiles.active() {
            for dashboard in &profile.dashboards {
                for widget in &dashboard.widgets {
                    set.insert(widget.metric.clone());
                    for extra in &widget.extra_metrics {
                        set.insert(extra.clone());
                    }
                }
            }
        }
        set
    }

    /// Catalog of metrics exposed by the latest snapshot.
    pub fn catalog(&self) -> Vec<amo_hardware_gui_core::MetricDescriptor> {
        self.snapshot
            .as_ref()
            .map(amo_hardware_gui_core::metric::catalog)
            .unwrap_or_default()
    }

    /// Concrete metric ids exposed by the latest snapshot.
    pub fn catalog_ids(&self) -> Vec<MetricId> {
        self.snapshot
            .as_ref()
            .map(amo_hardware_gui_core::metric::base_metric_ids)
            .unwrap_or_default()
    }

    /// Latest sample for a metric (unsupported when nothing was collected yet).
    pub fn sample(&self, id: &MetricId) -> Sample {
        self.latest.get(id).copied().unwrap_or_else(|| {
            Sample::missing(
                amo_hardware::models::metric::Unit::None,
                amo_hardware::models::metric::Availability::Unavailable,
            )
        })
    }

    /// Reload alert rules after they were edited.
    pub fn sync_alert_engine(&mut self) {
        self.alert_engine.set_rules(self.settings.alerts.clone());
        self.alert_engine.set_enabled(self.settings.alerts_enabled);
    }
}
