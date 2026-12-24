//! The one door between the web view and the command API (migration plan §5.1).
//! Commands run on a blocking thread so export, import and page counts never
//! freeze the window. After a command that changed the project, the bridge
//! tells every view with the `project-changed` event (§5.3).

use portmanteau_api::{ApiResponse, Workspace};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tauri::Emitter;

pub struct State {
    pub ws: Arc<Mutex<Workspace>>,
    /// The settings file shared with the egui shell.
    pub config: PathBuf,
    /// Said once to the window: why the last project could not be reopened.
    pub notice: Mutex<Option<String>>,
    /// A safety copy from an earlier run that did not end cleanly, waiting for the writer's answer.
    pub recovery: Mutex<Option<crate::recovery::Found>>,
}

impl State {
    /// Opens what the writer left open; a first launch (or a project that has
    /// gone missing) shows the welcome project. `PORTMANTEAU_PROJECT` names a
    /// project to open, or `welcome` / `demo`, as in the egui shell.
    pub fn new() -> Self {
        // Screenshot runs (`npm run shots`) never touch the writer's settings and start from
        // the demonstration project unless PORTMANTEAU_PROJECT says otherwise.
        let shots = std::env::var("PORTMANTEAU_SHOTS").is_ok();
        if shots {
            portmanteau_config::set_read_only(true);
        }
        let config = portmanteau_config::config_path();
        let settings = if shots { Default::default() } else { portmanteau_config::load_settings_from(&config) };
        let wanted = std::env::var("PORTMANTEAU_PROJECT").ok().or(settings.last_project).or(shots.then(|| "demo".to_string()));
        let (mut ws, notice) = startup_workspace(wanted.as_deref(), &settings.interface_language);
        ws.spell.custom = settings.custom_words.clone();
        ws.spell.language = settings.language.clone();
        ws.versions = settings.versions;
        if !shots {
            // Page counts move slowly; no need to work them out after every pause.
            ws.page_every = std::time::Duration::from_secs(30);
        }
        let found = if shots && std::env::var("PORTMANTEAU_RECOVERY").is_err() { None } else { crate::recovery::find(&crate::recovery::folder()) };
        State { ws: Arc::new(Mutex::new(ws)), config, notice: Mutex::new(notice), recovery: Mutex::new(found) }
    }
}

/// The project to open at launch, and a notice if the wanted one failed.
pub fn startup_workspace(wanted: Option<&str>, language: &str) -> (Workspace, Option<String>) {
    match wanted {
        Some("demo") => (Workspace::demo(), None),
        Some("welcome") | None => (localized_welcome(language), None),
        Some(path) => match Workspace::open(Path::new(path)) {
            Ok(ws) => (ws, None),
            Err(error) => (localized_welcome(language), Some(format!("Could not reopen {path}: {error}"))),
        },
    }
}

/// Where "Finished commenting" goes: the most recent project that is the writer's own
/// (not a copy someone sent) and still opens, else the welcome project.
pub fn own_workspace(recent: &[String], current: Option<&Path>, language: &str) -> Workspace {
    recent
        .iter()
        .map(Path::new)
        .filter(|path| Some(*path) != current)
        .filter_map(|path| Workspace::open(path).ok())
        .find(|ws| ws.project.review.is_none())
        .unwrap_or_else(|| localized_welcome(language))
}

/// Leave a copy someone sent for comment. What was written in it stays in its folder.
#[tauri::command]
pub async fn copy_close(app: tauri::AppHandle, state: tauri::State<'_, State>) -> Result<(), String> {
    let workspace = Arc::clone(&state.ws);
    let config = state.config.clone();
    let revision = tauri::async_runtime::spawn_blocking(move || {
        let mut ws = workspace.lock().map_err(|_| "the project is unavailable".to_string())?;
        let mut settings = portmanteau_config::load_settings_from(&config);
        let mut next = own_workspace(&settings.recent_projects, ws.path.as_deref(), &settings.interface_language);
        next.spell.custom = ws.spell.custom.clone();
        next.spell.language = ws.spell.language.clone();
        (next.versions, next.page_every) = (ws.versions, ws.page_every);
        next.revision = ws.revision + 1;
        // So the next launch opens this too, not the copy just closed.
        match &next.path {
            Some(path) => settings.remember_project(&path.display().to_string()),
            None => settings.last_project = None,
        }
        let _ = portmanteau_config::save_settings_to(&config, &settings);
        *ws = next;
        Ok::<_, String>(ws.revision)
    })
    .await
    .map_err(|e| e.to_string())??;
    let _ = app.emit("project-changed", ProjectChanged { revision, command: "copy.close".into() });
    Ok(())
}

/// After a command that changes what the writer keeps in the settings file: the project's
/// folder as the last and a recent one (File › Open recent), the personal dictionary, the
/// spelling language.
fn remember(config: &Path, ws: &Workspace, command: &str) {
    if command == "project.save" {
        crate::recovery::remove(&crate::recovery::folder(), &ws.project.id);
    }
    let mut settings = portmanteau_config::load_settings_from(config);
    match command {
        "project.open" | "project.open_zip" | "project.save" => match &ws.path {
            Some(path) => settings.remember_project(&path.display().to_string()),
            None => return,
        },
        "spell.add" => settings.custom_words = ws.spell.custom.clone(),
        "spell.language" => settings.language = ws.spell.language.clone(),
        "history.rules" => settings.versions = ws.versions,
        _ => return,
    }
    let _ = portmanteau_config::save_settings_to(config, &settings);
}

/// What the web view receives for every command: the API's answer plus the
/// project's revision after it, so a caller knows which change was its own.
#[derive(Serialize)]
pub struct Reply {
    #[serde(flatten)]
    pub response: ApiResponse,
    pub revision: u64,
}

/// The event's payload.
#[derive(Serialize, Clone)]
pub struct ProjectChanged {
    pub revision: u64,
    pub command: String,
}

/// Run one command; returns the reply and, if the revision moved, the event to send.
pub fn run(
    ws: &mut Workspace,
    command: &str,
    payload: serde_json::Value,
    remember: &dyn Fn(&Workspace, &str),
) -> (Reply, Option<ProjectChanged>) {
    let before = ws.revision;
    let response = ws.execute(command, payload);
    if response.ok {
        remember(ws, command);
    }
    let revision = ws.revision;
    let event = (revision != before).then(|| ProjectChanged { revision, command: command.to_string() });
    (Reply { response, revision }, event)
}

#[tauri::command]
pub async fn execute(
    app: tauri::AppHandle,
    state: tauri::State<'_, State>,
    command: String,
    payload: serde_json::Value,
) -> Result<Reply, String> {
    let workspace = Arc::clone(&state.ws);
    let config = state.config.clone();
    let (reply, event) = tauri::async_runtime::spawn_blocking(move || {
        let mut ws = workspace.lock().map_err(|_| "the project is unavailable".to_string())?;
        Ok::<_, String>(run(&mut ws, &command, payload, &|ws, command| remember(&config, ws, command)))
    })
    .await
    .map_err(|e| e.to_string())??;
    if let Some(event) = event {
        let _ = app.emit("project-changed", event);
    }
    Ok(reply)
}

/// What the window needs besides the project itself.
#[derive(Serialize)]
pub struct AppInfo {
    /// Recently opened project folders, newest first.
    pub recent: Vec<String>,
    /// Where Save As should start for the open project.
    pub save_draft: String,
    /// The untouched welcome project is open.
    pub welcome: bool,
    /// A one-time message, e.g. the last project could not be reopened.
    pub notice: Option<String>,
    /// The program's version, for the About window.
    pub version: &'static str,
    /// Development aids from the environment, as in the egui `--screenshot` mode.
    pub options: StartOptions,
}

/// `PORTMANTEAU_VIEW`, `PORTMANTEAU_DOC` (a part of a title) and `PORTMANTEAU_THEME`,
/// read once at start-up; the web view applies them.
#[derive(Serialize, Default)]
pub struct StartOptions {
    pub view: Option<String>,
    pub doc: Option<String>,
    pub theme: Option<String>,
    /// An interface language code (`fr`), for screenshots.
    pub lang: Option<String>,
    /// A test or screenshot run: nothing from an earlier session is restored.
    pub shots: bool,
}

impl StartOptions {
    pub fn from_env() -> Self {
        let var = |name: &str| std::env::var(name).ok().filter(|v| !v.trim().is_empty());
        StartOptions { view: var("PORTMANTEAU_VIEW"), doc: var("PORTMANTEAU_DOC"), theme: var("PORTMANTEAU_THEME"), lang: var("PORTMANTEAU_LANG"), shots: std::env::var("PORTMANTEAU_SHOTS").is_ok() }
    }
}

#[tauri::command]
pub async fn app_info(state: tauri::State<'_, State>) -> Result<AppInfo, String> {
    let workspace = Arc::clone(&state.ws);
    let (title, welcome) = {
        let ws = workspace.lock().map_err(|_| "the project is unavailable".to_string())?;
        let welcome = ws.path.is_none() && !ws.dirty && ws.log.first().is_some_and(|l| l == "Opened the welcome project");
        (ws.project.title.clone(), welcome)
    };
    let settings = portmanteau_config::load_settings_from(&state.config);
    let notice = state.notice.lock().map_err(|_| "unavailable".to_string())?.take();
    Ok(AppInfo {
        recent: settings.recent_projects,
        save_draft: portmanteau_config::default_save_draft(&title),
        welcome,
        notice,
        version: env!("CARGO_PKG_VERSION"),
        options: StartOptions::from_env(),
    })
}

/// The writer's preferences (the same `config.json` the egui shell uses), without the
/// bulky parts the web view has no use for.
pub fn settings_json(settings: &portmanteau_config::AppSettings) -> serde_json::Value {
    let mut value = serde_json::to_value(settings).unwrap_or_default();
    if let Some(map) = value.as_object_mut() {
        for key in ["styles", "style_sheets", "custom_words", "versions", "project_views", "recent_projects"] {
            map.remove(key);
        }
    }
    value
}

/// Change some preferences: every key of `patch` that the settings know replaces the
/// stored one; the file is rewritten. Returns the preferences as they are now.
pub fn settings_patch(config: &Path, patch: serde_json::Value) -> Result<serde_json::Value, String> {
    let mut current = serde_json::to_value(portmanteau_config::load_settings_from(config)).map_err(|e| e.to_string())?;
    let (Some(target), Some(patch)) = (current.as_object_mut(), patch.as_object()) else {
        return Err("the changes must be an object".into());
    };
    for (key, value) in patch {
        if !target.contains_key(key) {
            return Err(format!("unknown setting: {key}"));
        }
        target.insert(key.clone(), value.clone());
    }
    let updated: portmanteau_config::AppSettings =
        serde_json::from_value(current).map_err(|e| format!("not a valid setting: {e}"))?;
    portmanteau_config::save_settings_to(config, &updated)?;
    Ok(settings_json(&updated))
}

/// The writer's own theme files (`themes` folder beside the settings): `[{id, json}]`.
/// A file that cannot be read is left out; the web view validates the colours.
pub fn user_themes(config: &Path) -> Vec<serde_json::Value> {
    user_json_files(config, "themes")
}

/// The `.json` files of a folder beside the settings, as `[{id, json}]`.
fn user_json_files(config: &Path, folder: &str) -> Vec<serde_json::Value> {
    let dir = config.parent().map(Path::to_path_buf).unwrap_or_default().join(folder);
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .map(|entries| entries.filter_map(Result::ok).map(|e| e.path()).collect())
        .unwrap_or_default();
    files.sort();
    files
        .into_iter()
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("json")))
        .filter_map(|p| {
            let id = p.file_stem()?.to_string_lossy().into_owned();
            let json: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&p).ok()?).ok()?;
            Some(serde_json::json!({ "id": id, "json": json }))
        })
        .collect()
}

#[tauri::command]
pub fn settings_get(state: tauri::State<'_, State>) -> serde_json::Value {
    settings_json(&portmanteau_config::load_settings_from(&state.config))
}

#[tauri::command]
pub fn settings_update(state: tauri::State<'_, State>, patch: serde_json::Value) -> Result<serde_json::Value, String> {
    settings_patch(&state.config, patch)
}

fn themes_dir(config: &Path) -> PathBuf {
    config.parent().map(Path::to_path_buf).unwrap_or_default().join("themes")
}

/// Keep a theme as `<themes folder>/<id>.json`. `id` None makes a new file named after the theme.
/// Returns the id. Does nothing (but answers) in screenshot runs, which never write the writer's files.
pub fn theme_write(config: &Path, id: Option<&str>, name: &str, colors: &serde_json::Value) -> Result<String, String> {
    let colours = colors.as_object().ok_or("the colours must be an object")?;
    if colours.values().any(|v| !v.as_str().is_some_and(|c| c.starts_with('#'))) {
        return Err("every colour must be a #hex text".into());
    }
    let dir = themes_dir(config);
    let id = match id {
        Some(id) => portmanteau_core::slugify(id),
        None => {
            let base = portmanteau_core::slugify(name);
            let base = if base.is_empty() { "theme".to_string() } else { base };
            let mut candidate = base.clone();
            let mut n = 2;
            while dir.join(format!("{candidate}.json")).exists() || candidate == "light" || candidate == "dark" {
                candidate = format!("{base}-{n}");
                n += 1;
            }
            candidate
        }
    };
    if portmanteau_config::is_read_only() {
        return Ok(id);
    }
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let text = serde_json::to_string_pretty(&serde_json::json!({"name": name, "colors": colors})).map_err(|e| e.to_string())?;
    std::fs::write(dir.join(format!("{id}.json")), text).map_err(|e| e.to_string())?;
    Ok(id)
}

pub fn theme_remove(config: &Path, id: &str) -> Result<(), String> {
    if portmanteau_config::is_read_only() {
        return Ok(());
    }
    let file = themes_dir(config).join(format!("{}.json", portmanteau_core::slugify(id)));
    match std::fs::remove_file(file) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}

/// Read a theme file from anywhere (File › Import) and keep it as one of the writer's themes.
pub fn theme_import_file(config: &Path, path: &Path) -> Result<String, String> {
    let value: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).map_err(|e| e.to_string())?)
        .map_err(|e| format!("not a theme file: {e}"))?;
    let name = value.get("name").and_then(|n| n.as_str()).ok_or("not a theme file: no name")?;
    let colors = value.get("colors").ok_or("not a theme file: no colours")?;
    theme_write(config, None, name, colors)
}

#[tauri::command]
pub fn theme_save(state: tauri::State<'_, State>, id: Option<String>, name: String, colors: serde_json::Value) -> Result<String, String> {
    theme_write(&state.config, id.as_deref(), &name, &colors)
}

#[tauri::command]
pub fn theme_delete(state: tauri::State<'_, State>, id: String) -> Result<(), String> {
    theme_remove(&state.config, &id)
}

#[tauri::command]
pub fn theme_import(state: tauri::State<'_, State>, path: String) -> Result<String, String> {
    theme_import_file(&state.config, Path::new(&path))
}

/// Write a theme (name and colours) to a file of the writer's choosing.
#[tauri::command]
pub fn theme_export(name: String, colors: serde_json::Value, path: String) -> Result<(), String> {
    let text = serde_json::to_string_pretty(&serde_json::json!({"name": name, "colors": colors})).map_err(|e| e.to_string())?;
    std::fs::write(path, text).map_err(|e| e.to_string())
}

/// The element styles a new project starts with (the writer's saved defaults, else the built-in ones).
pub fn style_defaults(config: &Path) -> serde_json::Value {
    let settings = portmanteau_config::load_settings_from(config);
    serde_json::to_value(settings.element_styles_for_new_project()).unwrap_or_default()
}

/// Keep `styles` (an ElementStyles object) as the defaults for new projects; `None` restores the built-in ones.
pub fn style_defaults_set(config: &Path, styles: Option<serde_json::Value>) -> Result<(), String> {
    let mut settings = portmanteau_config::load_settings_from(config);
    match styles {
        Some(v) => {
            settings.styles = serde_json::from_value(v).map_err(|e| format!("not valid styles: {e}"))?;
            settings.style_sheets = Vec::new();
        }
        None => {
            settings.styles = Default::default();
            settings.style_sheets = Vec::new();
        }
    }
    settings.ensure_style_sheets();
    portmanteau_config::save_settings_to(config, &settings)
}

#[tauri::command]
pub fn style_defaults_get(state: tauri::State<'_, State>) -> serde_json::Value {
    style_defaults(&state.config)
}

#[tauri::command]
pub fn style_defaults_save(state: tauri::State<'_, State>, styles: Option<serde_json::Value>) -> Result<(), String> {
    style_defaults_set(&state.config, styles)
}

/// The writer's own language files (`languages` folder beside the settings): `[{id, json}]`.
#[tauri::command]
pub fn languages_user(state: tauri::State<'_, State>) -> Vec<serde_json::Value> {
    user_json_files(&state.config, "languages")
}

/// Keep a language file from anywhere as `<languages folder>/<code>.json`. Returns the code.
#[tauri::command]
pub fn language_import(state: tauri::State<'_, State>, path: String) -> Result<String, String> {
    let text = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let value: serde_json::Value = serde_json::from_str(&text).map_err(|e| format!("not a language file: {e}"))?;
    let code = value.get("code").and_then(|c| c.as_str()).filter(|c| !c.trim().is_empty()).ok_or("not a language file: no code")?;
    value.get("name").and_then(|n| n.as_str()).ok_or("not a language file: no name")?;
    if !value.get("strings").is_some_and(|s| s.is_object()) {
        return Err("not a language file: no strings".into());
    }
    let file = portmanteau_core::slugify(code);
    if file.is_empty() {
        return Err("not a language file: the code has no letters".into());
    }
    if !portmanteau_config::is_read_only() {
        let dir = state.config.parent().map(Path::to_path_buf).unwrap_or_default().join("languages");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        std::fs::write(dir.join(format!("{file}.json")), text).map_err(|e| e.to_string())?;
    }
    Ok(code.to_string())
}

/// Write a language file (or the empty template) to a place the writer chose.
#[tauri::command]
pub fn language_export(text: String, path: String) -> Result<(), String> {
    std::fs::write(path, text).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn themes_user(state: tauri::State<'_, State>) -> Vec<serde_json::Value> {
    user_themes(&state.config)
}

/// What the recovery question shows.
#[derive(Serialize)]
pub struct RecoveryInfo {
    pub title: String,
    pub saved: String,
    /// The folder the project was open from; none for a project never saved.
    pub original: Option<String>,
}

#[tauri::command]
pub fn recovery_info(state: tauri::State<'_, State>) -> Option<RecoveryInfo> {
    let found = state.recovery.lock().ok()?;
    found.as_ref().map(|f| RecoveryInfo {
        title: f.workspace.project.title.clone(),
        saved: f.saved.clone(),
        original: f.original.as_ref().map(|p| p.display().to_string()),
    })
}

/// Called every couple of minutes by the window: writes the safety copy while the project has
/// unsaved changes, and removes it when it has none.
#[tauri::command]
pub async fn recovery_keep(state: tauri::State<'_, State>) -> Result<(), String> {
    // A copy waiting for an answer must not be overwritten by a refresh of another project.
    if state.recovery.lock().map_err(|_| "unavailable".to_string())?.is_some() {
        return Ok(());
    }
    let dir = crate::recovery::folder();
    let workspace = Arc::clone(&state.ws);
    tauri::async_runtime::spawn_blocking(move || {
        // Hold the project only long enough to take its picture: packing a long book takes
        // seconds, and the writer must be able to type and save meanwhile.
        let (copy, removals) = {
            let ws = workspace.lock().map_err(|_| "the project is unavailable".to_string())?;
            if !ws.dirty {
                crate::recovery::remove(&dir, &ws.project.id);
                return Ok(());
            }
            (ws.recovery_copy(), crate::recovery::removals())
        };
        crate::recovery::write(&dir, &copy)?;
        // Saved or discarded while we were writing: this copy is out of date.
        if crate::recovery::removals() != removals {
            crate::recovery::remove(&dir, &copy.project.id);
        }
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The writer's answer: "restore", "discard" or "later".
#[tauri::command]
pub async fn recovery_answer(app: tauri::AppHandle, state: tauri::State<'_, State>, answer: String) -> Result<(), String> {
    let found = state.recovery.lock().map_err(|_| "unavailable".to_string())?.take();
    let Some(found) = found else { return Ok(()) };
    match answer.as_str() {
        "restore" => {
            let mut ws = state.ws.lock().map_err(|_| "the project is unavailable".to_string())?;
            let revision = ws.revision + 1;
            let mut restored = found.workspace;
            restored.spell.custom = ws.spell.custom.clone();
            restored.spell.language = ws.spell.language.clone();
            (restored.versions, restored.page_every) = (ws.versions, ws.page_every);
            restored.revision = revision;
            *ws = restored;
            crate::recovery::remove(&crate::recovery::folder(), &found.project_id);
            let _ = app.emit("project-changed", ProjectChanged { revision, command: "recovery.restore".into() });
        }
        "discard" => crate::recovery::remove(&crate::recovery::folder(), &found.project_id),
        "later" => crate::recovery::set_aside(&found),
        other => return Err(format!("unknown answer: {other}")),
    }
    Ok(())
}

/// What the `pm-asset` scheme answers for a request path such as `/images/img-1.png`
/// (migration plan §5.4): the picture's bytes and type, or a 404. The web view never reads
/// files; every picture goes through the export crate's checked loader.
pub fn asset_response(ws: &Workspace, request_path: &str) -> (u16, &'static str, Vec<u8>) {
    let asset_id = request_path.trim_start_matches('/');
    if let Some(rest) = asset_id.strip_prefix("research/") {
        return attachment_picture(ws, rest);
    }
    let found = ws.path.as_deref().and_then(|root| portmanteau_export::read_picture(root, asset_id));
    match found {
        Some(picture) => (200, picture.media, picture.bytes.clone()),
        None => (404, "text/plain", b"not found".to_vec()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn themes_are_kept_renamed_imported_and_removed() {
        let dir = std::env::temp_dir().join(format!("pm-themes-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let config = dir.join("config.json");
        let colors = serde_json::json!({"bg": "#101010", "text": "#eeeeee"});
        let id = theme_write(&config, None, "My look", &colors).unwrap();
        assert_eq!(id, "my-look");
        assert_eq!(theme_write(&config, None, "My look", &colors).unwrap(), "my-look-2");
        assert_eq!(user_themes(&config).len(), 2);
        theme_write(&config, Some("my-look"), "Renamed", &colors).unwrap();
        let all = user_themes(&config);
        let mine = all.iter().find(|t| t["id"] == "my-look").unwrap();
        assert_eq!(mine["json"]["name"], "Renamed");
        assert!(theme_write(&config, None, "x", &serde_json::json!({"bg": "red"})).is_err());
        let out = dir.join("out.json");
        std::fs::write(&out, r##"{"name":"Imported","colors":{"bg":"#ffffff"}}"##).unwrap();
        assert_eq!(theme_import_file(&config, &out).unwrap(), "imported");
        assert!(theme_import_file(&config, &dir.join("missing.json")).is_err());
        theme_remove(&config, "my-look").unwrap();
        theme_remove(&config, "my-look").unwrap();
        assert_eq!(user_themes(&config).len(), 2);
    }

    #[test]
    fn new_project_style_defaults_can_be_saved_and_reset() {
        let dir = std::env::temp_dir().join(format!("pm-styles-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let config = dir.join("settings.json");
        let builtin = style_defaults(&config);
        let mut changed = builtin.clone();
        changed["body"]["size"] = serde_json::json!(17.0);
        style_defaults_set(&config, Some(changed)).unwrap();
        assert_eq!(style_defaults(&config)["body"]["size"], 17.0);
        style_defaults_set(&config, None).unwrap();
        assert_eq!(style_defaults(&config), builtin);
        assert!(style_defaults_set(&config, Some(serde_json::json!({"body": 3}))).is_err());
    }

    #[test]
    fn settings_can_be_changed_by_name_and_stay_valid() {
        let dir = std::env::temp_dir().join(format!("pm-settings-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("config.json");
        let now = settings_patch(&file, json!({"spellcheck": false, "ui_scale": 1.2})).unwrap();
        assert_eq!(now["spellcheck"], false);
        assert!(now.get("custom_words").is_none(), "the dictionary is not sent to the window");
        assert!(!portmanteau_config::load_settings_from(&file).spellcheck);
        assert!(settings_patch(&file, json!({"nonsense": 1})).is_err());
        assert!(settings_patch(&file, json!({"spellcheck": "yes"})).is_err());
        assert!(!portmanteau_config::load_settings_from(&file).spellcheck, "a refused change leaves the file alone");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_change_sends_an_event_and_a_read_does_not() {
        let mut ws = Workspace::demo();
        let (read, event) = run(&mut ws, "document.list", json!({}), &|_, _| {});
        assert!(read.response.ok);
        assert!(event.is_none());

        let (changed, event) = run(&mut ws, "project.update", json!({"author": "New Name"}), &|_, _| {});
        let event = event.expect("a change must be announced");
        assert_eq!(event.command, "project.update");
        assert_eq!(event.revision, changed.revision);
        assert!(changed.revision > read.revision);
    }

    #[test]
    fn the_reply_carries_the_revision_next_to_the_api_fields() {
        let mut ws = Workspace::demo();
        let (reply, _) = run(&mut ws, "project.info", json!({}), &|_, _| {});
        let value = serde_json::to_value(&reply).unwrap();
        assert!(value["ok"].is_boolean() && value["revision"].is_u64() && value["data"].is_object());
    }

    #[test]
    fn saving_and_opening_remember_the_project_but_other_commands_do_not() {
        let dir = std::env::temp_dir().join(format!("pm-bridge-{}", std::process::id()));
        let folder = dir.join("book.portmanteau");
        let seen = std::cell::RefCell::new(Vec::<String>::new());
        let note = |_: &Workspace, c: &str| {
            if c.starts_with("project.o") || c == "project.save" {
                seen.borrow_mut().push(c.to_string())
            }
        };
        let mut ws = Workspace::demo();
        run(&mut ws, "project.update", json!({"author": "A"}), &note);
        assert!(seen.borrow().is_empty());
        let (saved, _) = run(&mut ws, "project.save", json!({"path": folder.display().to_string()}), &note);
        assert!(saved.response.ok, "{}", saved.response.message);
        let (opened, _) = run(&mut ws, "project.open", json!({"path": folder.display().to_string()}), &note);
        assert!(opened.response.ok);
        assert_eq!(seen.borrow().len(), 2);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn pictures_are_served_from_the_project_and_nothing_else() {
        let dir = std::env::temp_dir().join(format!("pm-asset-{}", std::process::id()));
        let folder = dir.join("book.portmanteau");
        let mut ws = Workspace::demo();
        assert!(run(&mut ws, "project.save", json!({"path": folder.display().to_string()}), &|_, _| {}).0.response.ok);
        std::fs::create_dir_all(folder.join("assets/images")).unwrap();
        let png = [0x89, b'P', b'N', b'G', 13, 10, 26, 10, 0, 0, 0, 13, b'I', b'H', b'D', b'R', 0, 0, 0, 2, 0, 0, 0, 1];
        std::fs::write(folder.join("assets/images/a.png"), png).unwrap();
        assert_eq!(asset_response(&ws, "/images/a.png").0, 200);
        assert_eq!(asset_response(&ws, "/images/a.png").1, "image/png");
        assert_eq!(asset_response(&ws, "/images/missing.png").0, 404);
        assert_eq!(asset_response(&ws, "/../project.json").0, 404);
        assert_eq!(asset_response(&ws, "//etc/passwd").0, 404);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn only_harmless_attachment_types_are_opened() {
        assert!(opens_safely("notes.PDF") && opens_safely("map of the bay.jpg"));
        assert!(!opens_safely("run.sh") && !opens_safely("setup.exe") && !opens_safely("thing.desktop") && !opens_safely("noext"));
        assert!(["old.doc", "sums.xls", "deck.ppt", "draft.odt", "table.csv", "memo.rtf"].iter().all(|n| !opens_safely(n)));
        assert_eq!(percent_decode("map%20of%20the%20bay.png"), "map of the bay.png");
    }

    #[test]
    fn the_welcome_project_speaks_the_interface_language() {
        let (english, _) = startup_workspace(None, "en");
        let (french, _) = startup_workspace(None, "fr");
        assert_ne!(english.project.title, french.project.title);
        assert!(french.project.title.contains("Bienvenue"));
    }

    #[test]
    fn closing_a_copy_returns_to_the_writers_own_project() {
        let folder = std::env::temp_dir().join(format!("pm-close-{}", std::process::id()));
        let at = |name: &str| folder.join(name).display().to_string();
        let mut ws = Workspace::demo();
        let chapter = ws.project.documents.iter().find(|d| d.title.starts_with("Chapter One")).unwrap().id.clone();
        assert!(ws.execute("project.save", serde_json::json!({"path": at("own.portmanteau")})).ok);
        let sent = ws.execute("review.create", serde_json::json!({"reader": "Sam", "documents": [chapter], "path": at("copy.zip")}));
        assert!(sent.ok, "{}", sent.message);
        assert!(ws.execute("project.open_zip", serde_json::json!({"path": at("copy.zip"), "folder": at("copy.portmanteau")})).ok);
        let recent = vec![at("copy.portmanteau"), at("gone.portmanteau"), at("own.portmanteau")];
        let back = own_workspace(&recent, ws.path.as_deref(), "en");
        assert_eq!(back.path, Some(folder.join("own.portmanteau")));
        let none = own_workspace(&recent[..2], ws.path.as_deref(), "en");
        assert!(none.path.is_none() && none.project.review.is_none());
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn startup_opens_the_welcome_project_unless_a_project_can_be_reopened() {
        let (ws, notice) = startup_workspace(None, "en");
        assert_eq!(ws.log.first().map(String::as_str), Some("Opened the welcome project"));
        assert!(notice.is_none());
        let (ws, notice) = startup_workspace(Some("/no/such/project"), "en");
        assert!(ws.path.is_none());
        assert!(notice.unwrap().contains("/no/such/project"));
        assert!(startup_workspace(Some("demo"), "en").0.log[0].contains("demonstration"));
    }
}

/// Open a file the program just wrote (a compiled manuscript) with the system's program for it.
/// The system's print dialog for what the window shows when printing.
#[tauri::command]
pub fn print_window(window: tauri::WebviewWindow) -> Result<(), String> {
    // Test runs must not leave a print dialog on the writer's screen.
    if std::env::var_os("PORTMANTEAU_SHOTS").is_some() {
        return Ok(());
    }
    window.print().map_err(|e| e.to_string())
}

/// Only an existing file with a known manuscript extension is ever handed to the system, so a
/// project cannot make this launch a program.
#[tauri::command]
pub fn open_written_file(app: tauri::AppHandle, path: String) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    const KNOWN: [&str; 11] = ["pdf", "docx", "epub", "md", "fdx", "fountain", "txt", "html", "htm", "zip", "rtf"];
    let p = Path::new(&path);
    let ext = p.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).unwrap_or_default();
    if !KNOWN.contains(&ext.as_str()) {
        return Err("only a compiled manuscript can be opened from here".into());
    }
    if !p.is_file() {
        return Err("the file is not there".into());
    }
    app.opener().open_path(path, None::<&str>).map_err(|e| e.to_string())
}

/// A preview of a research note's attached picture: `research/<note id>/<file name>`, checked by
/// the command layer's own path rules. Only picture types, and only up to 30 MB.
fn attachment_picture(ws: &Workspace, rest: &str) -> (u16, &'static str, Vec<u8>) {
    let missing = || (404, "text/plain", b"not found".to_vec());
    let Some((id, name)) = rest.split_once('/') else { return missing() };
    let name = percent_decode(name);
    let media = match name.rsplit('.').next().map(str::to_ascii_lowercase).as_deref() {
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        _ => return missing(),
    };
    let Some(path) = ws.research_file_path(&percent_decode(id), &name) else { return missing() };
    if std::fs::metadata(&path).map_or(true, |m| m.len() > 30_000_000) {
        return missing();
    }
    std::fs::read(path).map_or_else(|_| missing(), |bytes| (200, media, bytes))
}

fn percent_decode(text: &str) -> String {
    let raw = text.as_bytes();
    let mut out = Vec::with_capacity(raw.len());
    let mut i = 0;
    while i < raw.len() {
        let hex = (raw[i] == b'%' && i + 2 < raw.len()).then(|| std::str::from_utf8(&raw[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok())).flatten();
        match hex {
            Some(byte) => { out.push(byte); i += 3; }
            None => { out.push(raw[i]); i += 1; }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Attachment types handed to the system's own program. Anything else (a program, a script,
/// a shortcut, an office format that can carry macros or formulas) is only shown in its
/// folder: a project from someone else must not run things.
fn opens_safely(name: &str) -> bool {
    const SAFE: [&str; 19] = [
        "pdf", "txt", "md", "docx", "xlsx", "pptx", "epub",
        "png", "jpg", "jpeg", "gif", "webp", "tif", "tiff", "mp3", "wav", "m4a", "ogg", "mp4",
    ];
    name.rsplit_once('.').is_some_and(|(_, ext)| SAFE.contains(&ext.to_ascii_lowercase().as_str()))
}

/// Opens a research attachment, or shows it in its folder when its type could run something.
#[tauri::command]
pub fn open_attachment(app: tauri::AppHandle, state: tauri::State<'_, State>, id: String, name: String) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let path = state.ws.lock().map_err(|e| e.to_string())?.research_file_path(&id, &name).ok_or("the file is not there")?;
    if opens_safely(&name) {
        app.opener().open_path(path.to_string_lossy(), None::<&str>).map_err(|e| e.to_string())
    } else {
        app.opener().reveal_item_in_dir(path).map_err(|e| e.to_string())
    }
}

/// The welcome project's texts in a built-in language (`assets/welcome/<code>.json`), or nothing for English.
fn welcome_texts(code: &str) -> Option<std::collections::HashMap<String, String>> {
    let json = match code {
        "fr" => include_str!("../../../assets/welcome/fr.json"),
        "es" => include_str!("../../../assets/welcome/es.json"),
        _ => return None,
    };
    let value: serde_json::Value = serde_json::from_str(json).ok()?;
    let map = value.get("welcome")?.as_object()?;
    Some(map.iter().filter_map(|(k, v)| v.as_str().map(|t| (k.clone(), t.to_string()))).collect())
}

/// The welcome project as it is before the writer touches it, in the interface language.
fn localized_welcome(code: &str) -> Workspace {
    let texts = welcome_texts(code);
    Workspace::welcome_with(&|id| texts.as_ref().and_then(|t| t.get(id).cloned()))
}

/// The interface language changed: an untouched welcome project is shown again in it.
#[tauri::command]
pub fn welcome_localize(app: tauri::AppHandle, state: tauri::State<'_, State>, code: String) -> Result<(), String> {
    let mut ws = state.ws.lock().map_err(|_| "the project is unavailable".to_string())?;
    let untouched = ws.path.is_none() && !ws.dirty && ws.log.len() == 1 && ws.log.first().is_some_and(|l| l == "Opened the welcome project");
    if !untouched {
        return Ok(());
    }
    let mut fresh = localized_welcome(&code);
    fresh.spell.custom = ws.spell.custom.clone();
    fresh.spell.language = ws.spell.language.clone();
    (fresh.versions, fresh.page_every) = (ws.versions, ws.page_every);
    fresh.revision = ws.revision + 1;
    let revision = fresh.revision;
    *ws = fresh;
    let _ = app.emit("project-changed", ProjectChanged { revision, command: "welcome.localize".into() });
    Ok(())
}
