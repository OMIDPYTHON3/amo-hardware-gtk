//! Dashboard canvas: free-form widget placement with drag, resize and context
//! menus.

use crate::app_state::AppState;
use crate::widget_view::WidgetView;
use gtk::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

#[derive(Clone)]
struct Inner {
    root: gtk::ScrolledWindow,
    state: Rc<RefCell<AppState>>,
    views: RefCell<Vec<WidgetView>>,
    on_select: Rc<dyn Fn()>,
    on_change: Rc<dyn Fn()>,
    edit_mode: Cell<bool>,
}

/// The dashboard canvas.
#[derive(Clone)]
pub struct DashboardView {
    inner: Rc<Inner>,
}

impl DashboardView {
    /// Build the canvas. `on_select` refreshes the editor, `on_change` reloads
    /// the dashboard after structural edits.
    pub fn new(
        state: Rc<RefCell<AppState>>,
        on_select: Rc<dyn Fn()>,
        on_change: Rc<dyn Fn()>,
    ) -> Self {
        let root = gtk::ScrolledWindow::new();
        root.set_hexpand(true);
        root.set_vexpand(true);
        root.set_policy(gtk::PolicyType::Automatic, gtk::PolicyType::Automatic);
        let view = DashboardView {
            inner: Rc::new(Inner {
                root,
                state,
                views: RefCell::new(Vec::new()),
                on_select,
                on_change,
                edit_mode: Cell::new(false),
            }),
        };
        view.rebuild();
        view
    }

    /// Root widget.
    pub fn root(&self) -> &gtk::ScrolledWindow {
        &self.inner.root
    }

    /// Toggle edit mode (shows drag/resize handles).
    pub fn set_edit_mode(&self, edit: bool) {
        self.inner.edit_mode.set(edit);
        self.rebuild();
    }

    /// Refresh data of every widget.
    pub fn refresh(&self) {
        let state = self.inner.state.borrow();
        for view in self.inner.views.borrow().iter() {
            view.refresh(&state);
        }
    }

    /// Rebuild the canvas from the active dashboard.
    pub fn rebuild(&self) {
        let theme = {
            let state = self.inner.state.borrow();
            state.themes.active().cloned().unwrap_or_default()
        };
        let (widgets, canvas_w, canvas_h, grid, snap, pinned) = {
            let state = self.inner.state.borrow();
            match state.active_dashboard() {
                Some(d) => (
                    d.widgets.clone(),
                    d.canvas_width,
                    d.canvas_height,
                    d.grid_size,
                    d.snap_to_grid,
                    state.settings.window.pinned,
                ),
                None => (Vec::new(), 800, 600, 8, true, true),
            }
        };
        let edit = self.inner.edit_mode.get();
        let fixed = gtk::Fixed::new();
        fixed.set_size_request(canvas_w, canvas_h);
        fixed.add_css_class("amo-canvas");
        let mut views = Vec::new();

        for config in widgets.iter().filter(|w| w.visible) {
            let view = WidgetView::new(config, &theme);
            view.root
                .set_size_request(config.layout.width, config.layout.height);
            view.handle.set_visible(edit);
            fixed.put(&view.root, config.layout.x as f64, config.layout.y as f64);

            // Selection.
            let click = gtk::GestureClick::new();
            click.set_button(1);
            {
                let state = Rc::clone(&self.inner.state);
                let on_select = Rc::clone(&self.inner.on_select);
                let id = config.id;
                click.connect_pressed(move |_, n, _, _| {
                    if n != 1 {
                        return;
                    }
                    state.borrow_mut().selected = Some(id);
                    on_select();
                });
            }
            view.root.add_controller(click);

            if edit && !pinned {
                self.attach_drag(&view, &fixed, config.id, grid, snap);
                self.attach_resize(&view, config.id, grid, snap);
            }
            self.attach_context_menu(&view, config.id, &theme);
            views.push(view);
        }
        if views.is_empty() {
            let empty = gtk::Label::new(Some(
                "This dashboard is empty.\nUse “Add widget” in the editor to place one.",
            ));
            empty.add_css_class("amo-empty");
            empty.set_justify(gtk::Justification::Center);
            fixed.put(&empty, 24.0, 24.0);
        }
        *self.inner.views.borrow_mut() = views;
        self.inner.root.set_child(Some(&fixed));
    }

    fn attach_drag(
        &self,
        view: &WidgetView,
        fixed: &gtk::Fixed,
        id: amo_hardware_gui_core::widget::WidgetId,
        grid: i32,
        snap: bool,
    ) {
        let drag = gtk::GestureDrag::new();
        drag.set_button(1);
        let start = Rc::new(Cell::new((0i32, 0i32)));
        {
            let start = Rc::clone(&start);
            let state = Rc::clone(&self.inner.state);
            drag.connect_drag_begin(move |_, _, _| {
                let st = state.borrow();
                if let Some(w) = st.active_dashboard().and_then(|d| d.widget(id)) {
                    start.set((w.layout.x, w.layout.y));
                }
            });
        }
        {
            let start = Rc::clone(&start);
            let fixed = fixed.clone();
            let root = view.root.clone();
            drag.connect_drag_update(move |_, dx, dy| {
                let (sx, sy) = start.get();
                let nx = (sx + dx as i32).max(0);
                let ny = (sy + dy as i32).max(0);
                fixed.move_(&root, nx as f64, ny as f64);
            });
        }
        {
            let start = Rc::clone(&start);
            let fixed = fixed.clone();
            let root = view.root.clone();
            let state = Rc::clone(&self.inner.state);
            let on_change = Rc::clone(&self.inner.on_change);
            drag.connect_drag_end(move |_, dx, dy| {
                let (sx, sy) = start.get();
                {
                    let mut st = state.borrow_mut();
                    if let Some(d) = st.active_dashboard_mut() {
                        d.move_widget(id, sx + dx as i32, sy + dy as i32);
                    }
                    st.save_profiles();
                }
                let pos = {
                    let st = state.borrow();
                    st.active_dashboard()
                        .and_then(|d| d.widget(id))
                        .map(|w| (w.layout.x, w.layout.y))
                };
                if let Some((x, y)) = pos {
                    fixed.move_(&root, x as f64, y as f64);
                }
                let _ = grid;
                let _ = snap;
                on_change();
            });
        }
        view.header.add_controller(drag);
    }

    fn attach_resize(
        &self,
        view: &WidgetView,
        id: amo_hardware_gui_core::widget::WidgetId,
        grid: i32,
        snap: bool,
    ) {
        let drag = gtk::GestureDrag::new();
        drag.set_button(1);
        let start = Rc::new(Cell::new((0i32, 0i32)));
        {
            let start = Rc::clone(&start);
            let state = Rc::clone(&self.inner.state);
            drag.connect_drag_begin(move |_, _, _| {
                let st = state.borrow();
                if let Some(w) = st.active_dashboard().and_then(|d| d.widget(id)) {
                    start.set((w.layout.width, w.layout.height));
                }
            });
        }
        {
            let start = Rc::clone(&start);
            let root = view.root.clone();
            drag.connect_drag_update(move |_, dx, dy| {
                let (sw, sh) = start.get();
                let min_w = amo_hardware_gui_core::widget::WidgetLayout::MIN_WIDTH;
                let min_h = amo_hardware_gui_core::widget::WidgetLayout::MIN_HEIGHT;
                root.set_size_request((sw + dx as i32).max(min_w), (sh + dy as i32).max(min_h));
            });
        }
        {
            let start = Rc::clone(&start);
            let root = view.root.clone();
            let state = Rc::clone(&self.inner.state);
            let on_change = Rc::clone(&self.inner.on_change);
            drag.connect_drag_end(move |_, dx, dy| {
                let (sw, sh) = start.get();
                {
                    let mut st = state.borrow_mut();
                    if let Some(d) = st.active_dashboard_mut() {
                        d.resize_widget(id, sw + dx as i32, sh + dy as i32);
                    }
                    st.save_profiles();
                }
                let size = {
                    let st = state.borrow();
                    st.active_dashboard()
                        .and_then(|d| d.widget(id))
                        .map(|w| (w.layout.width, w.layout.height))
                };
                if let Some((w, h)) = size {
                    root.set_size_request(w, h);
                }
                let _ = (grid, snap);
                on_change();
            });
        }
        view.handle.add_controller(drag);
    }

    fn attach_context_menu(
        &self,
        view: &WidgetView,
        id: amo_hardware_gui_core::widget::WidgetId,
        theme: &amo_hardware_gui_core::theme::Theme,
    ) {
        let popover = gtk::Popover::new();
        popover.set_parent(&view.root);
        popover.add_css_class("amo-menu");
        let content = gtk::Box::new(gtk::Orientation::Vertical, 2);
        type WidgetAction = Box<dyn Fn(&Rc<RefCell<AppState>>)>;
        let actions: Vec<(&str, WidgetAction)> = vec![
            (
                "Edit",
                Box::new(move |state: &Rc<RefCell<AppState>>| {
                    state.borrow_mut().selected = Some(id);
                }),
            ),
            (
                "Duplicate",
                Box::new(move |state: &Rc<RefCell<AppState>>| {
                    if let Some(d) = state.borrow_mut().active_dashboard_mut() {
                        d.duplicate_widget(id);
                    }
                }),
            ),
            (
                "Reset appearance",
                Box::new(move |state: &Rc<RefCell<AppState>>| {
                    if let Some(d) = state.borrow_mut().active_dashboard_mut() {
                        d.reset_widget(id);
                    }
                }),
            ),
            (
                "Hide",
                Box::new(move |state: &Rc<RefCell<AppState>>| {
                    if let Some(d) = state.borrow_mut().active_dashboard_mut() {
                        d.set_visible(id, false);
                    }
                }),
            ),
            (
                "Remove",
                Box::new(move |state: &Rc<RefCell<AppState>>| {
                    if let Some(d) = state.borrow_mut().active_dashboard_mut() {
                        d.remove_widget(id);
                    }
                }),
            ),
        ];
        for (label, action) in actions {
            let button = gtk::Button::with_label(label);
            button.add_css_class("flat");
            button.set_halign(gtk::Align::Fill);
            let state = Rc::clone(&self.inner.state);
            let popover = popover.clone();
            let on_change = Rc::clone(&self.inner.on_change);
            button.connect_clicked(move |_| {
                popover.popdown();
                action(&state);
                state.borrow().save_profiles();
                on_change();
            });
            content.append(&button);
        }
        popover.set_child(Some(&content));

        let click = gtk::GestureClick::new();
        click.set_button(3);
        let popover_clone = popover.clone();
        click.connect_pressed(move |_, _, x, y| {
            popover_clone
                .set_pointing_to(Some(&gtk::gdk::Rectangle::new(x as i32, y as i32, 1, 1)));
            popover_clone.popup();
        });
        view.root.add_controller(click);
        let _ = theme;
    }
}
