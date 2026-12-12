//! Native desktop notifications for alert events.

use amo_hardware_gui_core::alerts::{AlertEvent, AlertUrgency};
use gtk::prelude::*;
use std::sync::atomic::{AtomicU64, Ordering};

static COUNTER: AtomicU64 = AtomicU64::new(0);

/// Send a notification through the application's GNotification channel
/// (org.freedesktop.Notifications on GNOME).
pub fn send(app: &adw::Application, event: &AlertEvent) {
    let notification = gtk::gio::Notification::new(&event.title);
    notification.set_body(Some(&event.body));
    notification.set_priority(match event.urgency {
        AlertUrgency::Low => gtk::gio::NotificationPriority::Low,
        AlertUrgency::Normal => gtk::gio::NotificationPriority::Normal,
        AlertUrgency::High => gtk::gio::NotificationPriority::High,
        AlertUrgency::Critical => gtk::gio::NotificationPriority::Urgent,
    });
    let id = format!(
        "amo-hardware-{}-{}",
        event.kind.label().replace(' ', "-"),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    );
    app.send_notification(Some(&id), &notification);
}
