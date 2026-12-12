//! Application settings and window configuration.

use crate::alerts::{default_rules, AlertRule};
use serde::{Deserialize, Serialize};

/// Presentation mode of the main window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WindowMode {
    /// Regular desktop window with full controls.
    Normal,
    /// Frameless floating widget layer.
    FloatingWidget,
    /// Compact minimal monitoring panel.
    CompactPanel,
}

impl WindowMode {
    /// All modes.
    pub const ALL: &'static [WindowMode] = &[
        WindowMode::Normal,
        WindowMode::FloatingWidget,
        WindowMode::CompactPanel,
    ];

    /// Human readable name.
    pub fn label(self) -> &'static str {
        match self {
            WindowMode::Normal => "Normal window",
            WindowMode::FloatingWidget => "Floating widget",
            WindowMode::CompactPanel => "Compact panel",
        }
    }

    /// Suggested default size for the mode.
    pub fn default_size(self) -> (i32, i32) {
        match self {
            WindowMode::Normal => (1200, 800),
            WindowMode::FloatingWidget => (420, 260),
            WindowMode::CompactPanel => (320, 120),
        }
    }
}

/// A screen position.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Position {
    /// X coordinate.
    pub x: i32,
    /// Y coordinate.
    pub y: i32,
}

/// Window-related settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WindowSettings {
    /// Presentation mode.
    #[serde(default = "default_mode")]
    pub mode: WindowMode,
    /// Window width.
    #[serde(default = "default_width")]
    pub width: i32,
    /// Window height.
    #[serde(default = "default_height")]
    pub height: i32,
    /// Remembered position (X11 only; Wayland does not allow positioning).
    #[serde(default)]
    pub position: Option<Position>,
    /// Remove window decorations.
    #[serde(default)]
    pub frameless: bool,
    /// Request always-on-top (needs the GNOME Shell extension under Wayland).
    #[serde(default)]
    pub always_on_top: bool,
    /// Pin/lock the widget layout (disables dragging).
    #[serde(default)]
    pub pinned: bool,
    /// Transparent window background.
    #[serde(default)]
    pub transparent: bool,
    /// Window opacity.
    #[serde(default = "default_opacity")]
    pub opacity: f64,
    /// Let pointer events pass through the window (toggle back with a shortcut).
    #[serde(default)]
    pub click_through: bool,
    /// Show window decorations/titlebar.
    #[serde(default = "default_true")]
    pub decorations: bool,
    /// Show the in-window toolbar.
    #[serde(default = "default_true")]
    pub show_controls: bool,
    /// Persist size/position between runs.
    #[serde(default = "default_true")]
    pub remember_geometry: bool,
}

fn default_mode() -> WindowMode {
    WindowMode::Normal
}
fn default_width() -> i32 {
    1200
}
fn default_height() -> i32 {
    800
}
fn default_opacity() -> f64 {
    1.0
}
fn default_true() -> bool {
    true
}

impl Default for WindowSettings {
    fn default() -> Self {
        WindowSettings {
            mode: WindowMode::Normal,
            width: 1200,
            height: 800,
            position: None,
            frameless: false,
            always_on_top: false,
            pinned: false,
            transparent: false,
            opacity: 1.0,
            click_through: false,
            decorations: true,
            show_controls: true,
            remember_geometry: true,
        }
    }
}

impl WindowSettings {
    /// Clamp values into supported ranges.
    pub fn validate(&mut self) {
        self.width = self.width.clamp(240, 8000);
        self.height = self.height.clamp(180, 8000);
        self.opacity = if self.opacity.is_finite() {
            self.opacity.clamp(0.1, 1.0)
        } else {
            1.0
        };
        if let Some(pos) = &mut self.position {
            pos.x = pos.x.max(-16_000);
            pos.y = pos.y.max(-16_000);
        }
    }
}

/// Persistent application settings (TOML).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppSettings {
    /// Telemetry interval in milliseconds.
    #[serde(default = "default_interval")]
    pub update_interval_ms: u64,
    /// Window configuration.
    #[serde(default)]
    pub window: WindowSettings,
    /// Active theme name.
    #[serde(default = "default_theme")]
    pub active_theme: String,
    /// Active profile name.
    #[serde(default = "default_profile")]
    pub active_profile: String,
    /// Master switch for desktop alerts.
    #[serde(default = "default_true")]
    pub alerts_enabled: bool,
    /// Alert rules.
    #[serde(default = "default_rules")]
    pub alerts: Vec<AlertRule>,
    /// Allow the allow-listed external read-only tools.
    #[serde(default)]
    pub external_tools: bool,
    /// Allow elevated read-only access to root-only kernel files.
    #[serde(default)]
    pub elevated_readonly: bool,
    /// Serve telemetry to the GNOME Shell extension over the local socket.
    #[serde(default = "default_true")]
    pub ipc_enabled: bool,
    /// History points kept per metric.
    #[serde(default = "default_history")]
    pub history_len: usize,
    /// Enable widget animations.
    #[serde(default = "default_true")]
    pub animations: bool,
    /// Start with the window hidden (extension/panel use).
    #[serde(default)]
    pub start_hidden: bool,
}

fn default_interval() -> u64 {
    1000
}
fn default_theme() -> String {
    "Dark".into()
}
fn default_profile() -> String {
    "System Overview".into()
}
fn default_history() -> usize {
    300
}

impl Default for AppSettings {
    fn default() -> Self {
        AppSettings {
            update_interval_ms: default_interval(),
            window: WindowSettings::default(),
            active_theme: default_theme(),
            active_profile: default_profile(),
            alerts_enabled: true,
            alerts: default_rules(),
            external_tools: false,
            elevated_readonly: false,
            ipc_enabled: true,
            history_len: default_history(),
            animations: true,
            start_hidden: false,
        }
    }
}

impl AppSettings {
    /// Clamp every value into a supported range.
    pub fn validate(&mut self) {
        self.update_interval_ms = self.update_interval_ms.clamp(100, 60_000);
        self.history_len = self.history_len.clamp(10, 2000);
        self.window.validate();
        for rule in &mut self.alerts {
            rule.validate();
        }
    }

    /// Sampling interval.
    pub fn interval(&self) -> std::time::Duration {
        std::time::Duration::from_millis(self.update_interval_ms.clamp(100, 60_000))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_valid() {
        let mut s = AppSettings::default();
        s.validate();
        assert_eq!(s.update_interval_ms, 1000);
        assert_eq!(s.window.mode, WindowMode::Normal);
        assert!(!s.alerts.is_empty());
    }

    #[test]
    fn validation_clamps() {
        let mut w = WindowSettings {
            width: 10,
            height: 10,
            opacity: 9.0,
            ..Default::default()
        };
        w.validate();
        assert_eq!(w.width, 240);
        assert_eq!(w.height, 180);
        assert_eq!(w.opacity, 1.0);

        let mut s = AppSettings {
            update_interval_ms: 1,
            history_len: 1_000_000,
            ..Default::default()
        };
        s.validate();
        assert_eq!(s.update_interval_ms, 100);
        assert_eq!(s.history_len, 2000);
    }

    #[test]
    fn toml_roundtrip() {
        let s = AppSettings::default();
        let text = toml::to_string_pretty(&s).unwrap();
        let back: AppSettings = toml::from_str(&text).unwrap();
        assert_eq!(s, back);
    }

    #[test]
    fn partial_toml_uses_defaults() {
        let s: AppSettings = toml::from_str("update_interval_ms = 500\n").unwrap();
        assert_eq!(s.update_interval_ms, 500);
        assert_eq!(s.active_theme, "Dark");
        assert_eq!(s.window.width, 1200);
    }

    #[test]
    fn mode_sizes() {
        assert_eq!(WindowMode::CompactPanel.default_size(), (320, 120));
        assert_eq!(WindowMode::FloatingWidget.default_size(), (420, 260));
    }
}
