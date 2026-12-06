//! Global defaults stored outside any project: `$XDG_CONFIG_HOME` (or
//! `~/.config`) under `portmanteau/config.json`. The Settings workspace edits
//! these and can copy them into the current project.

#[cfg(target_arch = "wasm32")]
use std::path::PathBuf;

use portmanteau_core::AppSettings;

#[cfg(not(target_arch = "wasm32"))]
pub use portmanteau_config::{config_path, home_dir, set_read_only};

/// Where Save As starts for a project that has no folder yet.
pub fn default_save_draft(title: &str) -> String {
    let home = home_dir().map_or_else(|| ".".to_string(), |h| h.display().to_string());
    format!("{home}/Portmanteau/{}.portmanteau/", crate::app::slug(title))
}

/// The writer's home folder (the browser has none).
#[cfg(target_arch = "wasm32")]
pub fn home_dir() -> Option<PathBuf> {
    None
}

/// Where the global configuration would live (the browser keeps it in local storage).
#[cfg(target_arch = "wasm32")]
pub fn config_path() -> PathBuf {
    PathBuf::from("portmanteau-config.json")
}

/// Read the global defaults. A missing or malformed file is not an error:
/// the built-in defaults are used instead.
#[cfg(target_arch = "wasm32")]
fn browser_storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok()?
}

#[cfg(target_arch = "wasm32")]
const BROWSER_KEY: &str = "portmanteau-settings";

/// In the browser the global defaults live in the page's local storage.
#[cfg(target_arch = "wasm32")]
pub fn load_settings() -> AppSettings {
    let text = browser_storage().and_then(|s| s.get_item(BROWSER_KEY).ok().flatten());
    let mut settings: AppSettings = text.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    settings.ensure_style_sheets();
    settings
}

#[cfg(target_arch = "wasm32")]
pub fn save_settings(settings: &AppSettings) -> Result<(), String> {
    let json = serde_json::to_string(settings).map_err(|e| e.to_string())?;
    browser_storage()
        .ok_or_else(|| crate::i18n::tr("This browser has no local storage available").to_string())?
        .set_item(BROWSER_KEY, &json)
        .map_err(|e| format!("{e:?}"))
}

#[cfg(not(target_arch = "wasm32"))]
pub fn load_settings() -> AppSettings {
    portmanteau_config::load_settings()
}

/// Write the global defaults. Unit tests exercise the shell and can toggle
/// layout controls, so they must never overwrite the writer's real
/// configuration: the test binary gets a no-op save.
#[cfg(not(target_arch = "wasm32"))]
pub fn save_settings(settings: &AppSettings) -> Result<(), String> {
    if cfg!(test) {
        return Ok(());
    }
    portmanteau_config::save_settings(settings)
}
