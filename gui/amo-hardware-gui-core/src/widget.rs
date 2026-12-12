//! Widget model: independent, configurable dashboard widgets bound to a
//! hardware metric, with their own visualization, colors and geometry.

use crate::metric::MetricId;
use serde::{Deserialize, Serialize};

/// Stable widget identifier (unique inside a dashboard).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct WidgetId(pub u64);

/// Visualization style of a widget.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VisualizationKind {
    /// Line chart.
    Line,
    /// Smoothed line chart.
    SmoothLine,
    /// Filled area chart.
    Area,
    /// Stacked area chart.
    StackedArea,
    /// Vertical bars.
    Bar,
    /// Horizontal bars.
    HorizontalBar,
    /// Grouped bars (one group per sample, one bar per series).
    GroupedBar,
    /// Stacked bars.
    StackedBar,
    /// Circular progress ring.
    CircularProgress,
    /// Donut chart.
    Donut,
    /// Pie chart.
    Pie,
    /// Radial gauge (270°).
    RadialGauge,
    /// Semi-circular gauge.
    SemiGauge,
    /// Speedometer-style gauge.
    Speedometer,
    /// Sparkline.
    Sparkline,
    /// Heatmap.
    Heatmap,
    /// Histogram.
    Histogram,
    /// Several series on one plot.
    MultiSeries,
    /// Large numeric indicator.
    Numeric,
    /// Small statistical card.
    StatCard,
    /// Percentage indicator.
    Percentage,
    /// Progress bar.
    ProgressBar,
    /// Mini graph.
    MiniGraph,
    /// Minimum / maximum / average card.
    MinMaxAvg,
    /// Table of values.
    Table,
    /// One graph per CPU core.
    PerCoreGraphs,
    /// One graph per network interface.
    PerInterfaceGraphs,
    /// One indicator per drive.
    PerDriveIndicators,
}

impl VisualizationKind {
    /// All variants, in a sensible UI order.
    pub const ALL: &'static [VisualizationKind] = &[
        VisualizationKind::Line,
        VisualizationKind::SmoothLine,
        VisualizationKind::Area,
        VisualizationKind::StackedArea,
        VisualizationKind::Bar,
        VisualizationKind::HorizontalBar,
        VisualizationKind::GroupedBar,
        VisualizationKind::StackedBar,
        VisualizationKind::CircularProgress,
        VisualizationKind::Donut,
        VisualizationKind::Pie,
        VisualizationKind::RadialGauge,
        VisualizationKind::SemiGauge,
        VisualizationKind::Speedometer,
        VisualizationKind::Sparkline,
        VisualizationKind::Heatmap,
        VisualizationKind::Histogram,
        VisualizationKind::MultiSeries,
        VisualizationKind::Numeric,
        VisualizationKind::StatCard,
        VisualizationKind::Percentage,
        VisualizationKind::ProgressBar,
        VisualizationKind::MiniGraph,
        VisualizationKind::MinMaxAvg,
        VisualizationKind::Table,
        VisualizationKind::PerCoreGraphs,
        VisualizationKind::PerInterfaceGraphs,
        VisualizationKind::PerDriveIndicators,
    ];

    /// Human readable name.
    pub fn label(self) -> &'static str {
        match self {
            VisualizationKind::Line => "Line chart",
            VisualizationKind::SmoothLine => "Smooth line",
            VisualizationKind::Area => "Area chart",
            VisualizationKind::StackedArea => "Stacked area",
            VisualizationKind::Bar => "Bar chart",
            VisualizationKind::HorizontalBar => "Horizontal bar",
            VisualizationKind::GroupedBar => "Grouped bar",
            VisualizationKind::StackedBar => "Stacked bar",
            VisualizationKind::CircularProgress => "Circular progress",
            VisualizationKind::Donut => "Donut",
            VisualizationKind::Pie => "Pie chart",
            VisualizationKind::RadialGauge => "Radial gauge",
            VisualizationKind::SemiGauge => "Semi gauge",
            VisualizationKind::Speedometer => "Speedometer",
            VisualizationKind::Sparkline => "Sparkline",
            VisualizationKind::Heatmap => "Heatmap",
            VisualizationKind::Histogram => "Histogram",
            VisualizationKind::MultiSeries => "Multi series",
            VisualizationKind::Numeric => "Numeric",
            VisualizationKind::StatCard => "Stat card",
            VisualizationKind::Percentage => "Percentage",
            VisualizationKind::ProgressBar => "Progress bar",
            VisualizationKind::MiniGraph => "Mini graph",
            VisualizationKind::MinMaxAvg => "Min / max / avg",
            VisualizationKind::Table => "Table",
            VisualizationKind::PerCoreGraphs => "Per-core graphs",
            VisualizationKind::PerInterfaceGraphs => "Per-interface graphs",
            VisualizationKind::PerDriveIndicators => "Per-drive indicators",
        }
    }

    /// True when the kind is drawn by the chart renderer.
    pub fn is_chart(self) -> bool {
        !matches!(
            self,
            VisualizationKind::Numeric
                | VisualizationKind::StatCard
                | VisualizationKind::Percentage
                | VisualizationKind::MinMaxAvg
                | VisualizationKind::Table
                | VisualizationKind::PerCoreGraphs
                | VisualizationKind::PerInterfaceGraphs
                | VisualizationKind::PerDriveIndicators
        )
    }
}

/// Position and size of a widget in dashboard coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WidgetLayout {
    /// Left position.
    pub x: i32,
    /// Top position.
    pub y: i32,
    /// Width.
    pub width: i32,
    /// Height.
    pub height: i32,
}

impl WidgetLayout {
    /// Recommended minimum widget size.
    pub const MIN_WIDTH: i32 = 140;
    /// Recommended minimum widget height.
    pub const MIN_HEIGHT: i32 = 90;

    /// Build a layout with minimum sizes enforced.
    pub fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        WidgetLayout {
            x: x.max(0),
            y: y.max(0),
            width: width.max(Self::MIN_WIDTH),
            height: height.max(Self::MIN_HEIGHT),
        }
    }

    /// Right edge.
    pub fn right(&self) -> i32 {
        self.x + self.width
    }

    /// Bottom edge.
    pub fn bottom(&self) -> i32 {
        self.y + self.height
    }

    /// Intersection area with another layout.
    pub fn intersection_area(&self, other: &WidgetLayout) -> i32 {
        let w = (self.right().min(other.right()) - self.x.max(other.x)).max(0);
        let h = (self.bottom().min(other.bottom()) - self.y.max(other.y)).max(0);
        w * h
    }

    /// Overlap test.
    pub fn overlaps(&self, other: &WidgetLayout) -> bool {
        self.intersection_area(other) > 0
    }

    /// Clamp inside a canvas, keeping the minimum size and shrinking only if
    /// the canvas itself is smaller.
    pub fn clamp_to(&mut self, canvas_width: i32, canvas_height: i32) {
        let cw = canvas_width.max(Self::MIN_WIDTH);
        let ch = canvas_height.max(Self::MIN_HEIGHT);
        self.width = self.width.clamp(Self::MIN_WIDTH, cw);
        self.height = self.height.clamp(Self::MIN_HEIGHT, ch);
        self.x = self.x.clamp(0, (cw - self.width).max(0));
        self.y = self.y.clamp(0, (ch - self.height).max(0));
    }

    /// Snap edges to a grid.
    pub fn snapped(&self, grid: i32) -> WidgetLayout {
        if grid <= 1 {
            return *self;
        }
        let snap = |v: i32| ((v as f64 / grid as f64).round() as i32) * grid;
        WidgetLayout {
            x: snap(self.x).max(0),
            y: snap(self.y).max(0),
            width: snap(self.width).max(WidgetLayout::MIN_WIDTH),
            height: snap(self.height).max(WidgetLayout::MIN_HEIGHT),
        }
    }
}

/// Complete configuration of one widget.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WidgetConfig {
    /// Unique id inside the dashboard.
    pub id: WidgetId,
    /// User-visible title.
    pub title: String,
    /// Primary metric.
    pub metric: MetricId,
    /// Extra metrics for multi-series widgets.
    #[serde(default)]
    pub extra_metrics: Vec<MetricId>,
    /// Visualization style.
    pub visualization: VisualizationKind,
    /// Series colors as CSS hex strings.
    #[serde(default)]
    pub colors: Vec<String>,
    /// Widget background override.
    #[serde(default)]
    pub background: Option<String>,
    /// Text color override.
    #[serde(default)]
    pub text_color: Option<String>,
    /// Optional custom label.
    #[serde(default)]
    pub label: Option<String>,
    /// Optional unit override (display only).
    #[serde(default)]
    pub unit_override: Option<String>,
    /// Fixed scale minimum.
    #[serde(default)]
    pub min: Option<f64>,
    /// Fixed scale maximum.
    #[serde(default)]
    pub max: Option<f64>,
    /// Enable animations for this widget.
    #[serde(default = "default_true")]
    pub animation: bool,
    /// Show min/max/avg statistics.
    #[serde(default)]
    pub show_stats: bool,
    /// History length used by this widget.
    #[serde(default = "default_history")]
    pub history_len: usize,
    /// Whether the widget is visible.
    #[serde(default = "default_true")]
    pub visible: bool,
    /// Geometry.
    pub layout: WidgetLayout,
    /// Sample every N updates (1 = every update).
    #[serde(default = "default_one")]
    pub refresh_divisor: u32,
}

fn default_true() -> bool {
    true
}

fn default_one() -> u32 {
    1
}

fn default_history() -> usize {
    180
}

impl WidgetConfig {
    /// Create a widget for a metric with a sensible default visualization.
    pub fn new(id: WidgetId, metric: MetricId) -> Self {
        let visualization = default_visualization(&metric);
        WidgetConfig {
            id,
            title: metric.label(),
            colors: Vec::new(),
            background: None,
            text_color: None,
            label: None,
            unit_override: None,
            min: None,
            max: None,
            animation: true,
            show_stats: false,
            history_len: default_history(),
            visible: true,
            refresh_divisor: 1,
            extra_metrics: Vec::new(),
            metric,
            visualization,
            layout: WidgetLayout::new(0, 0, 320, 180),
        }
    }

    /// Set the layout.
    pub fn with_layout(mut self, layout: WidgetLayout) -> Self {
        self.layout = layout;
        self
    }

    /// Set the visualization.
    pub fn with_visualization(mut self, visualization: VisualizationKind) -> Self {
        self.visualization = visualization;
        self
    }

    /// Set the title.
    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    /// Set the color palette.
    pub fn with_colors(mut self, colors: Vec<String>) -> Self {
        self.colors = colors;
        self
    }

    /// Duplicate the widget with a new id.
    pub fn duplicate(&self, id: WidgetId) -> Self {
        let mut copy = self.clone();
        copy.id = id;
        copy.title = format!("{} (copy)", self.title);
        copy.layout.x += 16;
        copy.layout.y += 16;
        copy
    }

    /// Reset appearance to defaults while keeping id, metric and layout.
    pub fn reset_appearance(&mut self) {
        let id = self.id;
        let metric = self.metric.clone();
        let layout = self.layout;
        *self = WidgetConfig::new(id, metric).with_layout(layout);
    }

    /// Basic validation and normalization.
    pub fn validate(&mut self) {
        self.history_len = self.history_len.clamp(10, 2000);
        self.refresh_divisor = self.refresh_divisor.clamp(1, 60);
        if self.title.trim().is_empty() {
            self.title = self.metric.label();
        }
        if let (Some(min), Some(max)) = (self.min, self.max) {
            if min >= max {
                self.max = None;
            }
        }
        if self.colors.len() > 16 {
            self.colors.truncate(16);
        }
    }
}

/// Pick a useful default visualization for a metric.
pub fn default_visualization(metric: &MetricId) -> VisualizationKind {
    let key = metric.key();
    if key.ends_with(".temp") || key == "cpu.temp" {
        VisualizationKind::RadialGauge
    } else if key.contains("vram") || key == "mem.used_pct" {
        VisualizationKind::CircularProgress
    } else if key.starts_with("net/") {
        VisualizationKind::Area
    } else if key.starts_with("storage/") {
        VisualizationKind::ProgressBar
    } else if key.starts_with("gpu.") && key.ends_with(".util") {
        VisualizationKind::Bar
    } else if key.starts_with("cpu.core.") {
        VisualizationKind::Sparkline
    } else if key.ends_with(".power") || key.contains("power") {
        VisualizationKind::Bar
    } else if key.ends_with(".usage") || key.ends_with(".util") {
        VisualizationKind::Line
    } else if key.starts_with("sensor/") || key == "system.uptime" {
        VisualizationKind::Numeric
    } else {
        VisualizationKind::Line
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_clamps_and_snaps() {
        let mut l = WidgetLayout::new(-10, -5, 10, 10);
        assert_eq!(l.x, 0);
        assert_eq!(l.width, WidgetLayout::MIN_WIDTH);
        l.clamp_to(800, 600);
        assert!(l.right() <= 800 && l.bottom() <= 600);
        let s = WidgetLayout::new(13, 27, 301, 191).snapped(16);
        assert_eq!((s.x, s.y), (16, 32));
        assert_eq!(s.width % 16, 0);
    }

    #[test]
    fn overlap_detection() {
        let a = WidgetLayout::new(0, 0, 200, 100);
        let b = WidgetLayout::new(100, 50, 200, 100);
        let c = WidgetLayout::new(300, 0, 100, 100);
        assert!(a.overlaps(&b));
        assert!(!a.overlaps(&c));
        assert_eq!(a.intersection_area(&b), 100 * 50);
    }

    #[test]
    fn widget_duplication_gets_new_id() {
        let w = WidgetConfig::new(WidgetId(1), MetricId::cpu_usage());
        let d = w.duplicate(WidgetId(2));
        assert_eq!(d.id, WidgetId(2));
        assert_eq!(d.metric, w.metric);
        assert_ne!(d.layout, w.layout);
    }

    #[test]
    fn defaults_match_metric_semantics() {
        assert_eq!(
            default_visualization(&MetricId::cpu_usage()),
            VisualizationKind::Line
        );
        assert_eq!(
            default_visualization(&MetricId::cpu_temperature()),
            VisualizationKind::RadialGauge
        );
        assert_eq!(
            default_visualization(&MetricId::gpu(0, "util")),
            VisualizationKind::Bar
        );
        assert_eq!(
            default_visualization(&MetricId::network("eth0", "down")),
            VisualizationKind::Area
        );
        assert_eq!(
            default_visualization(&MetricId::storage("sda", "util")),
            VisualizationKind::ProgressBar
        );
    }

    #[test]
    fn validation_normalizes() {
        let mut w = WidgetConfig::new(WidgetId(1), MetricId::cpu_usage());
        w.title = "  ".into();
        w.history_len = 1;
        w.min = Some(10.0);
        w.max = Some(5.0);
        w.validate();
        assert_eq!(w.title, "CPU Usage");
        assert_eq!(w.history_len, 10);
        assert_eq!(w.max, None);
    }
}
