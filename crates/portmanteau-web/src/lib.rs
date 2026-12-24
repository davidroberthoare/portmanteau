//! The command bus in the browser (docs/web-build.md). A web page cannot call the Tauri bridge, so
//! this crate wraps the same `Workspace` in a small WebAssembly interface that a Web Worker drives.
//! It holds no domain logic: it does what `tauri/src-tauri/src/bridge.rs` does (settings, the
//! welcome project, the reply shape) on memory instead of folders, and keeps a project that has no
//! folder as "the project in this browser".
//!
//! Plain Rust below (no `wasm_bindgen` types in the logic) so it is tested natively.

use portmanteau_api::Workspace;
use portmanteau_core::AppSettings;
use serde_json::{json, Value};
use wasm_bindgen::prelude::*;

/// What a front end shows as the project's place: a project here has no folder.
pub const BROWSER_PLACE: &str = "In this browser";

/// The core of the web version: one open project plus the writer's settings.
pub struct Core {
    pub ws: Workspace,
    pub settings: AppSettings,
    /// Files a command produced for the page to offer as downloads: (file name, bytes).
    pub downloads: Vec<(String, Vec<u8>)>,
}

impl Core {
    /// Opens the project saved in this browser (`saved` is its zip) or the welcome project.
    pub fn new(settings_json: &str, saved: Option<&[u8]>) -> Core {
        portmanteau_api::allow_memory_files(true);
        let mut settings: AppSettings = serde_json::from_str(settings_json).unwrap_or_default();
        settings.ensure_style_sheets();
        let mut ws = saved
            .and_then(|bytes| Workspace::from_zip_bytes(bytes).ok())
            .unwrap_or_else(|| localized_welcome(&settings.interface_language));
        ws.spell.custom = settings.custom_words.clone();
        ws.spell.language = settings.language.clone();
        ws.versions = settings.versions;
        Core {
            ws,
            settings,
            downloads: Vec::new(),
        }
    }

    /// Run one command. The answer is the API's, plus the project's revision after it.
    pub fn execute(&mut self, command: &str, payload: Value) -> Value {
        let before = self.ws.revision;
        let reply = match command {
            // There is no folder: "save" means the browser copy (the page writes it), and Save As
            // or a backup is a downloaded zip.
            "project.save" => match payload
                .get("path")
                .and_then(Value::as_str)
                .filter(|p| !p.is_empty())
            {
                None => {
                    self.ws.dirty = false;
                    ok(
                        command,
                        "Saved in this browser",
                        json!({ "message": "Saved in this browser" }),
                    )
                }
                Some(name) => self.download_zip(command, name),
            },
            "project.pack" => {
                let name = payload
                    .get("path")
                    .and_then(Value::as_str)
                    .unwrap_or("project.portmanteau.zip")
                    .to_string();
                self.download_zip(command, &name)
            }
            "review.return" if payload.get("as_data").is_none() => match self.ws.review_return_bytes() {
                Ok(bytes) => {
                    let name = payload.get("path").and_then(Value::as_str).unwrap_or("comments.json").to_string();
                    self.downloads.push((name.clone(), bytes));
                    let message = format!("Downloaded {name}");
                    ok(command, &message, json!({ "message": message }))
                }
                Err(e) => err(command, &e),
            },
            "review.create" if payload.get("as_data").is_none() => match self.ws.review_zip_bytes(&payload) {
                Ok((bytes, record)) => {
                    let name = payload.get("path").and_then(Value::as_str).unwrap_or("review.portmanteau.zip").to_string();
                    let id = record.id.clone();
                    self.ws.keep_review(record);
                    self.downloads.push((name.clone(), bytes));
                    let message = format!("Downloaded {name}");
                    ok(command, &message, json!({ "message": message, "review_id": id }))
                }
                Err(e) => err(command, &e),
            },
            "project.open_zip" | "project.open" => {
                err(command, "Choose a project .zip file to open")
            }
            _ => {
                let response = self.ws.execute(command, payload);
                if response.ok {
                    self.remember(command);
                }
                #[cfg(target_arch = "wasm32")]
                self.downloads.extend(portmanteau_export::take_outbox());
                serde_json::to_value(response).unwrap_or(Value::Null)
            }
        };
        self.finish(reply, before)
    }

    /// Open a project from the bytes of a `.zip` (the page read the file the writer chose).
    pub fn open_zip(&mut self, bytes: &[u8]) -> Value {
        let before = self.ws.revision;
        let reply = match Workspace::from_zip_bytes(bytes) {
            Ok(ws) => {
                self.ws.replace_with(ws);
                ok(
                    "project.open_zip",
                    "Project opened from the zip",
                    self.ws.project_summary(),
                )
            }
            Err(e) => err("project.open_zip", &e),
        };
        self.finish(reply, before)
    }

    /// The files a project with no folder holds (pictures, covers, attachments), for the page to show.
    pub fn assets(&self) -> &[(String, Vec<u8>)] {
        &self.ws.memory_assets
    }

    /// The project and its pictures as a `.zip`: what the page keeps in the browser's storage.
    pub fn zip(&self) -> Result<Vec<u8>, String> {
        self.ws.zip_bytes()
    }

    fn download_zip(&mut self, command: &str, name: &str) -> Value {
        match self.ws.zip_bytes() {
            Ok(bytes) => {
                let name = if name.to_ascii_lowercase().ends_with(".zip") {
                    name.to_string()
                } else {
                    format!("{name}.zip")
                };
                self.downloads.push((name.clone(), bytes));
                ok(
                    command,
                    &format!("Downloaded {name}"),
                    json!({ "message": format!("Downloaded {name}") }),
                )
            }
            Err(e) => err(command, &e),
        }
    }

    /// The personal dictionary and the spelling language are the writer's, not the project's.
    fn remember(&mut self, command: &str) {
        match command {
            "spell.add" => self.settings.custom_words = self.ws.spell.custom.clone(),
            "spell.language" => self.settings.language = self.ws.spell.language.clone(),
            "history.rules" => self.settings.versions = self.ws.versions,
            _ => {}
        }
    }

    /// Adds the revision, and shows a project with no folder as living in the browser.
    fn finish(&self, mut reply: Value, before: u64) -> Value {
        if let Some(data) = reply.get_mut("data").and_then(Value::as_object_mut) {
            if data.get("path").is_some_and(Value::is_null) && data.contains_key("dirty") {
                data.insert("path".into(), json!(BROWSER_PLACE));
                // The page keeps the browser's copy up to date as you type, so nothing is ever unsaved.
                data.insert("dirty".into(), json!(false));
            }
        }
        reply["revision"] = json!(self.ws.revision);
        let _ = before;
        reply
    }

    /// The open project's id and title, for the browser's project list.
    pub fn identity(&self) -> (String, String) {
        // A copy someone sent has the same title as the original: tell them apart by the reader.
        let project = &self.ws.project;
        let title = match &project.review {
            Some(review) => format!("{} ({})", project.title, review.reader),
            None => project.title.clone(),
        };
        (project.id.clone(), title)
    }

    /// What the window needs besides the project (the Tauri command `app_info`).
    pub fn app_info(&self, options: Value) -> Value {
        let welcome = self.ws.path.is_none()
            && !self.ws.dirty
            && self
                .ws
                .log
                .first()
                .is_some_and(|l| l == "Opened the welcome project");
        json!({
            "recent": [],
            "save_draft": format!("{}.portmanteau.zip", portmanteau_core::slugify(&self.ws.project.title)),
            "welcome": welcome,
            "notice": null,
            "version": env!("CARGO_PKG_VERSION"),
            "options": options,
        })
    }

    /// The preferences the window uses (without the bulky parts).
    pub fn settings_json(&self) -> Value {
        let mut value = serde_json::to_value(&self.settings).unwrap_or_default();
        if let Some(map) = value.as_object_mut() {
            for key in [
                "styles",
                "style_sheets",
                "custom_words",
                "versions",
                "project_views",
                "recent_projects",
            ] {
                map.remove(key);
            }
        }
        value
    }

    /// Every key of `patch` that the settings know replaces the stored one.
    pub fn settings_update(&mut self, patch: Value) -> Result<Value, String> {
        let mut current = serde_json::to_value(&self.settings).map_err(|e| e.to_string())?;
        let (Some(target), Some(patch)) = (current.as_object_mut(), patch.as_object()) else {
            return Err("the changes must be an object".into());
        };
        for (key, value) in patch {
            if !target.contains_key(key) {
                return Err(format!("unknown setting: {key}"));
            }
            target.insert(key.clone(), value.clone());
        }
        self.settings =
            serde_json::from_value(current).map_err(|e| format!("not a valid setting: {e}"))?;
        Ok(self.settings_json())
    }

    /// All the settings, for the page to keep.
    pub fn settings_full(&self) -> String {
        serde_json::to_string(&self.settings).unwrap_or_default()
    }

    pub fn style_defaults(&self) -> Value {
        serde_json::to_value(self.settings.element_styles_for_new_project()).unwrap_or_default()
    }

    pub fn style_defaults_save(&mut self, styles: Option<Value>) -> Result<(), String> {
        match styles {
            Some(v) => {
                self.settings.styles =
                    serde_json::from_value(v).map_err(|e| format!("not valid styles: {e}"))?
            }
            None => self.settings.styles = Default::default(),
        }
        self.settings.style_sheets = Vec::new();
        self.settings.ensure_style_sheets();
        Ok(())
    }

    /// The interface language changed: an untouched welcome project is shown again in it.
    /// Returns whether the project was replaced.
    pub fn welcome_localize(&mut self, code: &str) -> bool {
        let untouched = self.ws.path.is_none()
            && !self.ws.dirty
            && self.ws.log.len() == 1
            && self
                .ws
                .log
                .first()
                .is_some_and(|l| l == "Opened the welcome project");
        if !untouched {
            return false;
        }
        let mut fresh = localized_welcome(code);
        fresh.spell.custom = self.ws.spell.custom.clone();
        fresh.spell.language = self.ws.spell.language.clone();
        fresh.versions = self.ws.versions;
        fresh.revision = self.ws.revision + 1;
        self.ws = fresh;
        true
    }
}

fn ok(command: &str, message: &str, data: Value) -> Value {
    json!({ "ok": true, "command": command, "message": message, "data": data })
}

fn err(command: &str, message: &str) -> Value {
    json!({ "ok": false, "command": command, "message": message, "data": null })
}

/// The welcome project's texts in a built-in language, or nothing for English.
fn welcome_texts(code: &str) -> Option<std::collections::HashMap<String, String>> {
    let json = match code {
        "fr" => include_str!("../../../assets/welcome/fr.json"),
        "es" => include_str!("../../../assets/welcome/es.json"),
        _ => return None,
    };
    let value: Value = serde_json::from_str(json).ok()?;
    let map = value.get("welcome")?.as_object()?;
    Some(
        map.iter()
            .filter_map(|(k, v)| v.as_str().map(|t| (k.clone(), t.to_string())))
            .collect(),
    )
}

fn localized_welcome(code: &str) -> Workspace {
    let texts = welcome_texts(code);
    Workspace::welcome_with(&|id| texts.as_ref().and_then(|t| t.get(id).cloned()))
}

/// The WebAssembly face of [`Core`]: strings in, strings out, so the worker does the JSON.
#[wasm_bindgen]
pub struct Engine {
    core: Core,
}

#[wasm_bindgen]
impl Engine {
    /// `settings` is the stored settings JSON (empty for the defaults); `saved` the browser's copy
    /// of the project (a zip), if any.
    #[wasm_bindgen(constructor)]
    pub fn new(settings: &str, saved: Option<Vec<u8>>) -> Engine {
        Engine {
            core: Core::new(settings, saved.as_deref()),
        }
    }

    pub fn execute(&mut self, command: &str, payload: &str) -> String {
        let payload = serde_json::from_str(payload).unwrap_or(Value::Null);
        self.core.execute(command, payload).to_string()
    }

    pub fn open_zip(&mut self, bytes: &[u8]) -> String {
        self.core.open_zip(bytes).to_string()
    }

    /// The project as a zip, for the browser's storage.
    pub fn zip(&self) -> Result<Vec<u8>, JsError> {
        self.core.zip().map_err(|e| JsError::new(&e))
    }

    /// Files to offer as downloads: an array of `[name, bytes]`, emptied by the call.
    pub fn take_downloads(&mut self) -> js_sys::Array {
        let out = js_sys::Array::new();
        for (name, bytes) in std::mem::take(&mut self.core.downloads) {
            let pair = js_sys::Array::new();
            pair.push(&JsValue::from_str(&name));
            pair.push(&js_sys::Uint8Array::from(bytes.as_slice()));
            out.push(&pair);
        }
        out
    }

    /// The project's files as an array of `[path, bytes]`.
    pub fn assets(&self) -> js_sys::Array {
        let out = js_sys::Array::new();
        for (path, bytes) in self.core.assets() {
            let pair = js_sys::Array::new();
            pair.push(&JsValue::from_str(path));
            pair.push(&js_sys::Uint8Array::from(bytes.as_slice()));
            out.push(&pair);
        }
        out
    }

    /// The open project's id and title, as `id` + tab + `title`.
    pub fn identity(&self) -> String {
        let (id, title) = self.core.identity();
        format!("{id}\t{title}")
    }

    pub fn revision(&self) -> f64 {
        self.core.ws.revision as f64
    }

    /// The project has no unsaved change that the browser's copy lacks.
    pub fn mark_clean(&mut self) {
        self.core.ws.dirty = false;
    }

    pub fn app_info(&self, options: &str) -> String {
        self.core
            .app_info(serde_json::from_str(options).unwrap_or(Value::Null))
            .to_string()
    }

    pub fn settings_get(&self) -> String {
        self.core.settings_json().to_string()
    }

    pub fn settings_update(&mut self, patch: &str) -> Result<String, JsError> {
        let patch = serde_json::from_str(patch).map_err(|e| JsError::new(&e.to_string()))?;
        self.core
            .settings_update(patch)
            .map(|v| v.to_string())
            .map_err(|e| JsError::new(&e))
    }

    /// All the settings as JSON, for the page to store.
    pub fn settings_full(&self) -> String {
        self.core.settings_full()
    }

    pub fn style_defaults_get(&self) -> String {
        self.core.style_defaults().to_string()
    }

    pub fn style_defaults_save(&mut self, styles: &str) -> Result<(), JsError> {
        let styles: Value = serde_json::from_str(styles).unwrap_or(Value::Null);
        self.core
            .style_defaults_save((!styles.is_null()).then_some(styles))
            .map_err(|e| JsError::new(&e))
    }

    pub fn welcome_localize(&mut self, code: &str) -> bool {
        self.core.welcome_localize(code)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn core() -> Core {
        Core::new("", None)
    }

    #[test]
    fn it_opens_the_welcome_project_and_reports_a_place_in_the_browser() {
        let mut c = core();
        let reply = c.execute("project.info", json!({}));
        assert_eq!(reply["ok"], true);
        assert_eq!(reply["data"]["path"], BROWSER_PLACE);
        assert!(c.app_info(Value::Null)["welcome"].as_bool().unwrap());
        c.execute("project.update", json!({"author": "Ada"}));
        assert_eq!(
            c.execute("project.info", json!({}))["data"]["dirty"],
            false,
            "the browser copy is continuous"
        );
    }

    #[test]
    fn save_marks_clean_and_save_as_is_a_download() {
        let mut c = core();
        c.execute("project.update", json!({"author": "Ada"}));
        assert!(c.ws.dirty);
        assert_eq!(c.execute("project.save", json!({}))["ok"], true);
        assert!(!c.ws.dirty);
        assert_eq!(
            c.execute("project.save", json!({"path": "book"}))["ok"],
            true
        );
        assert_eq!(c.downloads.len(), 1);
        assert_eq!(c.downloads[0].0, "book.zip");
        assert!(c.downloads[0].1.starts_with(b"PK"));
    }

    #[test]
    fn a_project_survives_a_trip_through_the_browser_copy() {
        let mut c = core();
        c.execute(
            "project.update",
            json!({"title": "Salt", "author": "Ada Marlowe"}),
        );
        let zip = c.zip().unwrap();
        let mut again = Core::new(&c.settings_full(), Some(&zip));
        assert_eq!(
            again.execute("project.info", json!({}))["data"]["author"],
            "Ada Marlowe"
        );
    }

    #[test]
    fn opening_a_zip_replaces_the_project_and_keeps_counting_revisions() {
        let mut a = core();
        a.execute("project.update", json!({"title": "Other"}));
        let zip = a.zip().unwrap();
        let mut b = core();
        let before = b.ws.revision;
        let reply = b.open_zip(&zip);
        assert_eq!(reply["ok"], true);
        assert!(reply["revision"].as_u64().unwrap() > before);
        assert_eq!(
            b.execute("project.info", json!({}))["data"]["title"],
            "Other"
        );
        assert_eq!(b.open_zip(b"not a zip")["ok"], false);
    }

    #[test]
    fn settings_changes_are_checked_and_the_dictionary_is_kept() {
        let mut c = core();
        assert!(c.settings_update(json!({"nonsense": 1})).is_err());
        assert_eq!(
            c.settings_update(json!({"theme": "dark"})).unwrap()["theme"],
            "dark"
        );
        c.execute("spell.add", json!({"word": "Hoverfly"}));
        let again = Core::new(&c.settings_full(), None);
        assert!(again.ws.spell.custom.iter().any(|w| w == "hoverfly"));
    }

    #[test]
    fn the_welcome_project_follows_the_interface_language_until_touched() {
        let mut c = core();
        assert!(c.welcome_localize("fr"));
        c.execute("project.update", json!({"author": "A"}));
        assert!(!c.welcome_localize("es"));
    }

    #[test]
    fn a_picture_is_kept_in_memory_drawn_in_the_export_and_survives_the_zip() {
        use base64::Engine;
        // A 1x1 PNG.
        let png = base64::engine::general_purpose::STANDARD.decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==").unwrap();
        let mut c = core();
        let reply = c.execute("image.add", json!({"data": base64::engine::general_purpose::STANDARD.encode(&png), "extension": "png"}));
        assert_eq!(reply["ok"], true, "{reply}");
        let id = reply["data"]["image"]["asset_id"]
            .as_str()
            .unwrap()
            .to_string();
        assert!(c.assets().iter().any(|(p, _)| *p == format!("assets/{id}")));
        assert!(portmanteau_export::read_memory_picture(&id).is_some());
        // Not a picture: refused and not kept.
        let bad = c.execute("image.add", json!({"data": base64::engine::general_purpose::STANDARD.encode(b"hello"), "extension": "png"}));
        assert_eq!(bad["ok"], false);
        assert_eq!(c.assets().len(), 1);
        // The zip carries it.
        let zip = c.zip().unwrap();
        let again = Core::new("", Some(&zip));
        assert_eq!(again.assets().len(), 1);
        // A cover and an attachment.
        let cover = c.execute("project.set_cover", json!({"path": "cover.png", "data": base64::engine::general_purpose::STANDARD.encode(&png)}));
        assert_eq!(cover["ok"], true, "{cover}");
        let note = c.execute("research.add", json!({"title": "N"}));
        let nid = note["data"]["id"].as_str().unwrap().to_string();
        let att = c.execute("research.attach", json!({"id": nid, "name": "a.txt", "data": base64::engine::general_purpose::STANDARD.encode(b"hi")}));
        assert_eq!(att["ok"], true, "{att}");
        assert_eq!(c.assets().len(), 3);
        assert_eq!(
            c.execute("research.detach", json!({"id": nid, "name": "a.txt"}))["ok"],
            true
        );
        assert_eq!(c.assets().len(), 2);
        assert_eq!(c.execute("research.delete", json!({"id": nid}))["ok"], true);
    }

    #[test]
    fn an_export_in_memory_needs_no_folder_natively_only_a_path() {
        // On the desktop a project with no folder still needs a path; the browser offers a download.
        let mut c = core();
        let reply = c.execute("export.formats", json!({}));
        assert_eq!(reply["ok"], true);
    }
}
