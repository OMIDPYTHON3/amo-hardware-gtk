//! Settings page: themes, window behaviour, monitoring and alerts.

use crate::app_state::AppState;
use amo_hardware_gui_core::alerts::AlertKind;
use amo_hardware_gui_core::settings::WindowMode;
use amo_hardware_gui_core::theme::Theme;
use gtk::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

#[derive(Clone)]
struct Inner {
    root: gtk::ScrolledWindow,
    content: gtk::Box,
    state: Rc<RefCell<AppState>>,
    on_apply: Rc<dyn Fn()>,
    on_theme: Rc<dyn Fn()>,
}

/// Application settings page.
#[derive(Clone)]
pub struct SettingsPage {
    inner: Rc<Inner>,
}

impl SettingsPage {
    /// Build the page.
    pub fn new(
        state: Rc<RefCell<AppState>>,
        on_apply: Rc<dyn Fn()>,
        on_theme: Rc<dyn Fn()>,
    ) -> Self {
        let content = gtk::Box::new(gtk::Orientation::Vertical, 10);
        content.add_css_class("amo-page");
        content.set_margin_top(12);
        content.set_margin_bottom(12);
        content.set_margin_start(12);
        content.set_margin_end(12);
        let root = gtk::ScrolledWindow::new();
        root.set_vexpand(true);
        root.set_hexpand(true);
        root.set_child(Some(&content));
        let page = SettingsPage {
            inner: Rc::new(Inner {
                root,
                content,
                state,
                on_apply,
                on_theme,
            }),
        };
        page.refresh();
        page
    }

    /// Root widget.
    pub fn root(&self) -> &gtk::ScrolledWindow {
        &self.inner.root
    }

    /// Rebuild the page from the current state.
    pub fn refresh(&self) {
        let content = &self.inner.content;
        while let Some(child) = content.first_child() {
            child.unparent();
        }
        let title = gtk::Label::new(Some("Settings"));
        title.add_css_class("amo-page-title");
        title.set_xalign(0.0);
        content.append(&title);
        self.appearance();
        self.window_section();
        self.monitoring();
        self.alerts();
    }

    fn appearance(&self) {
        let state = self.inner.state.clone();
        let on_theme = self.inner.on_theme.clone();
        let section = section("Appearance");
        let names: Vec<String> = state
            .borrow()
            .themes
            .all()
            .iter()
            .map(|t| t.name.clone())
            .collect();
        let active = state.borrow().themes.active_name().to_string();
        let labels: Vec<&str> = names.iter().map(String::as_str).collect();
        let dropdown = gtk::DropDown::from_strings(&labels);
        if let Some(pos) = names.iter().position(|n| *n == active) {
            dropdown.set_selected(pos as u32);
        }
        {
            let state = state.clone();
            let on_theme = on_theme.clone();
            let names = names.clone();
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

        // Theme editor.
        let theme = state.borrow().themes.active().cloned().unwrap_or_default();
        let editor_title = gtk::Label::new(Some("Custom theme"));
        editor_title.set_xalign(0.0);
        editor_title.add_css_class("amo-editor-section-title");
        section.append(&editor_title);
        let fields = [
            ("Name", theme.name.clone()),
            ("Background", theme.background.clone()),
            ("Widget background", theme.widget_background.clone()),
            ("Text", theme.text.clone()),
            ("Accent", theme.accent.clone()),
        ];
        let mut entries = Vec::new();
        for (label, value) in fields {
            let entry = gtk::Entry::new();
            entry.set_text(&value);
            section.append(&labeled(label, &entry));
            entries.push(entry);
        }
        let radius = gtk::SpinButton::with_range(0.0, 48.0, 1.0);
        radius.set_value(theme.corner_radius);
        section.append(&labeled("Corner radius", &radius));
        let padding = gtk::SpinButton::with_range(0.0, 48.0, 1.0);
        padding.set_value(theme.padding);
        section.append(&labeled("Padding", &padding));
        let font_size = gtk::SpinButton::with_range(6.0, 48.0, 0.5);
        font_size.set_value(theme.font_size);
        section.append(&labeled("Font size", &font_size));

        let save = gtk::Button::with_label("Save as custom theme");
        {
            let state = state.clone();
            let on_theme = on_theme.clone();
            let entries = entries.clone();
            save.connect_clicked(move |_| {
                let mut theme = Theme::default();
                theme.name = entries[0].text().to_string();
                theme.background = entries[1].text().to_string();
                theme.widget_background = entries[2].text().to_string();
                theme.text = entries[3].text().to_string();
                theme.accent = entries[4].text().to_string();
                theme.chart = vec![theme.accent.clone()];
                theme.corner_radius = radius.value();
                theme.padding = padding.value();
                theme.font_size = font_size.value();
                if theme.validate().is_ok() {
                    let mut st = state.borrow_mut();
                    let _ = st.themes.add_custom(theme.clone());
                    let _ = st.store.save_theme(&theme);
                    let _ = st.themes.set_active(&theme.name);
                    st.settings.active_theme = theme.name.clone();
                    st.save_settings();
                    drop(st);
                    on_theme();
                }
            });
        }
        section.append(&save);

        let io_path = gtk::Entry::new();
        io_path.set_placeholder_text(Some("/path/to/theme.toml"));
        section.append(&labeled("Theme file (TOML)", &io_path));
        let io_row = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        let export = gtk::Button::with_label("Export active");
        {
            let state = state.clone();
            let io_path = io_path.clone();
            export.connect_clicked(move |_| {
                let st = state.borrow();
                if let Ok(text) = st.themes.export(st.themes.active_name()) {
                    let _ = std::fs::write(io_path.text().as_str(), text);
                }
            });
        }
        let import = gtk::Button::with_label("Import");
        {
            let state = state.clone();
            let on_theme = on_theme.clone();
            let io_path = io_path.clone();
            import.connect_clicked(move |_| {
                if let Ok(text) = std::fs::read_to_string(io_path.text().as_str()) {
                    let mut st = state.borrow_mut();
                    if let Ok(theme) = st.themes.import(&text) {
                        let _ = st.store.save_theme(&theme);
                        let _ = st.themes.set_active(&theme.name);
                        st.settings.active_theme = theme.name;
                        st.save_settings();
                        drop(st);
                        on_theme();
                    }
                }
            });
        }
        io_row.append(&export);
        io_row.append(&import);
        section.append(&io_row);
        self.inner.content.append(&section);
    }

    fn window_section(&self) {
        let state = self.inner.state.clone();
        let on_apply = self.inner.on_apply.clone();
        let section = section("Window");
        let labels: Vec<&str> = WindowMode::ALL.iter().map(|m| m.label()).collect();
        let dropdown = gtk::DropDown::from_strings(&labels);
        let mode = state.borrow().settings.window.mode;
        dropdown.set_selected(WindowMode::ALL.iter().position(|m| *m == mode).unwrap_or(0) as u32);
        {
            let state = state.clone();
            let on_apply = on_apply.clone();
            dropdown.connect_selected_notify(move |dd| {
                if let Some(mode) = WindowMode::ALL.get(dd.selected() as usize) {
                    {
                        let mut st = state.borrow_mut();
                        st.settings.window.mode = *mode;
                        let (w, h) = mode.default_size();
                        st.settings.window.width = w;
                        st.settings.window.height = h;
                        st.save_settings();
                    }
                    on_apply();
                }
            });
        }
        section.append(&labeled("Presentation mode", &dropdown));

        for (label, get, set) in [
            (
                "Window decorations",
                Box::new(|s: &AppState| s.settings.window.decorations)
                    as Box<dyn Fn(&AppState) -> bool>,
                Box::new(|s: &mut AppState, v: bool| s.settings.window.decorations = v)
                    as Box<dyn Fn(&mut AppState, bool)>,
            ),
            (
                "Frameless",
                Box::new(|s: &AppState| s.settings.window.frameless),
                Box::new(|s: &mut AppState, v: bool| s.settings.window.frameless = v),
            ),
            (
                "Transparent background",
                Box::new(|s: &AppState| s.settings.window.transparent),
                Box::new(|s: &mut AppState, v: bool| s.settings.window.transparent = v),
            ),
            (
                "Pin layout (lock widgets)",
                Box::new(|s: &AppState| s.settings.window.pinned),
                Box::new(|s: &mut AppState, v: bool| s.settings.window.pinned = v),
            ),
            (
                "Click-through",
                Box::new(|s: &AppState| s.settings.window.click_through),
                Box::new(|s: &mut AppState, v: bool| s.settings.window.click_through = v),
            ),
            (
                "Always on top (applied by the Shell extension)",
                Box::new(|s: &AppState| s.settings.window.always_on_top),
                Box::new(|s: &mut AppState, v: bool| s.settings.window.always_on_top = v),
            ),
        ] {
            let switch = gtk::Switch::new();
            switch.set_active(get(&state.borrow()));
            {
                let state = state.clone();
                let on_apply = on_apply.clone();
                switch.connect_active_notify(move |sw| {
                    {
                        let mut st = state.borrow_mut();
                        set(&mut st, sw.is_active());
                        st.save_settings();
                    }
                    on_apply();
                });
            }
            section.append(&labeled(label, &switch));
        }
        self.inner.content.append(&section);
    }

    fn monitoring(&self) {
        let state = self.inner.state.clone();
        let on_apply = self.inner.on_apply.clone();
        let section = section("Monitoring");
        let interval = gtk::SpinButton::with_range(100.0, 60_000.0, 100.0);
        interval.set_value(state.borrow().settings.update_interval_ms as f64);
        {
            let state = state.clone();
            let on_apply = on_apply.clone();
            interval.connect_value_changed(move |spin| {
                {
                    let mut st = state.borrow_mut();
                    st.settings.update_interval_ms = spin.value() as u64;
                    st.save_settings();
                }
                on_apply();
            });
        }
        section.append(&labeled("Update interval (ms)", &interval));
        for (label, get, set) in [
            (
                "Elevated read-only mode",
                Box::new(|s: &AppState| s.settings.elevated_readonly)
                    as Box<dyn Fn(&AppState) -> bool>,
                Box::new(|s: &mut AppState, v: bool| s.settings.elevated_readonly = v)
                    as Box<dyn Fn(&mut AppState, bool)>,
            ),
            (
                "External read-only tools",
                Box::new(|s: &AppState| s.settings.external_tools),
                Box::new(|s: &mut AppState, v: bool| s.settings.external_tools = v),
            ),
            (
                "Serve telemetry to the Shell extension",
                Box::new(|s: &AppState| s.settings.ipc_enabled),
                Box::new(|s: &mut AppState, v: bool| s.settings.ipc_enabled = v),
            ),
        ] {
            let switch = gtk::Switch::new();
            switch.set_active(get(&state.borrow()));
            {
                let state = state.clone();
                let on_apply = on_apply.clone();
                switch.connect_active_notify(move |sw| {
                    {
                        let mut st = state.borrow_mut();
                        set(&mut st, sw.is_active());
                        st.save_settings();
                    }
                    on_apply();
                });
            }
            section.append(&labeled(label, &switch));
        }
        self.inner.content.append(&section);
    }

    fn alerts(&self) {
        let state = self.inner.state.clone();
        let on_apply = self.inner.on_apply.clone();
        let section = section("Alerts");
        let master = gtk::Switch::new();
        master.set_active(state.borrow().settings.alerts_enabled);
        {
            let state = state.clone();
            let on_apply = on_apply.clone();
            master.connect_active_notify(move |sw| {
                {
                    let mut st = state.borrow_mut();
                    st.settings.alerts_enabled = sw.is_active();
                    st.sync_alert_engine();
                    st.save_settings();
                }
                on_apply();
            });
        }
        section.append(&labeled("Enable notifications", &master));

        let kinds: Vec<(usize, AlertKind, bool, f64, u64)> = state
            .borrow()
            .settings
            .alerts
            .iter()
            .enumerate()
            .map(|(i, r)| (i, r.kind, r.enabled, r.threshold, r.cooldown_secs))
            .collect();
        for (index, kind, enabled, threshold, cooldown) in kinds {
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
            let switch = gtk::Switch::new();
            switch.set_active(enabled);
            {
                let state = state.clone();
                let on_apply = on_apply.clone();
                switch.connect_active_notify(move |sw| {
                    {
                        let mut st = state.borrow_mut();
                        if let Some(rule) = st.settings.alerts.get_mut(index) {
                            rule.enabled = sw.is_active();
                        }
                        st.sync_alert_engine();
                        st.save_settings();
                    }
                    on_apply();
                });
            }
            let label = gtk::Label::new(Some(kind.label()));
            label.set_xalign(0.0);
            label.set_hexpand(true);
            let threshold_spin = gtk::SpinButton::with_range(0.0, 1000.0, 1.0);
            threshold_spin.set_value(threshold);
            {
                let state = state.clone();
                let on_apply = on_apply.clone();
                threshold_spin.connect_value_changed(move |spin| {
                    {
                        let mut st = state.borrow_mut();
                        if let Some(rule) = st.settings.alerts.get_mut(index) {
                            rule.threshold = spin.value();
                        }
                        st.sync_alert_engine();
                        st.save_settings();
                    }
                    on_apply();
                });
            }
            let cooldown_spin = gtk::SpinButton::with_range(0.0, 86_400.0, 10.0);
            cooldown_spin.set_value(cooldown as f64);
            {
                let state = state.clone();
                cooldown_spin.connect_value_changed(move |spin| {
                    let mut st = state.borrow_mut();
                    if let Some(rule) = st.settings.alerts.get_mut(index) {
                        rule.cooldown_secs = spin.value() as u64;
                    }
                    st.save_settings();
                });
            }
            row.append(&switch);
            row.append(&label);
            row.append(&threshold_spin);
            row.append(&cooldown_spin);
            section.append(&row);
        }
        self.inner.content.append(&section);
    }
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
