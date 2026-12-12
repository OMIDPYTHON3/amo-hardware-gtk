//! Main application window: pages, window modes, telemetry pump, IPC command
//! handling and geometry persistence.

use crate::app_state::AppState;
use crate::dashboard_view::DashboardView;
use crate::editor_panel::EditorPanel;
use crate::hardware_page::HardwarePage;
use crate::ipc_server::{IpcServer, SharedTelemetry};
use crate::notifications;
use crate::profiles_page::ProfilesPage;
use crate::settings_page::SettingsPage;
use crate::telemetry::{TelemetryConfig, TelemetryUpdate, TelemetryWorker};
use crate::theme_gtk::ThemeApplier;
use adw::prelude::*;
use amo_hardware_gui_core::ipc::{socket_path, ClientCommand};
use amo_hardware_gui_core::settings::WindowMode;
use gtk::glib;
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

struct Inner {
    window: adw::ApplicationWindow,
    state: Rc<RefCell<AppState>>,
    dashboard: DashboardView,
    editor: EditorPanel,
    hardware: HardwarePage,
    switcher: gtk::StackSwitcher,
    menu: gtk::Popover,
    telemetry: RefCell<Option<TelemetryWorker>>,
    ipc: RefCell<Option<IpcServer>>,
    shared: SharedTelemetry,
    running: Rc<Cell<bool>>,
    pending_rx: RefCell<Option<mpsc::Receiver<TelemetryUpdate>>>,
}

/// The application window handle.
#[derive(Clone)]
pub struct MainWindow {
    inner: Rc<Inner>,
}

impl MainWindow {
    /// Build the window and start telemetry / IPC.
    pub fn new(app: &adw::Application) -> Self {
        let state = Rc::new(RefCell::new(AppState::load()));
        let applier = ThemeApplier::new();
        if let Some(theme) = state.borrow().themes.active() {
            applier.apply(theme);
        }

        let window = adw::ApplicationWindow::builder()
            .application(app)
            .title("amo-hardware")
            .default_width(1200)
            .default_height(800)
            .build();
        window.add_css_class("amo-window");

        let stack = gtk::Stack::new();
        stack.set_hexpand(true);
        stack.set_vexpand(true);

        let editor_slot: Rc<RefCell<Option<EditorPanel>>> = Rc::new(RefCell::new(None));

        let on_select = {
            let slot = Rc::clone(&editor_slot);
            Rc::new(move || {
                if let Some(editor) = slot.borrow().as_ref() {
                    editor.refresh();
                }
            }) as Rc<dyn Fn()>
        };
        let on_change = {
            let slot = Rc::clone(&editor_slot);
            Rc::new(move || {
                if let Some(editor) = slot.borrow().as_ref() {
                    editor.refresh();
                }
            }) as Rc<dyn Fn()>
        };
        let dashboard = DashboardView::new(Rc::clone(&state), on_select, on_change);

        let on_rebuild = {
            let dashboard = dashboard.clone();
            let slot = Rc::clone(&editor_slot);
            Rc::new(move || {
                dashboard.rebuild();
                if let Some(editor) = slot.borrow().as_ref() {
                    editor.refresh();
                }
            }) as Rc<dyn Fn()>
        };
        let on_theme = {
            let state = Rc::clone(&state);
            let dashboard = dashboard.clone();
            let applier = applier.clone();
            let slot = Rc::clone(&editor_slot);
            Rc::new(move || {
                if let Some(theme) = state.borrow().themes.active() {
                    applier.apply(theme);
                }
                dashboard.rebuild();
                if let Some(editor) = slot.borrow().as_ref() {
                    editor.refresh();
                }
            }) as Rc<dyn Fn()>
        };
        let editor = EditorPanel::new(
            Rc::clone(&state),
            Rc::clone(&on_rebuild),
            Rc::clone(&on_theme),
        );
        *editor_slot.borrow_mut() = Some(editor.clone());

        let dashboard_page = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        dashboard_page.append(dashboard.root());
        dashboard_page.append(editor.root());
        stack.add_titled(&dashboard_page, Some("dashboard"), "Dashboard");

        let hardware = HardwarePage::new();
        stack.add_titled(hardware.root(), Some("hardware"), "Hardware");

        let profiles = ProfilesPage::new(Rc::clone(&state), {
            let dashboard = dashboard.clone();
            let editor = editor.clone();
            Rc::new(move || {
                dashboard.rebuild();
                editor.refresh();
            }) as Rc<dyn Fn()>
        });
        stack.add_titled(profiles.root(), Some("profiles"), "Profiles");

        let on_apply = {
            let window = window.clone();
            let state = Rc::clone(&state);
            Rc::new(move || {
                apply_window_settings(&window, &state);
            }) as Rc<dyn Fn()>
        };
        let settings = SettingsPage::new(Rc::clone(&state), on_apply, Rc::clone(&on_theme));
        stack.add_titled(settings.root(), Some("settings"), "Settings");

        let switcher = gtk::StackSwitcher::new();
        switcher.set_stack(Some(&stack));
        let header = adw::HeaderBar::new();
        header.set_title_widget(Some(&switcher));
        let menu_button = gtk::MenuButton::new();
        menu_button.set_icon_name("open-menu-symbolic");
        let menu = gtk::Popover::new();
        menu_button.set_popover(Some(&menu));
        header.pack_end(&menu_button);

        let layout = gtk::Box::new(gtk::Orientation::Vertical, 0);
        layout.append(&header);
        layout.append(&stack);
        window.set_content(Some(&layout));

        let shared: SharedTelemetry = Arc::new(Mutex::new(None));
        let running = Rc::new(Cell::new(true));
        {
            let running = Rc::clone(&running);
            let state = Rc::clone(&state);
            window.connect_close_request(move |w| {
                running.set(false);
                {
                    let mut st = state.borrow_mut();
                    if st.settings.window.remember_geometry {
                        st.settings.window.width = w.width();
                        st.settings.window.height = w.height();
                    }
                    st.save_all();
                }
                glib::Propagation::Proceed
            });
        }

        let this = MainWindow {
            inner: Rc::new(Inner {
                window,
                state,
                dashboard,
                editor,
                hardware,
                switcher: switcher.clone(),
                menu,
                telemetry: RefCell::new(None),
                ipc: RefCell::new(None),
                shared,
                running,
                pending_rx: RefCell::new(None),
            }),
        };
        this.install_menu();
        this.install_actions(app);
        this.apply_window_settings();
        this.start_background(app);
        this
    }

    /// Present the window.
    pub fn present(&self) {
        self.inner.window.present();
    }

    fn apply_window_settings(&self) {
        apply_window_settings(&self.inner.window, &self.inner.state);
        let compact = self.inner.state.borrow().settings.window.mode == WindowMode::CompactPanel;
        self.inner.switcher.set_visible(!compact);
        self.inner.editor.root().set_visible(!compact);
        self.inner
            .dashboard
            .set_edit_mode(self.inner.state.borrow().edit_mode);
    }

    fn install_menu(&self) {
        let content = gtk::Box::new(gtk::Orientation::Vertical, 2);
        let add_mode = |content: &gtk::Box, mode: WindowMode, this: &MainWindow| {
            let button = gtk::Button::with_label(mode.label());
            button.add_css_class("flat");
            button.set_halign(gtk::Align::Fill);
            let this = this.clone();
            button.connect_clicked(move |_| {
                {
                    let mut st = this.inner.state.borrow_mut();
                    st.settings.window.mode = mode;
                    let (w, h) = mode.default_size();
                    st.settings.window.width = w;
                    st.settings.window.height = h;
                    st.save_settings();
                }
                this.apply_window_settings();
                this.inner.menu.popdown();
            });
            content.append(&button);
        };
        add_mode(&content, WindowMode::Normal, self);
        add_mode(&content, WindowMode::FloatingWidget, self);
        add_mode(&content, WindowMode::CompactPanel, self);

        content.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        for (label, action) in [
            ("Toggle edit mode (Ctrl+E)", MenuAction::Edit),
            (
                "Toggle click-through (Ctrl+Shift+C)",
                MenuAction::ClickThrough,
            ),
            ("Toggle pin layout", MenuAction::Pin),
            ("Toggle transparency", MenuAction::Transparent),
            ("Refresh hardware inventory (F5)", MenuAction::Refresh),
        ] {
            let button = gtk::Button::with_label(label);
            button.add_css_class("flat");
            button.set_halign(gtk::Align::Fill);
            let this = self.clone();
            button.connect_clicked(move |_| {
                this.run_menu_action(action);
                this.inner.menu.popdown();
            });
            content.append(&button);
        }
        content.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        let note = gtk::Label::new(Some(
            "Wayland: window size, position and always-on-top are controlled by the compositor or the GNOME Shell extension.",
        ));
        note.set_wrap(true);
        note.set_max_width_chars(32);
        note.add_css_class("amo-empty");
        content.append(&note);
        self.inner.menu.set_child(Some(&content));
    }

    fn run_menu_action(&self, action: MenuAction) {
        match action {
            MenuAction::Edit => self.toggle_edit(),
            MenuAction::ClickThrough => {
                let value = {
                    let mut st = self.inner.state.borrow_mut();
                    st.settings.window.click_through = !st.settings.window.click_through;
                    st.save_settings();
                    st.settings.window.click_through
                };
                set_click_through(&self.inner.window, value);
            }
            MenuAction::Pin => {
                {
                    let mut st = self.inner.state.borrow_mut();
                    st.settings.window.pinned = !st.settings.window.pinned;
                    st.save_settings();
                }
                self.inner
                    .dashboard
                    .set_edit_mode(self.inner.state.borrow().edit_mode);
            }
            MenuAction::Transparent => {
                let value = {
                    let mut st = self.inner.state.borrow_mut();
                    st.settings.window.transparent = !st.settings.window.transparent;
                    st.save_settings();
                    st.settings.window.transparent
                };
                if value {
                    self.inner.window.add_css_class("amo-transparent");
                } else {
                    self.inner.window.remove_css_class("amo-transparent");
                }
            }
            MenuAction::Refresh => {
                if let Some(worker) = self.inner.telemetry.borrow_mut().take() {
                    drop(worker);
                }
                self.restart_telemetry();
            }
        }
    }

    fn toggle_edit(&self) {
        let edit = {
            let mut st = self.inner.state.borrow_mut();
            st.edit_mode = !st.edit_mode;
            st.edit_mode
        };
        self.inner.dashboard.set_edit_mode(edit);
        self.inner.editor.refresh();
    }

    fn install_actions(&self, app: &adw::Application) {
        type ActionSpec = (&'static str, &'static [&'static str], Box<dyn Fn()>);
        let actions: Vec<ActionSpec> = vec![
            (
                "quit",
                &["<Ctrl>q"],
                Box::new({
                    let app = app.clone();
                    move || app.quit()
                }),
            ),
            (
                "edit",
                &["<Ctrl>e"],
                Box::new({
                    let this = self.clone();
                    move || this.toggle_edit()
                }),
            ),
            (
                "click-through",
                &["<Ctrl><Shift>c"],
                Box::new({
                    let this = self.clone();
                    move || this.run_menu_action(MenuAction::ClickThrough)
                }),
            ),
            (
                "refresh",
                &["F5"],
                Box::new({
                    let this = self.clone();
                    move || this.run_menu_action(MenuAction::Refresh)
                }),
            ),
            (
                "mode-normal",
                &["<Ctrl>1"],
                Box::new({
                    let this = self.clone();
                    move || this.set_mode(WindowMode::Normal)
                }),
            ),
            (
                "mode-floating",
                &["<Ctrl>2"],
                Box::new({
                    let this = self.clone();
                    move || this.set_mode(WindowMode::FloatingWidget)
                }),
            ),
            (
                "mode-compact",
                &["<Ctrl>3"],
                Box::new({
                    let this = self.clone();
                    move || this.set_mode(WindowMode::CompactPanel)
                }),
            ),
        ];
        for (name, accels, callback) in actions {
            let action = gtk::gio::SimpleAction::new(name, None);
            action.connect_activate(move |_, _| callback());
            app.add_action(&action);
            let accel_refs: Vec<&str> = accels.to_vec();
            app.set_accels_for_action(&format!("app.{name}"), &accel_refs);
        }
    }

    fn set_mode(&self, mode: WindowMode) {
        {
            let mut st = self.inner.state.borrow_mut();
            st.settings.window.mode = mode;
            let (w, h) = mode.default_size();
            st.settings.window.width = w;
            st.settings.window.height = h;
            st.save_settings();
        }
        self.apply_window_settings();
    }

    fn start_background(&self, app: &adw::Application) {
        self.restart_telemetry();

        let (cmd_tx, cmd_rx) = mpsc::channel::<ClientCommand>();
        let runtime = runtime_dir();
        let server = IpcServer::spawn(
            socket_path(&runtime),
            cmd_tx,
            Arc::clone(&self.inner.shared),
        );
        *self.inner.ipc.borrow_mut() = Some(server);

        // UI pump: telemetry + IPC commands, on the GTK main thread.
        let this = self.clone();
        let app = app.clone();
        let cmd_rx = Rc::new(RefCell::new(cmd_rx));
        glib::timeout_add_local(Duration::from_millis(100), move || {
            if !this.inner.running.get() {
                return glib::ControlFlow::Break;
            }
            let mut got_snapshot = false;
            let mut got_inventory = false;
            if let Some(rx) = this.inner.pending_rx.borrow().as_ref() {
                while let Ok(update) = rx.try_recv() {
                    match update {
                        TelemetryUpdate::Inventory(inv) => {
                            this.inner.state.borrow_mut().set_inventory(*inv);
                            got_inventory = true;
                        }
                        TelemetryUpdate::Snapshot(snap) => {
                            let events = this.inner.state.borrow_mut().push_snapshot(*snap);
                            for event in events {
                                notifications::send(&app, &event);
                            }
                            if let Some(line) = this.inner.state.borrow().telemetry_line {
                                if let Ok(mut shared) = this.inner.shared.lock() {
                                    *shared = Some(line);
                                }
                            }
                            got_snapshot = true;
                        }
                        TelemetryUpdate::Error(message) => eprintln!("telemetry: {message}"),
                    }
                }
            }
            while let Ok(command) = cmd_rx.borrow().try_recv() {
                this.handle_command(command);
            }
            if got_inventory {
                let inventory = this.inner.state.borrow().inventory.clone();
                if let Some(inventory) = inventory {
                    this.inner.hardware.set_inventory(&inventory);
                }
                this.inner.dashboard.rebuild();
            }
            if got_snapshot {
                this.inner.dashboard.refresh();
            }
            glib::ControlFlow::Continue
        });
    }

    fn restart_telemetry(&self) {
        if let Some(mut worker) = self.inner.telemetry.borrow_mut().take() {
            worker.stop();
        }
        let settings = self.inner.state.borrow().settings.clone();
        let mut config = TelemetryConfig::new(settings.interval());
        if settings.elevated_readonly {
            config.access = amo_hardware::access::AccessPolicy::elevated_read_only();
        }
        if settings.external_tools {
            config.external_tools = amo_hardware::exec::ExternalTools::enabled();
            config.access.allow_external_commands = true;
        }
        let (tx, rx) = mpsc::channel();
        let worker = TelemetryWorker::spawn(config, tx);
        *self.inner.telemetry.borrow_mut() = Some(worker);
        *self.inner.pending_rx.borrow_mut() = Some(rx);
    }

    fn handle_command(&self, command: ClientCommand) {
        match command {
            ClientCommand::Show => self.inner.window.present(),
            ClientCommand::Hide => self.inner.window.set_visible(false),
            ClientCommand::Toggle => {
                if self.inner.window.is_visible() {
                    self.inner.window.set_visible(false);
                } else {
                    self.inner.window.present();
                }
            }
            ClientCommand::Quit => {
                if let Some(app) = self.inner.window.application() {
                    app.quit();
                }
            }
            ClientCommand::Subscribe | ClientCommand::Ping => {}
            ClientCommand::SetMode(mode) => self.set_mode(mode),
            ClientCommand::SetPinned(pinned) => {
                {
                    let mut st = self.inner.state.borrow_mut();
                    st.settings.window.pinned = pinned;
                    st.save_settings();
                }
                self.inner
                    .dashboard
                    .set_edit_mode(self.inner.state.borrow().edit_mode);
            }
            ClientCommand::SetClickThrough(enabled) => {
                {
                    let mut st = self.inner.state.borrow_mut();
                    st.settings.window.click_through = enabled;
                    st.save_settings();
                }
                set_click_through(&self.inner.window, enabled);
            }
        }
    }
}

#[derive(Clone, Copy)]
enum MenuAction {
    Edit,
    ClickThrough,
    Pin,
    Transparent,
    Refresh,
}

/// Apply window settings (mode, decorations, opacity, transparency).
pub fn apply_window_settings(window: &adw::ApplicationWindow, state: &Rc<RefCell<AppState>>) {
    let st = state.borrow();
    let ws = &st.settings.window;
    let decorated = ws.decorations && !ws.frameless && ws.mode == WindowMode::Normal;
    window.set_decorated(decorated);
    // Compact mode hides the page switcher; the pages stay reachable through
    // the menu and keyboard shortcuts.
    let _ = ws.mode;
    window.set_opacity(ws.opacity.clamp(0.1, 1.0));
    if ws.transparent {
        window.add_css_class("amo-transparent");
    } else {
        window.remove_css_class("amo-transparent");
    }
    window.set_default_size(ws.width, ws.height);
}

/// Enable or disable pointer pass-through on the window surface.
///
/// Wayland supports input regions, so this works on GNOME; use the keyboard
/// shortcut Ctrl+Shift+C (or the Shell extension) to disable it again.
pub fn set_click_through(window: &adw::ApplicationWindow, enabled: bool) {
    let Some(surface) = window.surface() else {
        return;
    };
    if enabled {
        surface.set_input_region(&cairo::Region::create());
    } else {
        let scale = window.scale_factor();
        let rect = cairo::RectangleInt::new(
            0,
            0,
            (window.width() * scale).max(1),
            (window.height() * scale).max(1),
        );
        surface.set_input_region(&cairo::Region::create_rectangle(&rect));
    }
}

fn runtime_dir() -> PathBuf {
    std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
}
