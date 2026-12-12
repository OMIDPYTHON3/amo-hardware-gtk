//! GTK-independent core of the amo-hardware GNOME monitor.
//!
//! Everything in this crate is pure Rust: widget and dashboard models, the
//! metric catalog, chart geometry, themes, settings, profiles, alerts, bounded
//! history and the local IPC protocol. The GTK4/Libadwaita application crate
//! renders these structures; it contains no hardware logic of its own.
//!
//! No JSON is used anywhere. Configuration and themes are stored in TOML, and
//! hardware data comes directly from the `amo-hardware` engine as native
//! structs.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod alerts;
pub mod charts;
pub mod dashboard;
pub mod error;
pub mod history;
pub mod ipc;
pub mod metric;
pub mod profile;
pub mod settings;
pub mod store;
pub mod theme;
pub mod widget;

#[cfg(test)]
mod test_support;

pub use error::{GuiError, Result};
pub use metric::{MetricCategory, MetricDescriptor, MetricId, Sample};
pub use widget::{VisualizationKind, WidgetConfig, WidgetId, WidgetLayout};
