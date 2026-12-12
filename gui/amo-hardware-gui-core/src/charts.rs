//! Visualization geometry: turns metric history into renderer-agnostic shapes.
//!
//! The GTK layer maps [`Shape`] values to Cairo drawing calls; everything here
//! is pure math and can be unit tested without a display. Angles are radians,
//! with 0 at +X and increasing clockwise (screen coordinates, Y down).

use crate::widget::VisualizationKind;

/// A 2D point in widget coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    /// X coordinate.
    pub x: f64,
    /// Y coordinate.
    pub y: f64,
}

impl Point {
    /// Construct a point.
    pub fn new(x: f64, y: f64) -> Self {
        Point { x, y }
    }

    /// Euclidean distance.
    pub fn distance(&self, other: &Point) -> f64 {
        ((self.x - other.x).powi(2) + (self.y - other.y).powi(2)).sqrt()
    }
}

/// An axis-aligned rectangle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    /// Left.
    pub x: f64,
    /// Top.
    pub y: f64,
    /// Width.
    pub w: f64,
    /// Height.
    pub h: f64,
}

impl Rect {
    /// Construct a rectangle.
    pub fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
        Rect {
            x,
            y,
            w: w.max(0.0),
            h: h.max(0.0),
        }
    }

    /// Right edge.
    pub fn right(&self) -> f64 {
        self.x + self.w
    }

    /// Bottom edge.
    pub fn bottom(&self) -> f64 {
        self.y + self.h
    }

    /// Center point.
    pub fn center(&self) -> Point {
        Point::new(self.x + self.w / 2.0, self.y + self.h / 2.0)
    }

    /// Contains a point.
    pub fn contains(&self, p: Point) -> bool {
        p.x >= self.x && p.x <= self.right() && p.y >= self.y && p.y <= self.bottom()
    }
}

/// Numeric domain of a chart.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bounds {
    /// Minimum.
    pub min: f64,
    /// Maximum.
    pub max: f64,
}

impl Bounds {
    /// Normalized bounds (expanded when degenerate, finite).
    pub fn new(min: f64, max: f64) -> Self {
        let (min, max) = if min.is_finite() && max.is_finite() {
            if min > max {
                (max, min)
            } else {
                (min, max)
            }
        } else {
            (0.0, 1.0)
        };
        if (max - min).abs() < f64::EPSILON {
            let pad = if min.abs() > 1.0 {
                min.abs() * 0.1
            } else {
                1.0
            };
            Bounds {
                min: min - pad,
                max: max + pad,
            }
        } else {
            Bounds { min, max }
        }
    }

    /// Span.
    pub fn span(&self) -> f64 {
        self.max - self.min
    }

    /// Map a value to 0..1.
    pub fn normalize(&self, value: f64) -> f64 {
        if !value.is_finite() {
            return 0.0;
        }
        if self.span() <= 0.0 {
            return 0.0;
        }
        ((value - self.min) / self.span()).clamp(0.0, 1.0)
    }

    /// Bounds from values with optional overrides.
    pub fn from_values(
        values: &[f64],
        min_override: Option<f64>,
        max_override: Option<f64>,
    ) -> Self {
        let mut min = f64::INFINITY;
        let mut max = f64::NEG_INFINITY;
        for v in values {
            if v.is_finite() {
                min = min.min(*v);
                max = max.max(*v);
            }
        }
        if !min.is_finite() || !max.is_finite() {
            min = 0.0;
            max = 1.0;
        }
        Bounds::new(min_override.unwrap_or(min), max_override.unwrap_or(max))
    }

    /// Round bounds outward to "nice" numbers and return tick values.
    pub fn nice(&self, target_ticks: usize) -> (Bounds, Vec<f64>) {
        let target = target_ticks.max(2);
        let range = nice_number(self.span(), false);
        let step = nice_number(range / (target - 1) as f64, true);
        let min = (self.min / step).floor() * step;
        let max = (self.max / step).ceil() * step;
        let bounds = Bounds::new(min, max);
        let mut ticks = Vec::new();
        let mut v = min;
        let mut guard = 0;
        while v <= max + step * 0.5 && guard < 1000 {
            ticks.push(v);
            v += step;
            guard += 1;
        }
        (bounds, ticks)
    }
}

fn nice_number(range: f64, round: bool) -> f64 {
    if !range.is_finite() || range <= 0.0 {
        return 1.0;
    }
    let exp = range.log10().floor();
    let frac = range / 10f64.powf(exp);
    let nice = if round {
        if frac < 1.5 {
            1.0
        } else if frac < 3.0 {
            2.0
        } else if frac < 7.0 {
            5.0
        } else {
            10.0
        }
    } else if frac <= 1.0 {
        1.0
    } else if frac <= 2.0 {
        2.0
    } else if frac <= 5.0 {
        5.0
    } else {
        10.0
    };
    nice * 10f64.powf(exp)
}

/// One drawable primitive.
#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    /// Straight polyline.
    Polyline(Vec<Point>),
    /// Polyline to be smoothed by the renderer (Catmull-Rom).
    SmoothPolyline(Vec<Point>),
    /// Closed filled polygon.
    Polygon(Vec<Point>),
    /// Rectangle.
    Rect(Rect),
    /// Arc stroke.
    Arc {
        /// Center X.
        cx: f64,
        /// Center Y.
        cy: f64,
        /// Radius.
        radius: f64,
        /// Start angle (radians).
        start: f64,
        /// End angle (radians, may exceed start).
        end: f64,
        /// Stroke thickness.
        thickness: f64,
    },
    /// Filled ring segment.
    Wedge {
        /// Center X.
        cx: f64,
        /// Center Y.
        cy: f64,
        /// Inner radius.
        inner: f64,
        /// Outer radius.
        outer: f64,
        /// Start angle.
        start: f64,
        /// End angle.
        end: f64,
    },
    /// Straight segment.
    Line {
        /// Start.
        from: Point,
        /// End.
        to: Point,
    },
}

/// A shape plus style information.
#[derive(Debug, Clone, PartialEq)]
pub struct ChartShape {
    /// Geometry.
    pub shape: Shape,
    /// Palette slot (index into the widget colors).
    pub color_index: usize,
    /// Fill the shape instead of stroking it.
    pub fill: bool,
}

impl ChartShape {
    /// Construct a stroked shape.
    pub fn stroke(shape: Shape, color_index: usize) -> Self {
        ChartShape {
            shape,
            color_index,
            fill: false,
        }
    }

    /// Construct a filled shape.
    pub fn fill(shape: Shape, color_index: usize) -> Self {
        ChartShape {
            shape,
            color_index,
            fill: true,
        }
    }
}

/// Label anchor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LabelAnchor {
    /// Left aligned.
    Start,
    /// Centered.
    Middle,
    /// Right aligned.
    End,
}

/// A text label produced by the geometry engine.
#[derive(Debug, Clone, PartialEq)]
pub struct ChartLabel {
    /// Text.
    pub text: String,
    /// Anchor position.
    pub pos: Point,
    /// Alignment.
    pub anchor: LabelAnchor,
}

/// Output of [`compute`].
#[derive(Debug, Clone, PartialEq)]
pub struct ChartGeometry {
    /// Shapes in paint order.
    pub shapes: Vec<ChartShape>,
    /// Text labels.
    pub labels: Vec<ChartLabel>,
    /// Value domain.
    pub bounds: Bounds,
    /// Tick values.
    pub ticks: Vec<f64>,
}

impl ChartGeometry {
    /// Empty geometry.
    pub fn empty() -> Self {
        ChartGeometry {
            shapes: Vec::new(),
            labels: Vec::new(),
            bounds: Bounds::new(0.0, 1.0),
            ticks: Vec::new(),
        }
    }

    /// No drawable content.
    pub fn is_empty(&self) -> bool {
        self.shapes.is_empty()
    }
}

/// One named series of values.
#[derive(Debug, Clone, PartialEq)]
pub struct ChartSeries {
    /// Series name.
    pub label: String,
    /// Values, oldest first.
    pub values: Vec<f64>,
}

impl ChartSeries {
    /// Construct a series.
    pub fn new(label: impl Into<String>, values: Vec<f64>) -> Self {
        ChartSeries {
            label: label.into(),
            values,
        }
    }

    /// Last finite value.
    pub fn latest(&self) -> Option<f64> {
        self.values.iter().rev().copied().find(|v| v.is_finite())
    }

    /// Finite values only.
    pub fn finite(&self) -> impl Iterator<Item = f64> + '_ {
        self.values.iter().copied().filter(|v| v.is_finite())
    }
}

/// Rendering options shared by every visualization.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChartOptions {
    /// Inner padding.
    pub padding: f64,
    /// Draw grid lines.
    pub show_grid: bool,
    /// Draw tick labels.
    pub show_labels: bool,
    /// Stack series.
    pub stacked: bool,
    /// Horizontal orientation.
    pub horizontal: bool,
    /// Smooth lines.
    pub smooth: bool,
    /// Scale minimum override.
    pub min: Option<f64>,
    /// Scale maximum override.
    pub max: Option<f64>,
    /// Maximum points per series (older points are dropped).
    pub max_points: usize,
}

impl Default for ChartOptions {
    fn default() -> Self {
        ChartOptions {
            padding: 10.0,
            show_grid: true,
            show_labels: true,
            stacked: false,
            horizontal: false,
            smooth: false,
            min: None,
            max: None,
            max_points: 600,
        }
    }
}

impl ChartOptions {
    /// Compact options for small widgets.
    pub fn compact() -> Self {
        ChartOptions {
            padding: 4.0,
            show_grid: false,
            show_labels: false,
            ..Default::default()
        }
    }
}

/// Compute the geometry for a visualization.
pub fn compute(
    kind: VisualizationKind,
    series: &[ChartSeries],
    width: f64,
    height: f64,
    options: &ChartOptions,
) -> ChartGeometry {
    if !(width.is_finite() && height.is_finite())
        || width <= 1.0
        || height <= 1.0
        || series.is_empty()
    {
        return ChartGeometry::empty();
    }
    let trimmed: Vec<ChartSeries> = series
        .iter()
        .map(|s| {
            let start = s.values.len().saturating_sub(options.max_points.max(2));
            ChartSeries::new(s.label.clone(), s.values[start..].to_vec())
        })
        .collect();
    let values: Vec<f64> = trimmed.iter().flat_map(|s| s.finite()).collect();
    let bounds = Bounds::from_values(&values, options.min, options.max);
    let (plot_bounds, ticks) = if options.show_grid || options.show_labels {
        bounds.nice(5)
    } else {
        (bounds, Vec::new())
    };

    match kind {
        VisualizationKind::Line
        | VisualizationKind::MultiSeries
        | VisualizationKind::Sparkline
        | VisualizationKind::MiniGraph => {
            cartesian_lines(&trimmed, width, height, options, plot_bounds, ticks, false)
        }
        VisualizationKind::SmoothLine => {
            cartesian_lines(&trimmed, width, height, options, plot_bounds, ticks, true)
        }
        VisualizationKind::Area => {
            cartesian_area(&trimmed, width, height, options, plot_bounds, ticks, false)
        }
        VisualizationKind::StackedArea => {
            cartesian_area(&trimmed, width, height, options, plot_bounds, ticks, true)
        }
        VisualizationKind::Bar => cartesian_bars(
            &trimmed,
            width,
            height,
            options,
            plot_bounds,
            ticks,
            BarMode::Simple,
        ),
        VisualizationKind::HorizontalBar => cartesian_bars(
            &trimmed,
            width,
            height,
            options,
            plot_bounds,
            ticks,
            BarMode::Horizontal,
        ),
        VisualizationKind::GroupedBar => cartesian_bars(
            &trimmed,
            width,
            height,
            options,
            plot_bounds,
            ticks,
            BarMode::Grouped,
        ),
        VisualizationKind::StackedBar => cartesian_bars(
            &trimmed,
            width,
            height,
            options,
            plot_bounds,
            ticks,
            BarMode::Stacked,
        ),
        VisualizationKind::CircularProgress => {
            circular_progress(&trimmed, width, height, plot_bounds)
        }
        VisualizationKind::Donut => pie(&trimmed, width, height, true),
        VisualizationKind::Pie => pie(&trimmed, width, height, false),
        VisualizationKind::RadialGauge => {
            gauge(&trimmed, width, height, plot_bounds, 135.0, 405.0, true)
        }
        VisualizationKind::SemiGauge => {
            gauge(&trimmed, width, height, plot_bounds, 180.0, 360.0, true)
        }
        VisualizationKind::Speedometer => {
            gauge(&trimmed, width, height, plot_bounds, 150.0, 390.0, true)
        }
        VisualizationKind::Heatmap => heatmap(&trimmed, width, height, options),
        VisualizationKind::Histogram => histogram(&trimmed, width, height, options),
        VisualizationKind::ProgressBar => progress_bar(&trimmed, width, height, plot_bounds),
        VisualizationKind::Numeric
        | VisualizationKind::StatCard
        | VisualizationKind::Percentage
        | VisualizationKind::MinMaxAvg
        | VisualizationKind::Table
        | VisualizationKind::PerCoreGraphs
        | VisualizationKind::PerInterfaceGraphs
        | VisualizationKind::PerDriveIndicators => ChartGeometry {
            shapes: Vec::new(),
            labels: Vec::new(),
            bounds: plot_bounds,
            ticks,
        },
    }
}

fn plot_area(width: f64, height: f64, options: &ChartOptions) -> Rect {
    let pad = options.padding.max(0.0);
    Rect::new(
        pad,
        pad,
        (width - pad * 2.0).max(1.0),
        (height - pad * 2.0).max(1.0),
    )
}

fn x_at(index: usize, len: usize, area: Rect) -> f64 {
    if len <= 1 {
        area.x + area.w / 2.0
    } else {
        area.x + area.w * index as f64 / (len - 1) as f64
    }
}

fn y_at(value: f64, bounds: Bounds, area: Rect) -> f64 {
    area.bottom() - bounds.normalize(value) * area.h
}

fn grid_shapes(
    bounds: Bounds,
    ticks: &[f64],
    area: Rect,
    options: &ChartOptions,
    out: &mut ChartGeometry,
) {
    if options.show_grid {
        for tick in ticks {
            let y = y_at(*tick, bounds, area);
            out.shapes.push(ChartShape::stroke(
                Shape::Line {
                    from: Point::new(area.x, y),
                    to: Point::new(area.right(), y),
                },
                0,
            ));
        }
    }
    if options.show_labels {
        for tick in ticks {
            out.labels.push(ChartLabel {
                text: format_tick(*tick),
                pos: Point::new(area.x - 2.0, y_at(*tick, bounds, area)),
                anchor: LabelAnchor::End,
            });
        }
    }
}

fn format_tick(v: f64) -> String {
    if v.abs() >= 1000.0 {
        format!("{:.0}", v)
    } else if v.abs() >= 10.0 {
        format!("{v:.1}")
    } else {
        format!("{v:.2}")
    }
}

fn cartesian_lines(
    series: &[ChartSeries],
    width: f64,
    height: f64,
    options: &ChartOptions,
    bounds: Bounds,
    ticks: Vec<f64>,
    smooth: bool,
) -> ChartGeometry {
    let area = plot_area(width, height, options);
    let mut out = ChartGeometry {
        shapes: Vec::new(),
        labels: Vec::new(),
        bounds,
        ticks: ticks.clone(),
    };
    grid_shapes(bounds, &ticks, area, options, &mut out);
    for (i, s) in series.iter().enumerate() {
        let points: Vec<Point> = s
            .values
            .iter()
            .enumerate()
            .filter(|(_, v)| v.is_finite())
            .map(|(idx, v)| Point::new(x_at(idx, s.values.len(), area), y_at(*v, bounds, area)))
            .collect();
        if points.len() < 2 {
            if let Some(p) = points.first() {
                out.shapes.push(ChartShape::stroke(
                    Shape::Line {
                        from: Point::new(p.x, area.bottom()),
                        to: *p,
                    },
                    i,
                ));
            }
            continue;
        }
        if smooth {
            out.shapes
                .push(ChartShape::stroke(Shape::SmoothPolyline(points), i));
        } else {
            out.shapes
                .push(ChartShape::stroke(Shape::Polyline(points), i));
        }
    }
    out
}

fn cartesian_area(
    series: &[ChartSeries],
    width: f64,
    height: f64,
    options: &ChartOptions,
    bounds: Bounds,
    ticks: Vec<f64>,
    stacked: bool,
) -> ChartGeometry {
    let area = plot_area(width, height, options);
    let mut out = ChartGeometry {
        shapes: Vec::new(),
        labels: Vec::new(),
        bounds,
        ticks: ticks.clone(),
    };
    grid_shapes(bounds, &ticks, area, options, &mut out);
    let len = series.iter().map(|s| s.values.len()).max().unwrap_or(0);

    if stacked {
        let mut cumulative = vec![0.0f64; len];
        for s in series {
            let mut top = Vec::new();
            let mut bottom = Vec::new();
            for (idx, cum) in cumulative.iter_mut().enumerate() {
                let v = s
                    .values
                    .get(idx)
                    .copied()
                    .filter(|v| v.is_finite())
                    .unwrap_or(0.0);
                let base = *cum;
                let sum = base + v;
                *cum = sum;
                let x = x_at(idx, len, area);
                bottom.push(Point::new(x, y_at(base, bounds, area)));
                top.push(Point::new(x, y_at(sum, bounds, area)));
            }
            top.extend(bottom.into_iter().rev());
            out.shapes.push(ChartShape::fill(Shape::Polygon(top), 0));
        }
    } else {
        for (i, s) in series.iter().enumerate() {
            let mut points = Vec::new();
            for (idx, v) in s.values.iter().enumerate() {
                if !v.is_finite() {
                    continue;
                }
                points.push(Point::new(
                    x_at(idx, s.values.len(), area),
                    y_at(*v, bounds, area),
                ));
            }
            if points.len() < 2 {
                continue;
            }
            let mut polygon = points.clone();
            polygon.push(Point::new(points.last().unwrap().x, area.bottom()));
            polygon.push(Point::new(points[0].x, area.bottom()));
            out.shapes
                .push(ChartShape::fill(Shape::Polygon(polygon), i));
            out.shapes
                .push(ChartShape::stroke(Shape::Polyline(points), i));
        }
    }
    out
}

enum BarMode {
    Simple,
    Horizontal,
    Grouped,
    Stacked,
}

fn cartesian_bars(
    series: &[ChartSeries],
    width: f64,
    height: f64,
    options: &ChartOptions,
    bounds: Bounds,
    ticks: Vec<f64>,
    mode: BarMode,
) -> ChartGeometry {
    let area = plot_area(width, height, options);
    let mut out = ChartGeometry {
        shapes: Vec::new(),
        labels: Vec::new(),
        bounds,
        ticks: ticks.clone(),
    };
    grid_shapes(bounds, &ticks, area, options, &mut out);
    let len = series
        .iter()
        .map(|s| s.values.len())
        .max()
        .unwrap_or(0)
        .max(1);
    let series_count = series.len().max(1);
    let slot = match mode {
        BarMode::Horizontal => area.h / len as f64,
        _ => area.w / len as f64,
    };
    let gap = (slot * 0.15).clamp(0.5, 4.0);

    match mode {
        BarMode::Simple => {
            if let Some(s) = series.first() {
                for (idx, v) in s.values.iter().enumerate() {
                    if !v.is_finite() {
                        continue;
                    }
                    let x = area.x + slot * idx as f64;
                    let y = y_at(*v, bounds, area);
                    out.shapes.push(ChartShape::fill(
                        Shape::Rect(Rect::new(
                            x + gap,
                            y,
                            (slot - gap * 2.0).max(1.0),
                            (area.bottom() - y).max(0.0),
                        )),
                        0,
                    ));
                }
            }
        }
        BarMode::Horizontal => {
            if let Some(s) = series.first() {
                for (idx, v) in s.values.iter().enumerate() {
                    if !v.is_finite() {
                        continue;
                    }
                    let y = area.y + slot * idx as f64;
                    let w = bounds.normalize(*v) * area.w;
                    out.shapes.push(ChartShape::fill(
                        Shape::Rect(Rect::new(area.x, y + gap, w, (slot - gap * 2.0).max(1.0))),
                        0,
                    ));
                }
            }
        }
        BarMode::Grouped => {
            let bar_w = (slot - gap * 2.0) / series_count as f64;
            for (si, s) in series.iter().enumerate() {
                for (idx, v) in s.values.iter().enumerate() {
                    if !v.is_finite() {
                        continue;
                    }
                    let x = area.x + slot * idx as f64 + gap + bar_w * si as f64;
                    let y = y_at(*v, bounds, area);
                    out.shapes.push(ChartShape::fill(
                        Shape::Rect(Rect::new(
                            x,
                            y,
                            bar_w.max(1.0),
                            (area.bottom() - y).max(0.0),
                        )),
                        si,
                    ));
                }
            }
        }
        BarMode::Stacked => {
            let mut cumulative = vec![0.0f64; len];
            for (si, s) in series.iter().enumerate() {
                for (idx, v) in s.values.iter().enumerate() {
                    if !v.is_finite() {
                        continue;
                    }
                    let base = cumulative[idx];
                    cumulative[idx] += *v;
                    let y_top = y_at(cumulative[idx], bounds, area);
                    let y_base = y_at(base, bounds, area);
                    let x = area.x + slot * idx as f64;
                    out.shapes.push(ChartShape::fill(
                        Shape::Rect(Rect::new(
                            x + gap,
                            y_top,
                            (slot - gap * 2.0).max(1.0),
                            (y_base - y_top).max(0.0),
                        )),
                        si,
                    ));
                }
            }
        }
    }
    out
}

fn latest_values(series: &[ChartSeries]) -> Vec<f64> {
    series
        .iter()
        .filter_map(|s| s.latest())
        .filter(|v| v.is_finite() && *v >= 0.0)
        .collect()
}

fn circular_progress(
    series: &[ChartSeries],
    width: f64,
    height: f64,
    bounds: Bounds,
) -> ChartGeometry {
    let value = series.first().and_then(|s| s.latest()).unwrap_or(0.0);
    let fraction = bounds.normalize(value);
    let cx = width / 2.0;
    let cy = height / 2.0;
    let radius = (width.min(height) / 2.0 - 6.0).max(2.0);
    let thickness = (radius * 0.18).clamp(2.0, 12.0);
    let start = -std::f64::consts::FRAC_PI_2;
    let end = start + std::f64::consts::TAU * fraction;
    let mut out = ChartGeometry {
        shapes: vec![ChartShape::stroke(
            Shape::Arc {
                cx,
                cy,
                radius: radius - thickness / 2.0,
                start,
                end: start + std::f64::consts::TAU,
                thickness,
            },
            1,
        )],
        labels: Vec::new(),
        bounds,
        ticks: Vec::new(),
    };
    if fraction > 0.0001 {
        out.shapes.push(ChartShape::stroke(
            Shape::Arc {
                cx,
                cy,
                radius: radius - thickness / 2.0,
                start,
                end,
                thickness,
            },
            0,
        ));
    }
    out.labels.push(ChartLabel {
        text: format!("{value:.1}"),
        pos: Point::new(cx, cy),
        anchor: LabelAnchor::Middle,
    });
    out
}

fn pie_values(series: &[ChartSeries]) -> Vec<f64> {
    if series.len() == 1 {
        let values: Vec<f64> = series[0].finite().filter(|v| *v >= 0.0).collect();
        if values.len() > 1 {
            return values
                .into_iter()
                .rev()
                .take(12)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect();
        }
    }
    latest_values(series)
}

fn pie(series: &[ChartSeries], width: f64, height: f64, donut: bool) -> ChartGeometry {
    let values = pie_values(series);
    let total: f64 = values.iter().sum();
    let cx = width / 2.0;
    let cy = height / 2.0;
    let outer = (width.min(height) / 2.0 - 4.0).max(2.0);
    let inner = if donut { outer * 0.6 } else { 0.0 };
    let mut out = ChartGeometry {
        shapes: Vec::new(),
        labels: Vec::new(),
        bounds: Bounds::new(0.0, total.max(1.0)),
        ticks: Vec::new(),
    };
    if total <= 0.0 {
        out.shapes.push(ChartShape::fill(
            Shape::Wedge {
                cx,
                cy,
                inner,
                outer,
                start: 0.0,
                end: std::f64::consts::TAU,
            },
            1,
        ));
        return out;
    }
    let mut angle = -std::f64::consts::FRAC_PI_2;
    for (i, v) in values.iter().enumerate() {
        let sweep = v / total * std::f64::consts::TAU;
        if sweep <= 0.0 {
            continue;
        }
        out.shapes.push(ChartShape::fill(
            Shape::Wedge {
                cx,
                cy,
                inner,
                outer,
                start: angle,
                end: angle + sweep,
            },
            i,
        ));
        angle += sweep;
    }
    out
}

fn gauge(
    series: &[ChartSeries],
    width: f64,
    height: f64,
    bounds: Bounds,
    start_deg: f64,
    end_deg: f64,
    ticks: bool,
) -> ChartGeometry {
    let value = series.first().and_then(|s| s.latest()).unwrap_or(0.0);
    let fraction = bounds.normalize(value);
    let cx = width / 2.0;
    let cy = height * 0.62;
    let radius = (width.min(height * 1.4) / 2.0 - 8.0).max(2.0);
    let thickness = (radius * 0.16).clamp(2.0, 14.0);
    let start = start_deg.to_radians();
    let end = end_deg.to_radians();
    let value_end = start + (end - start) * fraction;
    let mut out = ChartGeometry {
        shapes: vec![ChartShape::stroke(
            Shape::Arc {
                cx,
                cy,
                radius: radius - thickness / 2.0,
                start,
                end,
                thickness,
            },
            1,
        )],
        labels: Vec::new(),
        bounds,
        ticks: Vec::new(),
    };
    if fraction > 0.0001 {
        out.shapes.push(ChartShape::stroke(
            Shape::Arc {
                cx,
                cy,
                radius: radius - thickness / 2.0,
                start,
                end: value_end,
                thickness,
            },
            0,
        ));
    }
    if ticks {
        let tick_count = 9;
        for i in 0..=tick_count {
            let angle = start + (end - start) * i as f64 / tick_count as f64;
            let inner = radius + 2.0;
            let outer = inner + 5.0;
            out.shapes.push(ChartShape::stroke(
                Shape::Line {
                    from: Point::new(cx + inner * angle.cos(), cy + inner * angle.sin()),
                    to: Point::new(cx + outer * angle.cos(), cy + outer * angle.sin()),
                },
                2,
            ));
        }
    }
    out.labels.push(ChartLabel {
        text: format!("{value:.1}"),
        pos: Point::new(cx, cy - radius * 0.15),
        anchor: LabelAnchor::Middle,
    });
    out
}

fn heatmap(
    series: &[ChartSeries],
    width: f64,
    height: f64,
    options: &ChartOptions,
) -> ChartGeometry {
    let values: Vec<f64> = series
        .first()
        .map(|s| s.finite().collect())
        .unwrap_or_default();
    let mut out = ChartGeometry::empty();
    if values.is_empty() {
        return out;
    }
    let area = plot_area(width, height, options);
    let cols = (values.len() as f64).sqrt().ceil().max(1.0) as usize;
    let rows = values.len().div_ceil(cols);
    let cw = area.w / cols as f64;
    let ch = area.h / rows.max(1) as f64;
    let bounds = Bounds::from_values(&values, options.min, options.max);
    out.bounds = bounds;
    for (i, v) in values.iter().enumerate() {
        let col = i % cols;
        let row = i / cols;
        let intensity = bounds.normalize(*v);
        let bucket = ((1.0 - intensity) * 4.0).floor().clamp(0.0, 4.0) as usize;
        out.shapes.push(ChartShape::fill(
            Shape::Rect(Rect::new(
                area.x + col as f64 * cw,
                area.y + row as f64 * ch,
                (cw - 1.0).max(1.0),
                (ch - 1.0).max(1.0),
            )),
            bucket,
        ));
    }
    out
}

fn histogram(
    series: &[ChartSeries],
    width: f64,
    height: f64,
    options: &ChartOptions,
) -> ChartGeometry {
    let values: Vec<f64> = series.iter().flat_map(|s| s.finite()).collect();
    if values.is_empty() {
        return ChartGeometry::empty();
    }
    let area = plot_area(width, height, options);
    let bounds = Bounds::from_values(&values, options.min, options.max);
    let bins = 12usize;
    let mut counts = vec![0u64; bins];
    for v in &values {
        let idx = (bounds.normalize(*v) * (bins - 1) as f64).round() as usize;
        counts[idx.min(bins - 1)] += 1;
    }
    let max_count = counts.iter().copied().max().unwrap_or(1) as f64;
    let mut out = ChartGeometry {
        shapes: Vec::new(),
        labels: Vec::new(),
        bounds,
        ticks: Vec::new(),
    };
    let bw = area.w / bins as f64;
    for (i, c) in counts.iter().enumerate() {
        let h = *c as f64 / max_count * area.h;
        out.shapes.push(ChartShape::fill(
            Shape::Rect(Rect::new(
                area.x + i as f64 * bw,
                area.bottom() - h,
                (bw - 1.0).max(1.0),
                h,
            )),
            0,
        ));
    }
    out
}

fn progress_bar(series: &[ChartSeries], width: f64, height: f64, bounds: Bounds) -> ChartGeometry {
    let value = series.first().and_then(|s| s.latest()).unwrap_or(0.0);
    let fraction = bounds.normalize(value);
    let bar_h = (height * 0.5).clamp(6.0, 18.0);
    let y = (height - bar_h) / 2.0;
    let mut out = ChartGeometry {
        shapes: vec![ChartShape::fill(
            Shape::Rect(Rect::new(0.0, y, width, bar_h)),
            1,
        )],
        labels: Vec::new(),
        bounds,
        ticks: Vec::new(),
    };
    if fraction > 0.0 {
        out.shapes.push(ChartShape::fill(
            Shape::Rect(Rect::new(0.0, y, width * fraction, bar_h)),
            0,
        ));
    }
    out.labels.push(ChartLabel {
        text: format!("{:.1}%", fraction * 100.0),
        pos: Point::new(width / 2.0, y - 2.0),
        anchor: LabelAnchor::Middle,
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widget::VisualizationKind;

    fn series() -> Vec<ChartSeries> {
        vec![
            ChartSeries::new("cpu", vec![10.0, 20.0, 15.0, 30.0, 25.0]),
            ChartSeries::new("mem", vec![40.0, 35.0, 50.0, 45.0, 60.0]),
        ]
    }

    #[test]
    fn nice_bounds_and_ticks() {
        let b = Bounds::new(3.0, 97.0);
        let (nice, ticks) = b.nice(5);
        assert!(nice.min <= 3.0);
        assert!(nice.max >= 97.0);
        assert!(ticks.len() >= 2);
        for t in &ticks {
            assert!(*t >= nice.min - 1e-9 && *t <= nice.max + 1e-9);
        }
    }

    #[test]
    fn degenerate_bounds_are_expanded() {
        let b = Bounds::new(5.0, 5.0);
        assert!(b.max > b.min);
        assert_eq!(b.normalize(5.0), 0.5);
        let b = Bounds::new(f64::NAN, 1.0);
        assert!(b.min.is_finite() && b.max.is_finite());
    }

    #[test]
    fn line_points_stay_inside_plot_area() {
        let geo = compute(
            VisualizationKind::Line,
            &series(),
            400.0,
            200.0,
            &ChartOptions::default(),
        );
        assert!(!geo.shapes.is_empty());
        for shape in &geo.shapes {
            if let Shape::Polyline(points) = &shape.shape {
                for p in points {
                    assert!(p.x >= 0.0 && p.x <= 400.0);
                    assert!(p.y >= 0.0 && p.y <= 200.0);
                }
            }
        }
    }

    #[test]
    fn area_polygon_is_closed_to_baseline() {
        let geo = compute(
            VisualizationKind::Area,
            &series(),
            300.0,
            150.0,
            &ChartOptions::default(),
        );
        let polygons: Vec<&Shape> = geo
            .shapes
            .iter()
            .filter(|s| s.fill)
            .map(|s| &s.shape)
            .collect();
        assert!(!polygons.is_empty());
        if let Shape::Polygon(points) = polygons[0] {
            let first = points.first().unwrap();
            let last = points.last().unwrap();
            assert!((first.x - last.x).abs() < 1e-9);
            assert!(last.y >= first.y);
        }
    }

    #[test]
    fn stacked_area_is_cumulative() {
        let geo = compute(
            VisualizationKind::StackedArea,
            &series(),
            300.0,
            150.0,
            &ChartOptions::default(),
        );
        let fills = geo.shapes.iter().filter(|s| s.fill).count();
        assert_eq!(fills, 2);
    }

    #[test]
    fn bars_have_expected_counts() {
        let one = vec![ChartSeries::new("a", vec![1.0, 2.0, 3.0])];
        let geo = compute(
            VisualizationKind::Bar,
            &one,
            300.0,
            150.0,
            &ChartOptions::default(),
        );
        assert_eq!(
            geo.shapes
                .iter()
                .filter(|s| matches!(s.shape, Shape::Rect(_)))
                .count(),
            3
        );
        let geo = compute(
            VisualizationKind::GroupedBar,
            &series(),
            300.0,
            150.0,
            &ChartOptions::default(),
        );
        assert_eq!(
            geo.shapes
                .iter()
                .filter(|s| matches!(s.shape, Shape::Rect(_)))
                .count(),
            10
        );
        let geo = compute(
            VisualizationKind::StackedBar,
            &series(),
            300.0,
            150.0,
            &ChartOptions::default(),
        );
        assert_eq!(
            geo.shapes
                .iter()
                .filter(|s| matches!(s.shape, Shape::Rect(_)))
                .count(),
            10
        );
        let geo = compute(
            VisualizationKind::HorizontalBar,
            &series(),
            300.0,
            150.0,
            &ChartOptions::default(),
        );
        assert_eq!(
            geo.shapes
                .iter()
                .filter(|s| matches!(s.shape, Shape::Rect(_)))
                .count(),
            5
        );
    }

    #[test]
    fn pie_wedges_cover_full_circle() {
        let s = vec![
            ChartSeries::new("a", vec![1.0]),
            ChartSeries::new("b", vec![3.0]),
        ];
        let geo = compute(
            VisualizationKind::Pie,
            &s,
            200.0,
            200.0,
            &ChartOptions::default(),
        );
        let wedges: Vec<(f64, f64)> = geo
            .shapes
            .iter()
            .filter_map(|s| match s.shape {
                Shape::Wedge { start, end, .. } => Some((start, end)),
                _ => None,
            })
            .collect();
        assert_eq!(wedges.len(), 2);
        let total: f64 = wedges.iter().map(|(a, b)| b - a).sum();
        assert!((total - std::f64::consts::TAU).abs() < 1e-9);
    }

    #[test]
    fn donut_has_inner_radius() {
        let s = vec![ChartSeries::new("a", vec![50.0])];
        let geo = compute(
            VisualizationKind::Donut,
            &s,
            200.0,
            200.0,
            &ChartOptions::default(),
        );
        match &geo.shapes[0].shape {
            Shape::Wedge { inner, outer, .. } => {
                assert!(*inner > 0.0);
                assert!(inner < outer);
            }
            other => panic!("unexpected shape {other:?}"),
        }
    }

    #[test]
    fn gauges_produce_arcs() {
        for kind in [
            VisualizationKind::RadialGauge,
            VisualizationKind::SemiGauge,
            VisualizationKind::Speedometer,
        ] {
            let s = vec![ChartSeries::new("cpu", vec![50.0])];
            let geo = compute(kind, &s, 200.0, 150.0, &ChartOptions::default());
            let arcs = geo
                .shapes
                .iter()
                .filter(|sh| matches!(sh.shape, Shape::Arc { .. }))
                .count();
            assert!(arcs >= 2, "{kind:?} should draw a track and a value arc");
        }
    }

    #[test]
    fn histogram_bins_all_values() {
        let s = vec![ChartSeries::new("a", (0..100).map(|v| v as f64).collect())];
        let geo = compute(
            VisualizationKind::Histogram,
            &s,
            300.0,
            150.0,
            &ChartOptions::default(),
        );
        assert_eq!(geo.shapes.len(), 12);
    }

    #[test]
    fn heatmap_cells_cover_values() {
        let s = vec![ChartSeries::new("a", (0..16).map(|v| v as f64).collect())];
        let geo = compute(
            VisualizationKind::Heatmap,
            &s,
            160.0,
            160.0,
            &ChartOptions::default(),
        );
        assert_eq!(geo.shapes.len(), 16);
        for shape in &geo.shapes {
            assert!(shape.color_index <= 4);
        }
    }

    #[test]
    fn progress_bar_fills_proportionally() {
        let s = vec![ChartSeries::new("a", vec![80.0])];
        let options = ChartOptions {
            min: Some(0.0),
            max: Some(100.0),
            ..Default::default()
        };
        let geo = compute(VisualizationKind::ProgressBar, &s, 200.0, 20.0, &options);
        let rects: Vec<Rect> = geo
            .shapes
            .iter()
            .filter_map(|s| match s.shape {
                Shape::Rect(r) => Some(r),
                _ => None,
            })
            .collect();
        assert_eq!(rects.len(), 2);
        assert!((rects[1].w - 160.0).abs() < 1e-6);
    }

    #[test]
    fn degenerate_inputs_never_panic() {
        let cases = vec![
            Vec::new(),
            vec![ChartSeries::new("nan", vec![f64::NAN, f64::INFINITY])],
            vec![ChartSeries::new("flat", vec![42.0; 3])],
            vec![ChartSeries::new("one", vec![1.0])],
        ];
        for kind in VisualizationKind::ALL {
            for s in &cases {
                let geo = compute(*kind, s, 100.0, 50.0, &ChartOptions::default());
                let _ = geo.is_empty();
            }
            let _ = compute(*kind, &series(), 0.0, 0.0, &ChartOptions::default());
        }
    }

    #[test]
    fn max_points_trims_history() {
        let s = vec![ChartSeries::new("a", (0..1000).map(|v| v as f64).collect())];
        let options = ChartOptions {
            max_points: 50,
            ..Default::default()
        };
        let geo = compute(VisualizationKind::Line, &s, 200.0, 100.0, &options);
        if let Some(ChartShape {
            shape: Shape::Polyline(points),
            ..
        }) = geo.shapes.last()
        {
            assert_eq!(points.len(), 50);
        }
    }
}
