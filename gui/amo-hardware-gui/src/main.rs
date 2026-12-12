//! amo-hardware GNOME monitor.
//!
//! GTK4 / Libadwaita front-end for the `amo-hardware` engine. Hardware
//! collection runs on a worker thread; the UI renders native Rust data
//! structures (no serialization layer).

mod app_state;
mod application;
mod chart_render;
mod dashboard_view;
mod editor_panel;
mod hardware_page;
mod ipc_server;
mod notifications;
mod profiles_page;
mod settings_page;
mod telemetry;
mod theme_gtk;
mod widget_view;
mod window;

fn main() -> gtk::glib::ExitCode {
    application::run()
}
