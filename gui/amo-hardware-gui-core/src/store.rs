//! Configuration persistence in TOML.
//!
//! Settings, profiles and themes are stored as TOML files under
//! `$XDG_CONFIG_HOME/amo-hardware-gui` (or `~/.config/amo-hardware-gui`).
//! Writes are atomic (temporary file + rename). Hardware data is never stored
//! here: the engine stays the single source of truth for hardware.

use crate::error::{GuiError, Result};
use crate::profile::ProfileManager;
use crate::settings::AppSettings;
use crate::theme::Theme;
use serde::de::DeserializeOwned;
use serde::Serialize;
use std::path::{Path, PathBuf};

/// Reads and writes the application configuration.
#[derive(Debug, Clone)]
pub struct ConfigStore {
    root: PathBuf,
}

impl ConfigStore {
    /// Store rooted at an explicit directory (tests, portable mode).
    pub fn new(root: impl Into<PathBuf>) -> Self {
        ConfigStore { root: root.into() }
    }

    /// Store at the standard XDG location.
    pub fn default_location() -> Self {
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
            .unwrap_or_else(|| PathBuf::from("."));
        ConfigStore::new(base.join("amo-hardware-gui"))
    }

    /// Root directory.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Settings file.
    pub fn settings_path(&self) -> PathBuf {
        self.root.join("settings.toml")
    }

    /// Profiles file.
    pub fn profiles_path(&self) -> PathBuf {
        self.root.join("profiles.toml")
    }

    /// Custom themes directory.
    pub fn themes_dir(&self) -> PathBuf {
        self.root.join("themes")
    }

    /// Create the directory tree.
    pub fn ensure_dirs(&self) -> Result<()> {
        std::fs::create_dir_all(self.themes_dir()).map_err(|e| GuiError::io(self.themes_dir(), e))
    }

    /// Load settings (defaults when the file does not exist).
    pub fn load_settings(&self) -> Result<AppSettings> {
        let mut settings = read_toml::<AppSettings>(&self.settings_path())?.unwrap_or_default();
        settings.validate();
        Ok(settings)
    }

    /// Save settings atomically.
    pub fn save_settings(&self, settings: &AppSettings) -> Result<()> {
        let mut settings = settings.clone();
        settings.validate();
        write_toml(&self.settings_path(), &settings)
    }

    /// Load profiles (built-ins when the file does not exist).
    pub fn load_profiles(&self) -> Result<ProfileManager> {
        let mut manager = match read_toml::<ProfileManager>(&self.profiles_path())? {
            Some(manager) => manager,
            None => ProfileManager::with_builtins(),
        };
        manager.validate();
        Ok(manager)
    }

    /// Save profiles atomically.
    pub fn save_profiles(&self, profiles: &ProfileManager) -> Result<()> {
        write_toml(&self.profiles_path(), profiles)
    }

    /// Save a custom theme and return its path.
    pub fn save_theme(&self, theme: &Theme) -> Result<PathBuf> {
        let mut theme = theme.clone();
        theme.validate()?;
        let path = self
            .themes_dir()
            .join(format!("{}.toml", crate::dashboard::slug(&theme.name)));
        write_toml(&path, &theme)?;
        Ok(path)
    }

    /// Load all custom themes, skipping unreadable ones with an error report.
    pub fn load_themes(&self) -> Result<Vec<Theme>> {
        let mut themes = Vec::new();
        let Ok(entries) = std::fs::read_dir(self.themes_dir()) else {
            return Ok(themes);
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("toml") {
                continue;
            }
            if let Some(mut theme) = read_toml::<Theme>(&path)? {
                if theme.validate().is_ok() {
                    themes.push(theme);
                }
            }
        }
        themes.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(themes)
    }

    /// Delete a custom theme by name.
    pub fn delete_theme(&self, name: &str) -> Result<bool> {
        let path = self
            .themes_dir()
            .join(format!("{}.toml", crate::dashboard::slug(name)));
        match std::fs::remove_file(&path) {
            Ok(()) => Ok(true),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(e) => Err(GuiError::io(path, e)),
        }
    }
}

fn read_toml<T: DeserializeOwned>(path: &Path) -> Result<Option<T>> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(toml::from_str(&text)?)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(GuiError::io(path, e)),
    }
}

fn write_toml<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| GuiError::io(parent, e))?;
    }
    let text = toml::to_string_pretty(value)?;
    let tmp = path.with_extension("toml.tmp");
    std::fs::write(&tmp, text).map_err(|e| GuiError::io(&tmp, e))?;
    std::fs::rename(&tmp, path).map_err(|e| GuiError::io(path, e))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> (tempfile::TempDir, ConfigStore) {
        let dir = tempfile::tempdir().unwrap();
        let store = ConfigStore::new(dir.path().join("config"));
        (dir, store)
    }

    #[test]
    fn missing_files_give_defaults() {
        let (_dir, store) = store();
        let settings = store.load_settings().unwrap();
        assert_eq!(settings.active_theme, "Dark");
        let profiles = store.load_profiles().unwrap();
        assert_eq!(profiles.names().len(), 8);
    }

    #[test]
    fn settings_roundtrip() {
        let (_dir, store) = store();
        let mut settings = AppSettings {
            update_interval_ms: 250,
            ..AppSettings::default()
        };
        settings.active_theme = "Nord".into();
        settings.window.mode = crate::settings::WindowMode::CompactPanel;
        store.save_settings(&settings).unwrap();
        let back = store.load_settings().unwrap();
        assert_eq!(settings, back);
        assert!(store.settings_path().exists());
    }

    #[test]
    fn profiles_roundtrip() {
        let (_dir, store) = store();
        let mut profiles = ProfileManager::with_builtins();
        profiles.create("Mine").unwrap();
        store.save_profiles(&profiles).unwrap();
        let back = store.load_profiles().unwrap();
        assert_eq!(profiles, back);
    }

    #[test]
    fn themes_roundtrip_and_delete() {
        let (_dir, store) = store();
        store.ensure_dirs().unwrap();
        let mut theme = crate::theme::theme_by_name("Nord").unwrap();
        theme.name = "My Nord".into();
        let path = store.save_theme(&theme).unwrap();
        assert!(path.exists());
        let loaded = store.load_themes().unwrap();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0], theme);
        assert!(store.delete_theme("My Nord").unwrap());
        assert!(!store.delete_theme("My Nord").unwrap());
        assert!(store.load_themes().unwrap().is_empty());
    }

    #[test]
    fn corrupt_toml_is_reported_with_context() {
        let (_dir, store) = store();
        std::fs::create_dir_all(store.root()).unwrap();
        std::fs::write(store.settings_path(), "update_interval_ms = [not valid").unwrap();
        assert!(store.load_settings().is_err());
    }

    #[test]
    fn only_toml_files_are_written() {
        let (_dir, store) = store();
        store.save_settings(&AppSettings::default()).unwrap();
        store
            .save_profiles(&ProfileManager::with_builtins())
            .unwrap();
        store.ensure_dirs().unwrap();
        store
            .save_theme(&crate::theme::theme_by_name("Dracula").unwrap())
            .unwrap();
        let mut extensions = std::collections::BTreeSet::new();
        let mut stack = vec![store.root().to_path_buf()];
        while let Some(dir) = stack.pop() {
            for entry in std::fs::read_dir(dir).unwrap().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                } else {
                    extensions.insert(
                        path.extension()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .into_owned(),
                    );
                }
            }
        }
        assert_eq!(
            extensions.into_iter().collect::<Vec<_>>(),
            vec!["toml".to_string()]
        );
    }
}
