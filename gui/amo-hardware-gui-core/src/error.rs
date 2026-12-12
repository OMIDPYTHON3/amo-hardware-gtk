//! Error type for the GUI core.

use std::path::PathBuf;

/// GUI core error.
#[derive(Debug, thiserror::Error)]
pub enum GuiError {
    /// Filesystem error with the path that caused it.
    #[error("I/O error at {path}: {source}")]
    Io {
        /// Path involved.
        path: PathBuf,
        /// Underlying error.
        #[source]
        source: std::io::Error,
    },
    /// TOML decoding error.
    #[error("TOML decode error: {0}")]
    TomlDecode(#[from] toml::de::Error),
    /// TOML encoding error.
    #[error("TOML encode error: {0}")]
    TomlEncode(#[from] toml::ser::Error),
    /// Invalid configuration value.
    #[error("invalid configuration: {0}")]
    Invalid(String),
    /// Named item not found.
    #[error("not found: {0}")]
    NotFound(String),
}

impl GuiError {
    /// Build an I/O error.
    pub fn io(path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        GuiError::Io {
            path: path.into(),
            source,
        }
    }
}

/// Convenience result type.
pub type Result<T> = std::result::Result<T, GuiError>;
