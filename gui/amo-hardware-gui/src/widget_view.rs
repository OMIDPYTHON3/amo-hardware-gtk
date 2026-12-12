//! One dashboard widget: header, chart / value area, statistics and a resize
//! handle. The view renders core data; it never collects hardware itself.

use crate::app_state::AppState;
use crate::chart_render::{draw, ChartStyle};
use amo_hardware_gui_core::charts::{compute, ChartOptions, ChartSeries};
use amo_hardware_gui_core::metric::format_sample;
use amo_hardware_gui_core::metric::MetricId;
use amo_hardware_gui_core::theme::Theme;
use amo_hardware_gui_core::widget::{VisualizationKind, WidgetConfig};
use gtk::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

/// Maximum number of rows for multi-value widgets.
const MAX_ROWS: usize = 16;

struct RenderData {
    series: Vec<ChartSeries>,
    visualization: VisualizationKind,
    colors: Vec<String>,
    min: Option<f64>,
    max: Option<f64>,
}

/// A widget card in the dashboard.
#[derive(Clone)]
pub struct WidgetView {
    /// Root widget.
    pub root: gtk::Box,
    /// Header used as the drag handle.
    pub header: gtk::Box,
    /// Resize handle.
    pub handle: gtk::Box,
    /// Primary metric.
    pub metric: MetricId,
    /// Extra metrics.
    pub extra: Vec<MetricId>,
    /// Current visualization.
    pub visualization: VisualizationKind,
    value: gtk::Label,
    stats: gtk::Label,
    area: gtk::DrawingArea,
    rows: gtk::Box,
    row_labels: RefCell<Vec<gtk::Label>>,
    row_sources: RefCell<Vec<MetricId>>,
    show_stats: bool,
    data: Rc<RefCell<RenderData>>,
}

impl WidgetView {
    /// Build a widget card.
    pub fn new(config: &WidgetConfig, theme: &Theme) -> Self {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 4);
        root.add_css_class("amo-widget");
        root.set_overflow(gtk::Overflow::Hidden);

        let header = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        header.add_css_class("amo-widget-header");
        let title = gtk::Label::new(Some(&config.title));
        title.add_css_class("amo-widget-title");
        title.set_xalign(0.0);
        title.set_hexpand(true);
        title.set_ellipsize(gtk::pango::EllipsizeMode::End);
        title.set_lines(1);
        let value = gtk::Label::new(None);
        value.add_css_class("amo-widget-value");
        value.set_xalign(1.0);
        value.set_ellipsize(gtk::pango::EllipsizeMode::End);
        header.append(&title);
        header.append(&value);
        root.append(&header);

        let data = Rc::new(RefCell::new(RenderData {
            series: Vec::new(),
            visualization: config.visualization,
            colors: config.colors.clone(),
            min: config.min,
            max: config.max,
        }));

        let area = gtk::DrawingArea::new();
        area.set_vexpand(true);
        area.set_hexpand(true);
        area.set_content_height(60);
        {
            let data = Rc::clone(&data);
            let theme = theme.clone();
            area.set_draw_func(move |_, cr, width, height| {
                let data = data.borrow();
                if data.series.is_empty() || width <= 1 || height <= 1 {
                    return;
                }
                let options = ChartOptions {
                    padding: 6.0,
                    show_grid: true,
                    show_labels: false,
                    min: data.min,
                    max: data.max,
                    ..ChartOptions::default()
                };
                let geometry = compute(
                    data.visualization,
                    &data.series,
                    width as f64,
                    height as f64,
                    &options,
                );
                draw(cr, &geometry, &ChartStyle::new(&theme, &data.colors));
            });
        }
        root.append(&area);

        let rows = gtk::Box::new(gtk::Orientation::Vertical, 2);
        rows.add_css_class("amo-widget-rows");
        root.append(&rows);

        let stats = gtk::Label::new(None);
        stats.add_css_class("amo-widget-subtitle");
        stats.set_xalign(0.0);
        stats.set_ellipsize(gtk::pango::EllipsizeMode::End);
        if config.show_stats {
            root.append(&stats);
        }

        let handle = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        handle.add_css_class("amo-resize-handle");
        handle.set_halign(gtk::Align::End);
        handle.set_valign(gtk::Align::End);
        handle.set_tooltip_text(Some("Drag to resize"));
        let grip = gtk::Label::new(Some("◢"));
        grip.add_css_class("amo-resize-grip");
        handle.append(&grip);
        root.append(&handle);

        let text_only = !config.visualization.is_chart();
        area.set_visible(!text_only);
        rows.set_visible(text_only);

        WidgetView {
            root,
            header,
            handle,
            metric: config.metric.clone(),
            extra: config.extra_metrics.clone(),
            visualization: config.visualization,
            value,
            stats,
            area,
            rows,
            row_labels: RefCell::new(Vec::new()),
            row_sources: RefCell::new(Vec::new()),
            show_stats: config.show_stats,
            data,
        }
    }

    /// Update the widget from the shared application state.
    pub fn refresh(&self, state: &AppState) {
        {
            let mut data = self.data.borrow_mut();
            data.series.clear();
            let ids: Vec<MetricId> = std::iter::once(self.metric.clone())
                .chain(self.extra.iter().cloned())
                .collect();
            for id in &ids {
                data.series
                    .push(ChartSeries::new(id.label(), state.history.values(id)));
            }
        }
        let sample = state.sample(&self.metric);
        self.value.set_text(&format_sample(&sample));
        if self.show_stats {
            if let Some(series) = state.history.series(&self.metric) {
                let text = match (series.min(), series.max(), series.average()) {
                    (Some(min), Some(max), Some(avg)) => {
                        format!("min {:.1}  max {:.1}  avg {:.1}", min, max, avg)
                    }
                    _ => "no history yet".to_string(),
                };
                self.stats.set_text(&text);
            }
        }
        if self.visualization.is_chart() {
            self.area.queue_draw();
        } else {
            self.refresh_rows(state);
        }
    }

    fn refresh_rows(&self, state: &AppState) {
        if self.row_sources.borrow().is_empty() {
            let mut sources = Vec::new();
            match self.visualization {
                VisualizationKind::PerCoreGraphs => {
                    sources.extend(
                        state
                            .catalog_ids()
                            .into_iter()
                            .filter(|id| {
                                id.key().starts_with("cpu.core.") && id.key().ends_with(".usage")
                            })
                            .take(MAX_ROWS),
                    );
                }
                VisualizationKind::PerInterfaceGraphs => {
                    sources.extend(
                        state
                            .catalog_ids()
                            .into_iter()
                            .filter(|id| {
                                id.key().starts_with("net/") && id.key().ends_with("/down")
                            })
                            .take(MAX_ROWS),
                    );
                }
                VisualizationKind::PerDriveIndicators => {
                    sources.extend(
                        state
                            .catalog_ids()
                            .into_iter()
                            .filter(|id| {
                                id.key().starts_with("storage/") && id.key().ends_with("/util")
                            })
                            .take(MAX_ROWS),
                    );
                }
                VisualizationKind::Table => {
                    sources.push(self.metric.clone());
                    sources.extend(self.extra.iter().cloned());
                }
                _ => sources.push(self.metric.clone()),
            }
            *self.row_sources.borrow_mut() = sources;
        }
        let sources = self.row_sources.borrow().clone();
        let mut labels = self.row_labels.borrow_mut();
        while labels.len() < sources.len() {
            let label = gtk::Label::new(None);
            label.set_xalign(0.0);
            label.set_ellipsize(gtk::pango::EllipsizeMode::End);
            label.add_css_class("amo-widget-row");
            self.rows.append(&label);
            labels.push(label);
        }
        for (i, label) in labels.iter().enumerate() {
            match sources.get(i) {
                Some(id) => {
                    let sample = state.sample(id);
                    label.set_text(&format!("{}: {}", id.label(), format_sample(&sample)));
                    label.set_visible(true);
                }
                None => label.set_visible(false),
            }
        }
    }
}
