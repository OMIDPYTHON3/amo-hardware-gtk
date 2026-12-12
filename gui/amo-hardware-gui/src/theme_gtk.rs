//! Applies a core [`Theme`] to GTK through a single CSS provider.

use amo_hardware_gui_core::theme::Theme;

/// Extra layout CSS that complements the generated theme.
const BASE_CSS: &str = r#"
.amo-window { border-radius: 0; }
.amo-transparent { background-color: transparent; }
.amo-widget-header { padding: 1px; }
.amo-resize-handle { min-width: 18px; min-height: 18px; opacity: 0.45; }
.amo-resize-grip { font-size: 10px; }
.amo-editor {
  padding: 10px;
  border-left: 1px solid rgba(128,128,128,0.25);
}
.amo-editor-content { padding: 6px; }
.amo-editor-title { font-size: 1.15em; font-weight: 700; }
.amo-editor-section {
  padding: 8px;
  border-radius: 8px;
  background-color: rgba(128,128,128,0.08);
}
.amo-editor-section-title { font-weight: 600; opacity: 0.85; }
.amo-editor-label { font-size: 0.85em; opacity: 0.7; }
.amo-page-title { font-size: 1.4em; font-weight: 700; }
.amo-kv-key { opacity: 0.7; }
.amo-widget-row { font-size: 0.9em; }
.amo-menu { padding: 6px; }
.amo-canvas { background-color: transparent; }
"#;

/// Holds the CSS provider so theme switches replace, not stack, stylesheets.
#[derive(Clone)]
pub struct ThemeApplier {
    provider: gtk::CssProvider,
}

impl ThemeApplier {
    /// Create the provider and attach it to the default display.
    pub fn new() -> Self {
        let provider = gtk::CssProvider::new();
        if let Some(display) = gtk::gdk::Display::default() {
            gtk::style_context_add_provider_for_display(
                &display,
                &provider,
                gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
            );
        }
        ThemeApplier { provider }
    }

    /// Apply a theme (generated CSS + layout CSS).
    pub fn apply(&self, theme: &Theme) {
        let css = format!("{}\n{}", theme.to_css(), BASE_CSS);
        self.provider.load_from_string(&css);
    }
}

impl Default for ThemeApplier {
    fn default() -> Self {
        Self::new()
    }
}
