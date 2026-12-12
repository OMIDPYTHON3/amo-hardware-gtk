//! Cairo renderer for [`ChartGeometry`].
//!
//! All layout math lives in the core crate; this file only maps shapes to
//! Cairo calls. Invalid colors fall back to the theme accent.
//!
//! Cairo drawing calls return a status that is irrelevant inside a GTK draw
//! callback (the context is short-lived), so unused statuses are allowed here.
#![allow(unused_must_use)]

use amo_hardware_gui_core::charts::{ChartGeometry, ChartLabel, ChartShape, LabelAnchor, Shape};
use amo_hardware_gui_core::theme::Theme;
use cairo::{Context, FontSlant, FontWeight, LineCap};

/// Style inputs for a chart.
pub struct ChartStyle<'a> {
    /// Active theme.
    pub theme: &'a Theme,
    /// Widget palette (may be empty).
    pub colors: &'a [String],
    /// Label font size.
    pub font_size: f64,
}

impl<'a> ChartStyle<'a> {
    /// Style from a theme with the widget's own palette.
    pub fn new(theme: &'a Theme, colors: &'a [String]) -> Self {
        ChartStyle {
            theme,
            colors,
            font_size: 9.0,
        }
    }

    fn color(&self, index: usize) -> (f64, f64, f64, f64) {
        // usize::MAX marks grid lines in the geometry.
        if index == usize::MAX {
            return parse_hex_color(&self.theme.grid_color).unwrap_or((1.0, 1.0, 1.0, 0.08));
        }
        if !self.colors.is_empty() {
            let c = &self.colors[index % self.colors.len()];
            if let Some(rgba) = parse_hex_color(c) {
                return rgba;
            }
        }
        parse_hex_color(self.theme.chart_color(index)).unwrap_or((0.2, 0.5, 0.9, 1.0))
    }
}

/// Parse `#RGB`, `#RGBA`, `#RRGGBB` or `#RRGGBBAA` into RGBA in 0..=1.
pub fn parse_hex_color(value: &str) -> Option<(f64, f64, f64, f64)> {
    let hex = value.strip_prefix('#')?;
    let digits: Vec<u8> = hex
        .chars()
        .map(|c| c.to_digit(16).map(|d| d as u8))
        .collect::<Option<_>>()?;
    let (r, g, b, a) = match digits.len() {
        3 => (digits[0] * 17, digits[1] * 17, digits[2] * 17, 255),
        4 => (
            digits[0] * 17,
            digits[1] * 17,
            digits[2] * 17,
            digits[3] * 17,
        ),
        6 => (
            digits[0] * 16 + digits[1],
            digits[2] * 16 + digits[3],
            digits[4] * 16 + digits[5],
            255,
        ),
        8 => (
            digits[0] * 16 + digits[1],
            digits[2] * 16 + digits[3],
            digits[4] * 16 + digits[5],
            digits[6] * 16 + digits[7],
        ),
        _ => return None,
    };
    Some((
        r as f64 / 255.0,
        g as f64 / 255.0,
        b as f64 / 255.0,
        a as f64 / 255.0,
    ))
}

/// Render a chart geometry.
pub fn draw(cr: &Context, geometry: &ChartGeometry, style: &ChartStyle<'_>) {
    for shape in &geometry.shapes {
        draw_shape(cr, shape, style);
    }
    for label in &geometry.labels {
        draw_label(cr, label, style);
    }
}

fn draw_shape(cr: &Context, shape: &ChartShape, style: &ChartStyle<'_>) {
    let (r, g, b, a) = style.color(shape.color_index);
    cr.set_source_rgba(r, g, b, if shape.fill { a * 0.55 } else { a });
    cr.set_line_cap(LineCap::Round);
    match &shape.shape {
        Shape::Polyline(points) => {
            polyline(cr, points);
            cr.stroke();
        }
        Shape::SmoothPolyline(points) => {
            smooth_polyline(cr, points);
            cr.stroke();
        }
        Shape::Polygon(points) => {
            if points.len() < 3 {
                return;
            }
            polyline(cr, points);
            cr.close_path();
            if shape.fill {
                cr.fill();
            } else {
                cr.stroke();
            }
        }
        Shape::Rect(rect) => {
            cr.rectangle(rect.x, rect.y, rect.w, rect.h);
            if shape.fill {
                cr.fill();
            } else {
                cr.stroke();
            }
        }
        Shape::Arc {
            cx,
            cy,
            radius,
            start,
            end,
            thickness,
        } => {
            cr.set_line_width(*thickness);
            cr.arc(*cx, *cy, *radius, *start, *end);
            cr.stroke();
        }
        Shape::Wedge {
            cx,
            cy,
            inner,
            outer,
            start,
            end,
        } => {
            if end <= start {
                return;
            }
            cr.arc(*cx, *cy, *outer, *start, *end);
            if *inner > 0.0 {
                cr.arc_negative(*cx, *cy, *inner, *end, *start);
            } else {
                cr.line_to(*cx, *cy);
            }
            cr.close_path();
            cr.fill();
        }
        Shape::Line { from, to } => {
            cr.move_to(from.x, from.y);
            cr.line_to(to.x, to.y);
            cr.stroke();
        }
    }
}

fn polyline(cr: &Context, points: &[amo_hardware_gui_core::charts::Point]) {
    let Some(first) = points.first() else { return };
    cr.move_to(first.x, first.y);
    for p in &points[1..] {
        cr.line_to(p.x, p.y);
    }
}

/// Catmull-Rom spline converted to cubic Béziers.
fn smooth_polyline(cr: &Context, points: &[amo_hardware_gui_core::charts::Point]) {
    if points.len() < 2 {
        return;
    }
    cr.move_to(points[0].x, points[0].y);
    for i in 0..points.len() - 1 {
        let p0 = if i == 0 { points[0] } else { points[i - 1] };
        let p1 = points[i];
        let p2 = points[i + 1];
        let p3 = points.get(i + 2).copied().unwrap_or(p2);
        let c1 = (p1.x + (p2.x - p0.x) / 6.0, p1.y + (p2.y - p0.y) / 6.0);
        let c2 = (p2.x - (p3.x - p1.x) / 6.0, p2.y - (p3.y - p1.y) / 6.0);
        cr.curve_to(c1.0, c1.1, c2.0, c2.1, p2.x, p2.y);
    }
}

fn draw_label(cr: &Context, label: &ChartLabel, style: &ChartStyle<'_>) {
    let (r, g, b, _) = parse_hex_color(&style.theme.text).unwrap_or((0.9, 0.9, 0.9, 1.0));
    cr.set_source_rgba(r, g, b, 0.7);
    cr.select_font_face(
        style
            .theme
            .font_family
            .split(',')
            .next()
            .unwrap_or("Sans")
            .trim(),
        FontSlant::Normal,
        FontWeight::Normal,
    );
    cr.set_font_size(style.font_size);
    let extents = cr
        .text_extents(&label.text)
        .map(|e| e.width())
        .unwrap_or(0.0);
    let x = match label.anchor {
        LabelAnchor::Start => label.pos.x,
        LabelAnchor::Middle => label.pos.x - extents / 2.0,
        LabelAnchor::End => label.pos.x - extents,
    };
    cr.move_to(x, label.pos.y + style.font_size * 0.35);
    cr.show_text(&label.text);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hex_colors() {
        assert_eq!(parse_hex_color("#ff0000"), Some((1.0, 0.0, 0.0, 1.0)));
        assert_eq!(
            parse_hex_color("#00ff0080"),
            Some((0.0, 1.0, 0.0, 128.0 / 255.0))
        );
        assert_eq!(parse_hex_color("#fff"), Some((1.0, 1.0, 1.0, 1.0)));
        assert_eq!(parse_hex_color("red"), None);
        assert_eq!(parse_hex_color("#xyz"), None);
    }

    #[test]
    fn draws_all_shapes_without_panicking() {
        let surface = cairo::ImageSurface::create(cairo::Format::ARgb32, 200, 100).unwrap();
        let cr = Context::new(&surface).unwrap();
        let theme = amo_hardware_gui_core::theme::theme_by_name("Nord").unwrap();
        let style = ChartStyle::new(&theme, &[]);
        let geometry = amo_hardware_gui_core::charts::compute(
            amo_hardware_gui_core::VisualizationKind::Line,
            &[amo_hardware_gui_core::charts::ChartSeries::new(
                "x",
                vec![1.0, 5.0, 3.0],
            )],
            200.0,
            100.0,
            &Default::default(),
        );
        draw(&cr, &geometry, &style);
    }
}
