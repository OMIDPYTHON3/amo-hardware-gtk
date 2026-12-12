//! Themes: palettes, typography, metrics and safe GTK CSS generation.
//!
//! A theme is a native Rust struct. It can be stored in TOML for import/export,
//! but it is applied to GTK by generating CSS with strictly validated values
//! (hex colors, bounded numbers, sanitized font names) so a malicious theme
//! file cannot inject arbitrary CSS.

use crate::error::{GuiError, Result};
use serde::{Deserialize, Serialize};

/// Complete visual theme.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Theme {
    /// Unique display name.
    pub name: String,
    /// Dark palette (affects icon hints and contrast defaults).
    #[serde(default)]
    pub dark: bool,
    /// Window background (hex, alpha allowed).
    pub background: String,
    /// Widget background.
    pub widget_background: String,
    /// Primary text color.
    pub text: String,
    /// Accent color.
    pub accent: String,
    /// Chart palette.
    #[serde(default)]
    pub chart: Vec<String>,
    /// Border color.
    #[serde(default = "default_border")]
    pub border_color: String,
    /// Border thickness in px.
    #[serde(default = "default_border_width")]
    pub border_width: f64,
    /// Corner radius in px.
    #[serde(default = "default_radius")]
    pub corner_radius: f64,
    /// Widget inner padding in px.
    #[serde(default = "default_padding")]
    pub padding: f64,
    /// Spacing between widgets in px.
    #[serde(default = "default_spacing")]
    pub spacing: f64,
    /// Draw a drop shadow under widgets.
    #[serde(default = "default_true")]
    pub shadow: bool,
    /// Window opacity (0.1..1.0).
    #[serde(default = "default_opacity")]
    pub opacity: f64,
    /// Font family.
    #[serde(default = "default_font")]
    pub font_family: String,
    /// Base font size in pt.
    #[serde(default = "default_font_size")]
    pub font_size: f64,
    /// Font weight (100..900).
    #[serde(default = "default_weight")]
    pub font_weight: u32,
    /// Draw chart grid lines.
    #[serde(default)]
    pub grid: bool,
    /// Grid line color.
    #[serde(default = "default_grid_color")]
    pub grid_color: String,
}

fn default_border() -> String {
    "#ffffff1a".into()
}
fn default_border_width() -> f64 {
    1.0
}
fn default_radius() -> f64 {
    10.0
}
fn default_padding() -> f64 {
    10.0
}
fn default_spacing() -> f64 {
    8.0
}
fn default_true() -> bool {
    true
}
fn default_opacity() -> f64 {
    1.0
}
fn default_font() -> String {
    "Cantarell, Sans".into()
}
fn default_font_size() -> f64 {
    10.0
}
fn default_weight() -> u32 {
    400
}
fn default_grid_color() -> String {
    "#ffffff14".into()
}

impl Default for Theme {
    fn default() -> Self {
        Theme {
            name: "Dark".into(),
            dark: true,
            background: "#1e1e1e".into(),
            widget_background: "#2a2a2a".into(),
            text: "#e6e6e6".into(),
            accent: "#3584e4".into(),
            chart: vec!["#3584e4".into()],
            border_color: default_border(),
            border_width: default_border_width(),
            corner_radius: default_radius(),
            padding: default_padding(),
            spacing: default_spacing(),
            shadow: true,
            opacity: 1.0,
            font_family: default_font(),
            font_size: default_font_size(),
            font_weight: default_weight(),
            grid: true,
            grid_color: default_grid_color(),
        }
    }
}

fn theme(
    name: &str,
    dark: bool,
    background: &str,
    widget: &str,
    text: &str,
    accent: &str,
    chart: &[&str],
) -> Theme {
    Theme {
        name: name.into(),
        dark,
        background: background.into(),
        widget_background: widget.into(),
        text: text.into(),
        accent: accent.into(),
        chart: chart.iter().map(|c| c.to_string()).collect(),
        ..Theme::default()
    }
}

/// All built-in themes.
pub fn builtin_themes() -> Vec<Theme> {
    vec![
        theme(
            "Dark",
            true,
            "#1e1e1e",
            "#2a2a2a",
            "#e6e6e6",
            "#3584e4",
            &[
                "#3584e4", "#26a269", "#e5a50a", "#e01b24", "#9141ac", "#33d17a",
            ],
        ),
        theme(
            "Light",
            false,
            "#f6f5f4",
            "#ffffff",
            "#1d1d1d",
            "#1c71d8",
            &[
                "#1c71d8", "#2ec27e", "#e5a50a", "#c01c28", "#813d9c", "#26a269",
            ],
        ),
        theme(
            "AMOLED",
            true,
            "#000000",
            "#0a0a0a",
            "#f2f2f2",
            "#00e5ff",
            &[
                "#00e5ff", "#00ff9d", "#ffd60a", "#ff3b30", "#bf5af2", "#64d2ff",
            ],
        ),
        theme(
            "Midnight",
            true,
            "#0f172a",
            "#1e293b",
            "#e2e8f0",
            "#38bdf8",
            &[
                "#38bdf8", "#818cf8", "#34d399", "#fbbf24", "#f472b6", "#22d3ee",
            ],
        ),
        theme(
            "Catppuccin",
            true,
            "#1e1e2e",
            "#313244",
            "#cdd6f4",
            "#cba6f7",
            &[
                "#f38ba8", "#a6e3a1", "#f9e2af", "#89b4fa", "#cba6f7", "#94e2d5",
            ],
        ),
        theme(
            "Nord",
            true,
            "#2e3440",
            "#3b4252",
            "#eceff4",
            "#88c0d0",
            &[
                "#bf616a", "#a3be8c", "#ebcb8b", "#81a1c1", "#b48ead", "#88c0d0",
            ],
        ),
        theme(
            "Dracula",
            true,
            "#282a36",
            "#44475a",
            "#f8f8f2",
            "#bd93f9",
            &[
                "#ff79c6", "#50fa7b", "#f1fa8c", "#8be9fd", "#bd93f9", "#ff5555",
            ],
        ),
        theme(
            "Tokyo Night",
            true,
            "#1a1b26",
            "#24283b",
            "#c0caf5",
            "#7aa2f7",
            &[
                "#7aa2f7", "#bb9af7", "#9ece6a", "#e0af68", "#f7768e", "#7dcfff",
            ],
        ),
        theme(
            "Gruvbox",
            true,
            "#282828",
            "#3c3836",
            "#ebdbb2",
            "#fabd2f",
            &[
                "#fb4934", "#b8bb26", "#fabd2f", "#83a598", "#d3869b", "#fe8019",
            ],
        ),
        theme(
            "Solarized Light",
            false,
            "#fdf6e3",
            "#eee8d5",
            "#657b83",
            "#268bd2",
            &[
                "#268bd2", "#859900", "#b58900", "#dc322f", "#6c71c4", "#2aa198",
            ],
        ),
        theme(
            "Monokai",
            true,
            "#272822",
            "#3e3d32",
            "#f8f8f2",
            "#a6e22e",
            &[
                "#f92672", "#a6e22e", "#e6db74", "#66d9ef", "#ae81ff", "#fd971f",
            ],
        ),
        theme(
            "Cyberpunk",
            true,
            "#0d0221",
            "#1a0b2e",
            "#f8f0ff",
            "#ff2a6d",
            &[
                "#05d9e8", "#ff2a6d", "#d1f7ff", "#ffc400", "#b967ff", "#00ff9f",
            ],
        ),
        theme(
            "Neon",
            true,
            "#0b0f1a",
            "#121a2b",
            "#e8f1ff",
            "#39ff14",
            &[
                "#39ff14", "#00e5ff", "#ff00e5", "#ffe600", "#ff6b35", "#7c4dff",
            ],
        ),
        {
            let mut t = theme(
                "Glass",
                true,
                "#1c1c2ecc",
                "#ffffff14",
                "#f0f0f5",
                "#8ab4f8",
                &[
                    "#8ab4f8", "#81c995", "#fdd663", "#f28b82", "#c58af9", "#78d9ec",
                ],
            );
            t.border_color = "#ffffff26".into();
            t.opacity = 0.85;
            t.shadow = true;
            t
        },
        {
            let mut t = theme(
                "Minimal",
                false,
                "#fafafa",
                "#ffffff",
                "#333333",
                "#666666",
                &[
                    "#666666", "#999999", "#444444", "#aaaaaa", "#777777", "#555555",
                ],
            );
            t.border_width = 0.0;
            t.corner_radius = 4.0;
            t.shadow = false;
            t.grid = false;
            t
        },
        theme(
            "Material",
            true,
            "#121212",
            "#1e1e1e",
            "#ffffff",
            "#bb86fc",
            &[
                "#bb86fc", "#03dac6", "#cf6679", "#ffb74d", "#81c784", "#64b5f6",
            ],
        ),
        {
            let mut t = theme(
                "GNOME",
                true,
                "#242424",
                "#303030",
                "#ffffff",
                "#3584e4",
                &[
                    "#3584e4", "#26a269", "#e5a50a", "#e01b24", "#9141ac", "#33d17a",
                ],
            );
            t.font_family = "Cantarell".into();
            t.corner_radius = 12.0;
            t
        },
        {
            let mut t = theme(
                "High Contrast",
                true,
                "#000000",
                "#000000",
                "#ffffff",
                "#ffff00",
                &[
                    "#ffff00", "#00ffff", "#ff00ff", "#00ff00", "#ff0000", "#ffffff",
                ],
            );
            t.border_color = "#ffffff".into();
            t.border_width = 2.0;
            t.font_size = 13.0;
            t.font_weight = 600;
            t.grid_color = "#ffffff".into();
            t
        },
    ]
}

/// Look up a built-in theme by name (case-insensitive).
pub fn theme_by_name(name: &str) -> Option<Theme> {
    builtin_themes()
        .into_iter()
        .find(|t| t.name.eq_ignore_ascii_case(name))
}

/// True for `#RGB`, `#RGBA`, `#RRGGBB` or `#RRGGBBAA`.
pub fn is_valid_color(value: &str) -> bool {
    let Some(hex) = value.strip_prefix('#') else {
        return false;
    };
    matches!(hex.len(), 3 | 4 | 6 | 8) && hex.chars().all(|c| c.is_ascii_hexdigit())
}

fn safe_color(value: &str, fallback: &str) -> String {
    if is_valid_color(value) {
        value.to_string()
    } else {
        fallback.to_string()
    }
}

fn clamp(value: f64, min: f64, max: f64, fallback: f64) -> f64 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        fallback
    }
}

impl Theme {
    /// Validate and clamp the theme, returning an error for unrecoverable
    /// problems (invalid colors or font names).
    pub fn validate(&mut self) -> Result<()> {
        if self.name.trim().is_empty() || self.name.len() > 64 {
            return Err(GuiError::Invalid(
                "theme name must be 1..=64 characters".into(),
            ));
        }
        if self.name.chars().any(|c| c.is_control()) {
            return Err(GuiError::Invalid(
                "theme name contains control characters".into(),
            ));
        }
        for (field, value) in [
            ("background", &self.background),
            ("widget_background", &self.widget_background),
            ("text", &self.text),
            ("accent", &self.accent),
            ("border_color", &self.border_color),
            ("grid_color", &self.grid_color),
        ] {
            if !is_valid_color(value) {
                return Err(GuiError::Invalid(format!(
                    "{field} is not a hex color: {value:?}"
                )));
            }
        }
        for color in &self.chart {
            if !is_valid_color(color) {
                return Err(GuiError::Invalid(format!(
                    "chart color is not a hex color: {color:?}"
                )));
            }
        }
        if self.chart.is_empty() {
            self.chart.push(self.accent.clone());
        }
        if !is_safe_font(&self.font_family) {
            return Err(GuiError::Invalid(format!(
                "unsafe font family: {:?}",
                self.font_family
            )));
        }
        self.border_width = clamp(self.border_width, 0.0, 8.0, 1.0);
        self.corner_radius = clamp(self.corner_radius, 0.0, 48.0, 10.0);
        self.padding = clamp(self.padding, 0.0, 48.0, 10.0);
        self.spacing = clamp(self.spacing, 0.0, 48.0, 8.0);
        self.opacity = clamp(self.opacity, 0.1, 1.0, 1.0);
        self.font_size = clamp(self.font_size, 6.0, 48.0, 10.0);
        self.font_weight = self.font_weight.clamp(100, 900);
        Ok(())
    }

    /// Chart color by palette slot.
    pub fn chart_color(&self, index: usize) -> &str {
        if self.chart.is_empty() {
            &self.accent
        } else {
            &self.chart[index % self.chart.len()]
        }
    }

    /// Generate GTK CSS for this theme.
    ///
    /// Every interpolated value is validated or clamped; invalid colors fall
    /// back to safe defaults instead of being emitted verbatim.
    pub fn to_css(&self) -> String {
        let bg = safe_color(&self.background, "#1e1e1e");
        let widget = safe_color(&self.widget_background, "#2a2a2a");
        let text = safe_color(&self.text, "#e6e6e6");
        let accent = safe_color(&self.accent, "#3584e4");
        let border = safe_color(&self.border_color, "#ffffff1a");
        let grid = safe_color(&self.grid_color, "#ffffff14");
        let font = sanitize_font(&self.font_family);
        let radius = clamp(self.corner_radius, 0.0, 48.0, 10.0);
        let padding = clamp(self.padding, 0.0, 48.0, 10.0);
        let spacing = clamp(self.spacing, 0.0, 48.0, 8.0);
        let border_width = clamp(self.border_width, 0.0, 8.0, 1.0);
        let font_size = clamp(self.font_size, 6.0, 48.0, 10.0);
        let weight = self.font_weight.clamp(100, 900);
        let opacity = clamp(self.opacity, 0.1, 1.0, 1.0);
        let shadow = if self.shadow {
            "box-shadow: 0 1px 5px rgba(0, 0, 0, 0.35);"
        } else {
            ""
        };
        format!(
            r#"/* Generated from theme "{name}" - do not edit by hand. */
.amo-window {{
  background-color: {bg};
  color: {text};
  font-family: "{font}";
  font-size: {font_size}pt;
  opacity: {opacity};
}}
.amo-dashboard {{
  padding: {spacing}px;
  background-color: transparent;
}}
.amo-widget {{
  background-color: {widget};
  border: {border_width}px solid {border};
  border-radius: {radius}px;
  padding: {padding}px;
  {shadow}
}}
.amo-widget-title {{
  color: {text};
  font-weight: {weight};
  font-size: 0.95em;
}}
.amo-widget-value {{
  color: {accent};
  font-weight: 700;
  font-size: 1.7em;
}}
.amo-widget-unit {{
  color: {text};
  opacity: 0.7;
  font-size: 0.8em;
}}
.amo-widget-subtitle {{
  color: {text};
  opacity: 0.65;
  font-size: 0.8em;
}}
.amo-accent {{ color: {accent}; }}
.amo-grid {{ color: {grid}; }}
.amo-toolbar {{
  background-color: {widget};
  border-bottom: 1px solid {border};
  padding: 6px;
}}
.amo-widget-selected {{
  border: 2px solid {accent};
}}
.amo-empty {{
  color: {text};
  opacity: 0.6;
}}
"#,
            name = self.name.replace(['"', '\\'], ""),
        )
    }

    /// Serialize the theme to TOML.
    pub fn to_toml(&self) -> Result<String> {
        let mut theme = self.clone();
        theme.validate()?;
        Ok(toml::to_string_pretty(&theme)?)
    }

    /// Parse and validate a theme from TOML.
    pub fn from_toml(text: &str) -> Result<Theme> {
        let mut theme: Theme = toml::from_str(text)?;
        theme.validate()?;
        Ok(theme)
    }
}

fn is_safe_font(font: &str) -> bool {
    !font.is_empty()
        && font.len() <= 100
        && font
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | ',' | '-' | '_'))
}

fn sanitize_font(font: &str) -> String {
    if is_safe_font(font) {
        font.replace('"', "")
    } else {
        "Cantarell, Sans".to_string()
    }
}

/// Manages built-in and user themes.
#[derive(Debug, Clone)]
pub struct ThemeManager {
    builtin: Vec<Theme>,
    custom: Vec<Theme>,
    active: String,
}

impl ThemeManager {
    /// Create a manager with the given active theme (falls back to Dark).
    pub fn new(active: impl Into<String>) -> Self {
        let builtin = builtin_themes();
        let requested = active.into();
        let active = if builtin
            .iter()
            .any(|t| t.name.eq_ignore_ascii_case(&requested))
        {
            builtin
                .iter()
                .find(|t| t.name.eq_ignore_ascii_case(&requested))
                .map(|t| t.name.clone())
                .unwrap_or_else(|| "Dark".into())
        } else {
            "Dark".into()
        };
        ThemeManager {
            builtin,
            custom: Vec::new(),
            active,
        }
    }

    /// Active theme name.
    pub fn active_name(&self) -> &str {
        &self.active
    }

    /// Active theme.
    pub fn active(&self) -> Option<&Theme> {
        self.get(&self.active)
    }

    /// Look up a theme by name.
    pub fn get(&self, name: &str) -> Option<&Theme> {
        self.builtin
            .iter()
            .chain(self.custom.iter())
            .find(|t| t.name.eq_ignore_ascii_case(name))
    }

    /// All themes (built-in first).
    pub fn all(&self) -> Vec<&Theme> {
        self.builtin.iter().chain(self.custom.iter()).collect()
    }

    /// Built-in theme names.
    pub fn builtin_names(&self) -> Vec<String> {
        self.builtin.iter().map(|t| t.name.clone()).collect()
    }

    /// Custom theme names.
    pub fn custom_names(&self) -> Vec<String> {
        self.custom.iter().map(|t| t.name.clone()).collect()
    }

    /// Activate a theme by name.
    pub fn set_active(&mut self, name: &str) -> Result<()> {
        if self.get(name).is_some() {
            self.active = self
                .get(name)
                .map(|t| t.name.clone())
                .unwrap_or_else(|| name.to_string());
            Ok(())
        } else {
            Err(GuiError::NotFound(format!("theme {name}")))
        }
    }

    /// Add or replace a custom theme.
    pub fn add_custom(&mut self, mut theme: Theme) -> Result<()> {
        theme.validate()?;
        self.custom
            .retain(|t| !t.name.eq_ignore_ascii_case(&theme.name));
        self.custom.push(theme);
        Ok(())
    }

    /// Remove a custom theme.
    pub fn remove_custom(&mut self, name: &str) -> bool {
        let before = self.custom.len();
        self.custom.retain(|t| !t.name.eq_ignore_ascii_case(name));
        let removed = self.custom.len() != before;
        if removed && self.active.eq_ignore_ascii_case(name) {
            self.active = "Dark".into();
        }
        removed
    }

    /// Export a theme as TOML.
    pub fn export(&self, name: &str) -> Result<String> {
        self.get(name)
            .ok_or_else(|| GuiError::NotFound(format!("theme {name}")))?
            .to_toml()
    }

    /// Import and register a theme from TOML.
    pub fn import(&mut self, text: &str) -> Result<Theme> {
        let theme = Theme::from_toml(text)?;
        self.add_custom(theme.clone())?;
        Ok(theme)
    }

    /// Replace the custom theme list (used when loading from disk).
    pub fn set_custom(&mut self, themes: Vec<Theme>) {
        self.custom = themes;
    }

    /// Custom themes (for persistence).
    pub fn custom(&self) -> &[Theme] {
        &self.custom
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_builtin_themes_are_valid() {
        let themes = builtin_themes();
        assert!(themes.len() >= 18);
        let mut names = std::collections::BTreeSet::new();
        for mut t in themes {
            t.validate().unwrap_or_else(|e| panic!("{}: {e}", t.name));
            assert!(names.insert(t.name.clone()), "duplicate theme {}", t.name);
        }
    }

    #[test]
    fn css_contains_selectors_and_theme_values() {
        let mut t = theme(
            "Test",
            true,
            "#101010",
            "#202020",
            "#eeeeee",
            "#ff0000",
            &["#00ff00"],
        );
        t.corner_radius = 12.0;
        let css = t.to_css();
        assert!(css.contains(".amo-widget"));
        assert!(css.contains("#101010"));
        assert!(css.contains("border-radius: 12px"));
        assert!(css.contains("font-family: \"Cantarell, Sans\""));
    }

    #[test]
    fn css_injection_is_neutralized() {
        let mut t = theme(
            "Evil",
            true,
            "#101010",
            "#202020",
            "#eeeeee",
            "#ff0000",
            &["#00ff00"],
        );
        t.font_family = "Foo; } body { background: url(http://evil)".into();
        let css = t.to_css();
        assert!(!css.contains("evil"));
        assert!(!css.contains("url("));
        t.background = "red; } * { color: blue".into();
        let css = t.to_css();
        assert!(!css.contains("color: blue"));
    }

    #[test]
    fn validation_rejects_bad_colors_and_fonts() {
        let mut t = Theme {
            accent: "not-a-color".into(),
            ..Theme::default()
        };
        assert!(t.validate().is_err());
        let mut t = Theme {
            font_family: "x\"; } * { color: red".into(),
            ..Theme::default()
        };
        assert!(t.validate().is_err());
        let mut t = Theme {
            opacity: 50.0,
            padding: -5.0,
            ..Theme::default()
        };
        t.validate().unwrap();
        assert_eq!(t.opacity, 1.0);
        assert_eq!(t.padding, 0.0);
    }

    #[test]
    fn toml_roundtrip() {
        let t = theme_by_name("catppuccin").unwrap();
        let toml = t.to_toml().unwrap();
        let back = Theme::from_toml(&toml).unwrap();
        assert_eq!(t, back);
    }

    #[test]
    fn manager_operations() {
        let mut m = ThemeManager::new("nord");
        assert_eq!(m.active_name(), "Nord");
        m.set_active("dracula").unwrap();
        assert_eq!(m.active_name(), "Dracula");
        assert!(m.set_active("does-not-exist").is_err());
        let custom = theme(
            "Custom",
            true,
            "#111111",
            "#222222",
            "#dddddd",
            "#123456",
            &["#654321"],
        );
        m.add_custom(custom.clone()).unwrap();
        assert_eq!(m.custom_names(), vec!["Custom"]);
        m.set_active("Custom").unwrap();
        assert!(m.remove_custom("Custom"));
        assert_eq!(m.active_name(), "Dark");
        let exported = m.export("Nord").unwrap();
        let imported = m.import(&exported).unwrap();
        assert_eq!(imported.name, "Nord");
    }
}
