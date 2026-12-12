//! GTK application setup.

use crate::window::MainWindow;
use gtk::glib;
use gtk::prelude::*;

/// Create the application and run the GTK main loop.
pub fn run() -> glib::ExitCode {
    let app = adw::Application::builder()
        .application_id("dev.omid.AmoHardware")
        .build();
    app.connect_activate(|app| {
        let window = MainWindow::new(app);
        window.present();
    });
    app.run()
}
