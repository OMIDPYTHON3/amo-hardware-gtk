//! Profile manager page: activate, create, rename, duplicate, delete, import
//! and export profiles (TOML).

use crate::app_state::AppState;
use gtk::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

#[derive(Clone)]
struct Inner {
    root: gtk::ScrolledWindow,
    content: gtk::Box,
    state: Rc<RefCell<AppState>>,
    on_change: Rc<dyn Fn()>,
}

/// The profile management page.
#[derive(Clone)]
pub struct ProfilesPage {
    inner: Rc<Inner>,
}

impl ProfilesPage {
    /// Build the page.
    pub fn new(state: Rc<RefCell<AppState>>, on_change: Rc<dyn Fn()>) -> Self {
        let content = gtk::Box::new(gtk::Orientation::Vertical, 8);
        content.add_css_class("amo-page");
        content.set_margin_top(12);
        content.set_margin_bottom(12);
        content.set_margin_start(12);
        content.set_margin_end(12);
        let root = gtk::ScrolledWindow::new();
        root.set_vexpand(true);
        root.set_hexpand(true);
        root.set_child(Some(&content));
        let page = ProfilesPage {
            inner: Rc::new(Inner {
                root,
                content,
                state,
                on_change,
            }),
        };
        page.refresh();
        page
    }

    /// Root widget.
    pub fn root(&self) -> &gtk::ScrolledWindow {
        &self.inner.root
    }

    /// Rebuild the page content.
    pub fn refresh(&self) {
        let content = &self.inner.content;
        while let Some(child) = content.first_child() {
            child.unparent();
        }
        let state = self.inner.state.clone();
        let on_change = self.inner.on_change.clone();

        let title = gtk::Label::new(Some("Profiles"));
        title.add_css_class("amo-page-title");
        title.set_xalign(0.0);
        content.append(&title);
        let hint = gtk::Label::new(Some(
            "Profiles bundle dashboards, widgets and layouts. Settings are stored separately in TOML.",
        ));
        hint.set_wrap(true);
        hint.set_xalign(0.0);
        hint.add_css_class("amo-empty");
        content.append(&hint);

        let names: Vec<String> = state.borrow().profiles.names();
        let active = state.borrow().profiles.active.clone();
        let labels: Vec<&str> = names.iter().map(String::as_str).collect();
        let dropdown = gtk::DropDown::from_strings(&labels);
        if let Some(pos) = names.iter().position(|n| *n == active) {
            dropdown.set_selected(pos as u32);
        }

        let row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        row.append(&dropdown);
        let activate = gtk::Button::with_label("Activate");
        {
            let state = state.clone();
            let on_change = on_change.clone();
            let names = names.clone();
            let dropdown = dropdown.clone();
            activate.connect_clicked(move |_| {
                if let Some(name) = names.get(dropdown.selected() as usize) {
                    {
                        let mut st = state.borrow_mut();
                        let _ = st.profiles.set_active(name);
                        st.settings.active_profile = name.clone();
                        st.save_settings();
                        st.save_profiles();
                    }
                    on_change();
                }
            });
        }
        row.append(&activate);
        content.append(&row);

        let name_entry = gtk::Entry::new();
        name_entry.set_placeholder_text(Some("New profile name"));
        content.append(&name_entry);
        let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        for (label, action) in [
            ("Create", Action::Create),
            ("Rename", Action::Rename),
            ("Duplicate", Action::Duplicate),
            ("Delete", Action::Delete),
        ] {
            let button = gtk::Button::with_label(label);
            let state = state.clone();
            let on_change = on_change.clone();
            let entry = name_entry.clone();
            let dropdown = dropdown.clone();
            let names = names.clone();
            button.connect_clicked(move |_| {
                let selected = names
                    .get(dropdown.selected() as usize)
                    .cloned()
                    .unwrap_or_default();
                let typed = entry.text().to_string();
                {
                    let mut st = state.borrow_mut();
                    let result = match action {
                        Action::Create => st.profiles.create(&typed),
                        Action::Rename => st.profiles.rename(&selected, &typed),
                        Action::Duplicate => st.profiles.duplicate(&selected).map(|_| ()),
                        Action::Delete => st.profiles.delete(&selected),
                    };
                    if result.is_ok() {
                        st.save_profiles();
                    }
                }
                on_change();
            });
            buttons.append(&button);
        }
        content.append(&buttons);

        // Dashboards of the active profile.
        let dashboards: Vec<String> = state
            .borrow()
            .profiles
            .active()
            .map(|p| {
                p.dashboards
                    .iter()
                    .map(|d| format!("{} ({} widgets)", d.name, d.widgets.len()))
                    .collect()
            })
            .unwrap_or_default();
        let dash_title = gtk::Label::new(Some("Dashboards of the active profile"));
        dash_title.set_xalign(0.0);
        dash_title.add_css_class("amo-editor-section-title");
        content.append(&dash_title);
        for d in dashboards {
            let label = gtk::Label::new(Some(&d));
            label.set_xalign(0.0);
            content.append(&label);
        }

        // Import / export.
        let io_title = gtk::Label::new(Some("Import / export profile (TOML)"));
        io_title.set_xalign(0.0);
        io_title.add_css_class("amo-editor-section-title");
        content.append(&io_title);
        let path_entry = gtk::Entry::new();
        path_entry.set_placeholder_text(Some("/path/to/profile.toml"));
        content.append(&path_entry);
        let io_row = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        let export = gtk::Button::with_label("Export active");
        {
            let state = state.clone();
            let path_entry = path_entry.clone();
            export.connect_clicked(move |_| {
                let st = state.borrow();
                if let Ok(text) = st.profiles.export(&st.profiles.active) {
                    let _ = std::fs::write(path_entry.text().as_str(), text);
                }
            });
        }
        let import = gtk::Button::with_label("Import");
        {
            let state = state.clone();
            let on_change = on_change.clone();
            let path_entry = path_entry.clone();
            import.connect_clicked(move |_| {
                if let Ok(text) = std::fs::read_to_string(path_entry.text().as_str()) {
                    {
                        let mut st = state.borrow_mut();
                        let _ = st.profiles.import(&text);
                        st.save_profiles();
                    }
                    on_change();
                }
            });
        }
        io_row.append(&export);
        io_row.append(&import);
        content.append(&io_row);
    }
}

#[derive(Clone, Copy)]
enum Action {
    Create,
    Rename,
    Duplicate,
    Delete,
}
