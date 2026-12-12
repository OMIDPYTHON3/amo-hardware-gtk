//! Widget editor: metric binding, visualization choice, colors, geometry and
//! dashboard management.

use crate::app_state::AppState;
use amo_hardware_gui_core::metric::{MetricDescriptor, MetricId};
use amo_hardware_gui_core::widget::{VisualizationKind, WidgetConfig, WidgetId, WidgetLayout};
use gtk::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

#[derive(Clone)]
struct Inner {
    root: gtk::Box,
    content: gtk::Box,
    state: Rc<RefCell<AppState>>,
    on_rebuild: Rc<dyn Fn()>,
    on_theme: Rc<dyn Fn()>,
}

/// Side panel with widget and dashboard controls.
#[derive(Clone)]
pub struct EditorPanel {
    inner: Rc<Inner>,
}

impl EditorPanel {
    /// Build the panel.
    pub fn new(
        state: Rc<RefCell<AppState>>,
        on_rebuild: Rc<dyn Fn()>,
        on_theme: Rc<dyn Fn()>,
    ) -> Self {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 6);
        root.add_css_class("amo-editor");
        root.set_width_request(320);
        let header = gtk::Label::new(Some("Widget editor"));
        header.add_css_class("amo-editor-title");
        header.set_xalign(0.0);
        root.append(&header);
        let scrolled = gtk::ScrolledWindow::new();
        scrolled.set_vexpand(true);
        scrolled.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        let content = gtk::Box::new(gtk::Orientation::Vertical, 8);
        content.add_css_class("amo-editor-content");
        scrolled.set_child(Some(&content));
        root.append(&scrolled);
        let panel = EditorPanel {
            inner: Rc::new(Inner {
                root,
                content,
                state,
                on_rebuild,
                on_theme,
            }),
        };
        panel.refresh();
        panel
    }

    /// Root widget.
    pub fn root(&self) -> &gtk::Box {
        &self.inner.root
    }

    /// Rebuild the controls from the current state.
    pub fn refresh(&self) {
        let content = &self.inner.content;
        while let Some(child) = content.first_child() {
            child.unparent();
        }
        self.build_dashboard_section();
        self.build_widget_section();
        self.build_general_section();
    }

    fn build_dashboard_section(&self) {
        let state = self.inner.state.clone();
        let on_rebuild = self.inner.on_rebuild.clone();
        let section = section("Dashboard");
        let dashboards: Vec<String> = state
            .borrow()
            .profiles
            .active()
            .map(|p| p.dashboards.iter().map(|d| d.name.clone()).collect())
            .unwrap_or_default();
        let active = state
            .borrow()
            .profiles
            .active()
            .map(|p| p.active_dashboard)
            .unwrap_or(0) as u32;
        let dropdown =
            gtk::DropDown::from_strings(&dashboards.iter().map(|s| s.as_str()).collect::<Vec<_>>());
        dropdown.set_selected(active.min(dashboards.len().saturating_sub(1) as u32));
        {
            let state = state.clone();
            let on_rebuild = on_rebuild.clone();
            dropdown.connect_selected_notify(move |dd| {
                {
                    let mut st = state.borrow_mut();
                    if let Some(p) = st.profiles.active_mut() {
                        p.active_dashboard = dd.selected() as usize;
                    }
                    st.save_profiles();
                }
                on_rebuild();
            });
        }
        section.append(&dropdown);

        let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        let add = gtk::Button::with_label("New dashboard");
        {
            let state = state.clone();
            let on_rebuild = on_rebuild.clone();
            add.connect_clicked(move |_| {
                {
                    let mut st = state.borrow_mut();
                    if let Some(p) = st.profiles.active_mut() {
                        let n = p.dashboards.len() + 1;
                        p.add_dashboard(format!("Dashboard {n}"));
                    }
                    st.save_profiles();
                }
                on_rebuild();
            });
        }
        let arrange = gtk::Button::with_label("Auto arrange");
        {
            let state = state.clone();
            let on_rebuild = on_rebuild.clone();
            arrange.connect_clicked(move |_| {
                {
                    let mut st = state.borrow_mut();
                    if let Some(d) = st.active_dashboard_mut() {
                        let width = d.canvas_width;
                        let columns = ((width / 300).max(1)) as usize;
                        d.auto_arrange(columns, 8);
                    }
                    st.save_profiles();
                }
                on_rebuild();
            });
        }
        let remove = gtk::Button::with_label("Remove dashboard");
        {
            let state = state.clone();
            let on_rebuild = on_rebuild.clone();
            remove.connect_clicked(move |_| {
                {
                    let mut st = state.borrow_mut();
                    let index = st
                        .profiles
                        .active()
                        .map(|p| p.active_dashboard)
                        .unwrap_or(0);
                    if let Some(p) = st.profiles.active_mut() {
                        let _ = p.remove_dashboard(index);
                    }
                    st.save_profiles();
                }
                on_rebuild();
            });
        }
        buttons.append(&add);
        buttons.append(&arrange);
        buttons.append(&remove);
        section.append(&buttons);
        self.inner.content.append(&section);
    }

    fn build_widget_section(&self) {
        let state = self.inner.state.clone();
        let on_rebuild = self.inner.on_rebuild.clone();
        let section = section("Widgets");

        let add = gtk::Button::with_label("+ Add widget");
        add.add_css_class("suggested-action");
        {
            let state = state.clone();
            let on_rebuild = on_rebuild.clone();
            add.connect_clicked(move |_| {
                {
                    let mut st = state.borrow_mut();
                    let metric = st
                        .catalog()
                        .first()
                        .map(|d| d.id.clone())
                        .unwrap_or_else(MetricId::cpu_usage);
                    if let Some(d) = st.active_dashboard_mut() {
                        let id = d.add_widget(metric);
                        st.selected = Some(id);
                    }
                    st.save_profiles();
                }
                on_rebuild();
            });
        }
        section.append(&add);

        let selected = state.borrow().selected;
        let widget = selected.and_then(|id| {
            state
                .borrow()
                .active_dashboard()
                .and_then(|d| d.widget(id))
                .cloned()
        });
        let Some(widget) = widget else {
            let hint = gtk::Label::new(Some(
                "Select a widget on the dashboard (or add one) to edit its metric, visualization colors and size.",
            ));
            hint.set_wrap(true);
            hint.set_xalign(0.0);
            hint.add_css_class("amo-empty");
            section.append(&hint);
            self.inner.content.append(&section);
            return;
        };
        let id = widget.id;

        // Title
        let title = gtk::Entry::new();
        title.set_text(&widget.title);
        {
            let state = state.clone();
            let on_rebuild = on_rebuild.clone();
            title.connect_activate(move |entry| {
                apply(&state, id, |w| w.title = entry.text().to_string());
                on_rebuild();
            });
        }
        section.append(&labeled("Title", &title));

        // Metric picker
        let catalog: Vec<MetricDescriptor> = state.borrow().catalog();
        let mut ids: Vec<MetricId> = catalog.iter().map(|d| d.id.clone()).collect();
        if ids.is_empty() {
            ids = vec![
                MetricId::cpu_usage(),
                MetricId::memory("used_pct"),
                MetricId::cpu_temperature(),
            ];
        }
        let labels: Vec<String> = ids.iter().map(|id| id.label()).collect();
        let label_refs: Vec<&str> = labels.iter().map(String::as_str).collect();
        let metric_dd = gtk::DropDown::from_strings(&label_refs);
        if let Some(pos) = ids.iter().position(|m| *m == widget.metric) {
            metric_dd.set_selected(pos as u32);
        }
        {
            let state = state.clone();
            let on_rebuild = on_rebuild.clone();
            let ids = ids.clone();
            metric_dd.connect_selected_notify(move |dd| {
                if let Some(metric) = ids.get(dd.selected() as usize).cloned() {
                    apply(&state, id, |w| {
                        w.metric = metric;
                        w.title = w.metric.label();
                    });
                    on_rebuild();
                }
            });
        }
        section.append(&labeled("Metric", &metric_dd));

        // Visualization picker
        let viz_labels: Vec<&str> = VisualizationKind::ALL.iter().map(|v| v.label()).collect();
        let viz_dd = gtk::DropDown::from_strings(&viz_labels);
        if let Some(pos) = VisualizationKind::ALL
            .iter()
            .position(|v| *v == widget.visualization)
        {
            viz_dd.set_selected(pos as u32);
        }
        {
            let state = state.clone();
            let on_rebuild = on_rebuild.clone();
            viz_dd.connect_selected_notify(move |dd| {
                if let Some(viz) = VisualizationKind::ALL.get(dd.selected() as usize) {
                    apply(&state, id, |w| w.visualization = *viz);
                    on_rebuild();
                }
            });
        }
        section.append(&labeled("Visualization", &viz_dd));

        // Colors
        let colors = gtk::Entry::new();
        colors.set_text(&widget.colors.join(", "));
        colors.set_placeholder_text(Some("#3584e4, #26a269"));
        {
            let state = state.clone();
            let on_rebuild = on_rebuild.clone();
            colors.connect_activate(move |entry| {
                let parsed: Vec<String> = entry
                    .text()
                    .split(',')
                    .map(str::trim)
                    .filter(|c| amo_hardware_gui_core::theme::is_valid_color(c))
                    .map(str::to_string)
                    .collect();
                apply(&state, id, |w| w.colors = parsed);
                on_rebuild();
            });
        }
        section.append(&labeled("Colors (hex, comma separated)", &colors));

        // Min / max
        let min = gtk::SpinButton::with_range(-1_000_000.0, 1_000_000.0, 1.0);
        min.set_value(widget.min.unwrap_or(0.0));
        let max = gtk::SpinButton::with_range(-1_000_000.0, 1_000_000.0, 1.0);
        max.set_value(widget.max.unwrap_or(100.0));

        // Geometry
        let x = gtk::SpinButton::with_range(0.0, 20_000.0, 1.0);
        x.set_value(widget.layout.x as f64);
        let y = gtk::SpinButton::with_range(0.0, 20_000.0, 1.0);
        y.set_value(widget.layout.y as f64);
        let w = gtk::SpinButton::with_range(140.0, 20_000.0, 1.0);
        w.set_value(widget.layout.width as f64);
        let h = gtk::SpinButton::with_range(90.0, 20_000.0, 1.0);
        h.set_value(widget.layout.height as f64);
        let apply_geometry = {
            let state = state.clone();
            let on_rebuild = on_rebuild.clone();
            let (x, y, w, h) = (x.clone(), y.clone(), w.clone(), h.clone());
            let (min, max) = (min.clone(), max.clone());
            move |_: &gtk::Button| {
                apply(&state, id, |widget| {
                    widget.layout = WidgetLayout::new(
                        x.value() as i32,
                        y.value() as i32,
                        w.value() as i32,
                        h.value() as i32,
                    );
                    widget.min = Some(min.value());
                    widget.max = Some(max.value());
                });
                on_rebuild();
            }
        };
        let geometry_row = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        for (label, spin) in [("X", &x), ("Y", &y), ("W", &w), ("H", &h)] {
            geometry_row.append(&labeled(label, spin));
        }
        section.append(&geometry_row);
        let scale_row = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        scale_row.append(&labeled("Min", &min));
        scale_row.append(&labeled("Max", &max));
        section.append(&scale_row);
        let apply_button = gtk::Button::with_label("Apply size and scale");
        apply_button.connect_clicked(apply_geometry);
        section.append(&apply_button);

        // Toggles
        let stats = gtk::Switch::new();
        stats.set_active(widget.show_stats);
        {
            let state = state.clone();
            let on_rebuild = on_rebuild.clone();
            stats.connect_active_notify(move |sw| {
                apply(&state, id, |w| w.show_stats = sw.is_active());
                on_rebuild();
            });
        }
        section.append(&labeled("Show statistics", &stats));

        // Actions
        let actions = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        let duplicate = gtk::Button::with_label("Duplicate");
        {
            let state = state.clone();
            let on_rebuild = on_rebuild.clone();
            duplicate.connect_clicked(move |_| {
                {
                    let mut st = state.borrow_mut();
                    if let Some(d) = st.active_dashboard_mut() {
                        if let Some(new_id) = d.duplicate_widget(id) {
                            st.selected = Some(new_id);
                        }
                    }
                    st.save_profiles();
                }
                on_rebuild();
            });
        }
        let remove = gtk::Button::with_label("Remove");
        {
            let state = state.clone();
            let on_rebuild = on_rebuild.clone();
            remove.connect_clicked(move |_| {
                {
                    let mut st = state.borrow_mut();
                    if let Some(d) = st.active_dashboard_mut() {
                        d.remove_widget(id);
                    }
                    st.selected = None;
                    st.save_profiles();
                }
                on_rebuild();
            });
        }
        let reset = gtk::Button::with_label("Reset");
        {
            let state = state.clone();
            let on_rebuild = on_rebuild.clone();
            reset.connect_clicked(move |_| {
                {
                    let mut st = state.borrow_mut();
                    if let Some(d) = st.active_dashboard_mut() {
                        d.reset_widget(id);
                    }
                    st.save_profiles();
                }
                on_rebuild();
            });
        }
        actions.append(&duplicate);
        actions.append(&remove);
        actions.append(&reset);
        section.append(&actions);
        self.inner.content.append(&section);
    }

    fn build_general_section(&self) {
        let state = self.inner.state.clone();
        let on_theme = self.inner.on_theme.clone();
        let on_rebuild = self.inner.on_rebuild.clone();
        let section = section("Appearance");
        let theme_names: Vec<String> = state
            .borrow()
            .themes
            .all()
            .iter()
            .map(|t| t.name.clone())
            .collect();
        let active = state.borrow().themes.active_name().to_string();
        let labels: Vec<&str> = theme_names.iter().map(String::as_str).collect();
        let dropdown = gtk::DropDown::from_strings(&labels);
        if let Some(pos) = theme_names.iter().position(|n| *n == active) {
            dropdown.set_selected(pos as u32);
        }
        {
            let state = state.clone();
            let on_theme = on_theme.clone();
            let names = theme_names.clone();
            dropdown.connect_selected_notify(move |dd| {
                if let Some(name) = names.get(dd.selected() as usize) {
                    {
                        let mut st = state.borrow_mut();
                        let _ = st.themes.set_active(name);
                        st.settings.active_theme = name.clone();
                        st.save_settings();
                    }
                    on_theme();
                }
            });
        }
        section.append(&labeled("Theme", &dropdown));

        let opacity = gtk::Scale::with_range(gtk::Orientation::Horizontal, 0.2, 1.0, 0.05);
        opacity.set_value(state.borrow().settings.window.opacity);
        {
            let state = state.clone();
            let on_theme = on_theme.clone();
            opacity.connect_value_changed(move |scale| {
                {
                    let mut st = state.borrow_mut();
                    st.settings.window.opacity = scale.value();
                    st.save_settings();
                }
                on_theme();
            });
        }
        section.append(&labeled("Window opacity", &opacity));

        let interval = gtk::SpinButton::with_range(100.0, 60_000.0, 100.0);
        interval.set_value(state.borrow().settings.update_interval_ms as f64);
        {
            let state = state.clone();
            interval.connect_value_changed(move |spin| {
                let mut st = state.borrow_mut();
                st.settings.update_interval_ms = spin.value() as u64;
                st.save_settings();
            });
        }
        section.append(&labeled("Update interval (ms)", &interval));

        let edit = gtk::Switch::new();
        edit.set_active(state.borrow().edit_mode);
        {
            let state = state.clone();
            let on_rebuild = on_rebuild.clone();
            edit.connect_active_notify(move |sw| {
                state.borrow_mut().edit_mode = sw.is_active();
                on_rebuild();
            });
        }
        section.append(&labeled("Edit mode (drag & resize)", &edit));
        self.inner.content.append(&section);
    }
}

fn apply<F: FnOnce(&mut WidgetConfig)>(state: &Rc<RefCell<AppState>>, id: WidgetId, f: F) {
    let mut st = state.borrow_mut();
    if let Some(d) = st.active_dashboard_mut() {
        if let Some(w) = d.widget_mut(id) {
            f(w);
            w.validate();
        }
    }
    st.save_profiles();
}

fn section(title: &str) -> gtk::Box {
    let header = gtk::Label::new(Some(title));
    header.add_css_class("amo-editor-section-title");
    header.set_xalign(0.0);
    let box_ = gtk::Box::new(gtk::Orientation::Vertical, 6);
    box_.add_css_class("amo-editor-section");
    box_.append(&header);
    box_
}

fn labeled<W: IsA<gtk::Widget>>(label: &str, control: &W) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Vertical, 2);
    let l = gtk::Label::new(Some(label));
    l.set_xalign(0.0);
    l.add_css_class("amo-editor-label");
    row.append(&l);
    row.append(control);
    row
}
