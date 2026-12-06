//! The writer's global settings file (`config.json`), shared by the egui and
//! the Tauri shell so both read and write the same file. Native only: the
//! browser build keeps its settings in local storage (see the egui shell).

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

pub use portmanteau_core::AppSettings;

/// The writer's home folder: `$HOME`, else `%USERPROFILE%` (Windows).
pub fn home_dir() -> Option<PathBuf> {
    ["HOME", "USERPROFILE"]
        .iter()
        .filter_map(|name| std::env::var(name).ok())
        .find(|value| !value.trim().is_empty())
        .map(PathBuf::from)
}

/// Where Save As starts for a project that has no folder yet.
pub fn default_save_draft(title: &str) -> String {
    let home = home_dir().map_or_else(|| ".".to_string(), |h| h.display().to_string());
    format!("{home}/Portmanteau/{}.portmanteau/", portmanteau_core::slugify(title))
}

/// Where the global configuration lives. Follows the XDG base directory
/// convention, then `%APPDATA%` on Windows, then the home folder, then the
/// working directory.
pub fn config_path() -> PathBuf {
    if let Ok(dir) = std::env::var("XDG_CONFIG_HOME") {
        if !dir.trim().is_empty() {
            return PathBuf::from(dir).join("portmanteau").join("config.json");
        }
    }
    if cfg!(windows) {
        if let Ok(dir) = std::env::var("APPDATA") {
            if !dir.trim().is_empty() {
                return PathBuf::from(dir).join("portmanteau").join("config.json");
            }
        }
    }
    if let Some(home) = home_dir() {
        return home.join(".config").join("portmanteau").join("config.json");
    }
    PathBuf::from("portmanteau-config.json")
}

/// Screenshot runs must never rewrite the writer's real configuration.
static READ_ONLY: AtomicBool = AtomicBool::new(false);

pub fn is_read_only() -> bool {
    READ_ONLY.load(Ordering::Relaxed)
}

pub fn set_read_only(read_only: bool) {
    READ_ONLY.store(read_only, Ordering::Relaxed);
}

/// Read the global defaults from `path`. A missing or malformed file is not
/// an error: the built-in defaults are used instead.
pub fn load_settings_from(path: &std::path::Path) -> AppSettings {
    match std::fs::read_to_string(path) {
        Ok(text) => {
            let mut settings: AppSettings = serde_json::from_str(&text).unwrap_or_default();
            settings.ensure_style_sheets();
            settings
        }
        Err(_) => AppSettings::default(),
    }
}

pub fn load_settings() -> AppSettings {
    load_settings_from(&config_path())
}

/// Write the settings as pretty JSON to `path`, creating the folder if needed.
pub fn save_settings_to(path: &std::path::Path, settings: &AppSettings) -> Result<(), String> {
    if READ_ONLY.load(Ordering::Relaxed) {
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    std::fs::write(path, json).map_err(|e| e.to_string())
}

pub fn save_settings(settings: &AppSettings) -> Result<(), String> {
    save_settings_to(&config_path(), settings)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remembered_projects_survive_a_round_trip() {
        let dir = std::env::temp_dir().join(format!("pm-config-{}", std::process::id()));
        let file = dir.join("config.json");
        let mut s = load_settings_from(&file);
        assert!(s.recent_projects.is_empty());
        s.remember_project("/tmp/a.portmanteau");
        save_settings_to(&file, &s).unwrap();
        let back = load_settings_from(&file);
        assert_eq!(back.last_project.as_deref(), Some("/tmp/a.portmanteau"));
        let _ = std::fs::remove_dir_all(dir);
    }
}
