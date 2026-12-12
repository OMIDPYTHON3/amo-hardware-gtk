//! Dashboard model: a named collection of freely positioned, resizable widgets.

use crate::metric::MetricId;
use crate::widget::{VisualizationKind, WidgetConfig, WidgetId, WidgetLayout};
use serde::{Deserialize, Serialize};

/// One dashboard of widgets.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Dashboard {
    /// Stable identifier.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Widgets in z-order (last drawn on top).
    pub widgets: Vec<WidgetConfig>,
    /// Optional background override.
    #[serde(default)]
    pub background: Option<String>,
    /// Grid spacing used when snapping.
    #[serde(default = "default_grid")]
    pub grid_size: i32,
    /// Snap movement/resizing to the grid.
    #[serde(default = "default_true")]
    pub snap_to_grid: bool,
    /// Design canvas width used for clamping.
    #[serde(default = "default_canvas_w")]
    pub canvas_width: i32,
    /// Design canvas height.
    #[serde(default = "default_canvas_h")]
    pub canvas_height: i32,
    /// Next widget id allocator.
    #[serde(default)]
    next_id: u64,
}

fn default_grid() -> i32 {
    8
}
fn default_true() -> bool {
    true
}
fn default_canvas_w() -> i32 {
    1200
}
fn default_canvas_h() -> i32 {
    800
}

/// Slugify a name for use as an id.
pub fn slug(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_matches('-').to_string()
}

impl Dashboard {
    /// Empty dashboard.
    pub fn new(name: impl Into<String>) -> Self {
        let name = name.into();
        Dashboard {
            id: slug(&name),
            name,
            widgets: Vec::new(),
            background: None,
            grid_size: default_grid(),
            snap_to_grid: true,
            canvas_width: default_canvas_w(),
            canvas_height: default_canvas_h(),
            next_id: 1,
        }
    }

    /// Allocate a new widget id.
    pub fn allocate_id(&mut self) -> WidgetId {
        let id = WidgetId(self.next_id.max(1));
        self.next_id = id.0 + 1;
        id
    }

    /// Add a widget for a metric, placed in the first free spot.
    pub fn add_widget(&mut self, metric: MetricId) -> WidgetId {
        let id = self.allocate_id();
        let mut widget = WidgetConfig::new(id, metric);
        let (x, y) = self.find_free_spot(widget.layout.width, widget.layout.height);
        widget.layout = WidgetLayout::new(x, y, widget.layout.width, widget.layout.height);
        self.widgets.push(widget);
        id
    }

    /// Add a fully configured widget.
    pub fn add_widget_config(&mut self, widget: WidgetConfig) {
        self.next_id = self.next_id.max(widget.id.0 + 1);
        self.widgets.push(widget);
    }

    /// Remove a widget.
    pub fn remove_widget(&mut self, id: WidgetId) -> Option<WidgetConfig> {
        let index = self.widgets.iter().position(|w| w.id == id)?;
        Some(self.widgets.remove(index))
    }

    /// Duplicate a widget and return the copy's id.
    pub fn duplicate_widget(&mut self, id: WidgetId) -> Option<WidgetId> {
        let original = self.widgets.iter().find(|w| w.id == id)?.clone();
        let new_id = self.allocate_id();
        let mut copy = original.duplicate(new_id);
        let (x, y) = self.find_free_spot(copy.layout.width, copy.layout.height);
        copy.layout = WidgetLayout::new(x, y, copy.layout.width, copy.layout.height);
        self.widgets.push(copy);
        Some(new_id)
    }

    /// Widget by id.
    pub fn widget(&self, id: WidgetId) -> Option<&WidgetConfig> {
        self.widgets.iter().find(|w| w.id == id)
    }

    /// Mutable widget by id.
    pub fn widget_mut(&mut self, id: WidgetId) -> Option<&mut WidgetConfig> {
        self.widgets.iter_mut().find(|w| w.id == id)
    }

    /// Move a widget, clamped and optionally snapped.
    pub fn move_widget(&mut self, id: WidgetId, x: i32, y: i32) {
        let snap = self.snap_to_grid;
        let grid = self.grid_size;
        let (cw, ch) = (self.canvas_width, self.canvas_height);
        if let Some(w) = self.widget_mut(id) {
            let mut layout = WidgetLayout { x, y, ..w.layout };
            if snap {
                layout = layout.snapped(grid);
            }
            layout.clamp_to(cw, ch);
            w.layout = layout;
        }
    }

    /// Resize a widget, clamped and optionally snapped.
    pub fn resize_widget(&mut self, id: WidgetId, width: i32, height: i32) {
        let snap = self.snap_to_grid;
        let grid = self.grid_size;
        let (cw, ch) = (self.canvas_width, self.canvas_height);
        if let Some(w) = self.widget_mut(id) {
            let mut layout = WidgetLayout {
                width,
                height,
                ..w.layout
            };
            if snap {
                layout = layout.snapped(grid);
            }
            layout.clamp_to(cw, ch);
            w.layout = layout;
        }
    }

    /// Set the full geometry.
    pub fn set_layout(&mut self, id: WidgetId, layout: WidgetLayout) {
        if let Some(w) = self.widget_mut(id) {
            w.layout = layout;
        }
    }

    /// Show or hide a widget.
    pub fn set_visible(&mut self, id: WidgetId, visible: bool) {
        if let Some(w) = self.widget_mut(id) {
            w.visible = visible;
        }
    }

    /// Change the visualization of a widget.
    pub fn set_visualization(&mut self, id: WidgetId, visualization: VisualizationKind) {
        if let Some(w) = self.widget_mut(id) {
            w.visualization = visualization;
        }
    }

    /// Reset a widget's appearance to its defaults.
    pub fn reset_widget(&mut self, id: WidgetId) {
        if let Some(w) = self.widget_mut(id) {
            w.reset_appearance();
        }
    }

    /// Raise a widget to the top of the z-order.
    pub fn bring_to_front(&mut self, id: WidgetId) {
        if let Some(index) = self.widgets.iter().position(|w| w.id == id) {
            let w = self.widgets.remove(index);
            self.widgets.push(w);
        }
    }

    /// Remove every widget.
    pub fn clear(&mut self) {
        self.widgets.clear();
    }

    /// Find a free position for a widget of the given size.
    pub fn find_free_spot(&self, width: i32, height: i32) -> (i32, i32) {
        let grid = self.grid_size.max(1);
        let step_x = ((width.max(grid) + grid - 1) / grid) * grid;
        let step_y = ((height.max(grid) + grid - 1) / grid) * grid;
        let mut y = 0;
        while y + height <= self.canvas_height.max(height) {
            let mut x = 0;
            while x + width <= self.canvas_width.max(width) {
                let candidate = WidgetLayout::new(x, y, width, height);
                if self
                    .widgets
                    .iter()
                    .filter(|w| w.visible)
                    .all(|w| !w.layout.overlaps(&candidate))
                {
                    return (x, y);
                }
                x += grid.max(step_x / 2);
            }
            y += grid.max(step_y / 2);
        }
        (0, 0)
    }

    /// Reflow visible widgets into a grid of `columns` columns.
    pub fn auto_arrange(&mut self, columns: usize, gap: i32) {
        let columns = columns.max(1) as i32;
        let available = self.canvas_width.max(320);
        let cell_w = ((available - gap * (columns + 1)) / columns).max(WidgetLayout::MIN_WIDTH);
        let mut row_heights: Vec<i32> = vec![0; self.widgets.len().div_ceil(columns as usize)];
        let mut x = gap;
        let mut y = gap;
        let mut col = 0;
        let mut row = 0;
        for w in &mut self.widgets {
            if !w.visible {
                continue;
            }
            w.layout =
                WidgetLayout::new(x, y, cell_w, w.layout.height.max(WidgetLayout::MIN_HEIGHT));
            if let Some(h) = row_heights.get_mut(row) {
                *h = (*h).max(w.layout.height);
            }
            col += 1;
            x += cell_w + gap;
            if col >= columns {
                col = 0;
                x = gap;
                y += row_heights.get(row).copied().unwrap_or(0) + gap;
                row += 1;
            }
        }
    }

    /// Clamp every widget into a (possibly new) canvas size, e.g. after a
    /// window resize. Keeps widgets visible in small windows.
    pub fn clamp_all(&mut self, canvas_width: i32, canvas_height: i32) {
        self.canvas_width = canvas_width.max(WidgetLayout::MIN_WIDTH);
        self.canvas_height = canvas_height.max(WidgetLayout::MIN_HEIGHT);
        for w in &mut self.widgets {
            w.layout.clamp_to(self.canvas_width, self.canvas_height);
        }
    }

    /// Normalize all widget configurations.
    pub fn validate(&mut self) {
        if self.grid_size < 1 {
            self.grid_size = 1;
        }
        self.grid_size = self.grid_size.min(64);
        self.canvas_width = self.canvas_width.max(WidgetLayout::MIN_WIDTH);
        self.canvas_height = self.canvas_height.max(WidgetLayout::MIN_HEIGHT);
        for w in &mut self.widgets {
            w.validate();
            w.layout.clamp_to(self.canvas_width, self.canvas_height);
        }
        self.next_id = self
            .next_id
            .max(self.widgets.iter().map(|w| w.id.0 + 1).max().unwrap_or(1));
    }

    /// Visible widgets.
    pub fn visible_widgets(&self) -> impl Iterator<Item = &WidgetConfig> {
        self.widgets.iter().filter(|w| w.visible)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dashboard() -> Dashboard {
        let mut d = Dashboard::new("Test Board");
        d.canvas_width = 800;
        d.canvas_height = 600;
        d
    }

    #[test]
    fn slug_ids() {
        assert_eq!(slug("CPU Focus!"), "cpu-focus");
        assert_eq!(slug("  "), "");
    }

    #[test]
    fn add_remove_duplicate() {
        let mut d = dashboard();
        let a = d.add_widget(MetricId::cpu_usage());
        let b = d.add_widget(MetricId::cpu_temperature());
        assert_eq!(d.widgets.len(), 2);
        assert_ne!(a, b);
        let c = d.duplicate_widget(a).unwrap();
        assert_eq!(d.widgets.len(), 3);
        assert_eq!(d.widget(c).unwrap().metric, MetricId::cpu_usage());
        assert!(d.remove_widget(b).is_some());
        assert!(d.remove_widget(b).is_none());
        assert_eq!(d.widgets.len(), 2);
    }

    #[test]
    fn ids_are_unique_after_removal() {
        let mut d = dashboard();
        let a = d.add_widget(MetricId::cpu_usage());
        d.remove_widget(a);
        let b = d.add_widget(MetricId::cpu_usage());
        assert_ne!(a, b);
    }

    #[test]
    fn widgets_do_not_overlap_by_default() {
        let mut d = dashboard();
        for _ in 0..5 {
            d.add_widget(MetricId::cpu_usage());
        }
        for (i, a) in d.widgets.iter().enumerate() {
            for b in d.widgets.iter().skip(i + 1) {
                assert!(
                    !a.layout.overlaps(&b.layout),
                    "{:?} overlaps {:?}",
                    a.layout,
                    b.layout
                );
            }
        }
    }

    #[test]
    fn move_and_resize_are_clamped() {
        let mut d = dashboard();
        let id = d.add_widget(MetricId::cpu_usage());
        d.move_widget(id, 10_000, 10_000);
        let layout = d.widget(id).unwrap().layout;
        assert!(layout.right() <= d.canvas_width);
        assert!(layout.bottom() <= d.canvas_height);
        d.resize_widget(id, 10, 10);
        let layout = d.widget(id).unwrap().layout;
        assert_eq!(layout.width, WidgetLayout::MIN_WIDTH);
        assert_eq!(layout.height, WidgetLayout::MIN_HEIGHT);
    }

    #[test]
    fn auto_arrange_flows_widgets() {
        let mut d = dashboard();
        d.canvas_width = 900;
        for _ in 0..6 {
            d.add_widget(MetricId::cpu_usage());
        }
        d.auto_arrange(3, 8);
        let xs: std::collections::BTreeSet<i32> = d.widgets.iter().map(|w| w.layout.x).collect();
        assert_eq!(xs.len(), 3);
    }

    #[test]
    fn visibility_and_z_order() {
        let mut d = dashboard();
        let a = d.add_widget(MetricId::cpu_usage());
        let b = d.add_widget(MetricId::memory("used"));
        d.set_visible(a, false);
        assert_eq!(d.visible_widgets().count(), 1);
        d.bring_to_front(a);
        assert_eq!(d.widgets.last().unwrap().id, a);
        assert_eq!(d.widgets.first().unwrap().id, b);
    }

    #[test]
    fn clamping_after_shrink_keeps_widgets_inside() {
        let mut d = dashboard();
        let id = d.add_widget(MetricId::cpu_usage());
        d.set_layout(id, WidgetLayout::new(700, 500, 300, 200));
        d.clamp_all(400, 300);
        let layout = d.widget(id).unwrap().layout;
        assert!(layout.right() <= 400);
        assert!(layout.bottom() <= 300);
    }

    #[test]
    fn validate_repairs_allocator() {
        let mut d = dashboard();
        d.add_widget(MetricId::cpu_usage());
        d.next_id = 0;
        d.validate();
        let id = d.add_widget(MetricId::cpu_usage());
        assert!(d.widget(id).is_some());
        assert_eq!(d.widgets.len(), 2);
    }
}
