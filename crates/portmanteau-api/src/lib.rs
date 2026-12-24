//! The command bus.
//!
//! The UI, the MCP server and the CLI all speak the same JSON commands. The
//! desktop layer is a view onto this API rather than a second implementation,
//! which keeps agent testing honest.

use std::path::{Path, PathBuf};

pub mod archive;
mod compact;
pub mod merge;
mod report;
pub mod review;
pub mod storage;

use portmanteau_core::*;
use portmanteau_core::ReviewRecord;
use portmanteau_import::{detect as import_detect, ImportFormat, ImportOptions, Split};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// One row of `document.list`: a binder entry without its text.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct DocumentRow {
    pub id: String,
    pub parent: Option<String>,
    pub title: String,
    pub kind: portmanteau_core::DocKind,
    pub medium: portmanteau_core::Medium,
    pub words: u32,
    pub pages: Option<usize>,
    pub status: String,
    pub label: String,
    pub include_in_export: bool,
    pub show_title: bool,
    pub list_in_contents: bool,
    /// The synopsis as plain text (the corkboard's card).
    pub synopsis: String,
    /// Comments not yet resolved.
    pub open_comments: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ApiResponse {
    pub ok: bool,
    pub command: String,
    pub message: String,
    pub data: Value,
}

impl ApiResponse {
    fn ok(command: &str, message: impl Into<String>, data: Value) -> Self {
        Self {
            ok: true,
            command: command.into(),
            message: message.into(),
            data,
        }
    }
    fn err(command: &str, message: impl Into<String>) -> Self {
        Self {
            ok: false,
            command: command.into(),
            message: message.into(),
            data: Value::Null,
        }
    }
}

/// Whether a project with no folder may keep pictures and attachments in memory (the browser
/// version; on the desktop they need a saved project). Set once at start-up by the web build.
static MEMORY_FILES: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn allow_memory_files(allow: bool) {
    MEMORY_FILES.store(allow, std::sync::atomic::Ordering::Relaxed);
}

fn memory_files_allowed() -> bool {
    MEMORY_FILES.load(std::sync::atomic::Ordering::Relaxed)
}

pub struct Workspace {
    pub project: Project,
    pub path: Option<PathBuf>,
    pub dirty: bool,
    pub log: Vec<String>,
    pub last_export: Option<portmanteau_export::ExportInfo>,
    pub last_message: String,
    /// Files under `assets/` held in memory, for a project with no folder (the
    /// browser version). Kept so a zip opened and saved again loses nothing.
    pub memory_assets: storage::PackageFiles,
    /// Counts every change to the project (or to what is saved); a front end
    /// compares it to know when to look again. See `touch`.
    pub revision: u64,
    /// The spelling language and the writer's own words; they belong to the writer, not to a
    /// project, so opening another project keeps them (`replace_with`).
    pub spell: SpellState,
    /// When to take automatic versions: the writer's choice, like the spelling language.
    pub versions: VersionRules,
    /// How often page counts are worked out again after a change; zero is every time. The
    /// desktop app counts lazily, since the figures move slowly.
    pub page_every: std::time::Duration,
    pages: Option<CountedPages>,
}

/// Page counts and when they were worked out, for `page_every`.
struct CountedPages {
    at: std::time::Instant,
    documents: Vec<String>,
    counts: portmanteau_export::PageCounts,
}

/// A still picture of the project for a safety copy. See `Workspace::recovery_copy`.
pub struct RecoveryCopy {
    pub project: Project,
    pub path: Option<PathBuf>,
    assets: storage::PackageFiles,
}

impl RecoveryCopy {
    pub fn bytes(&self) -> Result<Vec<u8>, String> {
        archive::pack_zip(&self.project, self.assets.clone())
    }
}

/// What `spell.*` commands know besides the project.
pub struct SpellState {
    pub language: String,
    /// The personal dictionary. The shell loads it from the settings and saves it when it changes.
    pub custom: Vec<String>,
    /// Ignored for this session only.
    pub ignored: Vec<String>,
}

impl Default for SpellState {
    fn default() -> Self {
        SpellState { language: portmanteau_core::spell_dict::DEFAULT_LANGUAGE.into(), custom: Vec::new(), ignored: Vec::new() }
    }
}

impl Default for Workspace {
    fn default() -> Self {
        Self::demo()
    }
}

impl Workspace {
    pub fn demo() -> Self {
        Self {
            project: sample::demo(),
            path: None,
            dirty: false,
            log: vec!["Opened the demonstration project".into()],
            last_export: None,
            last_message: "Ready".into(),
            memory_assets: Vec::new(),
            spell: SpellState::default(),
            versions: VersionRules::default(),
            page_every: Default::default(),
            pages: None,
            revision: 0,
        }
    }

    /// The first-launch project: instructions plus a small sample of everything.
    pub fn welcome() -> Self {
        Self::welcome_with(&|_| None)
    }

    /// The welcome project in another language: `lookup` gives the translation
    /// of a text by its id (`None` keeps the English).
    pub fn welcome_with(lookup: &dyn Fn(&str) -> Option<String>) -> Self {
        Self {
            project: sample::welcome_with(lookup),
            path: None,
            dirty: false,
            log: vec!["Opened the welcome project".into()],
            last_export: None,
            last_message: "Ready".into(),
            memory_assets: Vec::new(),
            spell: SpellState::default(),
            versions: VersionRules::default(),
            page_every: Default::default(),
            pages: None,
            revision: 0,
        }
    }

    pub fn new_project(title: &str, kind: ProjectKind) -> Self {
        let project = Project::new(title, kind);
        Self {
            project,
            path: None,
            dirty: true,
            log: vec![format!("Created {}", title)],
            last_export: None,
            last_message: "New project".into(),
            memory_assets: Vec::new(),
            spell: SpellState::default(),
            versions: VersionRules::default(),
            page_every: Default::default(),
            pages: None,
            revision: 0,
        }
    }

    pub fn open(path: &Path) -> Result<Self, String> {
        if !path.is_dir() {
            return Err("Not a Portmanteau project (expected a .portmanteau folder)".into());
        }
        let mut project = storage::load_folder(path)?;
        project.ensure_style_sheets();
        project.asset_root = Some(path.to_path_buf());
        Ok(Self {
            project,
            path: Some(path.to_path_buf()),
            dirty: false,
            log: vec![format!("Opened {}", path.display())],
            last_export: None,
            last_message: "Project opened".into(),
            memory_assets: Vec::new(),
            spell: SpellState::default(),
            versions: VersionRules::default(),
            page_every: Default::default(),
            pages: None,
            revision: 0,
        })
    }

    /// The project, with its attachments, as the bytes of a `.zip`: the folder
    /// package plus the files under `assets/`. The same content `pack_zip`
    /// writes; the browser version stores and downloads it.
    pub fn zip_bytes(&self) -> Result<Vec<u8>, String> {
        archive::pack_zip(&self.project, self.all_assets()?)
    }

    /// Every picture and attachment, wherever the project keeps them.
    fn all_assets(&self) -> Result<storage::PackageFiles, String> {
        Ok(match &self.path {
            Some(dir) => read_assets(&dir.join("assets"), "assets")?,
            None => self.memory_assets.clone(),
        })
    }

    /// The `.zip` of a review copy (`review.create`) and the record to keep of
    /// it. The project is not changed; `keep_review` does that once the file is safe.
    pub fn review_zip_bytes(&self, payload: &Value) -> Result<(Vec<u8>, ReviewRecord), String> {
        let text = |key: &str| str_arg(payload, key).unwrap_or_default();
        let flag = |key: &str| payload.get(key).and_then(Value::as_bool).unwrap_or(false);
        let documents: Vec<String> = payload
            .get("documents")
            .and_then(Value::as_array)
            .map(|list| list.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect())
            .unwrap_or_default();
        let (reader, message) = (text("reader"), text("message"));
        let share = review::Share { reader: &reader, message: &message, can_edit: flag("can_edit"), whole: flag("whole"), documents: &documents, own_comments: flag("own_comments"), attachments: payload.get("attachments").and_then(Value::as_bool).unwrap_or(true) };
        let copy = review::review_copy(&self.project, &share)?;
        let info = copy.review.clone().unwrap_or_default();
        let record = ReviewRecord {
            id: info.id,
            reader: info.reader,
            created: info.created,
            documents: copy.documents.iter().filter(|d| !d.kind.is_folder()).map(|d| d.id.clone()).collect(),
            sent: copy.documents.iter().flat_map(|d| d.comments.iter().map(|c| c.id.clone())).collect(),
            dismissed: Vec::new(),
            can_edit: info.can_edit,
            whole: info.whole,
            base: if info.can_edit { serde_json::to_string(&copy).map_err(|e| e.to_string())? } else { String::new() },
        };
        Ok((review::review_zip(&copy, self.all_assets()?)?, record))
    }

    /// What goes back from a copy someone sent (`review.return`): the edited copy
    /// as a .zip when it could be edited, otherwise a small comments file.
    pub fn review_return_bytes(&self) -> Result<Vec<u8>, String> {
        match &self.project.review {
            Some(info) if info.can_edit => review::edited_zip(&self.project, self.all_assets()?),
            _ => review::comments_file(&self.project),
        }
    }

    /// The `review.changes` and `review.apply` commands, on a returned copy.
    fn returned_copy(&mut self, command: &str, payload: &Value) -> ApiResponse {
        let bytes = match (str_arg(payload, "data"), str_arg(payload, "path")) {
            (Some(data), _) => {
                use base64::Engine;
                base64::engine::general_purpose::STANDARD.decode(data.trim()).map_err(|_| "The file data is not valid base64".to_string())
            }
            (None, Some(path)) => std::fs::read(&path).map_err(|e| format!("Could not read {path}: {e}")),
            (None, None) => Err("Choose the file they sent back".into()),
        };
        let unpacked = match bytes.and_then(|b| archive::unpack_zip(&b)) {
            Ok(unpacked) => unpacked,
            Err(e) => return ApiResponse::err(command, e),
        };
        // Only attachments whose files really came, under plain names, are considered.
        let mut unpacked = unpacked;
        for doc in &mut unpacked.project.documents {
            let folder = format!("assets/research/{}/", storage::safe_component(&doc.id));
            if let Some(research) = doc.research.as_mut() {
                research.attachments.retain(|name| is_safe_attachment_name(name) && unpacked.assets.iter().any(|(p, _)| *p == format!("{folder}{name}")));
            }
        }
        if command == "review.changes" {
            return match merge::propose(&self.project, unpacked.project) {
                Ok(proposal) => {
                    let mut data = serde_json::to_value(&proposal).unwrap_or(Value::Null);
                    data["revision"] = json!(self.revision);
                    ApiResponse::ok(command, format!("{} changes from {}", proposal.changes.len(), proposal.reader), data)
                }
                Err(e) => ApiResponse::err(command, e),
            };
        }
        if payload.get("revision").and_then(Value::as_u64).is_some_and(|r| r != self.revision) {
            return ApiResponse::err(command, "The project changed since these changes were listed. Open the file again");
        }
        let accept: Vec<String> = payload
            .get("accept")
            .and_then(Value::as_array)
            .map(|list| list.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect())
            .unwrap_or_default();
        let applied = match merge::apply(&mut self.project, unpacked.project, &accept) {
            Ok(applied) => applied,
            Err(e) => return ApiResponse::err(command, e),
        };
        self.keep_new_attachments(&applied.documents, &unpacked.assets);
        self.keep_new_pictures(unpacked.assets);
        self.touch();
        let message = format!("Applied {} changes from {}", applied.accepted, applied.reader);
        ApiResponse::ok(command, message, serde_json::to_value(&applied).unwrap_or(Value::Null))
    }

    /// Pictures the text now shows that came with a returned copy. Nothing already
    /// here is replaced, and only plain file names inside `assets/images` are used.
    fn keep_new_pictures(&mut self, assets: storage::PackageFiles) {
        let used = review::pictures_of(&self.project);
        for (path, bytes) in assets {
            let plain = path.strip_prefix("assets/images/").is_some_and(|name| is_safe_attachment_name(name));
            if !plain || !used.contains(&path) {
                continue;
            }
            match &self.path {
                Some(dir) => {
                    let target = dir.join(&path);
                    if !target.exists() {
                        let made = target.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::write(&target, bytes));
                        if let Err(e) = made {
                            self.log.push(format!("Could not keep a picture: {e}"));
                        }
                    }
                }
                None => {
                    if !self.memory_assets.iter().any(|(p, _)| *p == path) {
                        self.memory_assets.push((path, bytes));
                    }
                }
            }
        }
        self.sync_memory_assets();
    }

    /// The files behind attachments that came with a returned copy. A file already
    /// here is never replaced.
    fn keep_new_attachments(&mut self, documents: &[String], assets: &storage::PackageFiles) {
        let wanted: Vec<(String, String)> = documents
            .iter()
            .filter_map(|id| self.project.document(id))
            .flat_map(|d| d.research.iter().flat_map(|r| &r.attachments).map(|name| (d.id.clone(), name.clone())))
            .collect();
        for (id, name) in wanted {
            let held = format!("assets/research/{}/{name}", storage::safe_component(&id));
            let Some((_, bytes)) = assets.iter().find(|(p, _)| *p == held) else { continue };
            if self.path.is_none() {
                if !self.memory_assets.iter().any(|(p, _)| *p == held) {
                    self.memory_assets.push((held, bytes.clone()));
                }
                continue;
            }
            let made = self.checked_research_dir(&id, true).and_then(|dir| {
                let target = dir.join(&name);
                if std::fs::symlink_metadata(&target).is_ok() {
                    return Ok(());
                }
                std::fs::write(&target, bytes).map_err(|e| e.to_string())
            });
            if let Err(e) = made {
                self.log.push(format!("Could not keep an attachment: {e}"));
            }
        }
    }

    /// Remember a review copy that was written.
    pub fn keep_review(&mut self, record: ReviewRecord) {
        self.project.reviews.push(record);
        self.touch();
    }

    /// A safety copy of the unsaved state as zip bytes. A project that has a
    /// folder leaves its pictures and attachments there (they are written when
    /// added), so the copy is just the project's own files; one with no folder
    /// carries what it holds in memory.
    pub fn recovery_bytes(&self) -> Result<Vec<u8>, String> {
        self.recovery_copy().bytes()
    }

    /// What a safety copy is made from, taken apart from the workspace so the slow part
    /// (packing and writing it) can happen while the writer carries on.
    pub fn recovery_copy(&self) -> RecoveryCopy {
        let assets = if self.path.is_some() { Vec::new() } else { self.memory_assets.clone() };
        RecoveryCopy { project: self.project.clone(), path: self.path.clone(), assets }
    }

    /// A project from a safety copy. With `original` (the folder it was open
    /// from) it carries on as that project, so saving writes back to the folder
    /// and its pictures are found there; otherwise it is held in memory.
    pub fn from_recovery(bytes: &[u8], original: Option<PathBuf>) -> Result<Self, String> {
        let mut ws = Self::from_zip_bytes(bytes)?;
        if let Some(folder) = original.filter(|p| p.is_dir()) {
            ws.project.asset_root = Some(folder.clone());
            ws.path = Some(folder);
            ws.memory_assets.clear();
        }
        ws.dirty = true;
        ws.log.push("Recovered unsaved changes".into());
        Ok(ws)
    }

    /// A project held entirely in memory, from the bytes of a project `.zip`.
    pub fn from_zip_bytes(bytes: &[u8]) -> Result<Self, String> {
        let unpacked = archive::unpack_zip(bytes)?;
        portmanteau_export::set_memory_assets(&unpacked.assets);
        Ok(Self {
            project: unpacked.project,
            path: None,
            dirty: false,
            log: vec!["Opened a project zip".into()],
            last_export: None,
            last_message: "Project opened".into(),
            memory_assets: unpacked.assets,
            spell: SpellState::default(),
            versions: VersionRules::default(),
            page_every: Default::default(),
            pages: None,
            revision: 0,
        })
    }

    /// Write the project and its attachments to one `.zip` (see
    /// [`Workspace::zip_bytes`]). The file is written whole or not at all.
    pub fn pack_zip(&self, zip_path: &Path) -> Result<String, String> {
        let bytes = self.zip_bytes()?;
        write_whole(zip_path, bytes)
    }
}

/// Read a file that should be small, without loading a huge one first.
fn read_capped(path: &Path, max: usize) -> Result<Vec<u8>, String> {
    use std::io::Read;
    let failed = |e: std::io::Error| format!("Could not read {}: {e}", path.display());
    let mut bytes = Vec::new();
    std::fs::File::open(path).map_err(failed)?.take(max as u64 + 1).read_to_end(&mut bytes).map_err(failed)?;
    Ok(bytes)
}

/// Write a file whole or not at all, making its folder if needed.
fn write_whole(zip_path: &Path, bytes: Vec<u8>) -> Result<String, String> {
        if let Some(parent) = zip_path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
        }
        let mut temp = zip_path.as_os_str().to_os_string();
        temp.push(".part");
        let temp = PathBuf::from(temp);
        std::fs::write(&temp, bytes).map_err(|e| format!("Could not write {}: {e}", zip_path.display()))?;
        std::fs::rename(&temp, zip_path).map_err(|e| {
            let _ = std::fs::remove_file(&temp);
            format!("Could not write {}: {e}", zip_path.display())
        })?;
        Ok(format!("Wrote {}", zip_path.display()))
}

impl Workspace {
    /// Unpack a project zip into the new folder `folder` and open it. The
    /// folder must not exist yet (or be empty): an existing project is never
    /// overwritten.
    pub fn open_zip(zip_path: &Path, folder: &Path) -> Result<Self, String> {
        let bytes = std::fs::read(zip_path).map_err(|e| format!("Could not read {}: {e}", zip_path.display()))?;
        Self::open_zip_data(&bytes, folder)
    }

    /// The same for a zip already in memory (one fetched by link).
    pub fn open_zip_data(bytes: &[u8], folder: &Path) -> Result<Self, String> {
        if folder.exists() && std::fs::read_dir(folder).map_or(true, |mut d| d.next().is_some()) {
            return Err(format!("{} already exists; choose a new folder", folder.display()));
        }
        let unpacked = archive::unpack_zip(bytes)?;
        std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
        storage::save_folder(&unpacked.project, folder)?;
        for (path, data) in unpacked.assets {
            let target = folder.join(&path);
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            std::fs::write(&target, data).map_err(|e| format!("Could not write {}: {e}", target.display()))?;
        }
        Workspace::open(folder)
    }

    pub fn save(&mut self, path: Option<PathBuf>) -> Result<String, String> {
        let target = path
            .or_else(|| self.path.clone())
            .unwrap_or_else(|| default_save_path(&self.project));
        if let Some(parent) = target.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
        }
        if self.path.as_deref() != Some(target.as_path()) && target.exists() {
            let non_empty = !target.is_dir()
                || std::fs::read_dir(&target).map_or(true, |mut d| d.next().is_some());
            if non_empty && !target.join("project.json").is_file() {
                return Err(format!(
                    "{} already exists and is not a Portmanteau project; choose a new or empty folder",
                    target.display()
                ));
            }
        }
        std::fs::create_dir_all(&target).map_err(|e| e.to_string())?;
        storage::save_folder_from(&self.project, &target, self.path.as_deref())?;
        if self.path.is_none() {
            for (path, data) in std::mem::take(&mut self.memory_assets) {
                let file = target.join(&path);
                if let Some(parent) = file.parent() {
                    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }
                std::fs::write(&file, data)
                    .map_err(|e| format!("Could not write {}: {e}", file.display()))?;
            }
        }
        self.path = Some(target.clone());
        self.project.asset_root = Some(target.clone());
        self.dirty = false;
        self.revision += 1;
        let msg = format!("Saved {}", target.display());
        self.log.push(msg.clone());
        Ok(msg)
    }

    /// Record that the project changed: it now has unsaved work and a new
    /// revision. Every command that changes anything calls this (never set
    /// `dirty` by hand in this crate).
    pub fn touch(&mut self) {
        self.dirty = true;
        self.revision += 1;
    }

    /// Swap in another project (new, open) but keep counting revisions.
    /// The `spell.*` commands: Hunspell checks, suggestions and the personal dictionary.
    fn spell_command(&mut self, command: &str, payload: &Value) -> ApiResponse {
        use portmanteau_core::spell_dict;
        if command == "spell.language" {
            if let Some(code) = str_arg(payload, "language") {
                if !spell_dict::LANGUAGES.iter().any(|(c, _)| *c == code) {
                    return ApiResponse::err(command, "Unknown spelling language");
                }
                self.spell.language = code;
            }
            let languages: Vec<Value> = spell_dict::LANGUAGES.iter().map(|(code, label)| json!({"code": code, "label": label})).collect();
            return ApiResponse::ok(command, "Spelling language", json!({"language": self.spell.language, "languages": languages}));
        }
        if matches!(command, "spell.add" | "spell.ignore") {
            let word = portmanteau_core::spell::normalise(&str_arg(payload, "word").unwrap_or_default());
            if word.is_empty() {
                return ApiResponse::err(command, "A word is required");
            }
            if command == "spell.add" {
                if !self.spell.custom.contains(&word) {
                    self.spell.custom.push(word.clone());
                }
            } else if !self.project.ignored_words.contains(&word) {
                // Kept with the project, so the exception survives a save, a reopen and a zip.
                self.project.ignored_words.push(word.clone());
                self.touch();
            }
            return ApiResponse::ok(command, if command == "spell.add" { "Added to the dictionary" } else { "Ignored" }, json!({"word": word}));
        }
        let language = str_arg(payload, "language").unwrap_or_else(|| self.spell.language.clone());
        static CHECKER: std::sync::OnceLock<std::sync::Mutex<Option<(String, portmanteau_core::spell::SpellChecker)>>> = std::sync::OnceLock::new();
        let cell = CHECKER.get_or_init(|| std::sync::Mutex::new(None));
        let mut guard = cell.lock().unwrap_or_else(|e| e.into_inner());
        if !matches!(&*guard, Some((code, _)) if *code == language) {
            *guard = Some((language.clone(), spell_dict::load(&language)));
        }
        let checker = &mut guard.as_mut().expect("just set").1;
        checker.set_custom(self.spell.custom.iter().cloned());
        checker.set_project_words(self.project.items.iter().map(|i| i.title.as_str()));
        for word in self.project.ignored_words.iter().chain(&self.spell.ignored) {
            checker.ignore(word);
        }
        if command == "spell.suggest" {
            let Some(word) = str_arg(payload, "word") else {
                return ApiResponse::err(command, "A word is required");
            };
            let limit = payload.get("limit").and_then(|v| v.as_u64()).unwrap_or(6) as usize;
            return ApiResponse::ok(command, "Suggestions", json!({"word": word, "suggestions": checker.suggest(&word, limit)}));
        }
        let paragraphs: Vec<String> = match (str_arg(payload, "id"), str_arg(payload, "text")) {
            (Some(id), _) => match self.project.document(&id) {
                Some(doc) => doc.content.paragraphs.iter().map(|p| p.plain_text()).collect(),
                None => return ApiResponse::err(command, "Document not found"),
            },
            (None, Some(text)) => text.split('\n').map(str::to_owned).collect(),
            (None, None) => return ApiResponse::err(command, "Give a document id or some text"),
        };
        // Only these paragraphs (the ones that changed) when `paragraphs` is given.
        let only: Option<Vec<usize>> = payload.get("paragraphs").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|v| v.as_u64().map(|n| n as usize)).collect());
        let mut issues = Vec::new();
        for (index, text) in paragraphs.iter().enumerate() {
            if only.as_ref().is_some_and(|list| !list.contains(&index)) {
                continue;
            }
            for (start, end) in checker.misspelled_spans(text) {
                issues.push(json!({"paragraph": index, "start": start, "end": end, "word": &text[start..end]}));
            }
        }
        ApiResponse::ok(command, format!("{} misspelled", issues.len()), json!({"count": issues.len(), "paragraphs": paragraphs.len(), "issues": issues}))
    }

    pub fn replace_with(&mut self, other: Workspace) {
        let revision = self.revision + 1;
        let spell = std::mem::take(&mut self.spell);
        let (versions, page_every) = (self.versions, self.page_every);
        *self = other;
        self.revision = revision;
        self.spell = spell;
        (self.versions, self.page_every) = (versions, page_every);
        self.sync_memory_assets();
    }

    /// The `comment.*` commands. `id` is the document; `comment` is a comment's id.
    fn comment_command(&mut self, command: &str, payload: &Value) -> ApiResponse {
        let Some(id) = str_arg(payload, "id") else {
            return ApiResponse::err(command, "A document id is required");
        };
        let Some(doc) = self.project.document(&id) else {
            return ApiResponse::err(command, "Document not found");
        };
        if command == "comment.list" {
            let ranges = doc.content.comment_ranges();
            let text: Vec<char> = doc.content.editor_text().chars().collect();
            let mut list: Vec<(usize, Value)> = doc
                .comments
                .iter()
                .map(|c| {
                    let at = ranges.iter().find(|(other, ..)| *other == c.id);
                    let mut row = serde_json::to_value(c).unwrap_or(Value::Null);
                    row["start"] = json!(at.map(|r| r.1));
                    row["end"] = json!(at.map(|r| r.2));
                    row["attached"] = json!(at.is_some());
                    // In a copy someone sent, resolving is the writer's, and what arrived stays.
                    let review = self.project.review.as_ref();
                    row["can_resolve"] = json!(review.is_none());
                    row["can_change"] = json!(review.is_none_or(|r| !r.received.contains(&c.id)));
                    row["passage"] = json!(at.map(|r| text[r.1..r.2].iter().collect::<String>()));
                    (at.map_or(usize::MAX, |r| r.1), row)
                })
                .collect();
            // Reading order, detached ones last (the sort keeps their order).
            list.sort_by_key(|(start, _)| *start);
            let list: Vec<Value> = list.into_iter().map(|(_, row)| row).collect();
            return ApiResponse::ok(command, format!("{} comments", list.len()), Value::Array(list));
        }
        // The text of a comment or reply.
        let text = match payload.get("text").and_then(Value::as_str) {
            Some(t) if t.trim().is_empty() => return ApiResponse::err(command, "A comment cannot be empty"),
            Some(t) if t.chars().count() > MAX_COMMENT_CHARS => return ApiResponse::err(command, "That comment is too long"),
            other => other.map(str::to_string),
        };
        if command == "comment.add" {
            let Some(text) = text else {
                return ApiResponse::err(command, "A comment needs some text");
            };
            let (Some(start), Some(end)) = (payload.get("start").and_then(Value::as_u64), payload.get("end").and_then(Value::as_u64)) else {
                return ApiResponse::err(command, "start and end (character positions) are required");
            };
            let (start, end) = (start as usize, end as usize);
            let all: Vec<char> = doc.content.editor_text().chars().collect();
            if start >= end || end > all.len() {
                return ApiResponse::err(command, "Choose some text to comment on");
            }
            let comment = Comment::new(text, all[start..end].iter().collect::<String>());
            let doc = self.project.document_mut(&id).expect("found above");
            if !doc.content.mark_comment(start, end, &comment.id) {
                return ApiResponse::err(command, "Choose some text to comment on");
            }
            doc.comments.push(comment.clone());
            doc.touch();
            self.touch();
            return ApiResponse::ok(command, "Comment added", serde_json::to_value(comment).unwrap_or(Value::Null));
        }
        let Some(wanted) = str_arg(payload, "comment") else {
            return ApiResponse::err(command, "A comment id is required");
        };
        // Neither would reach the writer, so a copy does not offer them.
        if let Some(review) = &self.project.review {
            if command == "comment.update" && payload.get("resolved").is_some() {
                return ApiResponse::err(command, "Only the writer resolves comments");
            }
            if command != "comment.reply" && review.received.contains(&wanted) {
                return ApiResponse::err(command, "That comment came with the copy; reply to it instead");
            }
        }
        let doc = self.project.document_mut(&id).expect("found above");
        let Some(index) = doc.comments.iter().position(|c| c.id == wanted) else {
            return ApiResponse::err(command, "Comment not found");
        };
        let message = match command {
            "comment.update" => {
                let resolved = payload.get("resolved").and_then(Value::as_bool);
                if text.is_none() && resolved.is_none() {
                    return ApiResponse::err(command, "Give the new text or resolved");
                }
                let comment = &mut doc.comments[index];
                if let Some(text) = text {
                    comment.text = text;
                }
                if let Some(resolved) = resolved {
                    comment.resolved = resolved;
                }
                "Comment updated"
            }
            "comment.reply" => {
                let Some(text) = text else {
                    return ApiResponse::err(command, "A reply needs some text");
                };
                doc.comments[index].replies.push(Reply::new(text));
                "Reply added"
            }
            _ => {
                let gone = doc.comments.remove(index);
                doc.content.unmark_comment(&gone.id);
                // A reader's comment the author deletes must not return with their next file.
                if let Some(record) = self.project.reviews.iter_mut().find(|r| Some(&r.id) == gone.review_id.as_ref()) {
                    record.dismissed.push(gone.id);
                }
                "Comment deleted"
            }
        };
        let data = self.project.document(&id).and_then(|d| d.comments.iter().find(|c| c.id == wanted));
        let data = data.map_or_else(|| json!({"id": wanted}), |c| serde_json::to_value(c).unwrap_or(Value::Null));
        if let Some(doc) = self.project.document_mut(&id) {
            doc.touch();
        }
        self.touch();
        ApiResponse::ok(command, message, data)
    }

    /// `image.add` for a project with no folder: the bytes come as base64 `data`.
    fn add_memory_image(&mut self, command: &str, payload: &Value) -> ApiResponse {
        let bytes = match Self::payload_bytes(payload) {
            Ok(Some(bytes)) => bytes,
            Ok(None) => return ApiResponse::err(command, "Picture data is required"),
            Err(e) => return ApiResponse::err(command, e),
        };
        let ext = str_arg(payload, "extension").unwrap_or_else(|| "png".into()).to_ascii_lowercase();
        if !matches!(ext.as_str(), "png" | "jpg" | "jpeg") {
            return ApiResponse::err(command, "Only PNG and JPEG pictures can be placed in a document");
        }
        let stem = storage::safe_component(&portmanteau_core::new_id("img"));
        let relative = format!("assets/images/{stem}.{ext}");
        self.put_memory_asset(relative.clone(), bytes);
        let asset_id = relative.trim_start_matches("assets/").to_string();
        let Some(loaded) = portmanteau_export::read_memory_picture(&asset_id) else {
            self.memory_assets.retain(|(p, _)| *p != relative);
            self.sync_memory_assets();
            return ApiResponse::err(command, "Only PNG and JPEG pictures can be placed in a document");
        };
        let standalone = payload.get("standalone").and_then(|v| v.as_bool()).unwrap_or(true);
        let width = payload.get("width").and_then(|v| v.as_f64()).unwrap_or(324.0) as f32;
        let (pw, ph) = (loaded.px.0.max(1) as f32, loaded.px.1.max(1) as f32);
        let scale = if standalone { (width / pw).min(width * 1.4 / ph) } else { 20.0 / pw.max(ph) };
        let image = portmanteau_core::ImageObject {
            asset_id,
            alt_text: str_arg(payload, "alt_text").unwrap_or_default().trim().to_string(),
            caption: str_arg(payload, "caption").unwrap_or_default().trim().to_string(),
            width: Some(pw * scale),
            height: Some(ph * scale),
            ..Default::default()
        };
        self.touch();
        ApiResponse::ok(command, "Picture stored", json!({"image": image}))
    }

    /// `research.attach` for a project with no folder: the file comes as base64 `data` with its `name`.
    fn attach_in_memory(&mut self, command: &str, payload: &Value) -> ApiResponse {
        let (Some(id), Some(name)) = (str_arg(payload, "id"), str_arg(payload, "name")) else {
            return ApiResponse::err(command, "A research note id and a file name are required");
        };
        let bytes = match Self::payload_bytes(payload) {
            Ok(Some(bytes)) => bytes,
            Ok(None) => return ApiResponse::err(command, "File data is required"),
            Err(e) => return ApiResponse::err(command, e),
        };
        if !is_safe_attachment_name(&name) {
            return ApiResponse::err(command, "That file name is not allowed");
        }
        if self.project.document(&id).is_none_or(|d| !self.project.in_research(d)) {
            return ApiResponse::err(command, "That is not a research note");
        }
        self.put_memory_asset(format!("assets/research/{}/{name}", storage::safe_component(&id)), bytes);
        let Some(doc) = self.project.document_mut(&id) else {
            return ApiResponse::err(command, "Research note not found");
        };
        let meta = doc.research_meta();
        if !meta.attachments.contains(&name) {
            meta.attachments.push(name.clone());
        }
        doc.touch();
        self.touch();
        ApiResponse::ok(command, format!("Attached {name}"), json!({"id": id, "name": name}))
    }

    /// Tell the exporters which files a project with no folder holds (they draw its pictures).
    pub fn sync_memory_assets(&self) {
        portmanteau_export::set_memory_assets(&self.memory_assets);
    }

    /// Keep a file in memory (a project with no folder), replacing one of the same path.
    fn put_memory_asset(&mut self, relative: String, bytes: Vec<u8>) {
        self.memory_assets.retain(|(p, _)| *p != relative);
        self.memory_assets.push((relative, bytes));
        self.sync_memory_assets();
    }

    /// A file the page sent as base64 `data`, if the payload has it.
    fn payload_bytes(payload: &Value) -> Result<Option<Vec<u8>>, String> {
        use base64::Engine;
        match str_arg(payload, "data") {
            None => Ok(None),
            Some(data) => base64::engine::general_purpose::STANDARD
                .decode(data.trim())
                .map(Some)
                .map_err(|_| "The file data could not be read".to_string()),
        }
    }

    /// Pass a change of the project's styles (from `old`) on to the output
    /// formats that keep a copy of their own.
    fn formats_follow(&mut self, old: &ElementStyles) {
        for settings in &mut self.project.formats {
            settings.styles.follow(old, &self.project.styles);
        }
    }

    pub fn execute(&mut self, command: &str, payload: Value) -> ApiResponse {
        if let Some(refusal) = review::refusal(&self.project, command) {
            return ApiResponse::err(command, refusal);
        }
        // Automatic versions (`portmanteau_core::history`). Before anything that removes or
        // rewrites text wholesale, today's ones stop following the edits.
        if matches!(
            command,
            "snapshot.restore" | "snapshot.revert" | "search.replace" | "document.split" | "document.merge"
                | "document.delete" | "research.delete" | "item.delete" | "review.apply" | "document.import"
        ) {
            self.project.freeze_versions();
        }
        let writing = self.written_by(command, &payload);
        let response = self.dispatch(command, payload);
        if response.ok {
            for (id, before) in writing {
                if self.project.document(&id).is_some_and(|d| d.content != before) {
                    let rules = self.versions;
                    self.project.note_edit(&id, &rules);
                }
            }
        }
        response
    }

    /// The text, as it is now, of every document `command` is about to write in.
    fn written_by(&self, command: &str, payload: &Value) -> Vec<(String, RichDocument)> {
        let writes = match command {
            "document.update" => payload.get("content").is_some() || payload.get("text").is_some(),
            "note.add" | "note.update" | "note.remove" | "search.replace" => true,
            _ => false,
        };
        if !writes {
            return Vec::new();
        }
        let only = str_arg(payload, "id");
        self.project
            .documents
            .iter()
            .filter(|d| only.as_ref().is_none_or(|id| *id == d.id))
            .map(|d| (d.id.clone(), d.content.clone()))
            .collect()
    }

    fn page_counts(&mut self) -> portmanteau_export::PageCounts {
        if self.page_every.is_zero() {
            return portmanteau_export::page_counts(&self.project);
        }
        let documents: Vec<String> = self.project.documents.iter().map(|d| d.id.clone()).collect();
        match &self.pages {
            Some(c) if c.documents == documents && c.at.elapsed() < self.page_every => c.counts.clone(),
            _ => {
                let counts = portmanteau_export::page_counts(&self.project);
                self.pages = Some(CountedPages { at: std::time::Instant::now(), documents, counts: counts.clone() });
                counts
            }
        }
    }

    fn dispatch(&mut self, command: &str, payload: Value) -> ApiResponse {
        match command {
            "project.info" => ApiResponse::ok(command, "Project", self.project_summary()),
            "project.new" => {
                let title = str_arg(&payload, "title").unwrap_or_else(|| "Untitled".into());
                let kind = payload
                    .get("kind")
                    .and_then(|v| v.as_str())
                    .and_then(parse_project_kind)
                    .unwrap_or(ProjectKind::Novel);
                let mut fresh = Workspace::new_project(&title, kind);
                // Starter pages for the front and back matter (a new novel: copyright, dedication, …).
                let pages: Vec<portmanteau_core::StarterPage> = payload
                    .get("starter_pages")
                    .and_then(|v| v.as_array())
                    .map(|list| {
                        list.iter()
                            .map(|p| portmanteau_core::StarterPage {
                                front: p.get("front").and_then(|v| v.as_bool()).unwrap_or(true),
                                title: p.get("title").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                                text: p.get("text").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                                include: p.get("include").and_then(|v| v.as_bool()).unwrap_or(false),
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                if !pages.is_empty() {
                    fresh.project.add_starter_matter(&pages);
                }
                // A blank first page, so there is somewhere to type at once.
                let medium = kind.default_medium();
                let first = if medium.is_script() { DocKind::Scene } else { DocKind::Chapter };
                let folder = fresh.project.folder_id("Contents");
                let page = fresh.project.add_document(folder, "", first, medium);
                if let Some(doc) = fresh.project.document_mut(&page) {
                    // The interface sends the opening lines of a script in the writer's language.
                    if let Some(start) = payload.get("first_page") {
                        doc.title = str_arg(start, "title").unwrap_or_default();
                        if let Some(content) = first_page_content(start) {
                            doc.content = content;
                        }
                    } else if medium.is_script() {
                        // A script starts where a scene does: on its heading.
                        doc.content = RichDocument::empty(portmanteau_core::rich_text::script_style_id(portmanteau_core::ElementKind::SceneHeading));
                    }
                }
                self.replace_with(fresh);
                ApiResponse::ok(command, "Project created", self.project_summary())
            }
            "project.open" => {
                let Some(path) = str_arg(&payload, "path") else {
                    return ApiResponse::err(command, "A path is required");
                };
                match Workspace::open(Path::new(&path)) {
                    Ok(ws) => {
                        self.replace_with(ws);
                        ApiResponse::ok(command, "Project opened", self.project_summary())
                    }
                    Err(e) => ApiResponse::err(command, e),
                }
            }
            "project.save" => {
                let path = str_arg(&payload, "path").map(PathBuf::from);
                match self.save(path) {
                    Ok(msg) => ApiResponse::ok(command, msg.clone(), json!({"message": msg})),
                    Err(e) => ApiResponse::err(command, e),
                }
            }
            "project.pack" => {
                let Some(path) = str_arg(&payload, "path") else {
                    return ApiResponse::err(command, "A path for the .zip file is required");
                };
                match self.pack_zip(Path::new(&path)) {
                    Ok(msg) => ApiResponse::ok(command, msg.clone(), json!({"message": msg})),
                    Err(e) => ApiResponse::err(command, e),
                }
            }
            "review.return" if as_data(&payload) => match self.review_return_bytes() {
                Ok(bytes) => ApiResponse::ok(command, "Ready to send back", json!({"data": base64_of(&bytes)})),
                Err(e) => ApiResponse::err(command, e),
            },
            "review.return" => {
                let Some(path) = str_arg(&payload, "path") else {
                    return ApiResponse::err(command, "A path for the comments file is required");
                };
                match self.review_return_bytes().and_then(|bytes| write_whole(Path::new(&path), bytes)) {
                    Ok(message) => ApiResponse::ok(command, message.clone(), json!({"message": message})),
                    Err(e) => ApiResponse::err(command, e),
                }
            }
            "review.import" => {
                let bytes = match (str_arg(&payload, "data"), str_arg(&payload, "path")) {
                    (Some(data), _) => {
                        use base64::Engine;
                        base64::engine::general_purpose::STANDARD.decode(data.trim()).map_err(|_| "The file data is not valid base64".to_string())
                    }
                    (None, Some(path)) => read_capped(Path::new(&path), review::MAX_WORD_FILE),
                    (None, None) => Err("Choose the comments file".into()),
                };
                // A Word file is a zip; a reader's comments file is not.
                let done = bytes.and_then(|bytes| match bytes.starts_with(b"PK") {
                    true => portmanteau_import::docx_comments(&bytes).and_then(|file| review::import_word(&mut self.project, file)),
                    false if bytes.len() > review::MAX_FILE => Err("That file is too large to be a comments file".into()),
                    false => review::import_comments(&mut self.project, &bytes),
                });
                match done {
                    Ok(done) => {
                        if done.added + done.updated > 0 {
                            self.touch(); // tells the window to read the project again
                        }
                        let message = format!("{} new comments from {}", done.added, done.reader);
                        ApiResponse::ok(command, message, serde_json::to_value(done).unwrap_or(Value::Null))
                    }
                    Err(e) => ApiResponse::err(command, e),
                }
            }
            "review.changes" | "review.apply" => self.returned_copy(command, &payload),
            "review.create" if as_data(&payload) => match self.review_zip_bytes(&payload) {
                Ok((bytes, record)) => {
                    let data = json!({"data": base64_of(&bytes), "review_id": record.id});
                    self.keep_review(record);
                    ApiResponse::ok(command, "Copy made", data)
                }
                Err(e) => ApiResponse::err(command, e),
            },
            "review.create" => {
                let Some(path) = str_arg(&payload, "path") else {
                    return ApiResponse::err(command, "A path for the .zip file is required");
                };
                let made = self.review_zip_bytes(&payload).and_then(|(bytes, record)| {
                    let message = write_whole(Path::new(&path), bytes)?;
                    let id = record.id.clone();
                    self.keep_review(record);
                    Ok((message, id))
                });
                match made {
                    Ok((message, id)) => ApiResponse::ok(command, message.clone(), json!({"message": message, "review_id": id})),
                    Err(e) => ApiResponse::err(command, e),
                }
            }
            "project.open_zip" => {
                let data = str_arg(&payload, "data");
                let path = str_arg(&payload, "path");
                let (Some(folder), true) = (str_arg(&payload, "folder"), data.is_some() || path.is_some()) else {
                    return ApiResponse::err(command, "A zip (path or data) and a new folder are required");
                };
                let opened = match data {
                    Some(data) => {
                        use base64::Engine;
                        base64::engine::general_purpose::STANDARD
                            .decode(data.trim())
                            .map_err(|_| "The file data is not valid base64".to_string())
                            .and_then(|bytes| Workspace::open_zip_data(&bytes, Path::new(&folder)))
                    }
                    None => Workspace::open_zip(Path::new(path.as_deref().unwrap_or_default()), Path::new(&folder)),
                };
                match opened {
                    Ok(ws) => {
                        self.replace_with(ws);
                        ApiResponse::ok(command, "Project opened from the zip", self.project_summary())
                    }
                    Err(e) => ApiResponse::err(command, e),
                }
            }
            "project.update" => {
                if let Some(v) = payload.get("title").and_then(|v| v.as_str()) {
                    self.project.title = v.into();
                }
                if let Some(v) = payload.get("subtitle").and_then(|v| v.as_str()) {
                    self.project.subtitle = v.into();
                }
                if let Some(v) = payload.get("author").and_then(|v| v.as_str()) {
                    self.project.author = v.into();
                }
                if let Some(v) = payload.get("genre").and_then(|v| v.as_str()) {
                    self.project.genre = v.into();
                }
                if let Some(v) = payload.get("logline").and_then(|v| v.as_str()) {
                    self.project.logline = v.into();
                }
                if let Some(v) = payload.get("contact").and_then(|v| v.as_str()) {
                    self.project.contact = v.into();
                }
                if let Some(v) = payload.get("draft_label").and_then(|v| v.as_str()) {
                    self.project.draft_label = v.into();
                }
                if let Some(v) = payload.get("draft_date").and_then(|v| v.as_str()) {
                    self.project.draft_date = v.into();
                }
                if let Some(list) = payload.get("labels").and_then(|v| v.as_array()) {
                    let mut labels: Vec<String> = Vec::new();
                    for label in list.iter().filter_map(|v| v.as_str()).map(|v| v.trim()) {
                        if !label.is_empty() && !labels.iter().any(|l| l.eq_ignore_ascii_case(label)) {
                            labels.push(label.to_string());
                        }
                    }
                    self.project.labels = labels;
                }
                if let Some(goals) = payload.get("goals").and_then(|v| v.as_object()) {
                    let count = |key: &str, max: u64| goals.get(key).and_then(|v| v.as_u64()).map(|v| v.min(max) as u32);
                    let g = &mut self.project.goals;
                    if let Some(v) = count("daily_words", 200_000) { g.daily_words = v; }
                    if let Some(v) = count("weekly_words", 1_000_000) { g.weekly_words = v; }
                    if let Some(v) = count("daily_minutes", 1_440) { g.daily_minutes = v; }
                    if let Some(v) = count("weekly_minutes", 10_080) { g.weekly_minutes = v; }
                    if let Some(v) = goals.get("show_meter").and_then(|v| v.as_bool()) { g.show_meter = v; }
                    if let Some(v) = goals.get("encouragement").and_then(|v| v.as_bool()) { g.encouragement = v; }
                }
                self.project.touch();
                self.touch();
                ApiResponse::ok(command, "Project details updated", json!({"updated": true}))
            }
            "project.set_cover" => {
                // With a format, the picture belongs to that output format only.
                let format = match export_kind_arg(&payload) {
                    Ok(kind) => kind,
                    Err(e) => return ApiResponse::err(command, e),
                };
                let raw = str_arg(&payload, "path").unwrap_or_default();
                let raw = raw.trim();
                if raw.is_empty() {
                    match format {
                        Some(kind) => {
                            let mut settings = self.project.settings_for(kind);
                            settings.cover_image.clear();
                            self.project.set_settings(settings);
                        }
                        None => self.project.cover_image.clear(),
                    }
                    self.project.touch();
                    self.touch();
                    return ApiResponse::ok(command, "Cover removed", json!({"cover_image": ""}));
                }
                let source = PathBuf::from(raw);
                let ext = source
                    .extension()
                    .map(|e| e.to_string_lossy().to_ascii_lowercase())
                    .unwrap_or_default();
                if !matches!(ext.as_str(), "png" | "jpg" | "jpeg") {
                    return ApiResponse::err(command, "A cover must be a .png or .jpg picture");
                }
                let memory = self.path.is_none() && memory_files_allowed();
                if memory {
                    let bytes = match Self::payload_bytes(&payload) {
                        Ok(Some(bytes)) => bytes,
                        Ok(None) => return ApiResponse::err(command, "Picture data is required"),
                        Err(e) => return ApiResponse::err(command, e),
                    };
                    let stem = format.map_or_else(|| "cover".to_string(), |k| format!("cover-{}", k.short().to_ascii_lowercase()));
                    let relative = format!("assets/images/{}.{ext}", storage::safe_component(&stem));
                    self.put_memory_asset(relative.clone(), bytes);
                    match format {
                        Some(kind) => {
                            let mut settings = self.project.settings_for(kind);
                            settings.cover_image = relative.clone();
                            self.project.set_settings(settings);
                        }
                        None => self.project.cover_image = relative.clone(),
                    }
                    self.project.touch();
                    self.touch();
                    return ApiResponse::ok(command, "Cover set", json!({"cover_image": relative}));
                }
                if !source.is_file() {
                    return ApiResponse::err(command, format!("No such file: {raw}"));
                }
                // A saved project keeps its own copy, so the cover travels
                // with it; an unsaved one points at the file where it is.
                let stored = match &self.path {
                    Some(_) => match self.store_project_image(
                        &source,
                        &format.map_or_else(|| "cover".to_string(), |k| format!("cover-{}", k.short().to_ascii_lowercase())),
                    ) {
                        Ok(stored) => stored,
                        Err(e) => return ApiResponse::err(command, e),
                    },
                    None => source.display().to_string(),
                };
                match format {
                    Some(kind) => {
                        let mut settings = self.project.settings_for(kind);
                        settings.cover_image = stored.clone();
                        self.project.set_settings(settings);
                    }
                    None => self.project.cover_image = stored.clone(),
                }
                self.project.touch();
                self.touch();
                ApiResponse::ok(command, "Cover set", json!({"cover_image": stored}))
            }
            "project.checkpoint" => {
                let label = str_arg(&payload, "label").unwrap_or_else(|| "Manual checkpoint".into());
                let id = self.project.checkpoint(label, "manual");
                self.touch();
                ApiResponse::ok(command, "Checkpoint saved", json!({"id": id}))
            }
            "snapshot.delete" => {
                let (Some(document), Some(id)) = (str_arg(&payload, "document_id"), str_arg(&payload, "id")) else {
                    return ApiResponse::err(command, "document_id and id are required");
                };
                let Some(doc) = self.project.document_mut(&document) else {
                    return ApiResponse::err(command, "Document not found");
                };
                let before = doc.snapshots.len();
                doc.snapshots.retain(|s| s.id != id);
                if doc.snapshots.len() == before {
                    return ApiResponse::err(command, "Snapshot not found");
                }
                self.touch();
                ApiResponse::ok(command, "Snapshot deleted", json!({"id": id}))
            }
            "checkpoint.delete" => {
                let Some(id) = str_arg(&payload, "id") else {
                    return ApiResponse::err(command, "A checkpoint id is required");
                };
                let before = self.project.checkpoints.len();
                self.project.checkpoints.retain(|c| c.id != id);
                if self.project.checkpoints.len() == before {
                    return ApiResponse::err(command, "Checkpoint not found");
                }
                self.project.forget_unused_history();
                self.touch();
                ApiResponse::ok(command, "Checkpoint deleted", json!({"id": id}))
            }
            "history.rules" => {
                // Read the writer's rules for automatic versions, or change those given.
                let mut rules = serde_json::to_value(self.versions).unwrap_or_default();
                for key in ["snapshots", "checkpoints", "limit_mb"] {
                    if let Some(value) = payload.get(key) {
                        rules[key] = value.clone();
                    }
                }
                match serde_json::from_value(rules) {
                    Ok(rules) => self.versions = rules,
                    Err(e) => return ApiResponse::err(command, format!("Those rules cannot be read: {e}")),
                }
                ApiResponse::ok(command, "Automatic versions", json!(self.versions))
            }
            "history.info" => ApiResponse::ok(command, "History", self.history_info()),
            "history.tidy" => {
                // Thin old automatic versions harder. The writer's own are never touched.
                let preview = payload.get("preview").and_then(Value::as_bool).unwrap_or(false);
                let removed = if preview {
                    self.project.clone().thin_history(true)
                } else {
                    self.project.thin_history(true)
                };
                if removed > 0 && !preview {
                    self.touch();
                }
                ApiResponse::ok(command, format!("{removed} old versions"), json!({"removed": removed}))
            }
            "project.restore_checkpoint" => {
                let Some(id) = str_arg(&payload, "id") else {
                    return ApiResponse::err(command, "A checkpoint id is required");
                };
                if self.project.restore_checkpoint(&id) {
                    self.touch();
                    ApiResponse::ok(command, "Project restored", self.project_summary())
                } else {
                    ApiResponse::err(command, "Checkpoint not found")
                }
            }
            "checkpoint.diff" => {
                let Some(id) = str_arg(&payload, "id") else {
                    return ApiResponse::err(command, "A checkpoint id is required");
                };
                let Some(cp) = self.project.checkpoints.iter().find(|c| c.id == id) else {
                    return ApiResponse::err(command, "Checkpoint not found");
                };
                let Some(then) = self.project.at_checkpoint(&id) else {
                    return ApiResponse::err(command, "The checkpoint cannot be read");
                };
                // From the checkpoint to now: a document is added if only now has it, removed if only the checkpoint did.
                let mut documents = Vec::new();
                for now in self.project.documents.iter().filter(|d| !d.kind.is_folder()) {
                    match then.document(&now.id) {
                        None => documents.push(json!({"id": now.id, "title": now.title, "state": "added", "words_before": 0, "words_after": now.words()})),
                        Some(old) if old.content != now.content || old.title != now.title => documents.push(json!({"id": now.id, "title": now.title, "state": "changed", "words_before": old.words(), "words_after": now.words()})),
                        _ => {}
                    }
                }
                for old in then.documents.iter().filter(|d| !d.kind.is_folder() && self.project.document(&d.id).is_none()) {
                    documents.push(json!({"id": old.id, "title": old.title, "state": "removed", "words_before": old.words(), "words_after": 0}));
                }
                let mut data = json!({"id": cp.id, "label": cp.label, "created": cp.created, "words_before": cp.words, "words_after": self.project.words(), "documents": documents});
                if let Some(doc_id) = str_arg(&payload, "document") {
                    let empty = portmanteau_core::RichDocument::default();
                    let old = then.document(&doc_id).map(|d| &d.content).unwrap_or(&empty);
                    let new = self.project.document(&doc_id).map(|d| &d.content).unwrap_or(&empty);
                    let lines = portmanteau_core::revision::paragraph_diff(old, new);
                    let (added, removed) = portmanteau_core::diff_counts(&lines);
                    data["lines"] = json!(lines);
                    data["added"] = json!(added);
                    data["removed"] = json!(removed);
                }
                ApiResponse::ok(command, "Changes since the checkpoint", data)
            }
            "project.checkpoints" => {
                let list: Vec<Value> = self
                    .project
                    .checkpoints
                    .iter()
                    .map(|c| json!({"id": c.id, "label": c.label, "created": c.created, "kind": c.kind, "words": c.words, "auto": !c.is_yours()}))
                    .collect();
                ApiResponse::ok(command, format!("{} checkpoints", list.len()), Value::Array(list))
            }
            "project.snapshots" => {
                let mut list = Vec::new();
                for doc in &self.project.documents {
                    for snap in &doc.snapshots {
                        list.push(json!({
                            "id": snap.id,
                            "document_id": doc.id,
                            "document": doc.title,
                            "name": snap.name,
                            "note": snap.note,
                            "created": snap.created,
                            "words": snap.words,
                            "auto": snap.auto,
                        }));
                    }
                }
                ApiResponse::ok(command, "Snapshots", Value::Array(list))
            }
            "document.list" => {
                let counts = self.page_counts();
                let list: Vec<DocumentRow> = self
                    .project
                    .ordered_documents()
                    .into_iter()
                    .map(|d| DocumentRow {
                        id: d.id.clone(),
                        parent: d.parent.clone(),
                        title: d.title.clone(),
                        kind: d.kind,
                        medium: d.medium,
                        words: d.words(),
                        pages: counts.by_doc.get(&d.id).copied(),
                        status: d.status.clone(),
                        label: d.label.clone(),
                        include_in_export: d.include_in_export,
                        show_title: d.show_title,
                        list_in_contents: d.list_in_contents,
                        synopsis: d.synopsis.editor_text(),
                        open_comments: d.comments.iter().filter(|c| !c.resolved).count() as u32,
                    })
                    .collect();
                ApiResponse::ok(command, "Documents", serde_json::to_value(list).unwrap_or(Value::Null))
            }
            "document.get" => {
                let Some(id) = str_arg(&payload, "id") else {
                    return ApiResponse::err(command, "A document id is required");
                };
                match self.project.document(&id) {
                    Some(doc) => ApiResponse::ok(
                        command,
                        "Document",
                        serde_json::to_value(doc).unwrap_or(Value::Null),
                    ),
                    None => ApiResponse::err(command, "Document not found"),
                }
            }
            "document.create" => {
                let parent = str_arg(&payload, "parent")
                    .or_else(|| self.project.folder_id("Contents"));
                if let Err(e) = self.check_parent(parent.as_deref()) {
                    return ApiResponse::err(command, e);
                }
                let title = str_arg(&payload, "title").unwrap_or_default();
                let kind = match parse_arg(&payload, "kind", "document kind", parse_doc_kind) {
                    Ok(kind) => kind.unwrap_or(DocKind::Text),
                    Err(e) => return ApiResponse::err(command, e),
                };
                let medium = match parse_arg(&payload, "medium", "medium", parse_medium) {
                    Ok(medium) => medium.unwrap_or(Medium::Prose),
                    Err(e) => return ApiResponse::err(command, e),
                };
                let id = self
                    .project
                    .add_document(parent, &title, kind, medium);
                self.touch();
                ApiResponse::ok(command, "Document created", json!({"id": id}))
            }
            "document.import_preview" => {
                let prepared = match prepare_import(&payload) {
                    Ok(prepared) => prepared,
                    Err(error) => return ApiResponse::err(command, error),
                };
                let imported = &prepared.imported;
                let titles = self.import_titles(&prepared, &payload);
                let documents: Vec<Value> = imported
                    .documents
                    .iter()
                    .zip(&titles)
                    .enumerate()
                    .map(|(index, (part, title))| {
                        json!({
                            "index": index,
                            "title": title,
                            "kind": part.kind,
                            "words": portmanteau_core::count_words(&part.content.text_only()),
                            "paragraphs": part.content.paragraphs.len(),
                            "excerpt": part.content.plain_text().chars().take(90).collect::<String>(),
                        })
                    })
                    .collect();
                let styles: Vec<Value> = imported
                    .styles
                    .iter()
                    .map(|style| {
                        json!({
                            "name": style.name,
                            "count": style.count,
                            "default": style.default.token(),
                            "target": style.target.token(),
                        })
                    })
                    .collect();
                ApiResponse::ok(
                    command,
                    format!(
                        "{} · {} document{}, {} paragraphs",
                        imported.format.label(),
                        imported.documents.len(),
                        if imported.documents.len() == 1 { "" } else { "s" },
                        imported.paragraph_count()
                    ),
                    json!({
                        "format": imported.format.label(),
                        "format_key": format_key(imported.format),
                        "medium": imported.medium,
                        "title": imported.title,
                        "author": imported.author,
                        "contact": imported.contact,
                        "draft_date": imported.draft_date,
                        "documents": documents,
                        "styles": styles,
                        "warnings": imported.warnings,
                    }),
                )
            }
            "document.import" => {
                let prepared = match prepare_import(&payload) {
                    Ok(prepared) => prepared,
                    Err(error) => return ApiResponse::err(command, error),
                };
                let imported = &prepared.imported;
                let format = imported.format;
                let titles = self.import_titles(&prepared, &payload);
                let default_parent = str_arg(&payload, "parent")
                    .or_else(|| self.project.folder_id("Contents"));
                let kind_override = match parse_arg(&payload, "kind", "document kind", parse_doc_kind) {
                    Ok(kind) => kind,
                    Err(e) => return ApiResponse::err(command, e),
                };
                // The writer's per-document choices from the review: which to
                // keep, what to call them, what kind they are, where they go.
                let edits = payload.get("documents").and_then(|v| v.as_array());
                if let Err(e) = self.check_parent(default_parent.as_deref()) {
                    return ApiResponse::err(command, e);
                }
                for (index, _) in imported.documents.iter().enumerate() {
                    let edit = edits.and_then(|list| list.get(index));
                    if edit.and_then(|e| e.get("include")).and_then(|v| v.as_bool()) == Some(false) {
                        continue;
                    }
                    let parent = edit.and_then(|e| e.get("parent")).and_then(|v| v.as_str());
                    if let Err(e) = self.check_parent(parent) {
                        return ApiResponse::err(command, e);
                    }
                }
                let mut created = Vec::new();
                for (index, part) in imported.documents.iter().enumerate() {
                    let edit = edits.and_then(|list| list.get(index));
                    if edit.and_then(|e| e.get("include")).and_then(|v| v.as_bool()) == Some(false) {
                        continue;
                    }
                    let title = edit
                        .and_then(|e| e.get("title"))
                        .and_then(|v| v.as_str())
                        .map(str::trim)
                        .filter(|t| !t.is_empty())
                        .map(str::to_string)
                        .unwrap_or_else(|| titles[index].clone());
                    let kind = edit
                        .and_then(|e| e.get("kind"))
                        .and_then(|v| v.as_str())
                        .and_then(parse_doc_kind)
                        .or(kind_override)
                        .unwrap_or(part.kind);
                    let parent = edit
                        .and_then(|e| e.get("parent"))
                        .and_then(|v| v.as_str())
                        .map(str::to_string)
                        .or_else(|| default_parent.clone());
                    let id = self.project.add_document(parent, &title, kind, part.medium);
                    let mut content = part.content.clone();
                    self.create_imported_styles(&id, &mut content);
                    if let Some(doc) = self.project.document_mut(&id) {
                        doc.content = content;
                        if !part.synopsis.is_empty() {
                            doc.synopsis.set_plain_text(part.synopsis.clone(), "body");
                        }
                        doc.touch();
                    }
                    created.push(json!({
                        "id": id,
                        "title": title,
                        "paragraphs": part.content.paragraphs.len(),
                    }));
                }
                if created.is_empty() {
                    return ApiResponse::err(command, "Every document was left out, so nothing was imported");
                }
                if let Err(e) = self.store_imported_images(&prepared.imported, &created) {
                    return ApiResponse::err(command, e);
                }
                let new_characters = if payload.get("add_characters").and_then(|v| v.as_bool()).unwrap_or(false) {
                    let ids: Vec<String> = created.iter().filter_map(|c| c["id"].as_str().map(str::to_string)).collect();
                    self.project.add_cue_characters(Some(&ids))
                } else {
                    Vec::new()
                };
                let applied = match payload.get("details").and_then(|v| v.as_object()) {
                    // The review's choices: exactly these details, as edited.
                    Some(details) => self.set_import_details(details),
                    None => self.apply_import_details(
                        imported,
                        payload.get("replace_details").and_then(|v| v.as_bool()).unwrap_or(false),
                    ),
                };
                self.touch();

                let paragraphs = imported.paragraph_count();
                let mut message = format!(
                    "Imported {} document{} ({paragraphs} paragraphs) from {}",
                    created.len(),
                    if created.len() == 1 { "" } else { "s" },
                    format.label()
                );
                if !applied.is_empty() {
                    message.push_str(&format!(" · project {} set from the file", applied.join(", ")));
                }
                if !new_characters.is_empty() {
                    message.push_str(&format!(" · {} character(s) added to the Database", new_characters.len()));
                }
                if !imported.warnings.is_empty() {
                    message.push_str(" — ");
                    message.push_str(&imported.warnings.join("; "));
                }
                ApiResponse::ok(
                    command,
                    message,
                    json!({
                        "id": created[0]["id"],
                        "documents": created,
                        "paragraphs": paragraphs,
                        "format": format.label(),
                        "title": imported.title,
                        "author": imported.author,
                        "contact": imported.contact,
                        "draft_date": imported.draft_date,
                        "applied_details": applied,
                        "characters_added": new_characters,
                        "warnings": imported.warnings,
                    }),
                )
            }
            "document.update" => {
                let Some(id) = str_arg(&payload, "id") else {
                    return ApiResponse::err(command, "A document id is required");
                };
                let new_medium = match parse_arg(&payload, "medium", "medium", parse_medium) {
                    Ok(medium) => medium,
                    Err(e) => return ApiResponse::err(command, e),
                };
                let Some(doc) = self.project.document_mut(&id) else {
                    return ApiResponse::err(command, "Document not found");
                };
                if let Some(v) = payload.get("title").and_then(|v| v.as_str()) {
                    if doc.is_special_folder() && doc.title != v {
                        return ApiResponse::err(
                            command,
                            "Contents, Research, Front Matter and Back Matter are fixed folders and cannot be renamed",
                        );
                    }
                    doc.rename(v);
                }
                // Synopsis and notes take plain text, or a whole RichDocument (the editor's save).
                match payload.get("synopsis") {
                    Some(Value::String(v)) => doc.set_synopsis_text(v.as_str()),
                    Some(v @ Value::Object(_)) => match rich_document_arg(v) {
                        Ok(rich) => doc.synopsis = rich,
                        Err(e) => return ApiResponse::err(command, format!("synopsis: {e}")),
                    },
                    _ => {}
                }
                match payload.get("notes") {
                    Some(Value::String(v)) => doc.set_notes_text(v.as_str()),
                    Some(v @ Value::Object(_)) => match rich_document_arg(v) {
                        Ok(rich) => doc.notes = rich,
                        Err(e) => return ApiResponse::err(command, format!("notes: {e}")),
                    },
                    _ => {}
                }
                if let Some(v) = payload.get("content") {
                    match rich_document_arg(v) {
                        Ok(rich) => doc.content = rich,
                        Err(e) => return ApiResponse::err(command, format!("content: {e}")),
                    }
                    doc.drop_orphan_comment_marks();
                }
                if let Some(v) = payload.get("text").and_then(|v| v.as_str()) {
                    if doc.medium.is_script() {
                        doc.set_script_blocks(script::parse_loose(v));
                    } else {
                        doc.set_plain_text(v);
                    }
                }
                if let Some(v) = payload.get("label").and_then(|v| v.as_str()) {
                    doc.label = v.into();
                }
                if let Some(v) = payload.get("status").and_then(|v| v.as_str()) {
                    doc.status = v.into();
                }
                if let Some(v) = payload.get("show_title").and_then(|v| v.as_bool()) {
                    doc.show_title = v;
                }
                if let Some(v) = payload.get("list_in_contents").and_then(|v| v.as_bool()) {
                    doc.list_in_contents = v;
                }
                if let Some(v) = payload.get("include_in_export").and_then(|v| v.as_bool()) {
                    doc.include_in_export = v;
                }
                if let Some(v) = payload.get("word_target").and_then(|v| v.as_u64()) {
                    doc.word_target = v as u32;
                }
                if let Some(m) = new_medium {
                    doc.convert_medium(m);
                }
                doc.touch();
                self.touch();
                ApiResponse::ok(command, "Document updated", json!({"id": id}))
            }
            "image.add" => {
                // Copy a picture file into the project and describe it; the caller places the
                // returned ImageObject in a document (`document.update` with `content`).
                // A picture comes as a file path, or as `data` (base64, with its `extension`) when it
                // was pasted from the clipboard and has no file.
                // No folder and the browser's rules: the picture is kept in memory.
                if self.path.is_none() && memory_files_allowed() {
                    return self.add_memory_image(command, &payload);
                }
                let mut temporary: Option<PathBuf> = None;
                let source = if let Some(data) = str_arg(&payload, "data") {
                    use base64::Engine;
                    let ext = str_arg(&payload, "extension").unwrap_or_else(|| "png".into()).to_ascii_lowercase();
                    if !matches!(ext.as_str(), "png" | "jpg" | "jpeg") {
                        return ApiResponse::err(command, "Only PNG and JPEG pictures can be placed in a document");
                    }
                    let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(data.trim()) else {
                        return ApiResponse::err(command, "The picture data could not be read");
                    };
                    let file = std::env::temp_dir().join(format!("{}.{ext}", portmanteau_core::new_id("paste")));
                    if std::fs::write(&file, bytes).is_err() {
                        return ApiResponse::err(command, "The picture could not be written");
                    }
                    temporary = Some(file.clone());
                    file
                } else {
                    let Some(path) = str_arg(&payload, "path") else {
                        return ApiResponse::err(command, "A picture file path is required");
                    };
                    let source = PathBuf::from(path.trim());
                    if !source.is_file() {
                        return ApiResponse::err(command, "Choose an existing picture file");
                    }
                    source
                };
                let stored = self.store_project_image(&source, &portmanteau_core::new_id("img"));
                if let Some(file) = temporary {
                    let _ = std::fs::remove_file(file);
                }
                let stored = match stored {
                    Ok(stored) => stored,
                    Err(e) => return ApiResponse::err(command, e),
                };
                let asset_id = stored.trim_start_matches("assets/").to_string();
                let root = self.path.clone().unwrap_or_default();
                let Some(loaded) = portmanteau_export::read_picture(&root, &asset_id) else {
                    let _ = std::fs::remove_file(root.join(&stored));
                    return ApiResponse::err(command, "Only PNG and JPEG pictures can be placed in a document");
                };
                let standalone = payload.get("standalone").and_then(|v| v.as_bool()).unwrap_or(true);
                let width = payload.get("width").and_then(|v| v.as_f64()).unwrap_or(324.0) as f32;
                let (pw, ph) = (loaded.px.0.max(1) as f32, loaded.px.1.max(1) as f32);
                // A standalone picture is as wide as asked (but not taller than 1.4 times that);
                // an inline one is a 20 pt glyph-sized mark.
                let scale = if standalone { (width / pw).min(width * 1.4 / ph) } else { 20.0 / pw.max(ph) };
                let image = portmanteau_core::ImageObject {
                    asset_id,
                    alt_text: str_arg(&payload, "alt_text").unwrap_or_default().trim().to_string(),
                    caption: str_arg(&payload, "caption").unwrap_or_default().trim().to_string(),
                    width: Some(pw * scale),
                    height: Some(ph * scale),
                    ..Default::default()
                };
                self.touch();
                ApiResponse::ok(command, "Picture stored", json!({"image": image}))
            }
            "document.picture" => {
                // Change one picture's size, alignment, wrapping, padding, caption or
                // description. `paragraph` is the 0-based paragraph that holds it.
                let Some(id) = str_arg(&payload, "id") else {
                    return ApiResponse::err(command, "A document id is required");
                };
                let Some(index) = payload.get("paragraph").and_then(|v| v.as_u64()) else {
                    return ApiResponse::err(command, "A paragraph number is required");
                };
                let Some(doc) = self.project.document_mut(&id) else {
                    return ApiResponse::err(command, "Document not found");
                };
                if payload.get("remove").and_then(|v| v.as_bool()) == Some(true) {
                    // Take the picture out. A paragraph left holding nothing else
                    // goes with it (unless it is the document's only one).
                    let at = index as usize;
                    let Some(paragraph) = doc.content.paragraphs.get_mut(at) else {
                        return ApiResponse::err(command, "That paragraph holds no picture");
                    };
                    let before = paragraph.content.len();
                    paragraph.content.retain(|item| !matches!(item, portmanteau_core::InlineContent::Image(_)));
                    if paragraph.content.len() == before {
                        return ApiResponse::err(command, "That paragraph holds no picture");
                    }
                    let empty = paragraph.content.iter().all(|item| match item {
                        portmanteau_core::InlineContent::Text(run) => run.text.trim().is_empty(),
                        portmanteau_core::InlineContent::HardBreak => true,
                        _ => false,
                    });
                    if empty && doc.content.paragraphs.len() > 1 {
                        doc.content.paragraphs.remove(at);
                    }
                    doc.touch();
                    self.touch();
                    return ApiResponse::ok(command, "Picture removed", json!({"id": id, "paragraph": index}));
                }
                let Some(image) = doc
                    .content
                    .paragraphs
                    .get_mut(index as usize)
                    .and_then(|paragraph| {
                        paragraph.content.iter_mut().find_map(|item| match item {
                            portmanteau_core::InlineContent::Image(image) => Some(image),
                            _ => None,
                        })
                    })
                else {
                    return ApiResponse::err(command, "That paragraph holds no picture");
                };
                let number = |key: &str| payload.get(key).and_then(|v| v.as_f64()).map(|v| v as f32);
                let aspect = match (image.width, image.height) {
                    (Some(w), Some(h)) if w > 0.0 && h > 0.0 => h / w,
                    _ => 0.0,
                };
                if let Some(width) = number("width") {
                    if !(8.0..=2000.0).contains(&width) {
                        return ApiResponse::err(command, "Width must be between 8 and 2000 points");
                    }
                    image.width = Some(width);
                    if aspect > 0.0 && number("height").is_none() {
                        image.height = Some(width * aspect);
                    }
                }
                if let Some(height) = number("height") {
                    if !(8.0..=3000.0).contains(&height) {
                        return ApiResponse::err(command, "Height must be between 8 and 3000 points");
                    }
                    image.height = Some(height);
                }
                if let Some(value) = payload.get("align").and_then(|v| v.as_str()) {
                    image.align = match value.to_ascii_lowercase().as_str() {
                        "left" => portmanteau_core::PictureAlign::Left,
                        "center" | "centre" => portmanteau_core::PictureAlign::Center,
                        "right" => portmanteau_core::PictureAlign::Right,
                        _ => return ApiResponse::err(command, "align must be left, center or right"),
                    };
                }
                if let Some(value) = payload.get("wrap").and_then(|v| v.as_bool()) {
                    image.wrap = value;
                }
                if let Some(value) = number("padding") {
                    image.padding = value.clamp(0.0, 72.0);
                }
                if let Some(value) = payload.get("caption").and_then(|v| v.as_str()) {
                    // Kept as typed (exports trim it), so a space can be typed mid-sentence.
                    image.caption = value.to_owned();
                }
                if let Some(value) = payload.get("alt_text").and_then(|v| v.as_str()) {
                    image.alt_text = value.to_owned();
                }
                // Text can only run beside a picture that sits at one side.
                if image.align == portmanteau_core::PictureAlign::Center {
                    image.wrap = false;
                }
                let result = json!({
                    "id": id,
                    "paragraph": index,
                    "width": image.width,
                    "height": image.height,
                    "align": format!("{:?}", image.align).to_lowercase(),
                    "wrap": image.wrap,
                    "padding": image.padding,
                });
                doc.touch();
                self.touch();
                ApiResponse::ok(command, "Picture updated", result)
            }
            "note.list" => {
                let Some(id) = str_arg(&payload, "id") else {
                    return ApiResponse::err(command, "A document id is required");
                };
                let Some(doc) = self.project.document(&id) else {
                    return ApiResponse::err(command, "Document not found");
                };
                let notes: Vec<Value> = doc
                    .content
                    .notes()
                    .into_iter()
                    .map(|n| {
                        let text = doc.content.note(n.number).map(|note| note.text()).unwrap_or_default();
                        json!({"number": n.number, "paragraph": n.paragraph, "offset": n.offset, "text": text})
                    })
                    .collect();
                ApiResponse::ok(command, format!("{} note(s)", notes.len()), json!({"notes": notes}))
            }
            "note.add" => {
                let Some(id) = str_arg(&payload, "id") else {
                    return ApiResponse::err(command, "A document id is required");
                };
                let text = str_arg(&payload, "text").unwrap_or_default();
                let Some(doc) = self.project.document(&id) else {
                    return ApiResponse::err(command, "Document not found");
                };
                if doc.medium.is_script() {
                    return ApiResponse::err(command, "Notes belong in prose documents, not scripts");
                }
                // Where: `at` is a character position in the document's text
                // (as `search.find` reports it); omitted means the end.
                let at = payload.get("at").and_then(|v| v.as_u64()).map(|n| n as usize);
                let sheet = self.project.style_sheet_for(doc);
                let Some(doc) = self.project.document_mut(&id) else {
                    return ApiResponse::err(command, "Document not found");
                };
                let at = at.unwrap_or_else(|| doc.content.char_count());
                let (number, _) = doc.content.insert_note(at..at, &text, &sheet);
                doc.touch();
                self.touch();
                ApiResponse::ok(command, "Note added", json!({"id": id, "number": number}))
            }
            "note.update" => {
                let Some(id) = str_arg(&payload, "id") else {
                    return ApiResponse::err(command, "A document id is required");
                };
                let number = payload.get("number").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                let text = str_arg(&payload, "text").unwrap_or_default();
                let Some(doc) = self.project.document_mut(&id) else {
                    return ApiResponse::err(command, "Document not found");
                };
                if !doc.content.set_note_text(number, &text) {
                    return ApiResponse::err(command, "There is no such note");
                }
                doc.touch();
                self.touch();
                ApiResponse::ok(command, "Note updated", json!({"id": id, "number": number}))
            }
            "note.remove" => {
                let Some(id) = str_arg(&payload, "id") else {
                    return ApiResponse::err(command, "A document id is required");
                };
                let number = payload.get("number").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                let Some(doc) = self.project.document_mut(&id) else {
                    return ApiResponse::err(command, "Document not found");
                };
                if !doc.content.remove_note(number) {
                    return ApiResponse::err(command, "There is no such note");
                }
                doc.touch();
                self.touch();
                ApiResponse::ok(command, "Note removed", json!({"id": id, "number": number}))
            }
            "document.split" => {
                let Some(id) = str_arg(&payload, "id") else {
                    return ApiResponse::err(command, "A document id is required");
                };
                let at = payload.get("paragraph").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                let Some(doc) = self.project.document(&id).filter(|d| !d.kind.is_folder()) else {
                    return ApiResponse::err(command, "Document not found");
                };
                if at == 0 || at >= doc.content.paragraphs.len() {
                    return ApiResponse::err(command, "Choose a paragraph after the first one to start the new document");
                }
                let title = str_arg(&payload, "title").unwrap_or_else(|| doc.content.paragraphs[at].plain_text().trim().to_string());
                let (parent, kind, medium, status, include) = (doc.parent.clone(), doc.kind, doc.medium, doc.status.clone(), doc.include_in_export);
                // The text is kept whole in a snapshot, so a split can always be undone from History.
                if let Some(d) = self.project.document_mut(&id) {
                    d.safety_snapshot("Before split", "");
                }
                let moved = self.project.document_mut(&id).map(|d| d.content.paragraphs.split_off(at)).unwrap_or_default();
                // A comment whose text all moved goes with it; one spanning the cut stays behind.
                let moved_text = portmanteau_core::RichDocument { paragraphs: moved };
                let in_moved: Vec<String> = moved_text.comment_ranges().into_iter().map(|r| r.0).collect();
                let mut going = Vec::new();
                if let Some(d) = self.project.document_mut(&id) {
                    let staying: Vec<String> = d.content.comment_ranges().into_iter().map(|r| r.0).collect();
                    let (gone, kept): (Vec<_>, Vec<_>) = std::mem::take(&mut d.comments)
                        .into_iter()
                        .partition(|c| in_moved.contains(&c.id) && !staying.contains(&c.id));
                    d.comments = kept;
                    going = gone;
                }
                let new_id = self.project.add_document(parent, &title, kind, medium);
                self.project.move_after(&new_id, &id);
                if let Some(d) = self.project.document_mut(&new_id) {
                    d.content = moved_text;
                    d.comments = going;
                    d.drop_orphan_comment_marks();
                    d.status = status;
                    d.include_in_export = include;
                    d.touch();
                }
                if let Some(d) = self.project.document_mut(&id) {
                    d.touch();
                }
                self.touch();
                ApiResponse::ok(command, "Document split", json!({"id": new_id, "from": id}))
            }
            "document.merge" => {
                let Some(id) = str_arg(&payload, "id") else {
                    return ApiResponse::err(command, "A document id is required");
                };
                let Some(doc) = self.project.document(&id).filter(|d| !d.kind.is_folder()) else {
                    return ApiResponse::err(command, "Document not found");
                };
                if self.project.children(Some(&id)).iter().any(|_| true) {
                    return ApiResponse::err(command, "A document with documents inside it cannot be merged");
                }
                let siblings: Vec<(String, bool)> = self.project.children(doc.parent.as_deref()).iter().map(|d| (d.id.clone(), d.kind.is_folder() || d.medium != doc.medium)).collect();
                let Some(pos) = siblings.iter().position(|(s, _)| *s == id) else {
                    return ApiResponse::err(command, "Document not found");
                };
                let Some((previous, wrong)) = pos.checked_sub(1).map(|p| siblings[p].clone()) else {
                    return ApiResponse::err(command, "There is no document before this one to merge into");
                };
                if wrong {
                    return ApiResponse::err(command, "The document before this one is a folder or another kind of text");
                }
                let paragraphs = doc.content.paragraphs.clone();
                let comments = doc.comments.clone();
                let start = self.project.document(&previous).map(|d| d.content.paragraphs.len()).unwrap_or(0);
                if let Some(d) = self.project.document_mut(&previous) {
                    d.safety_snapshot("Before merge", "");
                    d.content.paragraphs.extend(paragraphs);
                    d.comments.extend(comments);
                    d.touch();
                }
                // What was merged is returned like a delete's, so the writer can still get it back.
                let removed = self.project.document(&id).cloned();
                self.project.delete_document(&id);
                self.touch();
                ApiResponse::ok(command, "Documents merged", json!({"id": previous, "paragraph": start, "removed": removed}))
            }
            "comment.list" | "comment.add" | "comment.update" | "comment.reply" | "comment.delete" => {
                self.comment_command(command, &payload)
            }
            "document.delete" => {
                let Some(id) = str_arg(&payload, "id") else {
                    return ApiResponse::err(command, "A document id is required");
                };
                if self.project.document(&id).is_none() {
                    return ApiResponse::err(command, "Document not found");
                }
                if self.project.is_special_folder(&id) {
                    return ApiResponse::err(
                        command,
                        "Contents, Research, Front Matter and Back Matter are fixed folders and cannot be deleted",
                    );
                }
                let notes: Vec<String> = self
                    .subtree_ids(&id)
                    .into_iter()
                    .filter(|doc_id| {
                        self.project
                            .document(doc_id)
                            .is_some_and(|d| d.research.is_some() || self.project.in_research(d))
                    })
                    .collect();
                // What is removed is returned, so `document.restore` can put it back.
                let removed: Vec<Document> = self
                    .subtree_ids(&id)
                    .iter()
                    .filter_map(|doc_id| self.project.document(doc_id).cloned())
                    .collect();
                self.project.delete_document(&id);
                for note in &notes {
                    self.remove_research_files(note);
                }
                self.touch();
                ApiResponse::ok(command, "Document deleted", json!({"id": id, "removed": removed}))
            }
            "document.restore" => {
                let docs: Vec<Document> = match payload.get("documents").cloned().map(serde_json::from_value) {
                    Some(Ok(docs)) => docs,
                    Some(Err(e)) => return ApiResponse::err(command, format!("Those are not documents: {e}")),
                    None => return ApiResponse::err(command, "documents (as returned by document.delete) are required"),
                };
                let restored = self.project.restore_documents(docs);
                if restored.is_empty() {
                    return ApiResponse::err(command, "Nothing to restore (those documents are already there)");
                }
                self.touch();
                ApiResponse::ok(command, "Documents restored", json!({"ids": restored}))
            }
            "document.move" => {
                let Some(id) = str_arg(&payload, "id") else {
                    return ApiResponse::err(command, "A document id is required");
                };
                if self.project.is_special_folder(&id) {
                    return ApiResponse::err(
                        command,
                        "Contents, Research, Front Matter and Back Matter are fixed folders and cannot be moved",
                    );
                }
                let moved = if payload.get("before").is_some() || payload.get("index").is_some() {
                    // An exact spot: `before` a sibling (its folder is used
                    // unless `parent` says otherwise), or `index` in `parent`.
                    let before = str_arg(&payload, "before");
                    let parent = if payload.get("parent").is_some() {
                        payload.get("parent").and_then(|v| v.as_str()).map(str::to_string)
                    } else if let Some(b) = &before {
                        match self.project.document(b) {
                            Some(d) => d.parent.clone(),
                            None => return ApiResponse::err(command, "The “before” document was not found"),
                        }
                    } else {
                        self.project.document(&id).and_then(|d| d.parent.clone())
                    };
                    let index = match &before {
                        Some(b) => {
                            let Some(pos) = self
                                .project
                                .children(parent.as_deref())
                                .iter()
                                .filter(|d| d.id != id)
                                .position(|d| &d.id == b)
                            else {
                                return ApiResponse::err(command, "The “before” document is not in that folder");
                            };
                            pos
                        }
                        None => payload.get("index").and_then(|v| v.as_u64()).unwrap_or(0) as usize,
                    };
                    self.project.place_document(&id, parent, index)
                } else if payload.get("parent").is_some() {
                    let parent = payload
                        .get("parent")
                        .and_then(|v| v.as_str())
                        .map(str::to_string);
                    self.project.reparent_document(&id, parent)
                } else {
                    let direction = match payload
                        .get("direction")
                        .and_then(|v| v.as_str())
                        .unwrap_or("down")
                        .to_ascii_lowercase()
                        .as_str()
                    {
                        "up" | "-1" => -1,
                        "down" | "1" => 1,
                        other => {
                            return ApiResponse::err(
                                command,
                                format!("Unknown direction “{other}”; use up or down"),
                            )
                        }
                    };
                    self.project.move_document(&id, direction)
                };
                if moved {
                    self.touch();
                    ApiResponse::ok(command, "Document moved", json!({"id": id}))
                } else {
                    ApiResponse::err(command, "The document cannot move there")
                }
            }
            "document.snapshot" => {
                let Some(id) = str_arg(&payload, "id") else {
                    return ApiResponse::err(command, "A document id is required");
                };
                let name = str_arg(&payload, "name").unwrap_or_else(|| "Snapshot".into());
                let note = str_arg(&payload, "note").unwrap_or_default();
                match self.project.document_mut(&id) {
                    Some(doc) => {
                        doc.snapshot(name.clone(), note);
                        self.touch();
                        ApiResponse::ok(
                            command,
                            format!("Snapshot “{name}” saved"),
                            json!({"id": id, "name": name}),
                        )
                    }
                    None => ApiResponse::err(command, "Document not found"),
                }
            }
            "snapshot.restore" => {
                let doc_id = str_arg(&payload, "document_id").unwrap_or_default();
                let Some(snap_id) = str_arg(&payload, "id") else {
                    return ApiResponse::err(command, "A snapshot id is required");
                };
                match self.project.document_mut(&doc_id) {
                    Some(doc) => {
                        if doc.restore_snapshot(&snap_id) {
                            doc.drop_orphan_comment_marks();
                            self.touch();
                            ApiResponse::ok(command, "Snapshot restored", json!({"id": doc_id}))
                        } else {
                            ApiResponse::err(command, "Snapshot not found")
                        }
                    }
                    None => ApiResponse::err(command, "Document not found"),
                }
            }
            "snapshot.revert" => {
                let doc_id = str_arg(&payload, "document_id").unwrap_or_default();
                let Some(snap_id) = str_arg(&payload, "id") else {
                    return ApiResponse::err(command, "A snapshot id is required");
                };
                let Some(wanted) = payload.get("changes").and_then(|v| v.as_array()) else {
                    return ApiResponse::err(command, "changes (the numbers from snapshot.diff lines' hunk) are required");
                };
                let wanted: Vec<usize> = wanted.iter().filter_map(|v| v.as_u64()).map(|n| n as usize).collect();
                let Some(doc) = self.project.document_mut(&doc_id) else {
                    return ApiResponse::err(command, "Document not found");
                };
                let Some(snap) = doc.snapshots.iter().find(|s| s.id == snap_id).cloned() else {
                    return ApiResponse::err(command, "Snapshot not found");
                };
                let total = portmanteau_core::revision::hunks(&snap.content, &doc.content).len();
                if wanted.is_empty() || wanted.iter().any(|n| *n >= total) {
                    return ApiResponse::err(command, format!("Choose change numbers from 0 to {}", total.saturating_sub(1)));
                }
                // The text as it is now is kept, so this can itself be undone.
                doc.safety_snapshot(format!("Before undoing changes from “{}”", snap.name), "Taken before undoing changes");
                doc.content = portmanteau_core::revision::revert_hunks(&snap.content, &doc.content, &wanted);
                doc.drop_orphan_comment_marks();
                doc.touch();
                self.touch();
                ApiResponse::ok(command, format!("{} change(s) undone", wanted.len()), json!({"id": doc_id, "undone": wanted}))
            }
            "snapshot.diff" => {
                let doc_id = str_arg(&payload, "document_id").unwrap_or_default();
                let Some(snap_id) = str_arg(&payload, "id") else {
                    return ApiResponse::err(command, "A snapshot id is required");
                };
                let Some(doc) = self.project.document(&doc_id) else {
                    return ApiResponse::err(command, "Document not found");
                };
                let Some(snap) = doc.snapshots.iter().find(|s| s.id == snap_id) else {
                    return ApiResponse::err(command, "Snapshot not found");
                };
                // Paragraph by paragraph, with each run of changes numbered so
                // `snapshot.revert` can put single changes back.
                let lines = portmanteau_core::revision::paragraph_diff(&snap.content, &doc.content);
                let (added, removed) = portmanteau_core::diff_counts(&lines);
                let changes = portmanteau_core::revision::hunks(&snap.content, &doc.content).len();
                ApiResponse::ok(
                    command,
                    format!("{added} added · {removed} removed"),
                    json!({
                        "document_id": doc_id,
                        "document": doc.title,
                        "snapshot_id": snap.id,
                        "snapshot": snap.name,
                        "created": snap.created,
                        "words_before": snap.words,
                        "words_after": doc.words(),
                        "added": added,
                        "removed": removed,
                        "changes": changes,
                        "lines": lines,
                    }),
                )
            }
            "item.add" => {
                let kind = match parse_arg(&payload, "kind", "item kind", parse_item_kind) {
                    Ok(kind) => kind.unwrap_or(ItemKind::Character),
                    Err(e) => return ApiResponse::err(command, e),
                };
                let title = str_arg(&payload, "title").unwrap_or_else(|| "New item".into());
                let mut item = DatabaseItem::new(kind, title);
                if let Some(v) = payload.get("notes").and_then(|v| v.as_str()) {
                    item.notes.set_plain_text(v, "body");
                }
                if let Some(Value::Array(tags)) = payload.get("tags") {
                    item.tags = string_list(tags);
                }
                let id = item.id.clone();
                self.project.items.push(item);
                self.touch();
                ApiResponse::ok(command, "Item added", json!({"id": id}))
            }
            "item.list" => {
                let kind = match parse_arg(&payload, "kind", "item kind", parse_item_kind) {
                    Ok(kind) => kind,
                    Err(e) => return ApiResponse::err(command, e),
                };
                let items: Vec<&DatabaseItem> = self.project.items.iter().filter(|i| kind.is_none_or(|k| i.kind == k)).collect();
                ApiResponse::ok(command, format!("{} item(s)", items.len()), json!({"items": items}))
            }
            "item.from_cues" => {
                // Optional: only the script documents with these ids.
                let scope: Option<Vec<String>> = payload
                    .get("documents")
                    .and_then(|v| v.as_array())
                    .map(|list| list.iter().filter_map(|v| v.as_str().map(str::to_string)).collect());
                let preview = payload.get("preview").and_then(|v| v.as_bool()).unwrap_or(false);
                let found = self.project.character_cues(scope.as_deref());
                if preview {
                    let list: Vec<Value> = found.iter().map(|(name, speeches)| json!({"name": name, "speeches": speeches})).collect();
                    return ApiResponse::ok(command, format!("{} character cue name(s)", list.len()), json!({"characters": list}));
                }
                let added = self.project.add_cue_characters(scope.as_deref());
                if !added.is_empty() {
                    self.touch();
                }
                ApiResponse::ok(
                    command,
                    if added.is_empty() { "No new characters".to_string() } else { format!("{} character(s) added", added.len()) },
                    json!({"added": added, "found": found.len()}),
                )
            }
            "item.get" => {
                let Some(id) = str_arg(&payload, "id") else {
                    return ApiResponse::err(command, "An item id is required");
                };
                let Some(item) = self.project.items.iter().find(|i| i.id == id) else {
                    return ApiResponse::err(command, "Item not found");
                };
                let appearances: Vec<Value> = self
                    .project
                    .appearances_of(item)
                    .into_iter()
                    .map(|a| {
                        json!({
                            "doc_id": a.doc_id, "title": a.title, "excerpt": a.excerpt, "by_link": a.by_link,
                            "in_research": a.in_research,
                            "paragraph": a.place.map(|p| p.0), "offset": a.place.map(|p| p.1),
                        })
                    })
                    .collect();
                let linked_from: Vec<Value> = self
                    .project
                    .items_linking_to(item)
                    .into_iter()
                    .map(|o| json!({"id": o.id, "title": o.title}))
                    .collect();
                ApiResponse::ok(command, "Item", json!({"item": item, "appearances": appearances, "linked_from": linked_from}))
            }
            "item.delete" => {
                let Some(id) = str_arg(&payload, "id") else {
                    return ApiResponse::err(command, "An item id is required");
                };
                let before = self.project.items.len();
                self.project.items.retain(|i| i.id != id);
                if self.project.items.len() == before {
                    return ApiResponse::err(command, "Item not found");
                }
                self.touch();
                ApiResponse::ok(command, "Item deleted", json!({"id": id}))
            }
            "item.update" => {
                let Some(id) = str_arg(&payload, "id") else {
                    return ApiResponse::err(command, "An item id is required");
                };
                let new_kind = match parse_arg(&payload, "kind", "item kind", parse_item_kind) {
                    Ok(kind) => kind,
                    Err(e) => return ApiResponse::err(command, e),
                };
                let Some(item) = self.project.items.iter_mut().find(|i| i.id == id) else {
                    return ApiResponse::err(command, "Item not found");
                };
                if let Some(kind) = new_kind {
                    item.kind = kind;
                }
                if let Some(v) = payload.get("title").and_then(|v| v.as_str()) {
                    item.title = v.into();
                }
                match payload.get("notes") {
                    Some(Value::String(v)) => item.notes.set_plain_text(v, "body"),
                    Some(v @ Value::Object(_)) => match rich_document_arg(v) {
                        Ok(rich) => item.notes = rich,
                        Err(e) => return ApiResponse::err(command, format!("notes: {e}")),
                    },
                    _ => {}
                }
                if let Some(Value::Array(tags)) = payload.get("tags") {
                    item.tags = string_list(tags);
                }
                if let Some(v) = payload.get("color").and_then(|v| v.as_u64()) {
                    item.color = v as u8;
                }
                self.touch();
                ApiResponse::ok(command, "Item updated", json!({"id": id}))
            }
            "research.add" => {
                let title = str_arg(&payload, "title").unwrap_or_else(|| "New note".into());
                let body = str_arg(&payload, "body").unwrap_or_default();
                let Some(folder) = str_arg(&payload, "parent").or_else(|| self.project.folder_id("Research"))
                else {
                    return ApiResponse::err(command, "The project has no Research folder");
                };
                if let Err(e) = self.check_parent(Some(&folder)) {
                    return ApiResponse::err(command, e);
                }
                let research_kind = match str_arg(&payload, "kind") {
                    None => "Note",
                    Some(k) => match canonical_research_kind(&k) {
                        Some(kind) => kind,
                        None => {
                            return ApiResponse::err(
                                command,
                                format!("Unknown research kind {k:?}; use {}", RESEARCH_KINDS.join(", ")),
                            )
                        }
                    },
                };
                let id = self.project.add_document(Some(folder), &title, DocKind::Research, Medium::Note);
                if let Some(doc) = self.project.document_mut(&id) {
                    doc.set_plain_text(body);
                    doc.include_in_export = false;
                    let meta = doc.research_meta();
                    meta.kind = research_kind.to_string();
                    meta.source = str_arg(&payload, "source").unwrap_or_default();
                }
                self.touch();
                ApiResponse::ok(command, "Research note added", json!({"id": id}))
            }
            "research.list" => {
                let notes: Vec<Value> = self
                    .project
                    .research_docs()
                    .into_iter()
                    .map(|doc| {
                        let meta = doc.research.clone().unwrap_or_default();
                        json!({
                            "id": doc.id,
                            "title": doc.title,
                            "kind": meta.kind,
                            "source": meta.source,
                            "words": doc.words(),
                            "attachments": meta.attachments,
                        })
                    })
                    .collect();
                ApiResponse::ok(command, format!("{} research notes", notes.len()), Value::Array(notes))
            }
            "research.update" => {
                let Some(id) = str_arg(&payload, "id") else {
                    return ApiResponse::err(command, "A research note id is required");
                };
                if self.project.document(&id).is_none_or(|d| !self.project.in_research(d)) {
                    return ApiResponse::err(command, "That is not a research note");
                }
                let Some(doc) = self.project.document_mut(&id) else {
                    return ApiResponse::err(command, "Research note not found");
                };
                if let Some(v) = str_arg(&payload, "title") {
                    doc.title = v;
                }
                if let Some(v) = str_arg(&payload, "body") {
                    doc.set_plain_text(v);
                }
                if let Some(v) = str_arg(&payload, "kind") {
                    match canonical_research_kind(&v) {
                        Some(kind) => doc.research_meta().kind = kind.to_string(),
                        None => {
                            return ApiResponse::err(
                                command,
                                format!("Unknown research kind {v:?}; use {}", RESEARCH_KINDS.join(", ")),
                            )
                        }
                    }
                }
                if let Some(v) = str_arg(&payload, "source") {
                    doc.research_meta().source = v;
                }
                doc.touch();
                self.touch();
                ApiResponse::ok(command, "Research note updated", json!({"id": id}))
            }
            "research.attach" => {
                if self.path.is_none() && memory_files_allowed() {
                    return self.attach_in_memory(command, &payload);
                }
                let (Some(id), Some(path)) = (str_arg(&payload, "id"), str_arg(&payload, "path")) else {
                    return ApiResponse::err(command, "A research note id and a file path are required");
                };
                match self.attach_to_research(&id, Path::new(&path)) {
                    Ok(name) => {
                        self.touch();
                        ApiResponse::ok(command, format!("Attached {name}"), json!({"id": id, "name": name}))
                    }
                    Err(error) => ApiResponse::err(command, error),
                }
            }
            "research.delete" => {
                let Some(id) = str_arg(&payload, "id") else {
                    return ApiResponse::err(command, "A research note id is required");
                };
                match self.delete_research(&id) {
                    Ok(()) => {
                        self.touch();
                        ApiResponse::ok(command, "Research note deleted", json!({"id": id}))
                    }
                    Err(error) => ApiResponse::err(command, error),
                }
            }
            "research.detach" => {
                let (Some(id), Some(name)) = (str_arg(&payload, "id"), str_arg(&payload, "name")) else {
                    return ApiResponse::err(command, "A research note id and an attachment name are required");
                };
                match self.detach_from_research(&id, &name) {
                    Ok(()) => {
                        self.touch();
                        ApiResponse::ok(command, format!("Removed {name}"), json!({"id": id, "name": name}))
                    }
                    Err(error) => ApiResponse::err(command, error),
                }
            }
            "search.find" | "search.replace" => {
                let query = match find_query(&payload) {
                    Ok(query) => query,
                    Err(error) => return ApiResponse::err(command, error),
                };
                if command == "search.find" {
                    match self.project.find_all(&query) {
                        Ok(hits) => {
                            let limit = payload.get("limit").and_then(|v| v.as_u64()).unwrap_or(200) as usize;
                            let total = hits.len();
                            let rows: Vec<Value> = hits
                                .iter()
                                .take(limit)
                                .map(|hit| {
                                    json!({
                                        "kind": match hit.source { FindSource::Document(_) => "document", FindSource::Item(_) => "item" },
                                        "id": hit.source.id(),
                                        "title": hit.title,
                                        "group": hit.group.label(),
                                        "field": hit.field.label(),
                                        "paragraph": hit.paragraph,
                                        "offset": hit.offset,
                                        "start": hit.start,
                                        "end": hit.end,
                                        "excerpt": hit.excerpt,
                                    })
                                })
                                .collect();
                            ApiResponse::ok(command, format!("{total} matches"), json!({"total": total, "hits": rows}))
                        }
                        Err(error) => ApiResponse::err(command, error),
                    }
                } else {
                    let Some(replacement) = payload.get("replacement").and_then(|v| v.as_str()) else {
                        return ApiResponse::err(command, "A replacement is required (it may be empty)");
                    };
                    // Optional narrowing to one document or item.
                    let source = match str_arg(&payload, "id") {
                        Some(id) if self.project.document(&id).is_some() => Some(FindSource::Document(id)),
                        Some(id) if self.project.items.iter().any(|i| i.id == id) => Some(FindSource::Item(id)),
                        Some(id) => return ApiResponse::err(command, format!("No document or item {id}")),
                        None => None,
                    };
                    // `start` (a hit's character offset, with its `field`) narrows it to that one match.
                    let field = match str_arg(&payload, "field").as_deref() {
                        Some("Text") => Some(HitField::Body),
                        Some("Synopsis") => Some(HitField::Synopsis),
                        Some("Notes") => Some(HitField::Notes),
                        Some(other) => return ApiResponse::err(command, format!("Unknown field {other} (Text, Synopsis, Notes)")),
                        None => None,
                    };
                    let start = payload.get("start").and_then(|v| v.as_u64());
                    if source.is_none() && (field.is_some() || start.is_some()) {
                        return ApiResponse::err(
                            command,
                            "\"field\" and \"start\" narrow a replacement to one document or item; give its \"id\"",
                        );
                    }
                    let scope = match (source, field, start) {
                        (Some(source), field, Some(start)) => ReplaceScope::Hit(source, field.unwrap_or(HitField::Body), start as usize),
                        (Some(source), Some(field), None) => ReplaceScope::Field(source, field),
                        (Some(source), None, None) => ReplaceScope::Source(source),
                        (None, _, _) => ReplaceScope::All,
                    };
                    match self.project.replace_matches(&query, replacement, &scope) {
                        Ok(count) => {
                            if count > 0 {
                                self.touch();
                            }
                            ApiResponse::ok(command, format!("Replaced {count}"), json!({"replaced": count}))
                        }
                        Err(error) => ApiResponse::err(command, error),
                    }
                }
            }
            "stats" => {
                let pages = self.page_counts().total;
                let stats = self.stats_with(pages);
                ApiResponse::ok(command, "Statistics", stats)
            }
            "stats.activity" => ApiResponse::ok(command, "Writing activity", self.activity_report()),
            "report.get" => {
                let name = str_arg(&payload, "report").unwrap_or_default();
                let ids: Option<Vec<String>> = payload
                    .get("ids")
                    .and_then(Value::as_array)
                    .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect());
                let Some(table) = report::build(&self.project, &name, ids.as_deref()) else {
                    return ApiResponse::err(command, "Unknown report: use outline, corkboard or database");
                };
                let csv = report::csv(&table, payload.get("headings"));
                let base = slugify(&self.project.title);
                let filename = format!("{}-{name}.csv", if base.is_empty() { "project" } else { &base });
                let mut written = None;
                if let Some(path) = str_arg(&payload, "path") {
                    let mut path = PathBuf::from(path);
                    if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("csv")) {
                        path.as_mut_os_string().push(".csv");
                    }
                    // The byte-order mark lets Excel read accented letters.
                    if let Err(e) = std::fs::write(&path, format!("\u{feff}{csv}")) {
                        return ApiResponse::err(command, format!("Could not write the file: {e}"));
                    }
                    written = Some(path.display().to_string());
                }
                ApiResponse::ok(
                    command,
                    "Report",
                    json!({"report": name, "columns": table.columns, "rows": table.rows, "csv": csv, "filename": filename, "path": written}),
                )
            }
            "stats.analysis" => {
                // Style measures for one document (`id`) or the whole manuscript.
                let paragraphs: Vec<String> = match str_arg(&payload, "id") {
                    Some(id) => match self.project.document(&id) {
                        Some(doc) => doc.content.paragraphs.iter().map(|p| p.plain_text()).collect(),
                        None => return ApiResponse::err(command, "Document not found"),
                    },
                    None => self
                        .project
                        .manuscript_documents()
                        .iter()
                        .filter(|d| !d.medium.is_script())
                        .flat_map(|d| d.content.paragraphs.iter().map(|p| p.plain_text()))
                        .collect(),
                };
                ApiResponse::ok(command, "Writing analysis", json!(portmanteau_core::analysis::analyze(&paragraphs)))
            }
            "grammar.check" => {
                // Grammar problems in one document (`id`) or in `text`; English only.
                let language = str_arg(&payload, "language").unwrap_or_else(|| "en_US".into());
                if !portmanteau_core::grammar::GrammarChecker::supports(&language) {
                    return ApiResponse::err(command, "Grammar checking covers English only (language en_US, en_GB, en_CA ...)");
                }
                let style = payload.get("style").and_then(|v| v.as_bool()).unwrap_or(false);
                let paragraphs: Vec<String> = match (str_arg(&payload, "id"), str_arg(&payload, "text")) {
                    (Some(id), _) => match self.project.document(&id) {
                        Some(doc) => doc.content.paragraphs.iter().map(|p| p.plain_text()).collect(),
                        None => return ApiResponse::err(command, "Document not found"),
                    },
                    (None, Some(text)) => text.split('\n').map(str::to_owned).collect(),
                    (None, None) => return ApiResponse::err(command, "Give a document id or some text"),
                };
                let mut issues = Vec::new();
                {
                    static CHECKER: std::sync::OnceLock<std::sync::Mutex<Option<(String, portmanteau_core::grammar::GrammarChecker)>>> =
                        std::sync::OnceLock::new();
                    let cell = CHECKER.get_or_init(|| std::sync::Mutex::new(None));
                    let mut guard = cell.lock().unwrap_or_else(|e| e.into_inner());
                    if !matches!(&*guard, Some((code, _)) if *code == language) {
                        *guard = portmanteau_core::grammar::GrammarChecker::for_language(&language).map(|c| (language.clone(), c));
                    }
                    let Some((_, checker)) = guard.as_mut() else {
                        return ApiResponse::err(command, "No grammar rules for that language");
                    };
                    checker.set_style(style);
                    let only: Option<Vec<usize>> = payload.get("paragraphs").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|v| v.as_u64().map(|n| n as usize)).collect());
                    for (paragraph, text) in paragraphs.iter().enumerate() {
                        if only.as_ref().is_some_and(|list| !list.contains(&paragraph)) {
                            continue;
                        }
                        for issue in checker.check(text) {
                            issues.push(json!({
                                "paragraph": paragraph,
                                "start": issue.start,
                                "end": issue.end,
                                "text": issue.text,
                                "kind": issue.kind,
                                "message": issue.message,
                                "fixes": issue.fixes.iter().map(|f| f.replacement.clone()).collect::<Vec<_>>(),
                            }));
                        }
                    }
                }
                let count = issues.len();
                ApiResponse::ok(command, format!("{count} grammar issues"), json!({"count": count, "issues": issues}))
            }
            "spell.check" | "spell.suggest" | "spell.add" | "spell.ignore" | "spell.language" => self.spell_command(command, &payload),
            "stats.record" => {
                // Note work done (the app calls this as the writer types and reads).
                let hour = match str_arg(&payload, "hour") {
                    Some(h) if h.len() == 13 && h.as_bytes()[10] == b'T' => h,
                    _ => return ApiResponse::err(command, "hour must look like 2026-11-26T14"),
                };
                let number = |key: &str| payload.get(key).and_then(|v| v.as_u64()).unwrap_or(0).min(100_000) as u32;
                let delta = portmanteau_core::ActivityTotals {
                    typing_secs: number("typing_secs").min(3_600),
                    reading_secs: number("reading_secs").min(3_600),
                    added: number("added"),
                    edited: number("edited"),
                    deleted: number("deleted"),
                };
                let doc = str_arg(&payload, "doc").unwrap_or_default();
                // Reading time alone is not worth an "unsaved changes" mark.
                let worth_saving = delta.typing_secs + delta.added + delta.edited + delta.deleted > 0;
                self.project.record_activity(&hour, &doc, delta);
                if worth_saving {
                    self.touch();
                }
                ApiResponse::ok(command, "Activity recorded", json!({"today_words": self.project.today_words()}))
            }
            "script.parse" => {
                let text = str_arg(&payload, "text").unwrap_or_default();
                let medium = match parse_arg(&payload, "medium", "medium", parse_medium) {
                    Ok(medium) => medium.unwrap_or(Medium::Screenplay),
                    Err(e) => return ApiResponse::err(command, e),
                };
                let blocks = script::parse_loose(&text);
                ApiResponse::ok(
                    command,
                    "Parsed script",
                    json!({"count": blocks.len(), "fountain": script::to_fountain(&blocks, medium)}),
                )
            }
            "export.formats" => {
                let formats: Vec<Value> = ExportKind::all()
                    .iter()
                    .map(|k| {
                        json!({
                            "id": k.label(),
                            "extension": k.extension(),
                            "description": k.description(),
                        })
                    })
                    .collect();
                ApiResponse::ok(command, "Export formats", Value::Array(formats))
            }
            "export.layout" => {
                use base64::Engine;
                let kind = match export_kind_arg(&payload) {
                    Ok(kind) => kind.unwrap_or(ExportKind::Pdf),
                    Err(e) => return ApiResponse::err(command, e),
                };
                let mut settings = self.project.settings_for(kind);
                if let Err(e) = apply_settings_overrides(&mut settings, &payload) {
                    return ApiResponse::err(command, e);
                }
                // A document id shows that document under its own manuscript type, as the editor's Paged view does.
                let document = str_arg(&payload, "document");
                if let Some(id) = &document {
                    let Some(doc) = self.project.document(id) else {
                        return ApiResponse::err(command, "Document not found");
                    };
                    settings.compile_type = Some(CompileType::from_medium(doc.medium));
                    settings.scope = CompileScope::Everything;
                }
                settings.asset_root = self.path.clone();
                let layout = portmanteau_export::pdf_layout(&self.project, &settings);
                let total = layout.pages.len();
                let (first, count) = match document.as_deref().and_then(|id| layout.sections.iter().find(|s| s.doc_id.as_deref() == Some(id))) {
                    Some(section) => (section.start_page, section.page_count),
                    None => (0, total),
                };
                let from = payload.get("from").and_then(|v| v.as_u64()).map(|v| v as usize).unwrap_or(first).min(total);
                let limit = payload.get("count").and_then(|v| v.as_u64()).map(|v| v as usize).unwrap_or(count).min(80);
                let pages: Vec<Value> = layout
                    .pages
                    .iter()
                    .enumerate()
                    .skip(from)
                    .take(limit)
                    .map(|(index, page)| {
                        let items: Vec<Value> = page
                            .items
                            .iter()
                            .map(|t| {
                                json!({
                                    "x": t.x, "baseline": t.baseline, "size": t.size,
                                    "segments": t.segments.iter().map(|g| json!({
                                        "text": g.text,
                                        "family": match g.face.family { portmanteau_export::Family::Serif => "serif", portmanteau_export::Family::Sans => "sans", portmanteau_export::Family::Mono => "mono" },
                                        "bold": g.face.bold, "italic": g.face.italic,
                                        "underline": g.face.underline, "strike": g.face.strike, "highlight": g.face.highlight,
                                    })).collect::<Vec<_>>(),
                                    "source": t.source.as_ref().map(|s| json!({"doc": &*s.doc_id, "paragraph": s.paragraph, "offset": s.offset, "line": s.line, "lines": s.lines})),
                                })
                            })
                            .collect();
                        let images: Vec<Value> = page
                            .images
                            .iter()
                            .map(|i| {
                                json!({
                                    "x": i.x, "y": i.y, "width": i.width, "height": i.height,
                                    "src": format!("data:{};base64,{}", i.picture.media, base64::engine::general_purpose::STANDARD.encode(&i.picture.bytes)),
                                })
                            })
                            .collect();
                        let jumps: Vec<Value> = page.jumps.iter().map(|j| json!({"x": j.x, "y": j.y, "width": j.width, "height": j.height, "page": j.page})).collect();
                        let boxes: Vec<Value> = page.boxes.iter().map(|b| json!({"x": b.x, "y": b.y, "width": b.width, "height": b.height, "top": b.top, "right": b.right, "bottom": b.bottom, "left": b.left, "stroke": b.stroke})).collect();
                        json!({"index": index, "items": items, "images": images, "jumps": jumps, "boxes": boxes})
                    })
                    .collect();
                let sections: Vec<Value> = layout
                    .sections
                    .iter()
                    .map(|s| json!({"label": s.label, "doc_id": s.doc_id, "start_page": s.start_page, "page_count": s.page_count}))
                    .collect();
                ApiResponse::ok(
                    command,
                    "Page layout",
                    json!({"width": layout.width, "height": layout.height, "total_pages": total, "first": first, "count": count, "pages": pages, "sections": sections}),
                )
            }
            "export.ebook" => {
                let mut settings = self.project.settings_for(ExportKind::Epub);
                if let Err(e) = apply_settings_overrides(&mut settings, &payload) {
                    return ApiResponse::err(command, e);
                }
                settings.asset_root = self.path.clone();
                let book = portmanteau_export::ebook_preview(&self.project, &settings);
                let pages: Vec<Value> = book
                    .pages
                    .iter()
                    .map(|p| json!({"file": p.file, "title": p.title, "body": p.body, "in_contents": p.in_nav}))
                    .collect();
                ApiResponse::ok(command, "E-book preview", json!({"css": book.css, "cover": book.cover, "pages": pages}))
            }
            "export.preview" => {
                let kind = match export_kind_arg(&payload) {
                    Ok(kind) => kind.unwrap_or(self.project.export.kind),
                    Err(e) => return ApiResponse::err(command, e),
                };
                let mut settings = self.project.settings_for(kind);
                if let Err(e) = apply_settings_overrides(&mut settings, &payload) {
                    return ApiResponse::err(command, e);
                }
                // One plan for each manuscript type the compile writes.
                let kinds = self.project.compile_kinds(&settings);
                let plans: Vec<_> = kinds
                    .iter()
                    .map(|&kind| {
                        let mut each = settings.clone();
                        each.compile_type = Some(kind);
                        self.project.compile_plan(&each)
                    })
                    .collect();
                let included: Vec<_> = plans.iter().flat_map(|p| p.included.iter().copied()).collect();
                let counts = portmanteau_export::page_counts(&self.project);
                let sections: Vec<Value> = included
                    .iter()
                    .filter(|d| {
                        matches!(settings.scope, CompileScope::FrontMatter | CompileScope::BackMatter)
                            || !matches!(d.kind, DocKind::FrontMatter | DocKind::BackMatter)
                    })
                    .map(|d| {
                        json!({
                            "id": d.id,
                            "title": d.title,
                            "medium": d.medium,
                            "words": d.words(),
                            "pages": counts.by_doc.get(&d.id),
                        })
                    })
                    .collect();
                // Left out only if no file takes it.
                let skipped: Vec<Value> = plans[0]
                    .skipped
                    .iter()
                    .filter(|s| !included.iter().any(|d| d.id == s.doc.id))
                    .map(|s| json!({"id": s.doc.id, "title": s.doc.title, "reason": s.reason}))
                    .collect();
                let files: usize = plans
                    .iter()
                    .map(|p| {
                        if settings.each_separately && p.kind.is_script() {
                            self.project.compile_groups(p).len()
                        } else {
                            1
                        }
                    })
                    .sum();
                ApiResponse::ok(
                    command,
                    "Compile preview",
                    json!({
                        "title": self.project.title,
                        "author": self.project.author,
                        "compile_type": plans[0].kind.key(),
                        "kinds": kinds.iter().map(|k| k.key()).collect::<Vec<_>>(),
                        "sections": sections,
                        "included": sections.len(),
                        "skipped": skipped,
                        "files": files,
                        "words": included.iter().map(|d| d.words()).sum::<u32>(),
                        "pages": sections.iter().filter_map(|s| s["pages"].as_u64()).sum::<u64>(),
                    }),
                )
            }
            "export.run" => {
                let kind = match export_kind_arg(&payload) {
                    Ok(kind) => kind.unwrap_or(self.project.export.kind),
                    Err(e) => return ApiResponse::err(command, e),
                };
                let mut settings = self.project.settings_for(kind);
                settings.kind = kind;
                if let Err(e) = apply_settings_overrides(&mut settings, &payload) {
                    return ApiResponse::err(command, e);
                }
                self.project.set_settings(settings.clone());
                self.project.export = settings.clone();
                self.touch();
                // Not saved with the settings: lets a project-relative cover be found.
                settings.asset_root = self.path.clone();
                // Compiled files belong with the project: in its `exports` folder
                // unless told otherwise, and a relative folder is inside it too.
                let chosen = PathBuf::from(settings.output_path.trim());
                let candidate = match &self.path {
                    Some(project) if chosen.as_os_str().is_empty() => Some(project.join("exports")),
                    Some(project) if chosen.is_relative() => Some(project.join(chosen)),
                    _ if chosen.as_os_str().is_empty() => None,
                    _ => Some(chosen),
                };
                // In the browser there is no disk: the file is offered as a download.
                if candidate.is_none() && !cfg!(target_arch = "wasm32") {
                    return ApiResponse::err(command, "Save the project first, or give a folder to compile into");
                }
                // A folder (no extension) receives the standard filename; a full
                // path is used exactly as given.
                let target = candidate.map(|candidate| {
                    if candidate.extension().is_some() {
                        candidate
                    } else {
                        candidate.join(portmanteau_export::default_filename(&self.project, settings.kind))
                    }
                });
                self.project.checkpoint(format!("Before export · {}", settings.kind.label()), "export");
                match portmanteau_export::export(&self.project, &settings, target.as_deref()) {
                    Ok(info) => {
                        self.last_message = info.message.clone();
                        self.log.push(format!("Exported {} → {}", info.format, info.path));
                        self.last_export = Some(info.clone());
                        ApiResponse::ok(
                            command,
                            info.message.clone(),
                            serde_json::to_value(info).unwrap_or(Value::Null),
                        )
                    }
                    Err(e) => ApiResponse::err(command, e),
                }
            }
            "export.settings.get" => {
                let kind = match export_kind_arg(&payload) {
                    Ok(Some(kind)) => kind,
                    Ok(None) => return ApiResponse::err(command, "A format is required"),
                    Err(e) => return ApiResponse::err(command, e),
                };
                let settings = self.project.settings_for(kind);
                ApiResponse::ok(
                    command,
                    "Export settings",
                    serde_json::to_value(settings).unwrap_or(Value::Null),
                )
            }
            "export.settings.update" => {
                let kind = match export_kind_arg(&payload) {
                    Ok(Some(kind)) => kind,
                    Ok(None) => return ApiResponse::err(command, "A format is required"),
                    Err(e) => return ApiResponse::err(command, e),
                };
                let mut settings = self.project.settings_for(kind);
                settings.kind = kind;
                if let Err(e) = apply_settings_overrides(&mut settings, &payload) {
                    return ApiResponse::err(command, e);
                }
                self.project.set_settings(settings.clone());
                self.touch();
                ApiResponse::ok(
                    command,
                    "Export settings updated",
                    serde_json::to_value(settings).unwrap_or(Value::Null),
                )
            }
            "export.settings.reset" => {
                let kind = match export_kind_arg(&payload) {
                    Ok(Some(kind)) => kind,
                    Ok(None) => return ApiResponse::err(command, "A format is required"),
                    Err(e) => return ApiResponse::err(command, e),
                };
                // A format with no settings of its own is seeded from the project's styles.
                self.project.formats.retain(|s| s.kind != kind);
                self.project.touch();
                self.touch();
                ApiResponse::ok(
                    command,
                    "Format reset to the base style",
                    serde_json::to_value(self.project.settings_for(kind)).unwrap_or(Value::Null),
                )
            }
            "style.get" => ApiResponse::ok(
                command,
                "Project style",
                serde_json::to_value(&self.project.styles).unwrap_or(Value::Null),
            ),
            "style.css" => {
                // CSS for the editor: for a document (`id`) or a named style sheet (`sheet`).
                let sheet_id = match (str_arg(&payload, "sheet"), str_arg(&payload, "id")) {
                    (Some(sheet), _) => sheet,
                    (None, Some(id)) => match self.project.document(&id) {
                        Some(doc) => doc.style_sheet_id.clone(),
                        None => return ApiResponse::err(command, "Document not found"),
                    },
                    (None, None) => return ApiResponse::err(command, "A document id or a sheet id is required"),
                };
                match self.project.style_sheets.iter().find(|s| s.id == sheet_id) {
                    Some(sheet) => ApiResponse::ok(command, "Editor CSS", json!({"css": portmanteau_export::editor_css(sheet), "sheet": sheet})),
                    None => ApiResponse::err(command, format!("No style sheet {sheet_id}")),
                }
            }
            "style.update" => {
                // Work on a clone so a rejected numeric value cannot leave the
                // style half-updated.
                let mut styles = self.project.styles.clone();
                if let Err(e) = apply_style_overrides(&mut styles, &payload) {
                    return ApiResponse::err(command, e);
                }
                let old = std::mem::replace(&mut self.project.styles, styles);
                self.formats_follow(&old);
                self.touch();
                ApiResponse::ok(
                    command,
                    "Project style updated",
                    serde_json::to_value(&self.project.styles).unwrap_or(Value::Null),
                )
            }
            "style.sheets" => ApiResponse::ok(command, "Style sheets", json!(self.project.style_sheets)),
            "style.sheet" => {
                // The page margins of a style sheet (a script format's page).
                let Some(id) = str_arg(&payload, "sheet") else {
                    return ApiResponse::err(command, "sheet is required");
                };
                let Some(index) = self.project.style_sheets.iter().position(|sheet| sheet.id == id) else {
                    return ApiResponse::err(command, format!("No style sheet {id}"));
                };
                if let Some(value) = payload.get("margins") {
                    let current = self.project.style_sheets[index].margins;
                    match parse_margins(value, Some(current)) {
                        Ok(Some(margins)) => self.project.style_sheets[index].margins = margins,
                        Ok(None) => return ApiResponse::err(command, "margins must be an object like {\"top\":72}"),
                        Err(e) => return ApiResponse::err(command, e),
                    }
                }
                self.touch();
                ApiResponse::ok(command, "Style sheet updated", json!(self.project.style_sheets[index]))
            }
            "style.add" => {
                let (Some(sheet_id), Some(name)) = (str_arg(&payload, "sheet"), str_arg(&payload, "name")) else {
                    return ApiResponse::err(command, "sheet and name are required");
                };
                let name = name.trim().to_string();
                if name.is_empty() {
                    return ApiResponse::err(command, "A style needs a name");
                }
                let taken = self.project.styles.custom.iter().any(|c| c.name == name)
                    || self.project.styles.element(&name).is_some()
                    || self.project.style_sheets.iter().flat_map(|s| s.styles.iter()).any(|s| s.name == name);
                if taken {
                    return ApiResponse::err(command, format!("There is already a style called {name}"));
                }
                let Some(sheet) = self.project.style_sheets.iter_mut().find(|sheet| sheet.id == sheet_id) else {
                    return ApiResponse::err(command, format!("No style sheet {sheet_id}"));
                };
                let slug: String = name.to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).collect();
                let mut id = slug.clone();
                let mut n = 2;
                while sheet.styles.iter().any(|style| style.id == id) {
                    id = format!("{slug}-{n}");
                    n += 1;
                }
                sheet.styles.push(ParagraphStyle { id: id.clone(), name: name.clone(), format: ElementStyle::default(), semantic_kind: None, next_style: None });
                self.project.styles.custom.push(CustomStyle { name, style: ElementStyle::default() });
                self.touch();
                ApiResponse::ok(command, "Style added", json!({"id": id}))
            }
            "style.edit" => {
                let (Some(sheet_id), Some(id)) = (str_arg(&payload, "sheet"), str_arg(&payload, "id")) else {
                    return ApiResponse::err(command, "sheet and id are required");
                };
                let Some(sheet) = self.project.style_sheets.iter().find(|sheet| sheet.id == sheet_id) else {
                    return ApiResponse::err(command, format!("No style sheet {sheet_id}"));
                };
                let Some(current) = sheet.style(&id).cloned() else {
                    return ApiResponse::err(command, format!("No style {id} in {sheet_id}"));
                };
                let mut edited = current.clone();
                if let Some(fields) = payload.get("format") {
                    if let Err(e) = apply_element_fields(&mut edited.format, fields) {
                        return ApiResponse::err(command, e);
                    }
                }
                if let Some(next) = payload.get("next_style") {
                    match next.as_str() {
                        Some(next) if sheet.style(next).is_some() => edited.next_style = Some(next.to_string()),
                        Some(next) => return ApiResponse::err(command, format!("No style {next} to follow with")),
                        None => edited.next_style = None,
                    }
                }
                let custom = is_custom_style(&current);
                let mut rename: Option<String> = None;
                if let Some(name) = str_arg(&payload, "name") {
                    let name = name.trim().to_string();
                    if name != current.name {
                        if !custom {
                            return ApiResponse::err(command, "Only styles you added can be renamed");
                        }
                        let taken = name.is_empty()
                            || self.project.styles.custom.iter().any(|c| c.name == name)
                            || self.project.styles.element(&name).is_some()
                            || self.project.style_sheets.iter().flat_map(|s| s.styles.iter()).any(|s| s.name == name);
                        if taken {
                            return ApiResponse::err(command, format!("{name:?} is empty or already a style"));
                        }
                        edited.name = name.clone();
                        rename = Some(name);
                    }
                }
                if let Some(name) = &rename {
                    for custom in &mut self.project.styles.custom {
                        if custom.name == current.name {
                            custom.name = name.clone();
                        }
                    }
                    for style in self.project.style_sheets.iter_mut().flat_map(|s| s.styles.iter_mut()) {
                        if style.name == current.name && style.semantic_kind.is_none() {
                            style.name = name.clone();
                        }
                    }
                }
                if let Some(style) = self
                    .project
                    .style_sheets
                    .iter_mut()
                    .find(|sheet| sheet.id == sheet_id)
                    .and_then(|sheet| sheet.styles.iter_mut().find(|style| style.id == id))
                {
                    *style = edited;
                }
                // The exports read the element styles: carry the sheet's look across,
                // into formats that have their own copy too.
                let old = self.project.styles.clone();
                self.project.sync_element_styles_from_sheets();
                self.formats_follow(&old);
                self.touch();
                ApiResponse::ok(command, "Style updated", json!(self.project.style_sheets.iter().find(|s| s.id == sheet_id)))
            }
            "style.remove" => {
                let (Some(sheet_id), Some(id)) = (str_arg(&payload, "sheet"), str_arg(&payload, "id")) else {
                    return ApiResponse::err(command, "sheet and id are required");
                };
                let Some(style) = self
                    .project
                    .style_sheets
                    .iter()
                    .find(|sheet| sheet.id == sheet_id)
                    .and_then(|sheet| sheet.style(&id))
                    .cloned()
                else {
                    return ApiResponse::err(command, format!("No style {id} in {sheet_id}"));
                };
                if !is_custom_style(&style) {
                    return ApiResponse::err(command, "Only styles you added can be removed");
                }
                self.project.styles.custom.retain(|custom| custom.name != style.name);
                for sheet in &mut self.project.style_sheets {
                    sheet.styles.retain(|s| s.name != style.name || s.semantic_kind.is_some());
                    for s in &mut sheet.styles {
                        if s.next_style.as_deref() == Some(style.id.as_str()) {
                            s.next_style = None;
                        }
                    }
                }
                // Paragraphs that used it fall back to the sheet's default style.
                self.project.repair_paragraph_styles();
                self.touch();
                ApiResponse::ok(command, "Style removed", json!({"id": id}))
            }
            "commands" => ApiResponse::ok(command, "Command catalogue", json!(command_catalogue())),
            _ => ApiResponse::err(command, format!("Unknown command: {command}")),
        }
    }

    /// Where a research note's attachments live, once the project has a folder.
    /// Only the *intended* location: nothing has been checked or created.
    pub fn research_assets_dir(&self, id: &str) -> Option<PathBuf> {
        let root = self.path.as_ref()?;
        Some(root.join("assets").join("research").join(storage::safe_component(id)))
    }

    /// The note's attachment folder, with the guarantee that it is exactly
    /// `<project>/assets/research/<id>` as a real directory. A project from
    /// elsewhere could make `assets`, `research` or the note's folder a symlink
    /// pointing anywhere (even somewhere else inside the project), so every
    /// step is checked and a link in any of those places is refused. `create`
    /// makes the folder first, never through a link.
    fn checked_research_dir(&self, id: &str, create: bool) -> Result<PathBuf, String> {
        self.checked_project_dir(&["assets", "research", &storage::safe_component(id)], create)
    }

    /// Copy a picture into the project's `assets/images` as `<stem>.<ext>` and
    /// return its project-relative path. Never writes through a link and never
    /// copies a file onto itself; the copy goes through a fresh exclusive temp
    /// file and is renamed into place.
    pub fn store_project_image(&self, source: &Path, stem: &str) -> Result<String, String> {
        let ext = source
            .extension()
            .map(|e| e.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();
        let dir = self.checked_project_dir(&["assets", "images"], true)?;
        let name = format!("{}.{ext}", storage::safe_component(stem));
        let dest = dir.join(&name);
        if let Ok(meta) = std::fs::symlink_metadata(&dest) {
            if !meta.file_type().is_file() {
                return Err("The existing picture is not an ordinary file, so it was left alone".into());
            }
        }
        let same = dest.canonicalize().ok().zip(source.canonicalize().ok()).is_some_and(|(a, b)| a == b);
        if !same {
            use std::io::Write;
            let unique = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let temp = dir.join(format!(".{name}.{}.{unique}.tmp", std::process::id()));
            let result = (|| -> std::io::Result<()> {
                let mut input = std::fs::File::open(source)?;
                let mut output = std::fs::OpenOptions::new().write(true).create_new(true).open(&temp)?;
                std::io::copy(&mut input, &mut output)?;
                output.flush()?;
                drop(output);
                std::fs::rename(&temp, &dest)
            })();
            if let Err(e) = result {
                let _ = std::fs::remove_file(&temp);
                return Err(format!("Could not copy the picture: {e}"));
            }
        }
        Ok(format!("assets/images/{name}"))
    }

    /// A folder inside the project (`parts` below the project folder) that is a
    /// real directory all the way down: a symlink at any step, or a path that
    /// resolves anywhere else, is refused. Optionally creates the missing steps.
    fn checked_project_dir(&self, parts: &[&str], create: bool) -> Result<PathBuf, String> {
        let root = self.path.as_ref().ok_or("Save the project first: files are copied into the project folder")?;
        let real_root = root.canonicalize().map_err(|e| format!("Could not read the project folder: {e}"))?;
        let refuse = || "A folder inside the project is not where it should be (a link points elsewhere), so it was not used".to_string();
        let mut step = root.clone();
        let mut expected = real_root.clone();
        for part in parts {
            step = step.join(part);
            expected = expected.join(part);
            match std::fs::symlink_metadata(&step) {
                Ok(meta) if meta.file_type().is_symlink() || !meta.is_dir() => return Err(refuse()),
                Ok(_) => {}
                Err(_) if create => {
                    std::fs::create_dir(&step).map_err(|e| format!("Could not prepare the folder: {e}"))?;
                }
                Err(_) => return Err("The folder does not exist".into()),
            }
        }
        let real = step.canonicalize().map_err(|_| refuse())?;
        if real != expected {
            return Err(refuse());
        }
        Ok(real)
    }

    /// The real path of one attached file, for opening or previewing, or `None`
    /// when the name is unsafe, the file is missing, or it is not an ordinary
    /// file inside the note's folder (a symlink out of the project, say).
    pub fn research_file_path(&self, id: &str, name: &str) -> Option<PathBuf> {
        if !is_safe_attachment_name(name) {
            return None;
        }
        let dir = self.checked_research_dir(id, false).ok()?;
        let candidate = dir.join(name);
        let meta = std::fs::symlink_metadata(&candidate).ok()?;
        if !meta.file_type().is_file() {
            return None;
        }
        let real = candidate.canonicalize().ok()?;
        real.starts_with(&dir).then_some(real)
    }

    /// Copy `source` into the note's assets and record its name. Names are kept
    /// as they are; a second file with the same name replaces the first.
    fn attach_to_research(&mut self, id: &str, source: &Path) -> Result<String, String> {
        if self.path.is_none() {
            return Err("Save the project first: attachments are copied into the project folder".into());
        }
        if !source.is_file() {
            return Err(format!("{} is not a file", source.display()));
        }
        let name = source
            .file_name()
            .and_then(|n| n.to_str())
            .filter(|n| is_safe_attachment_name(n))
            .ok_or("That file name is not allowed")?
            .to_string();
        if self.project.document(id).is_none_or(|d| !self.project.in_research(d)) {
            return Err("That is not a research note".into());
        }
        let dir = self.checked_research_dir(id, true)?;
        let dest = dir.join(&name);
        // Never write through a link that was put where the copy goes.
        if std::fs::symlink_metadata(&dest).is_ok_and(|m| !m.file_type().is_file()) {
            return Err("A link of that name is already in the note's folder, so the file was not copied".into());
        }
        if source.canonicalize().ok().as_deref() != Some(dest.as_path()) {
            std::fs::copy(source, &dest).map_err(|e| format!("Could not attach the file: {e}"))?;
        }
        let doc = self.project.document_mut(id).ok_or("Research note not found")?;
        let meta = doc.research_meta();
        if !meta.attachments.contains(&name) {
            meta.attachments.push(name.clone());
        }
        doc.touch();
        Ok(name)
    }

    fn detach_from_research(&mut self, id: &str, name: &str) -> Result<(), String> {
        if !is_safe_attachment_name(name) {
            return Err("That attachment name is not allowed".into());
        }
        let Some(doc) = self.project.document_mut(id) else {
            return Err("Research note not found".into());
        };
        let meta = doc.research_meta();
        if !meta.attachments.iter().any(|a| a == name) {
            return Err(format!("{name} is not attached to this note"));
        }
        meta.attachments.retain(|a| a != name);
        doc.touch();
        let held = format!("assets/research/{}/{name}", storage::safe_component(id));
        if self.memory_assets.iter().any(|(p, _)| *p == held) {
            self.memory_assets.retain(|(p, _)| *p != held);
            self.sync_memory_assets();
        }
        // Remove the stored file only when it is where it should be.
        if let Some(file) = self.research_file_path(id, name) {
            let _ = std::fs::remove_file(file);
        }
        Ok(())
    }

    /// Delete a research note and its stored files. Only the note's own
    /// folder is ever removed; a link standing in its place is removed as a
    /// link and nothing behind it is touched.
    fn delete_research(&mut self, id: &str) -> Result<(), String> {
        if self.project.document(id).is_none_or(|d| !self.project.in_research(d)) {
            return Err("That is not a research note".into());
        }
        let notes: Vec<String> = self.subtree_ids(id);
        self.project.delete_document(id);
        for note in &notes {
            self.remove_research_files(note);
        }
        Ok(())
    }

    /// `id` and every document below it.
    /// Keep the pictures an import carried (Word files) that the new documents
    /// use: in `assets/images` of a saved project, or in memory until the first save.
    fn store_imported_images(&mut self, imported: &portmanteau_import::Imported, created: &[Value]) -> Result<(), String> {
        if imported.images.is_empty() {
            return Ok(());
        }
        let used: std::collections::HashSet<String> = created
            .iter()
            .filter_map(|c| c.get("id").and_then(|v| v.as_str()))
            .filter_map(|id| self.project.document(id))
            .flat_map(|doc| doc.content.paragraphs.iter())
            .flat_map(|p| p.content.iter())
            .filter_map(|item| match item {
                InlineContent::Image(image) => Some(image.asset_id.clone()),
                _ => None,
            })
            .collect();
        for image in imported.images.iter().filter(|i| used.contains(&format!("images/{}", i.name))) {
            // Names come from the importer (`imp-<hex>.png`), never from the file.
            if !image.name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.') {
                continue;
            }
            let relative = format!("assets/images/{}", image.name);
            match &self.path {
                Some(root) => {
                    let file = root.join(&relative);
                    if let Some(dir) = file.parent() {
                        std::fs::create_dir_all(dir).map_err(|e| format!("Could not create the image folder: {e}"))?;
                    }
                    std::fs::write(&file, &image.bytes).map_err(|e| format!("Could not store a picture: {e}"))?;
                }
                None => {
                    if !self.memory_assets.iter().any(|(path, _)| *path == relative) {
                        self.memory_assets.push((relative, image.bytes.clone()));
                    }
                }
            }
        }
        self.sync_memory_assets();
        Ok(())
    }

    fn subtree_ids(&self, id: &str) -> Vec<String> {
        let mut ids = vec![id.to_string()];
        let mut i = 0;
        while i < ids.len() {
            let current = ids[i].clone();
            ids.extend(
                self.project
                    .documents
                    .iter()
                    .filter(|d| d.parent.as_deref() == Some(current.as_str()))
                    .map(|d| d.id.clone()),
            );
            i += 1;
        }
        ids
    }

    /// Remove a research note's stored files. Only the note's own folder is
    /// ever removed; a link standing in its place is removed as a link and
    /// nothing behind it is touched.
    fn remove_research_files(&mut self, id: &str) {
        let held = format!("assets/research/{}/", storage::safe_component(id));
        if self.memory_assets.iter().any(|(p, _)| p.starts_with(&held)) {
            self.memory_assets.retain(|(p, _)| !p.starts_with(&held));
            self.sync_memory_assets();
        }
        let intended = self.research_assets_dir(id);
        match (self.checked_research_dir(id, false).ok(), intended) {
            (Some(dir), _) => {
                let _ = std::fs::remove_dir_all(dir);
            }
            (None, Some(path)) => {
                if std::fs::symlink_metadata(&path).is_ok_and(|m| m.file_type().is_symlink()) {
                    let _ = std::fs::remove_file(path);
                }
            }
            (None, None) => {}
        }
    }

    /// An error unless `parent` is `None` or names an existing document.
    fn check_parent(&self, parent: Option<&str>) -> Result<(), String> {
        match parent {
            Some(id) if self.project.document(id).is_none() => {
                Err(format!("No document {id} to put it in"))
            }
            _ => Ok(()),
        }
    }

    /// The title each imported document will get: its own heading, else the
    /// work's title (or the file's name), numbered when the file splits.
    fn import_titles(&self, prepared: &PreparedImport, payload: &Value) -> Vec<String> {
        let imported = &prepared.imported;
        let base = str_arg(payload, "title")
            .or_else(|| imported.title.clone())
            .or_else(|| {
                prepared
                    .path
                    .as_deref()
                    .and_then(|path| Path::new(path).file_stem())
                    .and_then(|stem| stem.to_str())
                    .map(|stem| stem.to_owned())
            })
            .unwrap_or_else(|| {
                if imported.medium.is_script() {
                    "Imported screenplay".into()
                } else {
                    "Imported manuscript".into()
                }
            });
        let many = imported.documents.len() > 1;
        imported
            .documents
            .iter()
            .enumerate()
            .map(|(index, part)| {
                if !part.title.is_empty() {
                    part.title.clone()
                } else if many {
                    format!("{base} · {}", index + 1)
                } else {
                    base.clone()
                }
            })
            .collect()
    }

    /// Set exactly the details the review chose (title, author, contact,
    /// draft_date), replacing what the project had. Returns what changed.
    fn set_import_details(&mut self, details: &serde_json::Map<String, Value>) -> Vec<&'static str> {
        let project = &mut self.project;
        let mut applied = Vec::new();
        let mut set = |name: &'static str, field: &mut String, key: &str| {
            if let Some(value) = details.get(key).and_then(|v| v.as_str()).map(str::trim) {
                if !value.is_empty() && field.as_str() != value {
                    *field = value.to_string();
                    applied.push(name);
                }
            }
        };
        set("title", &mut project.title, "title");
        set("author", &mut project.author, "author");
        set("contact", &mut project.contact, "contact");
        set("draft date", &mut project.draft_date, "draft_date");
        if !applied.is_empty() {
            project.touch();
        }
        applied
    }

    /// Carry the file's title page into the project's own details. By default
    /// only details the project has not set yet are filled (a blank field, the
    /// placeholder title "Untitled" or author "Your name"), so importing a
    /// chapter into a finished project never renames it; `replace` takes the
    /// file's word for everything it states. Returns the names of what changed.
    fn apply_import_details(&mut self, imported: &portmanteau_import::Imported, replace: bool) -> Vec<&'static str> {
        let project = &mut self.project;
        let mut applied = Vec::new();
        let mut take = |name: &'static str, field: &mut String, value: &Option<String>, placeholder: &str| {
            let Some(value) = value.as_deref().map(str::trim).filter(|v| !v.is_empty()) else {
                return;
            };
            let unset = field.trim().is_empty() || field.trim() == placeholder;
            if (replace || unset) && field.as_str() != value {
                *field = value.to_string();
                applied.push(name);
            }
        };
        take("title", &mut project.title, &imported.title, "Untitled");
        take("author", &mut project.author, &imported.author, "Your name");
        take("contact", &mut project.contact, &imported.contact, "");
        take("draft date", &mut project.draft_date, &imported.draft_date, "");
        if !applied.is_empty() {
            project.touch();
        }
        applied
    }

    /// How much room the snapshots and checkpoints take.
    fn history_info(&self) -> Value {
        let snapshots = self.project.documents.iter().flat_map(|d| &d.snapshots);
        let snapshot_bytes: usize = snapshots.clone().map(|s| serde_json::to_string(&s.content).map_or(0, |t| t.len())).sum();
        let checkpoint_bytes: usize = self.project.checkpoints.iter().map(|c| c.payload.len()).sum::<usize>()
            + self.project.history.values().map(String::len).sum::<usize>();
        let total = snapshot_bytes + checkpoint_bytes;
        let limit = self.versions.limit_mb as usize * 1_000_000;
        json!({
            "snapshots": snapshots.count(),
            "snapshot_bytes": snapshot_bytes,
            "checkpoints": self.project.checkpoints.len(),
            "checkpoint_bytes": checkpoint_bytes,
            "limit_mb": self.versions.limit_mb,
            "over": limit > 0 && total > limit,
        })
    }

    pub fn project_summary(&self) -> Value {
        json!({
            "id": self.project.id,
            "title": self.project.title,
            "subtitle": self.project.subtitle,
            "author": self.project.author,
            "genre": self.project.genre,
            "logline": self.project.logline,
            "contact": self.project.contact,
            "draft_label": self.project.draft_label,
            "draft_date": self.project.draft_date,
            "cover_image": self.project.cover_image,
            "labels": self.project.labels,
            "kind": self.project.kind,
            "words": self.project.words(),
            "documents": self.project.documents.len(),
            "items": self.project.items.len(),
            "research": self.project.research_docs().len(),
            "checkpoints": self.project.checkpoints.len(),
            "today_words": self.project.today_words(),
            "goals": self.project.goals,
            "review": self.project.review,
            // Who copies have gone to, so the same person can be picked again.
            "readers": self.project.reviews.iter().map(|r| r.reader.as_str()).collect::<std::collections::BTreeSet<_>>(),
            "dirty": self.dirty,
            "path": self.path.as_ref().map(|p| p.display().to_string()),
        })
    }

    /// Everything the detailed statistics screen shows, as data.
    pub fn activity_report(&self) -> Value {
        use portmanteau_core::activity;
        let log = &self.project.activity;
        let now = chrono::Local::now().date_naive();
        let today = portmanteau_core::today();
        let progress = portmanteau_core::progress::progress(log, &self.project.goals, &today);
        let days = activity::per_day(log);
        let last_days: Vec<Value> = (0..30)
            .rev()
            .map(|back| {
                let key = (now - chrono::Duration::days(back)).format("%Y-%m-%d").to_string();
                let t = days.get(&key).copied().unwrap_or_default();
                json!({"date": key, "totals": t})
            })
            .collect();
        let weeks = activity::per_week(log);
        let last_weeks: Vec<Value> = weeks.iter().rev().take(12).rev().map(|(w, t)| json!({"week": w, "totals": t})).collect();
        let by_doc = activity::per_document(log);
        let documents: Vec<Value> = by_doc
            .iter()
            .map(|(id, t)| {
                let doc = self.project.document(id);
                json!({
                    "id": id,
                    "title": doc.map(|d| d.title.clone()).unwrap_or_else(|| "(deleted or unattached)".into()),
                    "words": doc.map(|d| d.words()).unwrap_or(0),
                    "totals": t,
                })
            })
            .collect();
        let month_start = (now - chrono::Duration::days(29)).format("%Y-%m-%d").to_string();
        json!({
            "today": today,
            "goals": self.project.goals,
            "progress": progress,
            "totals": {
                "today": progress.today,
                "week": progress.week,
                "last_30_days": activity::total(log, |r| r.hour.get(..10).unwrap_or("") >= month_start.as_str()),
                "all_time": activity::total(log, |_| true),
            },
            "days": last_days,
            "weeks": last_weeks,
            "hours_of_day": activity::per_hour_of_day(log),
            "documents": documents,
            "badges": portmanteau_core::progress::badges(log, &self.project.goals, &today),
            "encouragement": portmanteau_core::progress::encouragement(&progress, &self.project.goals),
        })
    }

    pub fn stats(&self) -> Value {
        self.stats_with(portmanteau_export::page_counts(&self.project).total)
    }

    fn stats_with(&self, pages: usize) -> Value {
        let docs = self.project.manuscript_documents();
        let script_words: u32 = docs
            .iter()
            .filter(|d| d.medium.is_script())
            .map(|d| d.words())
            .sum();
        let prose_words: u32 = docs
            .iter()
            .filter(|d| !d.medium.is_script())
            .map(|d| d.words())
            .sum();
        json!({
            "words": self.project.words(),
            "prose_words": prose_words,
            "script_words": script_words,
            "pages": pages,
            "documents": self.project.documents.len(),
            "scenes": self.project.documents.iter().filter(|d| d.kind == DocKind::Scene).count(),
            "chapters": self.project.documents.iter().filter(|d| d.kind == DocKind::Chapter).count(),
            "items": self.project.items.len(),
            "characters": self.count_items(ItemKind::Character),
            "places": self.count_items(ItemKind::Place),
            "events": self.count_items(ItemKind::Event),
            "props": self.count_items(ItemKind::Prop),
            "custom": self.count_items(ItemKind::Custom),
            "research": self.project.research_docs().len(),
            "locations": self.project.locations().len(),
            "today": self.project.today_words(),
            "target": self.project.goals.daily_words,
            "goals": self.project.goals,
        })
    }

    fn count_items(&self, kind: ItemKind) -> usize {
        self.project.items.iter().filter(|i| i.kind == kind).count()
    }
}

pub fn default_save_path(project: &Project) -> PathBuf {
    let home = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .unwrap_or_else(|_| ".".into());
    PathBuf::from(home)
        .join("Portmanteau")
        .join(format!("{}.portmanteau", slugify_or(&project.title, "untitled")))
}

/// A search query from a command payload.
fn find_query(payload: &Value) -> Result<FindQuery, String> {
    let text = str_arg(payload, "query").unwrap_or_default();
    let flag = |key: &str| payload.get(key).and_then(|v| v.as_bool()).unwrap_or(false);
    let mut query = FindQuery::new(text);
    query.options = FindOptions { case_sensitive: flag("case_sensitive"), whole_word: flag("whole_word"), regex: flag("regex") };
    if let Some(fields) = payload.get("fields").and_then(|v| v.as_array()) {
        for name in fields.iter().filter_map(|v| v.as_str()) {
            query.fields.push(match name {
                "Text" => HitField::Body,
                "Synopsis" => HitField::Synopsis,
                "Notes" => HitField::Notes,
                other => return Err(format!("Unknown field {other} (Text, Synopsis, Notes)")),
            });
        }
    }
    if let Some(groups) = payload.get("groups").and_then(|v| v.as_array()) {
        for name in groups.iter().filter_map(|v| v.as_str()) {
            let group = SearchGroup::all()
                .into_iter()
                .find(|g| g.label().eq_ignore_ascii_case(name) || format!("{g:?}").eq_ignore_ascii_case(name))
                .ok_or_else(|| format!("Unknown group {name} (Manuscript, Matter, Research, Database)"))?;
            query.groups.push(group);
        }
    }
    Ok(query)
}

/// A style the writer added: not tied to a screenplay element and not one of the prose built-ins.
fn is_custom_style(style: &ParagraphStyle) -> bool {
    style.semantic_kind.is_none() && !matches!(style.id.as_str(), "body" | "chapter-heading" | "image" | "image-caption")
}

/// `paragraphs` (style, text) as a document.
fn first_page_content(page: &Value) -> Option<RichDocument> {
    let paragraphs: Vec<RichParagraph> = page
        .get("paragraphs")?
        .as_array()?
        .iter()
        .map(|p| {
            let mut paragraph = RichParagraph::empty(str_arg(p, "style").unwrap_or_else(|| "body".into()));
            if let Some(text) = str_arg(p, "text").filter(|t| !t.is_empty()) {
                paragraph.content.push(InlineContent::Text(TextRun::plain(text)));
            }
            paragraph
        })
        .collect();
    (!paragraphs.is_empty()).then_some(RichDocument { paragraphs })
}

fn str_arg(value: &Value, key: &str) -> Option<String> {
    value.get(key).and_then(|v| v.as_str()).map(|s| s.to_string())
}

/// Parse a numeric setting that must be a finite number in `min..=max`.
/// This runs at the command boundary so an overflowing value such as `1e39`
/// is rejected instead of becoming f32 infinity (which serde_json writes as
/// `null` and makes the project unopenable).
fn parse_finite_f32(value: &Value, key: &str, min: f32, max: f32) -> Result<f32, String> {
    let raw = value
        .as_f64()
        .ok_or_else(|| format!("{key} must be a number"))?;
    let parsed = raw as f32;
    if !parsed.is_finite() || parsed < min || parsed > max {
        return Err(format!(
            "{key} must be a finite number between {min} and {max}"
        ));
    }
    Ok(parsed)
}

/// Merge a `{"<element>":{...}}` JSON object into an element-style set.
/// Unknown element names and unknown subfields are ignored, so a newer client
/// can send extra fields safely. Numeric values go through `parse_finite_f32`.
fn apply_style_overrides(styles: &mut ElementStyles, payload: &Value) -> Result<(), String> {
    let Some(object) = payload.as_object() else {
        return Ok(());
    };
    for (name, fields) in object {
        let Some(element) = styles.element_mut(name) else {
            continue;
        };
        apply_element_fields(element, fields)?;
    }
    Ok(())
}

/// Apply the look fields a caller supplied (font, flags, alignment, sizes) to one style.
fn apply_element_fields(element: &mut ElementStyle, fields: &Value) -> Result<(), String> {
    {
        if let Some(v) = fields.get("font").and_then(|v| v.as_str()) {
            element.font = v.into();
        }
        if let Some(v) = fields.get("uppercase").and_then(|v| v.as_bool()) {
            element.uppercase = v;
        }
        for (name, slot) in [
            ("italic", &mut element.italic),
            ("bold", &mut element.bold),
            ("underline", &mut element.underline),
            ("strikethrough", &mut element.strikethrough),
            ("border_top", &mut element.border_top),
            ("border_right", &mut element.border_right),
            ("border_bottom", &mut element.border_bottom),
            ("border_left", &mut element.border_left),
            ("drop_cap", &mut element.drop_cap),
        ] {
            if let Some(v) = fields.get(name).and_then(|v| v.as_bool()) {
                *slot = v;
            }
        }
        if let Some(v) = fields.get("align").and_then(|v| v.as_str()) {
            element.align = Alignment::all()
                .into_iter()
                .find(|a| format!("{a:?}").eq_ignore_ascii_case(v) || a.label().eq_ignore_ascii_case(v))
                .ok_or_else(|| {
                    format!("align must be Left, Center, Right or Justify (got {v:?})")
                })?;
        }
        for (field, value, min, max) in [
            ("size", fields.get("size"), 4.0, 72.0),
            ("leading", fields.get("leading"), 0.5, 3.0),
            ("indent", fields.get("indent"), 0.0, 800.0),
            ("first_line_indent", fields.get("first_line_indent"), 0.0, 800.0),
            ("right_indent", fields.get("right_indent"), 0.0, 800.0),
            ("before", fields.get("before"), 0.0, 800.0),
            ("after", fields.get("after"), 0.0, 800.0),
            ("border_width", fields.get("border_width"), 0.25, 12.0),
            ("border_padding", fields.get("border_padding"), 0.0, 31.0),
        ] {
            let Some(value) = value else { continue };
            let parsed = parse_finite_f32(value, field, min, max)?;
            match field {
                "size" => element.size = parsed,
                "leading" => element.leading = parsed,
                "indent" => element.indent = parsed,
                "first_line_indent" => element.first_line_indent = parsed,
                "right_indent" => element.right_indent = parsed,
                "before" => element.before = parsed,
                "after" => element.after = parsed,
                "border_width" => element.border_width = parsed,
                "border_padding" => element.border_padding = parsed,
                _ => {}
            }
        }
    }
    Ok(())
}

/// Merge the settings fields a caller may supply on top of a resolved set.
/// Unknown keys are ignored, so a newer client can send extra fields safely.
/// `null` or `"auto"` returns to automatic margins; an object sets any of
/// `top`, `bottom`, `left`, `right` (points), starting from the current values.
fn parse_margins(
    value: &Value,
    current: Option<PageMargins>,
) -> Result<Option<PageMargins>, String> {
    if value.is_null() || value.as_str().is_some_and(|s| s.trim().eq_ignore_ascii_case("auto")) {
        return Ok(None);
    }
    let Some(map) = value.as_object() else {
        return Err("margins must be an object like {\"top\":72,\"left\":90} or \"auto\"".into());
    };
    let mut margins = current.unwrap_or_default();
    for (key, slot) in [
        ("top", &mut margins.top),
        ("bottom", &mut margins.bottom),
        ("left", &mut margins.left),
        ("right", &mut margins.right),
    ] {
        if let Some(v) = map.get(key) {
            *slot = parse_finite_f32(v, key, 0.0, 300.0)?;
        }
    }
    Ok(Some(margins))
}

fn apply_settings_overrides(settings: &mut ExportSettings, payload: &Value) -> Result<(), String> {
    if let Some(v) = payload.get("path").and_then(|v| v.as_str()) {
        settings.output_path = v.into();
    }
    if let Some(v) = payload.get("output_path").and_then(|v| v.as_str()) {
        settings.output_path = v.into();
    }
    if let Some(p) = parse_arg(payload, "paper", "paper size", parse_paper)? {
        settings.paper = p;
    }
    // A width and height in millimetres make the paper a custom size.
    if payload.get("paper_width_mm").is_some() || payload.get("paper_height_mm").is_some() {
        let (w, h) = settings.paper_mm();
        let w = match payload.get("paper_width_mm") {
            Some(v) => parse_finite_f32(v, "paper_width_mm", 50.0, 600.0)?,
            None => w,
        };
        let h = match payload.get("paper_height_mm") {
            Some(v) => parse_finite_f32(v, "paper_height_mm", 50.0, 600.0)?,
            None => h,
        };
        settings.custom_paper_mm = (w, h);
        settings.paper = PaperSize::Custom;
    }
    if let Some(v) = payload.get("font").and_then(|v| v.as_str()) {
        settings.font = v.into();
    }
    if let Some(v) = payload.get("font_size") {
        settings.font_size = parse_finite_f32(v, "font_size", 4.0, 72.0)?;
    }
    if let Some(v) = payload.get("line_spacing") {
        settings.line_spacing = parse_finite_f32(v, "line_spacing", 0.5, 3.0)?;
    }
    if let Some(v) = payload.get("cover_image").and_then(|v| v.as_str()) {
        settings.cover_image = v.into();
    }
    if let Some(v) = payload.get("toc_after") {
        // A front-matter document's id, or null / "" for straight after the title page.
        settings.toc_after = v.as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
    }
    if let Some(v) = payload.get("toc_title").and_then(|v| v.as_str()) {
        settings.toc_title = v.trim().chars().take(80).collect();
    }
    if let Some(v) = payload.get("include_cover").and_then(|v| v.as_bool()) {
        settings.include_cover = v;
    }
    if let Some(v) = payload.get("notes_at").and_then(|v| v.as_str()) {
        match NotesAt::from_key(v) {
            Some(at) => settings.notes_at = at,
            None => return Err("notes_at must be end or foot".into()),
        }
    }
    if let Some(v) = payload.get("toc_entries").and_then(|v| v.as_str()) {
        match TocEntries::from_key(v) {
            Some(entries) => settings.toc_entries = entries,
            None => return Err("toc_entries must be headings, titles or numbered".into()),
        }
    }
    for (key, field) in [
        ("include_title_page", &mut settings.include_title_page),
        ("include_toc", &mut settings.include_toc),
        ("include_chapter_numbers", &mut settings.include_chapter_numbers),
        ("include_scene_numbers", &mut settings.include_scene_numbers),
        ("include_synopsis", &mut settings.include_synopsis),
        ("include_notes", &mut settings.include_notes),
        ("include_comments", &mut settings.include_comments),
        ("include_hyperlinks", &mut settings.include_hyperlinks),
        ("mirror_margins", &mut settings.mirror_margins),
        ("chapters_start_right", &mut settings.chapters_start_right),
        ("toc_page_numbers", &mut settings.toc_page_numbers),
        ("toc_leaders", &mut settings.toc_leaders),
    ] {
        if let Some(v) = payload.get(key).and_then(|v| v.as_bool()) {
            *field = v;
        }
    }
    if let Some(v) = payload.get("compile_type") {
        settings.compile_type = match v.as_str().map(str::trim) {
            None | Some("") | Some("auto") => None,
            Some(raw) => Some(
                CompileType::from_key(raw)
                    .ok_or_else(|| format!("Unknown compile_type: {raw} (prose, screenplay, tv, stage or auto)"))?,
            ),
        };
    }
    if let Some(v) = payload.get("scope") {
        settings.scope = match v.as_str() {
            Some(key) => CompileScope::from_key(key),
            None => CompileScope::Everything,
        };
    }
    if let Some(v) = payload.get("each_separately").and_then(|v| v.as_bool()) {
        settings.each_separately = v;
    }
    if let Some(v) = payload.get("margins") {
        settings.margins = parse_margins(v, settings.margins)?;
    }
    merge_header_footer(&mut settings.header_footer, payload)?;
    if let Some(v) = payload.get("styles") {
        apply_style_overrides(&mut settings.styles, v)?;
    }
    Ok(())
}

/// Merge a nested `{"header_footer":{...}}` object. Unknown subfields are
/// ignored; invalid values are rejected before the caller commits the clone.
///
/// Shape: switches (`page_numbers`, `different_odd_even`, `different_first_page`,
/// `no_header_on_chapter_openers`, `restart_body_numbering`), `number_format`,
/// `start_number`, spacing and `size`; `body` with `odd`, `even` and `first`
/// templates, each `{"header":[left,centre,right],"footer":[…]}` holding text
/// with `{page}`, `{pages}`, `{title}`, `{author}`, `{chapter}`,
/// `{chapter_number}`; and `front` / `back` with `mode` (same, custom, none),
/// `number_format`, `restart_numbering` and their own templates.
fn merge_header_footer(header_footer: &mut HeaderFooter, payload: &Value) -> Result<(), String> {
    let Some(fields) = payload.get("header_footer") else {
        return Ok(());
    };
    let Some(object) = fields.as_object() else {
        return Ok(());
    };
    for (key, field) in [
        ("page_numbers", &mut header_footer.page_numbers),
        ("restart_body_numbering", &mut header_footer.restart_body_numbering),
        ("different_odd_even", &mut header_footer.different_odd_even),
        ("different_first_page", &mut header_footer.different_first_page),
        (
            "no_header_on_chapter_openers",
            &mut header_footer.no_header_on_chapter_openers,
        ),
    ] {
        if let Some(v) = object.get(key).and_then(|v| v.as_bool()) {
            *field = v;
        }
    }
    if let Some(v) = object.get("number_format") {
        header_footer.number_format = parse_number_format(v)?;
    }
    for (key, field, min, max) in [
        ("header_spacing", &mut header_footer.header_spacing, 0.0, 300.0),
        ("footer_spacing", &mut header_footer.footer_spacing, 0.0, 300.0),
        ("size", &mut header_footer.size, 5.0, 24.0),
    ] {
        if let Some(v) = object.get(key) {
            *field = parse_finite_f32(v, key, min, max)?;
        }
    }
    if let Some(v) = object.get("start_number") {
        let n = v
            .as_u64()
            .ok_or_else(|| "start_number must be a non-negative integer".to_string())?;
        header_footer.start_number = n.min(9999) as u32;
    }
    if let Some(v) = object.get("body") {
        merge_furniture(&mut header_footer.body, v)?;
    }
    for (key, region) in [
        ("front", &mut header_footer.front),
        ("back", &mut header_footer.back),
    ] {
        let Some(v) = object.get(key) else { continue };
        if let Some(mode) = v.get("mode").and_then(|m| m.as_str()) {
            region.mode = RegionMode::all()
                .into_iter()
                .find(|m| {
                    format!("{m:?}").eq_ignore_ascii_case(mode)
                        || m.label().eq_ignore_ascii_case(mode)
                        || (matches!(m, RegionMode::SameAsBody) && mode.eq_ignore_ascii_case("same"))
                })
                .ok_or_else(|| format!("{key}.mode must be same, custom or none (got {mode:?})"))?;
        }
        if let Some(f) = v.get("number_format") {
            region.number_format = parse_number_format(f)?;
        }
        if let Some(r) = v.get("restart_numbering").and_then(|r| r.as_bool()) {
            region.restart_numbering = r;
        }
        merge_furniture(&mut region.furniture, v)?;
    }
    Ok(())
}

fn parse_number_format(v: &Value) -> Result<NumberFormat, String> {
    let name = v.as_str().unwrap_or_default();
    NumberFormat::all()
        .into_iter()
        .find(|f| format!("{f:?}").eq_ignore_ascii_case(name) || f.label().eq_ignore_ascii_case(name))
        .ok_or_else(|| format!("number_format must be Arabic, RomanLower or RomanUpper (got {v})"))
}

fn merge_furniture(furniture: &mut PageFurniture, value: &Value) -> Result<(), String> {
    for (key, slots) in [
        ("odd", &mut furniture.odd),
        ("even", &mut furniture.even),
        ("first", &mut furniture.first),
    ] {
        let Some(v) = value.get(key) else { continue };
        for (row, target) in [("header", &mut slots.header), ("footer", &mut slots.footer)] {
            let Some(list) = v.get(row) else { continue };
            let list = list
                .as_array()
                .filter(|l| l.len() == 3)
                .ok_or_else(|| format!("{key}.{row} must be a list of three texts: left, centre, right"))?;
            for (slot, text) in target.iter_mut().zip(list) {
                *slot = text
                    .as_str()
                    .ok_or_else(|| format!("{key}.{row} entries must be text"))?
                    .chars()
                    .take(200)
                    .collect();
            }
        }
    }
    Ok(())
}

/// A whole `RichDocument` sent by a client. An empty list of paragraphs
/// becomes one empty paragraph, because a document always has one.
fn rich_document_arg(value: &Value) -> Result<portmanteau_core::RichDocument, String> {
    let mut rich: portmanteau_core::RichDocument =
        serde_json::from_value(value.clone()).map_err(|e| format!("not a rich document: {e}"))?;
    if rich.paragraphs.is_empty() {
        rich.paragraphs.push(portmanteau_core::RichParagraph::empty("body"));
    }
    Ok(rich)
}

fn parse_project_kind(s: &str) -> Option<ProjectKind> {
    ProjectKind::all()
        .into_iter()
        .find(|k| format!("{k:?}").eq_ignore_ascii_case(s) || k.label().eq_ignore_ascii_case(s))
}

fn parse_doc_kind(s: &str) -> Option<DocKind> {
    [
        DocKind::Folder,
        DocKind::Chapter,
        DocKind::Scene,
        DocKind::Text,
        DocKind::Research,
        DocKind::Character,
        DocKind::FrontMatter,
        DocKind::BackMatter,
    ]
    .into_iter()
    .find(|k| format!("{k:?}").eq_ignore_ascii_case(s) || k.label().eq_ignore_ascii_case(s))
}

fn parse_medium(s: &str) -> Option<Medium> {
    Medium::all()
        .into_iter()
        .find(|k| format!("{k:?}").eq_ignore_ascii_case(s) || k.label().eq_ignore_ascii_case(s))
}

/// Everything an import needs, read from a command's payload.
struct PreparedImport {
    imported: portmanteau_import::Imported,
    path: Option<String>,
}

impl Workspace {
    /// Imported paragraphs mapped to "Create new style" carry the placeholder
    /// id `new:<Name>`. Give each name a real style in the document's style
    /// sheet (inheriting the sheet's default, Body, look) and point the
    /// paragraphs at it. A style of that name already there is reused.
    fn create_imported_styles(&mut self, doc_id: &str, content: &mut portmanteau_core::RichDocument) {
        if !content.paragraphs.iter().any(|p| p.style_id.starts_with(portmanteau_import::NEW_PREFIX)) {
            return;
        }
        let Some(sheet_id) = self.project.document(doc_id).map(|d| d.style_sheet_id.clone()) else { return };
        let Some(sheet) = self.project.style_sheets.iter_mut().find(|s| s.id == sheet_id) else { return };
        let mut resolved: std::collections::HashMap<String, String> = Default::default();
        for paragraph in &mut content.paragraphs {
            let Some(name) = paragraph.style_id.strip_prefix(portmanteau_import::NEW_PREFIX).map(str::to_string)
            else {
                continue;
            };
            let id = resolved.entry(name.to_lowercase()).or_insert_with(|| {
                if let Some(existing) = sheet.styles.iter().find(|s| s.name.eq_ignore_ascii_case(&name)) {
                    return existing.id.clone();
                }
                let slug: String = name
                    .to_lowercase()
                    .chars()
                    .map(|c| if c.is_alphanumeric() { c } else { '-' })
                    .collect::<String>()
                    .trim_matches('-')
                    .to_string();
                let base = if slug.is_empty() { "style".to_string() } else { slug };
                let mut id = base.clone();
                let mut n = 2;
                while sheet.styles.iter().any(|s| s.id == id) {
                    id = format!("{base}-{n}");
                    n += 1;
                }
                let format = sheet
                    .style(&sheet.default_style)
                    .or_else(|| sheet.styles.first())
                    .map(|s| s.format.clone())
                    .unwrap_or_default();
                sheet.styles.push(portmanteau_core::ParagraphStyle {
                    id: id.clone(),
                    name: name.clone(),
                    format,
                    semantic_kind: None,
                    next_style: None,
                });
                id
            });
            paragraph.style_id = id.clone();
        }
        // The new styles also show among the project's styles in Settings and Compile.
        self.project.sync_element_styles_from_sheets();
    }
}

/// A bare file name: nothing that could reach outside the note's folder.
/// The caller wants the file's bytes (to send somewhere) instead of a file on disk.
fn as_data(payload: &Value) -> bool {
    payload.get("as_data").and_then(Value::as_bool) == Some(true)
}

fn base64_of(bytes: &[u8]) -> String {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

pub fn is_safe_attachment_name(name: &str) -> bool {
    !(name.is_empty()
        || name.contains('/')
        || name.contains('\\')
        || name.contains('\0')
        || name == "."
        || name == "..")
}

fn canonical_research_kind(name: &str) -> Option<&'static str> {
    RESEARCH_KINDS.into_iter().find(|kind| kind.eq_ignore_ascii_case(name.trim()))
}

fn format_key(format: ImportFormat) -> &'static str {
    match format {
        ImportFormat::Fountain => "fountain",
        ImportFormat::Fdx => "fdx",
        ImportFormat::Docx => "docx",
        ImportFormat::PlainText => "text",
        ImportFormat::Markdown => "markdown",
    }
}

/// Read the file (or inline text), settle the format and options, and run the
/// importer. Touches nothing in the project, so a preview and the real import
/// share it and agree.
fn prepare_import(payload: &Value) -> Result<PreparedImport, String> {
    let inline_text = str_arg(payload, "text");
    let path = str_arg(payload, "path");
    // The file's own bytes, base64, with its name (the browser has no path to
    // give): the name stands in for the path when choosing the format and a title.
    let data = match str_arg(payload, "data") {
        Some(encoded) => {
            use base64::Engine;
            Some(
                base64::engine::general_purpose::STANDARD
                    .decode(encoded.trim())
                    .map_err(|_| "The file data is not valid base64".to_string())?,
            )
        }
        None => None,
    };
    let path = path.or_else(|| data.as_ref().and_then(|_| str_arg(payload, "name")));
    let bytes = match (&inline_text, &data, &path) {
        (Some(text), _, _) => text.clone().into_bytes(),
        (None, Some(bytes), _) => bytes.clone(),
        (None, None, Some(path)) => {
            std::fs::read(path).map_err(|error| format!("Could not read {path}: {error}"))?
        }
        (None, None, None) => return Err("A path, file data or inline text is required to import".into()),
    };
    let format = match str_arg(payload, "format") {
        Some(name) => ImportFormat::from_name(&name).ok_or_else(|| {
            format!("Unsupported import format {name:?}; use Fountain, FDX, DOCX or plain text")
        })?,
        None => import_detect(path.as_deref().map(Path::new), &bytes).ok_or(
            "Could not tell the file format; name it with \"format\" (fountain, fdx, docx or text)",
        )?,
    };
    let options = ImportOptions {
        medium: parse_arg(payload, "medium", "medium", parse_medium)?,
        split: match payload.get("split") {
            Some(v) if v.as_bool() == Some(false) || v.as_str() == Some("never") => Split::Never,
            _ => Split::Auto,
        },
        style_map: payload
            .get("style_map")
            .and_then(|v| v.as_object())
            .map(|map| {
                map.iter()
                    .filter_map(|(source, target)| Some((source.clone(), target.as_str()?.to_string())))
                    .collect()
            })
            .unwrap_or_default(),
    };
    let imported = portmanteau_import::import(format, &bytes, &options)?;
    Ok(PreparedImport { imported, path })
}

/// A named value in the payload: `None` when the key is absent (or null), an
/// error when it is present but `parse` does not know it.
fn parse_arg<T>(
    payload: &Value,
    key: &str,
    what: &str,
    parse: fn(&str) -> Option<T>,
) -> Result<Option<T>, String> {
    match payload.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => {
            let raw = value.as_str().map(str::to_string).unwrap_or_else(|| value.to_string());
            parse(&raw)
                .map(Some)
                .ok_or_else(|| format!("Unknown {what}: {raw}"))
        }
    }
}

/// The `format` of a payload as an export format (see [`parse_arg`]).
fn export_kind_arg(payload: &Value) -> Result<Option<ExportKind>, String> {
    parse_arg(payload, "format", "format", parse_export_kind)
}

fn parse_export_kind(s: &str) -> Option<ExportKind> {
    ExportKind::all().into_iter().find(|k| {
        format!("{k:?}").eq_ignore_ascii_case(s)
            || k.label().eq_ignore_ascii_case(s)
            || k.short().eq_ignore_ascii_case(s)
    })
}

fn parse_paper(s: &str) -> Option<PaperSize> {
    PaperSize::all()
        .into_iter()
        .find(|p| format!("{p:?}").eq_ignore_ascii_case(s) || p.label().eq_ignore_ascii_case(s))
}

fn parse_item_kind(s: &str) -> Option<ItemKind> {
    ItemKind::all()
        .into_iter()
        .find(|k| format!("{k:?}").eq_ignore_ascii_case(s) || k.label().eq_ignore_ascii_case(s))
}

fn string_list(values: &[Value]) -> Vec<String> {
    values
        .iter()
        .filter_map(|v| v.as_str().map(|s| s.to_string()))
        .collect()
}

/// One-line catalogue used by the UI's agent panel and by MCP tool discovery.
pub fn command_catalogue() -> Vec<Value> {
    let entries = [
        ("project.info", "Summarise the open project", "{}"),
        ("review.return", "In a copy someone sent you: write your comments to a small file to send back", r#"{"path":"Novel-comments-from-Sam.json"}"#),
        ("review.import", "Add the comments in a file a reader sent back (`path`, or `data` as base64)", r#"{"path":"Novel-comments-from-Sam.json"}"#),
        ("review.changes", "List what a co-writer changed in the copy they sent back (`path` or base64 `data`), without changing anything", r#"{"path":"Novel-changes-from-Sam.zip"}"#),
        ("review.apply", "Apply chosen changes (ids from review.changes) from a returned copy; the rest are turned down. Comments and replies are added. A checkpoint is taken first", r#"{"path":"Novel-changes-from-Sam.zip","accept":["doc-...|text|0"],"revision":12}"#),
        ("review.create", "Write a copy of chosen chapters (or, with `whole`, the whole project) to a .zip for someone else: to comment on, or with `can_edit` to change", r#"{"reader":"Sam","documents":["doc-..."],"message":"…","can_edit":false,"whole":false,"own_comments":false,"attachments":true,"path":"Novel-for-Sam.portmanteau.zip"}"#),
        ("project.update", "Change the project's details: title, subtitle, author, genre, logline, contact (one line each), draft_label, draft_date (blank = today), labels (the list documents can be labelled with) and goals (daily_words, weekly_words, daily_minutes, weekly_minutes, show_meter, encouragement)", r#"{"author":"Ada Marlowe","contact":"Ada Marlowe\nada@example.com","draft_date":"14 March 2027"}"#),
        ("document.import_preview", "Read an import file without changing the project: the documents it would create, the paragraph styles it uses and their targets, the title-page details, warnings", r#"{"path":"/tmp/script.docx","split":true,"style_map":{"Quote":"style:body","Epigraph":"new:Epigraph"}}"#),
        ("project.new", "Create a project with a blank first chapter (or scene) in Contents; starter_pages (front, title, text, include) fill the Front and Back Matter folders; first_page {title, paragraphs:[{style, text}]} is the opening document", r#"{"title":"...","kind":"Novel","starter_pages":[{"front":true,"title":"Copyright","text":"…","include":true}]}"#),
        ("project.open", "Open a project folder package", r#"{"path":"..."}"#),
        ("project.save", "Save the project to a folder package", r#"{"path":"..."}"#),
        ("project.pack", "Write the project (and its attachments) to one .zip file, for a backup or to send to someone", r#"{"path":"My Novel.portmanteau.zip"}"#),
        ("project.open_zip", "Unpack a project .zip into a new folder and open it", r#"{"path":"My Novel.portmanteau.zip","folder":"My Novel.portmanteau"}"#),
        ("project.set_cover", "Set the book's cover picture (a .png or .jpg; a saved project keeps its own copy) or clear it with an empty path. EPUB uses it unless that format names its own cover_image; `format` sets or clears only that format's picture", r#"{"path":"/path/to/cover.jpg","format":"EPUB"}"#),
        ("project.checkpoint", "Save a full version checkpoint", r#"{"label":"..."}"#),
        ("project.restore_checkpoint", "Restore a checkpoint", r#"{"id":"cp-..."}"#),
        ("checkpoint.diff", "Compare a checkpoint with the project as it is now: the documents added, removed or changed since, and with `document` the paragraph-by-paragraph changes in one of them", r#"{"id":"cp-...","document":"doc-..."}"#),
        ("snapshot.delete", "Delete one snapshot of a document", r#"{"document_id":"doc-...","id":"snap-..."}"#),
        ("checkpoint.delete", "Delete one checkpoint", r#"{"id":"cp-..."}"#),
        ("history.rules", "Read or change when automatic snapshots and checkpoints are taken: after words changed, hours of writing or writing days (0 = off), and the history size in MB to mention (0 = never)", r#"{"snapshots":{"words":0,"hours":0,"days":1},"checkpoints":{"days":7},"limit_mb":500}"#),
        ("history.info", "How many snapshots and checkpoints the project holds, their size, and whether that is over the limit", "{}"),
        ("history.tidy", "Thin old automatic versions harder (one a week beyond the last seven writing days); never the writer's own. `preview` only counts", r#"{"preview":true}"#),
        ("project.checkpoints", "List the project's version checkpoints, newest first (id, label, created, kind, words)", "{}"),
        ("project.snapshots", "List document snapshots", "{}"),
        ("document.list", "List every binder document", "{}"),
        ("document.get", "Read one document", r#"{"id":"doc-..."}"#),
        ("document.create", "Add a document", r#"{"parent":"doc-...","title":"...","kind":"Chapter","medium":"Prose"}"#),
        ("document.import", "Import a Fountain, FDX, DOCX or plain-text file as one or more documents (chapters split at headings, sections or chapter lines); returns warnings for anything not carried across", r#"{"path":"manuscript.docx","split":true}"#),
        ("style.sheets", "The project's style sheets: for each writing mode its page margins and named paragraph styles (id, name, look, next style)", "{}"),
        ("style.sheet", "Change the page margins of a style sheet", r#"{"sheet":"film-screenplay","margins":{"left":108}}"#),
        ("style.add", "Add a named paragraph style to a style sheet", r#"{"sheet":"prose","name":"Epigraph"}"#),
        ("style.edit", "Change a named paragraph style: its look (font, size, leading, indents, before, after, align, flags, border_top/right/bottom/left, border_width, border_padding, drop_cap), the style Enter moves to (next_style, null = repeat) or, for a style you added, its name", r#"{"sheet":"prose","id":"epigraph","format":{"italic":true,"indent":36},"next_style":"body"}"#),
        ("style.remove", "Remove a style you added; paragraphs that used it fall back to the sheet's default", r#"{"sheet":"prose","id":"epigraph"}"#),
        ("style.css", "The style sheet of a document (id) or by name (sheet), with CSS for the editor: one rule per paragraph style, point values as calc(N * var(--pt)). Answers {css, sheet}", r#"{"id":"doc-..."}"#),
        ("document.update", "Change title, text, synopsis, show_title (print the title as a heading in the compiled book), list_in_contents (list it in the compiled Contents) or metadata (the Contents, Research, Front Matter and Back Matter folders cannot be renamed)", r#"{"id":"doc-...","text":"..."}"#),
        ("note.list", "List a prose document's footnotes/endnotes with their number, place and text", r#"{"id":"doc-..."}"#),
        ("note.add", "Add a note to a prose document at a character position (at; omitted = the end); it prints as an endnote at the end of its chapter", r#"{"id":"doc-...","at":120,"text":"See the harbour records."}"#),
        ("note.update", "Change the text of note number N (from 1, in reading order)", r#"{"id":"doc-...","number":1,"text":"..."}"#),
        ("note.remove", "Remove note number N", r#"{"id":"doc-...","number":1}"#),
        ("comment.list", "List a document's comments (notes on stretches of text, never printed) in reading order, detached ones (their passage was deleted) last: id, author, date, text, quote, replies, resolved, start and end character positions and the passage now", r#"{"id":"doc-..."}"#),
        ("comment.add", "Comment on a stretch of a document's text; start and end are character positions as search.find counts them", r#"{"id":"doc-...","start":120,"end":134,"text":"…"}"#),
        ("comment.update", "Change a comment's text, or resolve or reopen it", r#"{"id":"doc-...","comment":"cmt-...","resolved":true}"#),
        ("comment.reply", "Reply to a comment", r#"{"id":"doc-...","comment":"cmt-...","text":"…"}"#),
        ("comment.delete", "Delete a comment (the text stays)", r#"{"id":"doc-...","comment":"cmt-..."}"#),
        ("document.split", "Start a new document at a paragraph: everything from paragraph N on moves into a new document right after this one (its title is that paragraph's text unless `title` is given). Snapshots the original first", r#"{"id":"doc-...","paragraph":4}"#),
        ("document.merge", "Append a document to the one before it (same folder and medium) and remove it; the earlier document is snapshotted first and the removed document is returned", r#"{"id":"doc-..."}"#),
        ("document.delete", "Delete a document and its children (not the four fixed top-level folders). Returns what was removed, for document.restore", r#"{"id":"doc-..."}"#),
        ("document.restore", "Put back documents that document.delete removed (pass its `removed` list). Attached research files are not restored", r#"{"documents":[]}"#),
        ("document.move", "Move a document up, down, into a folder, or to an exact spot (parent + index, or before a sibling)", r#"{"id":"doc-...","parent":"doc-...","index":0}"#),
        ("document.snapshot", "Snapshot a document", r#"{"id":"doc-...","name":"..."}"#),
        ("snapshot.restore", "Restore a document snapshot", r#"{"document_id":"...","id":"snap-..."}"#),
        ("snapshot.diff", "Compare a snapshot with the current document, paragraph by paragraph; each changed run carries a change number (hunk)", r#"{"document_id":"...","id":"snap-..."}"#),
        ("snapshot.revert", "Undo chosen changes (by number, from snapshot.diff) so those paragraphs read as in the snapshot, leaving the other changes; the current text is snapshotted first", r#"{"document_id":"...","id":"snap-...","changes":[0,2]}"#),
        ("item.add", "Add a story-database item", r#"{"kind":"Character","title":"...","notes":"...","tags":["..."]}"#),
        ("image.add", "Copy a PNG or JPEG into the project (it must be saved) and return the ImageObject to place in a document; pass `data` (base64) with its `extension` instead of `path` for a picture without a file", r#"{"path":"/path/to/picture.png","standalone":true,"width":324,"alt_text":"...","caption":"..."}"#),
        ("item.list", "List the story-database items (characters, places, events, props), optionally only one kind", r#"{"kind":"Character"}"#),
        ("item.from_cues", "Add a Character to the story database for every name that speaks in the scripts' character cues and is not there yet (documents optionally limits it to some script documents; preview just lists the names and how often each speaks)", r#"{"preview":true}"#),
        ("item.update", "Change a story-database item (notes take plain text or a whole RichDocument)", r#"{"id":"item-...","title":"...","tags":["..."]}"#),
        ("item.get", "Read one story-database item with where it appears in the writing and which items link to it", r#"{"id":"item-..."}"#),
        ("item.delete", "Delete a story-database item", r#"{"id":"item-..."}"#),
        ("document.picture", "Change a picture's size, alignment (left/center/right), text wrapping, padding, caption or description, or remove it (\"remove\":true)", r#"{"id":"doc-...","paragraph":3,"width":200,"align":"right","wrap":true,"padding":12,"caption":"..."}"#),
        ("research.add", "Add a research note", r#"{"title":"...","body":"...","kind":"Interview","source":"..."}"#),
        ("research.list", "List research notes with their kind, source and attachments", "{}"),
        ("research.update", "Change a research note's title, body, kind or source", r#"{"id":"doc-...","kind":"Data","source":"..."}"#),
        ("research.attach", "Copy a file into a research note's attachments (the project must be saved)", r#"{"id":"doc-...","path":"/path/to/file.pdf"}"#),
        ("research.detach", "Remove an attachment from a research note", r#"{"id":"doc-...","name":"file.pdf"}"#),
        ("research.delete", "Delete a research note and its attached files", r#"{"id":"doc-..."}"#),
        ("search.find", "Find text across documents, research and database notes (plain, whole-word or regex; filter by group and by field)", r#"{"query":"...","case_sensitive":false,"whole_word":false,"regex":false,"groups":["Manuscript","Research"],"fields":["Text","Synopsis","Notes"],"limit":200}"#),
        ("search.replace", "Replace every match, or just those in one document/item (id), one field of it (field) or one match (start); each changed document gets a snapshot first", r#"{"query":"...","replacement":"...","id":"doc-...","field":"Text","start":12}"#),
        ("stats", "Word, page and session statistics", "{}"),
        ("stats.activity", "Writing activity: time typing and reading, words added, edited and deleted by day, week, hour of day and document; goal progress, streaks and badges", "{}"),
        ("grammar.check", "Grammar problems (and, with style, style suggestions) in a document (id) or some text; English only. Ranges are byte offsets within the paragraph; fixes are replacement texts", r#"{"id":"doc-...","style":false,"language":"en_GB"}"#),
        ("report.get", "The outline, corkboard or story database as a table (columns, rows) and CSV text, for printing and spreadsheets; `ids` limits the rows, `headings` renames CSV columns, `path` writes the .csv file", r#"{"report":"outline","path":"/tmp/outline.csv"}"#),
        ("stats.analysis", "How the prose reads: sentence length, readability, dialogue share, -ly words, most-used words, echoed words; for one document (id) or the whole manuscript", r#"{"id":"doc-..."}"#),
        ("spell.check", "Misspelled words (byte ranges within each paragraph's plain text) in a document (id) or some text; `paragraphs` limits it to those paragraph numbers", r#"{"id":"doc-...","language":"en_CA","paragraphs":[0,3]}"#),
        ("spell.suggest", "Suggested spellings for a word", r#"{"word":"gardn","limit":6}"#),
        ("spell.add", "Add a word to the personal dictionary (the desktop app keeps it in its settings)", r#"{"word":"Hoverfly"}"#),
        ("spell.ignore", "Ignore a word in this project (the exception is saved with the project)", r#"{"word":"Hoverfly"}"#),
        ("spell.language", "Read or set the spelling language (en_CA, en_US, en_GB, fr_FR, es_ES)", r#"{"language":"en_GB"}"#),
        ("stats.record", "Note work done in an hour (YYYY-MM-DDTHH): typing_secs, reading_secs, added, edited, deleted, doc. The app calls this as the writer works", r#"{"hour":"2026-11-26T14","doc":"doc-...","typing_secs":120,"added":80}"#),
        ("script.parse", "Parse plain text into script blocks", r#"{"text":"INT. ..."}"#),
        ("export.preview", "Preview a compile: included and skipped documents and how many files it writes (scope: everything, contents, scripts, prose, front, back, research or a document id)", r#"{"scope":"contents"}"#),
        ("export.formats", "List supported output formats", "{}"),
        ("export.ebook", "The EPUB's pages (XHTML bodies in reading order), its stylesheet and cover, for an e-reader preview; writes nothing", "{}"),
        ("export.layout", "The compiled manuscript laid out as pages (positioned text lines with their source paragraph, pictures, page size) for a paged preview; give `document` to see one document's pages, or `from`/`count` for a page range (at most 80)", r#"{"format":"PDF","document":"doc-..."}"#),
        ("export.settings.get", "Read the settings for one output format", r#"{"format":"PDF"}"#),
        ("export.settings.update", "Change the settings for one output format (paper, margins in points or \"auto\", header/footer, element styles, include flags, toc_entries = headings, titles or numbered, notes_at = end or foot)", r#"{"format":"PDF","margins":{"left":90,"right":54},"font_size":11.5}"#),
        ("export.settings.reset", "Drop one output format's own settings so it is seeded again from the project's base styles", r#"{"format":"PDF"}"#),
        ("style.get", "Read the project's per-element styles", "{}"),
        ("style.update", "Change one or more per-element styles", r#"{"body":{"size":12,"font":"Georgia"},"dialogue":{"indent":80}}"#),
        ("export.run", "Export the manuscript", r#"{"format":"PDF","path":"exports","compile_type":"tv","scope":"scripts","each_separately":false}"#),
        ("commands", "This catalogue", "{}"),
    ];
    entries
        .iter()
        .map(|(name, description, example)| {
            json!({"name": name, "description": description, "example": example})
        })
        .collect()
}

/// The files under `dir` as package-relative entries (`prefix/…`), for a zip.
/// Links are skipped: a project never needs them and a zip must not follow one
/// out of the folder.
fn read_assets(dir: &Path, prefix: &str) -> Result<storage::PackageFiles, String> {
    let mut out = Vec::new();
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(_) => return Ok(out),
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let path = entry.path();
        let Ok(meta) = std::fs::symlink_metadata(&path) else { continue };
        let relative = format!("{prefix}/{name}");
        if meta.is_dir() {
            out.extend(read_assets(&path, &relative)?);
        } else if meta.is_file() {
            let bytes = std::fs::read(&path).map_err(|e| format!("Could not read {}: {e}", path.display()))?;
            out.push((relative, bytes));
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ebook_preview_shows_the_books_own_pages() {
        let mut ws = Workspace::demo();
        let book = ws.execute("export.ebook", json!({}));
        assert!(book.ok, "{}", book.message);
        assert!(book.data["css"].as_str().unwrap().contains("body {"));
        let pages = book.data["pages"].as_array().unwrap();
        assert!(pages.iter().any(|p| p["in_contents"] == true));
        // Markup in the writer's text must arrive as text, never as elements.
        let id = ws.execute("document.create", json!({"title": "<script>x</script>", "kind": "Chapter", "medium": "Prose"}));
        let id = id.data["id"].as_str().unwrap().to_owned();
        assert!(ws.execute("document.update", json!({"id": id, "text": "<img src=x onerror=alert(1)>"})).ok);
        let all = ws.execute("export.ebook", json!({})).data.to_string();
        assert!(!all.contains("<script>") && !all.contains("<img src=x"));
        assert!(all.contains("&lt;img src=x"));
    }

    #[test]
    fn command_roundtrip_creates_document() {
        let mut ws = Workspace::demo();
        let before = ws.project.documents.len();
        let res = ws.execute(
            "document.create",
            json!({"title":"New scene","kind":"Scene","medium":"Screenplay"}),
        );
        assert!(res.ok);
        assert_eq!(ws.project.documents.len(), before + 1);
    }

    #[test]
    fn importing_chapters_creates_one_document_each_in_order_under_draft() {
        let mut ws = Workspace::demo();
        let draft = ws.project.folder_id("Contents").expect("draft folder");
        let before = ws.project.documents.len();
        let text = "Prologue\n\nIt began.\n\nChapter 1\n\nOut it went.\n\nChapter 2\n\nAnd back.\n";
        let res = ws.execute("document.import", json!({"format":"text","title":"My Book","text":text}));
        assert!(res.ok, "{}", res.message);
        assert_eq!(ws.project.documents.len(), before + 3);
        let docs = res.data["documents"].as_array().expect("document list");
        let titles: Vec<&str> = docs.iter().map(|d| d["title"].as_str().unwrap()).collect();
        assert_eq!(titles, ["Prologue", "Chapter 1", "Chapter 2"]);
        let orders: Vec<u32> = docs
            .iter()
            .map(|d| ws.project.document(d["id"].as_str().unwrap()).unwrap().order as u32)
            .collect();
        assert!(orders.windows(2).all(|w| w[0] < w[1]), "binder order follows the file: {orders:?}");
        assert_eq!(
            ws.project.document(docs[0]["id"].as_str().unwrap()).unwrap().parent.as_deref(),
            Some(draft.as_str())
        );
        assert_eq!(res.data["id"], docs[0]["id"], "id points at the first document");

        // "split": false keeps it whole, and untitled parts fall back on the title given.
        let res = ws.execute(
            "document.import",
            json!({"format":"text","title":"Whole","text":text,"split":false}),
        );
        assert!(res.ok);
        assert_eq!(res.data["documents"].as_array().unwrap().len(), 1);
        assert_eq!(res.data["documents"][0]["title"], "Whole");
    }

    #[test]
    fn import_reports_what_it_could_not_carry_across() {
        let mut ws = Workspace::demo();
        let fdx = r#"<FinalDraft><Content>
            <Paragraph Type="Action"><Text>Kept.</Text></Paragraph>
            <Paragraph Type="Strange"><Text>Odd one.</Text></Paragraph>
        </Content></FinalDraft>"#;
        let res = ws.execute("document.import", json!({"format":"fdx","text":fdx}));
        assert!(res.ok, "an unknown paragraph type must not fail the import");
        let warnings = res.data["warnings"].as_array().expect("warnings");
        assert!(warnings.iter().any(|w| w.as_str().unwrap().contains("Strange")), "{warnings:?}");
        assert!(res.message.contains("Strange"), "the message carries the warning: {}", res.message);
    }

    #[test]
    fn import_detects_the_format_from_the_file_extension_and_rejects_the_unknown() {
        let mut ws = Workspace::demo();
        let dir = std::env::temp_dir().join(format!("portmanteau-api-import-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let script = dir.join("pilot.fountain");
        std::fs::write(&script, "Title: Pilot\nAuthor: Ada\n\nINT. ROOM - DAY\n\nMARA\nHi.\n").unwrap();
        let res = ws.execute("document.import", json!({"path": script.display().to_string()}));
        assert!(res.ok, "{}", res.message);
        assert_eq!(res.data["title"], "Pilot");
        assert_eq!(res.data["author"], "Ada");
        let id = res.data["id"].as_str().unwrap();
        // A script is cut into scenes, each titled by its heading; the file's own
        // title names the project, not the one scene.
        assert_eq!(ws.project.document(id).unwrap().title, "INT. ROOM - DAY");

        let odd = dir.join("notes.pdf");
        std::fs::write(&odd, "x").unwrap();
        let res = ws.execute("document.import", json!({"path": odd.display().to_string()}));
        assert!(!res.ok && res.message.contains("format"), "{}", res.message);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn import_fills_unset_project_details_from_the_title_page_and_never_overwrites_by_default() {
        let script = "Title: Tidewrack\nAuthor: Ada Marlowe\nContact:\n    Ada Marlowe\n    ada@example.com\nDraft date: 2 June 2027\n\nINT. HARBOR - DAWN\n\nMARA\nWe missed the tide.\n";

        // A fresh project has placeholders only: the file fills them.
        let mut ws = Workspace::new_project("Untitled", ProjectKind::Film);
        let res = ws.execute("document.import", json!({"format":"fountain","text":script}));
        assert!(res.ok, "{}", res.message);
        assert_eq!(ws.project.title, "Tidewrack");
        assert_eq!(ws.project.author, "Ada Marlowe");
        assert_eq!(ws.project.contact, "Ada Marlowe\nada@example.com");
        assert_eq!(ws.project.draft_date, "2 June 2027");
        assert!(res.message.contains("title, author, contact, draft date"), "{}", res.message);
        assert_eq!(res.data["applied_details"].as_array().map(Vec::len), Some(4));

        // A project that already has its own details keeps them.
        let mut ws = Workspace::demo();
        let (title, author) = (ws.project.title.clone(), ws.project.author.clone());
        let res = ws.execute("document.import", json!({"format":"fountain","text":script}));
        assert!(res.ok, "{}", res.message);
        assert_eq!((ws.project.title.clone(), ws.project.author.clone()), (title, author));
        assert_eq!(ws.project.contact, "Ada Marlowe\nada@example.com", "blank details are still filled");

        // Unless the writer says the file is the authority.
        let res = ws.execute(
            "document.import",
            json!({"format":"fountain","text":script,"replace_details":true}),
        );
        assert!(res.ok, "{}", res.message);
        assert_eq!(ws.project.title, "Tidewrack");
        assert_eq!(ws.project.author, "Ada Marlowe");
    }

    #[test]
    fn import_preview_changes_nothing_and_the_import_follows_the_reviews_choices() {
        let mut ws = Workspace::demo();
        let documents_before = ws.project.documents.len();
        let author_before = ws.project.author.clone();
        let script = "Title: Tidewrack\nAuthor: Someone Else\n\n# ACT ONE\n\nINT. HARBOR - DAWN\n\nMARA\nWe missed the tide.\n\n# ACT TWO\n\nEXT. PIER - DAY\n\nShe waits.\n";

        let preview = ws.execute("document.import_preview", json!({"format":"fountain","text":script}));
        assert!(preview.ok, "{}", preview.message);
        assert_eq!(ws.project.documents.len(), documents_before, "a preview adds nothing");
        assert_eq!(ws.project.author, author_before);
        assert_eq!(preview.data["title"], "Tidewrack");
        let listed = preview.data["documents"].as_array().unwrap();
        assert_eq!(listed.len(), 2, "split at the two sections");
        assert!(listed[0]["words"].as_u64().unwrap() > 0);

        // The review: leave the second document out, rename the first, and set
        // the author exactly as edited (replacing the demo's).
        let res = ws.execute(
            "document.import",
            json!({
                "format":"fountain","text":script,
                "documents":[{"include":true,"title":"Cold open","kind":"chapter"},{"include":false}],
                "details":{"author":"Ada, Edited","title":""},
            }),
        );
        assert!(res.ok, "{}", res.message);
        let created = res.data["documents"].as_array().unwrap();
        assert_eq!(created.len(), 1, "the left-out document is not created");
        assert_eq!(created[0]["title"], "Cold open");
        let doc = ws.project.document(created[0]["id"].as_str().unwrap()).unwrap();
        assert_eq!(doc.kind, DocKind::Chapter);
        assert_eq!(ws.project.author, "Ada, Edited");
        assert_ne!(ws.project.title, "", "an empty detail is not applied");

        let none = ws.execute(
            "document.import",
            json!({"format":"fountain","text":script,"documents":[{"include":false},{"include":false}]}),
        );
        assert!(!none.ok && none.message.contains("left out"), "{}", none.message);
    }

    #[test]
    fn import_preview_lists_word_styles_and_the_style_map_changes_the_result() {
        let mut ws = Workspace::demo();
        let dir = std::env::temp_dir().join(portmanteau_core::new_id("api-map"));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("a.docx");
        {
            let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
            let options = zip::write::SimpleFileOptions::default();
            zip.start_file("word/document.xml", options).unwrap();
            std::io::Write::write_all(
                &mut zip,
                br#"<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t>Plain.</w:t></w:r></w:p></w:body></w:document>"#,
            )
            .unwrap();
            zip.finish().unwrap();
        }
        let preview = ws.execute("document.import_preview", json!({"path": path.display().to_string()}));
        assert!(preview.ok, "{}", preview.message);
        let styles = preview.data["styles"].as_array().unwrap();
        assert_eq!(styles[0]["name"], "Normal");
        assert_eq!(styles[0]["default"], "style:body");
        let res = ws.execute(
            "document.import",
            json!({"path": path.display().to_string(), "style_map": {"Normal": "style:dialogue"}}),
        );
        assert!(res.ok, "{}", res.message);
        let id = res.data["id"].as_str().unwrap();
        assert_eq!(ws.project.document(id).unwrap().content.paragraphs[0].style_id, "dialogue");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn covers_may_be_png_or_jpeg_and_reach_the_exports() {
        const TINY_PNG: [u8; 67] = [
            0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48,
            0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00,
            0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78,
            0x9C, 0x63, 0x00, 0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00,
            0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
        ];
        let dir = std::env::temp_dir().join(portmanteau_core::new_id("api-cover"));
        std::fs::create_dir_all(&dir).unwrap();
        for name in ["cover.gif", "cover.pdf", "cover.webp"] {
            let file = dir.join(name);
            std::fs::write(&file, b"x").unwrap();
            let refused = Workspace::demo()
                .execute("project.set_cover", json!({"path": file.display().to_string()}));
            assert!(!refused.ok && refused.message.contains(".png or .jpg"), "{name}: {}", refused.message);
        }
        // Upper-case and .jpeg extensions count.
        let jpeg = dir.join("Cover.JPEG");
        std::fs::write(&jpeg, [0xFF, 0xD8, 0xFF, 0xD9]).unwrap();
        assert!(Workspace::demo().execute("project.set_cover", json!({"path": jpeg.display().to_string()})).ok);

        let png = dir.join("cover.png");
        std::fs::write(&png, TINY_PNG).unwrap();
        let mut ws = Workspace::demo();
        ws.save(Some(dir.join("book.portmanteau"))).unwrap();
        let set = ws.execute("project.set_cover", json!({"path": png.display().to_string()}));
        assert!(set.ok, "{}", set.message);
        let stored = set.data["cover_image"].as_str().unwrap().to_string();
        assert!(stored.ends_with(".png") && dir.join("book.portmanteau").join(&stored).is_file(), "{stored}");

        let epub = dir.join("book.epub");
        let made = ws.execute("export.run", json!({"format":"EPUB","path": epub.display().to_string()}));
        assert!(made.ok, "{}", made.message);
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&epub).unwrap()).unwrap();
        assert!(archive.by_name("OEBPS/cover-image/cover.png").is_ok(), "the EPUB carries the png cover");
        let pdf = dir.join("book.pdf");
        let made = ws.execute("export.run", json!({"format":"PDF","path": pdf.display().to_string()}));
        assert!(made.ok, "{}", made.message);
        let with_cover = std::fs::read(&pdf).unwrap();
        assert!(with_cover.windows(6).any(|w| w == b"/Image"), "the PDF draws the cover picture");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_style_mapped_to_new_is_added_to_the_style_sheet_once() {
        let mut ws = Workspace::demo();
        let dir = std::env::temp_dir().join(portmanteau_core::new_id("api-newstyle"));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("a.docx");
        {
            let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
            zip.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).unwrap();
            std::io::Write::write_all(
                &mut zip,
                br#"<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t>One.</w:t></w:r></w:p><w:p><w:r><w:t>Two.</w:t></w:r></w:p></w:body></w:document>"#,
            )
            .unwrap();
            zip.finish().unwrap();
        }
        let payload = json!({"path": path.display().to_string(), "style_map": {"Normal": "new:Block Text"}});
        let preview = ws.execute("document.import_preview", payload.clone());
        assert!(preview.ok, "{}", preview.message);
        assert_eq!(preview.data["styles"][0]["target"], "new:Block Text");
        let sheets_before: usize = ws.project.style_sheets.iter().map(|s| s.styles.len()).sum();
        let first = ws.execute("document.import", payload.clone());
        assert!(first.ok, "{}", first.message);
        let id = first.data["id"].as_str().unwrap().to_string();
        let doc = ws.project.document(&id).unwrap();
        let style_id = doc.content.paragraphs[0].style_id.clone();
        assert_eq!(style_id, "block-text");
        assert_eq!(doc.content.paragraphs[1].style_id, "block-text");
        let sheet = ws.project.style_sheets.iter().find(|s| s.id == doc.style_sheet_id).unwrap();
        let made = sheet.style("block-text").expect("style created");
        assert_eq!(made.name, "Block Text");
        assert_eq!(made.format, sheet.style(&sheet.default_style).unwrap().format);
        // Importing again reuses it instead of adding another.
        let second = ws.execute("document.import", payload);
        assert!(second.ok);
        let sheets_after: usize = ws.project.style_sheets.iter().map(|s| s.styles.len()).sum();
        assert_eq!(sheets_after, sheets_before + 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn research_notes_are_documents_managed_by_commands() {
        let mut ws = Workspace::demo();
        let before = ws.project.research_docs().len();
        assert!(before >= 4, "the demo has research notes");

        let added = ws.execute(
            "research.add",
            json!({"title":"Lighthouse log","body":"Lamp lit at dusk.","kind":"archive","source":"Trinity House"}),
        );
        assert!(added.ok, "{}", added.message);
        let id = added.data["id"].as_str().unwrap().to_string();
        let doc = ws.project.document(&id).unwrap();
        assert_eq!(doc.kind, DocKind::Research);
        assert!(!doc.include_in_export, "research is never compiled");
        assert_eq!(doc.research.as_ref().unwrap().kind, "Archive", "kinds are matched without regard to case");
        assert_eq!(ws.project.research_docs().len(), before + 1);

        let updated = ws.execute("research.update", json!({"id":id,"kind":"Interview","source":"Keeper, 3 May"}));
        assert!(updated.ok);
        let listed = ws.execute("research.list", json!({}));
        let row = listed.data.as_array().unwrap().iter().find(|r| r["id"] == id.as_str()).unwrap();
        assert_eq!((row["kind"].as_str(), row["source"].as_str()), (Some("Interview"), Some("Keeper, 3 May")));
        let bad = ws.execute("research.update", json!({"id":id,"kind":"Gossip"}));
        assert!(!bad.ok && bad.message.contains("Interview"), "{}", bad.message);

        // Attachments need a saved project, then live under the note's own folder.
        let file = std::env::temp_dir().join(portmanteau_core::new_id("attach")).join("map.png");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, b"PNG").unwrap();
        let early = ws.execute("research.attach", json!({"id":id,"path":file.display().to_string()}));
        assert!(!early.ok && early.message.contains("Save the project"), "{}", early.message);
        let dir = std::env::temp_dir().join(portmanteau_core::new_id("api-research"));
        ws.save(Some(dir.clone())).unwrap();
        let attached = ws.execute("research.attach", json!({"id":id,"path":file.display().to_string()}));
        assert!(attached.ok, "{}", attached.message);
        assert!(dir.join("assets").join("research").join(&id).join("map.png").is_file());
        assert_eq!(ws.project.document(&id).unwrap().research.as_ref().unwrap().attachments, ["map.png"]);
        let escape = ws.execute("research.detach", json!({"id":id,"name":"../project.json"}));
        assert!(!escape.ok, "a path cannot leave the note's folder");
        let gone = ws.execute("research.detach", json!({"id":id,"name":"map.png"}));
        assert!(gone.ok, "{}", gone.message);
        assert!(!dir.join("assets").join("research").join(&id).join("map.png").exists());
        let _ = std::fs::remove_dir_all(dir);
        let _ = std::fs::remove_dir_all(file.parent().unwrap());
    }

    /// A project from elsewhere is untrusted: its attachment names and folders
    /// must not let a copy, a delete or an "open" reach outside the project.
    #[test]
    fn research_attachments_cannot_escape_the_project() {
        let root = std::env::temp_dir().join(portmanteau_core::new_id("api-escape"));
        let outside = std::env::temp_dir().join(portmanteau_core::new_id("api-outside"));
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(outside.join("precious.txt"), b"keep me").unwrap();
        let source = outside.join("new.txt");
        std::fs::write(&source, b"new").unwrap();

        let mut ws = Workspace::demo();
        ws.save(Some(root.clone())).unwrap();
        let id = ws.project.research_docs()[0].id.clone();

        // A hostile name in the project file is neither opened nor deleted.
        ws.project.document_mut(&id).unwrap().research_meta().attachments.push("../../../precious.txt".into());
        assert!(ws.research_file_path(&id, "../../../precious.txt").is_none());
        let removed = ws.execute("research.detach", json!({"id": id, "name": "../../../precious.txt"}));
        assert!(!removed.ok);
        assert!(outside.join("precious.txt").is_file());

        // Loading drops such names outright.
        let dir = root.join("copy");
        ws.save(Some(dir.clone())).unwrap();
        let reloaded = Workspace::open(&dir).unwrap();
        assert!(reloaded.project.document(&id).unwrap().research.as_ref().unwrap().attachments.is_empty());

        #[cfg(unix)]
        {
            // The note's folder replaced by a link out of the project: nothing is written or read through it.
            let assets = ws.research_assets_dir(&id).unwrap();
            std::fs::create_dir_all(assets.parent().unwrap()).unwrap();
            std::os::unix::fs::symlink(&outside, &assets).unwrap();
            let attached = ws.execute("research.attach", json!({"id": id, "path": source.display().to_string()}));
            assert!(!attached.ok && attached.message.contains("a link points elsewhere"), "{}", attached.message);
            assert!(ws.research_file_path(&id, "precious.txt").is_none(), "no reading through the link");
            let deleted = ws.execute("research.delete", json!({"id": id}));
            assert!(deleted.ok);
            assert!(outside.join("precious.txt").is_file(), "deleting a note never deletes outside the project");
            std::fs::remove_file(&assets).ok();

            // A link to somewhere else *inside* the project (the root itself) is no better:
            // deleting the note removes the link, never the project behind it.
            std::os::unix::fs::symlink(&root, &assets).unwrap();
            assert!(ws.research_file_path(&id, "project.json").is_none());
            let victim = ws.project.add_document(ws.project.folder_id("Research"), "Victim", portmanteau_core::DocKind::Research, portmanteau_core::Medium::Note);
            let victim_assets = ws.research_assets_dir(&victim).unwrap();
            std::fs::create_dir_all(victim_assets.parent().unwrap()).unwrap();
            std::os::unix::fs::symlink(&root, &victim_assets).unwrap();
            let deleted = ws.execute("research.delete", json!({"id": victim}));
            assert!(deleted.ok);
            assert!(root.join("assets").is_dir() && root.join("project.json").is_file(), "the project behind the link is untouched");
            assert!(!victim_assets.exists(), "the link itself is gone");
            std::fs::remove_file(&assets).ok();

            // A file link inside a proper folder is not copied over either.
            let id2 = ws.project.research_docs()[0].id.clone();
            let dir2 = ws.research_assets_dir(&id2).unwrap();
            std::fs::create_dir_all(&dir2).unwrap();
            std::os::unix::fs::symlink(outside.join("precious.txt"), dir2.join("new.txt")).unwrap();
            let blocked = ws.execute("research.attach", json!({"id": id2, "path": source.display().to_string()}));
            assert!(!blocked.ok, "{}", blocked.message);
            assert_eq!(std::fs::read(outside.join("precious.txt")).unwrap(), b"keep me");
        }
        let _ = std::fs::remove_dir_all(root);
        let _ = std::fs::remove_dir_all(outside);
    }

    #[test]
    fn document_import_parses_fountain_and_fdx_into_rich_documents() {
        let mut ws = Workspace::demo();
        let fountain = "INT. HARBOR - DAWN\n\nMARA\nWe missed the tide.\n";
        let res = ws.execute(
            "document.import",
            json!({"format":"fountain","title":"Fountain import","text":fountain}),
        );
        assert!(res.ok, "{}", res.message);
        let id = res.data["id"].as_str().expect("import id").to_owned();
        let doc = ws.project.document(&id).expect("imported document exists");
        assert_eq!(doc.medium, Medium::Screenplay);
        assert!(doc.content.plain_text().contains("We missed the tide."));

        let res = ws.execute(
            "document.import",
            json!({"format":"text","title":"Text import","text":"A wrapped prose line\ncontinues here.\n\nSecond paragraph."}),
        );
        assert!(res.ok, "{}", res.message);
        let id = res.data["id"].as_str().expect("import id").to_owned();
        let doc = ws.project.document(&id).expect("imported text document exists");
        assert_eq!(doc.medium, Medium::Prose);
        assert_eq!(doc.content.paragraphs.len(), 2);
        assert_eq!(
            doc.content.paragraphs[0].plain_text(),
            "A wrapped prose line continues here."
        );

        let fdx = r#"<FinalDraft><Content>
            <Paragraph Type="Scene Heading"><Text>EXT. PIER - NIGHT</Text></Paragraph>
            <Paragraph Type="Action"><Text>The lamp swings.</Text></Paragraph>
        </Content></FinalDraft>"#;
        let res = ws.execute(
            "document.import",
            json!({"format":"fdx","title":"FDX import","text":fdx}),
        );
        assert!(res.ok, "{}", res.message);
        let id = res.data["id"].as_str().expect("import id").to_owned();
        let doc = ws.project.document(&id).expect("imported FDX document exists");
        assert_eq!(doc.content.paragraphs[0].style_id, "scene-heading");
        assert_eq!(doc.content.paragraphs[1].plain_text(), "The lamp swings.");
    }

    #[test]
    fn unknown_command_fails() {
        let mut ws = Workspace::demo();
        assert!(!ws.execute("does.not.exist", json!({})).ok);
    }

    #[test]
    fn stats_counts_manuscript() {
        let ws = Workspace::demo();
        let s = ws.stats();
        assert!(s["words"].as_u64().unwrap() > 500);
        assert_eq!(s["chapters"].as_u64().unwrap(), 3);
    }

    #[test]
    fn move_command_reorders_siblings() {
        let mut ws = Workspace::demo();
        let ids: Vec<String> = ws
            .project
            .children(ws.project.folder_id("Contents").as_deref())
            .iter()
            .map(|d| d.id.clone())
            .collect();
        assert!(ids.len() >= 2);
        let res = ws.execute("document.move", json!({"id": ids[1], "direction":"up"}));
        assert!(res.ok, "{}", res.message);
        let after: Vec<String> = ws
            .project
            .children(ws.project.folder_id("Contents").as_deref())
            .iter()
            .map(|d| d.id.clone())
            .collect();
        assert_eq!(after[0], ids[1]);
    }

    #[test]
    fn move_command_places_a_document_at_an_exact_spot() {
        let mut ws = Workspace::demo();
        let draft = ws.project.folder_id("Contents");
        let ids = |ws: &Workspace, p: Option<&str>| -> Vec<String> {
            ws.project.children(p).iter().map(|d| d.id.clone()).collect()
        };
        let before = ids(&ws, draft.as_deref());
        assert!(before.len() >= 3);
        let res = ws.execute("document.move", json!({"id": before[2], "parent": draft, "index": 0}));
        assert!(res.ok, "{}", res.message);
        let now = ids(&ws, draft.as_deref());
        assert_eq!(now[0], before[2]);
        assert_eq!(now[1], before[0]);
        let res = ws.execute("document.move", json!({"id": before[2], "before": before[1]}));
        assert!(res.ok, "{}", res.message);
        let now = ids(&ws, draft.as_deref());
        assert_eq!(now[..3], [before[0].clone(), before[2].clone(), before[1].clone()]);
        let folder = ws.execute("document.create", json!({"parent": draft, "title": "F", "kind": "Folder"}));
        assert!(folder.ok);
        let fid = folder.data["id"].as_str().unwrap().to_string();
        let res = ws.execute("document.move", json!({"id": before[0], "parent": fid, "index": 5}));
        assert!(res.ok, "{}", res.message);
        assert_eq!(ids(&ws, Some(&fid)), vec![before[0].clone()]);
        assert!(!ws.execute("document.move", json!({"id": fid, "parent": before[0], "index": 0})).ok);
        assert!(!ws.execute("document.move", json!({"id": fid, "parent": fid, "index": 0})).ok);
        assert!(!ws.execute("document.move", json!({"id": before[1], "before": "doc-missing"})).ok);
    }

    #[test]
    fn snapshot_diff_compares_against_current_text() {
        let mut ws = Workspace::demo();
        let id = ws
            .project
            .documents
            .iter()
            .find(|d| d.kind == DocKind::Chapter)
            .map(|d| d.id.clone())
            .unwrap();
        ws.execute("document.snapshot", json!({"id": id, "name":"Before"}));
        let snap = ws.project.document(&id).unwrap().snapshots[0].id.clone();
        ws.execute(
            "document.update",
            json!({"id": id, "text":"A completely different chapter."}),
        );
        let res = ws.execute(
            "snapshot.diff",
            json!({"document_id": id, "id": snap}),
        );
        assert!(res.ok, "{}", res.message);
        assert!(res.data["added"].as_u64().unwrap() > 0);
        assert!(!res.data["lines"].as_array().unwrap().is_empty());
    }

    #[test]
    fn document_picture_changes_size_position_wrapping_and_padding() {
        let mut ws = Workspace::demo();
        let id = ws
            .project
            .documents
            .iter()
            .find(|d| d.kind == DocKind::Chapter)
            .map(|d| d.id.clone())
            .unwrap();
        ws.project.document_mut(&id).unwrap().content.paragraphs.push(portmanteau_core::RichParagraph { parallel: false,
            style_id: "image".into(),
            content: vec![portmanteau_core::InlineContent::Image(portmanteau_core::ImageObject {
                asset_id: "images/a.png".into(),
                width: Some(200.0),
                height: Some(100.0),
                ..Default::default()
            })],
        });
        let at = ws.project.document(&id).unwrap().content.paragraphs.len() - 1;
        let res = ws.execute(
            "document.picture",
            json!({"id": id, "paragraph": at, "width": 100, "align": "right", "wrap": true, "padding": 14, "caption": " Low tide "}),
        );
        assert!(res.ok, "{}", res.message);
        let doc = ws.project.document(&id).unwrap();
        let portmanteau_core::InlineContent::Image(image) = &doc.content.paragraphs[at].content[0] else { panic!() };
        assert_eq!(image.width, Some(100.0));
        assert_eq!(image.height, Some(50.0), "width alone keeps the proportions");
        assert!(image.wrap && image.padding == 14.0 && image.caption == " Low tide ");
        // A centred picture cannot wrap.
        let res = ws.execute("document.picture", json!({"id": id, "paragraph": at, "align": "center"}));
        assert!(res.ok && !res.data["wrap"].as_bool().unwrap());
        // Bad input is refused and changes nothing.
        assert!(!ws.execute("document.picture", json!({"id": id, "paragraph": at, "width": 99999})).ok);
        assert!(!ws.execute("document.picture", json!({"id": id, "paragraph": 0, "align": "left"})).ok);
        assert!(!ws.execute("document.picture", json!({"id": id, "paragraph": at, "align": "sideways"})).ok);
    }

    #[test]
    fn grammar_check_flags_a_wrong_article_and_refuses_other_languages() {
        let mut ws = Workspace::demo();
        let reply = ws.execute("grammar.check", json!({"text": "This is an test.\nAll fine here."}));
        assert!(reply.ok, "{}", reply.message);
        let issues = reply.data["issues"].as_array().unwrap();
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert_eq!(issues[0]["paragraph"], 0);
        assert_eq!(issues[0]["fixes"][0], "a");
        assert!(!ws.execute("grammar.check", json!({"text": "Bonjour", "language": "fr_FR"})).ok);
        assert!(!ws.execute("grammar.check", json!({})).ok);
        assert!(!ws.execute("grammar.check", json!({"id": "nope"})).ok);
    }

    #[test]
    fn statistics_record_report_analyse_and_goals_round_trip() {
        let mut ws = Workspace::demo();
        let id = ws.project.documents.iter().find(|d| d.kind == DocKind::Chapter).map(|d| d.id.clone()).unwrap();
        let hour = format!("{}T10", portmanteau_core::today());
        let before = ws.project.today_words();
        let r = ws.execute("stats.record", json!({"hour": hour, "doc": id, "typing_secs": 300, "reading_secs": 60, "added": 120, "edited": 15, "deleted": 4}));
        assert!(r.ok, "{}", r.message);
        assert_eq!(ws.project.today_words(), before + 120);
        assert!(!ws.execute("stats.record", json!({"hour": "tomorrow"})).ok, "a bad hour is refused");

        let report = ws.execute("stats.activity", json!({}));
        assert!(report.ok);
        assert!(report.data["totals"]["today"]["typing_secs"].as_u64().unwrap() >= 300);
        assert_eq!(report.data["days"].as_array().unwrap().len(), 30);
        assert_eq!(report.data["badges"].as_array().unwrap().len(), 14);
        assert!(report.data["documents"].as_array().unwrap().iter().any(|d| d["id"] == json!(id)));

        let analysis = ws.execute("stats.analysis", json!({}));
        assert!(analysis.ok && analysis.data["words"].as_u64().unwrap() > 100);
        assert!(!ws.execute("stats.analysis", json!({"id": "nope"})).ok);

        let updated = ws.execute("project.update", json!({"goals": {"daily_words": 750, "weekly_minutes": 90, "encouragement": false}}));
        assert!(updated.ok);
        assert_eq!(ws.project.goals.daily_words, 750);
        assert_eq!(ws.project.goals.weekly_minutes, 90);
        assert!(!ws.project.goals.encouragement);
    }

    #[test]
    fn reading_time_alone_does_not_mark_the_project_unsaved() {
        let mut ws = Workspace::demo();
        ws.dirty = false;
        let hour = format!("{}T10", portmanteau_core::today());
        ws.execute("stats.record", json!({"hour": hour, "reading_secs": 30}));
        assert!(!ws.dirty);
        ws.execute("stats.record", json!({"hour": hour, "added": 5}));
        assert!(ws.dirty);
    }

    #[test]
    fn document_picture_remove_takes_the_picture_and_its_empty_paragraph_out() {
        let mut ws = Workspace::demo();
        let id = ws.project.documents.iter().find(|d| d.kind == DocKind::Chapter).map(|d| d.id.clone()).unwrap();
        let doc = ws.project.document_mut(&id).unwrap();
        let before = doc.content.paragraphs.len();
        doc.content.paragraphs.push(portmanteau_core::RichParagraph { parallel: false,
            style_id: "image".into(),
            content: vec![portmanteau_core::InlineContent::Image(portmanteau_core::ImageObject {
                asset_id: "images/a.png".into(),
                ..Default::default()
            })],
        });
        let result = ws.execute("document.picture", json!({"id": id, "paragraph": before, "remove": true}));
        assert!(result.ok, "{}", result.message);
        assert_eq!(ws.project.document(&id).unwrap().content.paragraphs.len(), before);
        let again = ws.execute("document.picture", json!({"id": id, "paragraph": before, "remove": true}));
        assert!(!again.ok, "nothing left to remove");
    }

    #[test]
    fn export_command_writes_a_file() {
        let mut ws = Workspace::demo();
        let dir = std::env::temp_dir().join(portmanteau_core::new_id("api-export"));
        let res = ws.execute(
            "export.run",
            json!({"format":"Fountain","path":dir.display().to_string()}),
        );
        assert!(res.ok, "{}", res.message);
        assert!(ws.last_export.is_some());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_format_can_have_its_own_cover_and_be_reset() {
        let mut ws = Workspace::demo();
        let picture = std::env::temp_dir().join(format!("{}.png", portmanteau_core::new_id("own-cover")));
        std::fs::write(&picture, b"png").unwrap();
        let set = ws.execute("project.set_cover", json!({"path": picture.display().to_string(), "format": "EPUB"}));
        assert!(set.ok, "{}", set.message);
        assert_eq!(ws.project.settings_for(ExportKind::Epub).cover_image, picture.display().to_string());
        assert!(ws.project.cover_image.is_empty(), "the project cover is untouched");
        ws.execute("project.set_cover", json!({"path": "", "format": "EPUB"}));
        assert!(ws.project.settings_for(ExportKind::Epub).cover_image.is_empty());

        let base = ws.project.settings_for(ExportKind::Pdf).font_size;
        assert!(ws.execute("export.settings.update", json!({"format":"PDF","font_size": base + 4.0})).ok);
        let reset = ws.execute("export.settings.reset", json!({"format":"PDF"}));
        assert!(reset.ok, "{}", reset.message);
        assert_eq!(ws.project.settings_for(ExportKind::Pdf).font_size, base);
        let _ = std::fs::remove_file(picture);
    }

    #[test]
    fn export_settings_are_per_format_and_round_trip() {
        let mut ws = Workspace::demo();
        let epub_before = ws.execute("export.settings.get", json!({"format":"EPUB"}));
        assert!(epub_before.ok, "{}", epub_before.message);
        assert_eq!(epub_before.data["kind"], "Epub");
        assert_eq!(epub_before.data["font_size"].as_f64().unwrap(), 12.0);

        let updated = ws.execute(
            "export.settings.update",
            json!({
                "format":"PDF",
                "font_size":15.5,
                "line_spacing":1.9,
                "header_footer":{"page_numbers":false,"number_format":"RomanLower","start_number":3,"different_odd_even":true,"body":{"even":{"header":["{author}","","{title}"]}},"front":{"mode":"none"}},
                "cover_image":"assets/cover.png"
            }),
        );
        assert!(updated.ok, "{}", updated.message);
        assert_eq!(updated.data["font_size"].as_f64().unwrap(), 15.5);
        assert_eq!(updated.data["header_footer"]["page_numbers"], false);
        assert_eq!(updated.data["header_footer"]["number_format"], "RomanLower");
        assert_eq!(updated.data["header_footer"]["body"]["even"]["header"][0], "{author}");
        assert_eq!(updated.data["header_footer"]["front"]["mode"], "None");
        assert_eq!(updated.data["header_footer"]["start_number"], 3);

        assert_eq!(ws.project.settings_for(ExportKind::Pdf).font_size, 15.5);
        assert_eq!(ws.project.settings_for(ExportKind::Pdf).line_spacing, 1.9);
        assert!(!ws.project.settings_for(ExportKind::Pdf).header_footer.page_numbers);
        assert_eq!(
            ws.project.settings_for(ExportKind::Pdf).header_footer.number_format,
            portmanteau_core::NumberFormat::RomanLower
        );
        assert_eq!(
            ws.project.settings_for(ExportKind::Pdf).header_footer.start_number,
            3
        );
        assert_eq!(ws.project.settings_for(ExportKind::Pdf).cover_image, "assets/cover.png");

        let epub_after = ws.execute("export.settings.get", json!({"format":"EPUB"}));
        assert_eq!(epub_after.data, epub_before.data);
        assert_eq!(ws.project.settings_for(ExportKind::Epub).font_size, 12.0);
    }

    #[test]
    fn export_settings_styles_are_per_format() {
        let mut ws = Workspace::demo();
        let epub_before = ws.execute("export.settings.get", json!({"format":"EPUB"}));
        assert!(epub_before.ok, "{}", epub_before.message);
        let epub_body_size = epub_before.data["styles"]["body"]["size"]
            .as_f64()
            .unwrap();
        assert_eq!(epub_body_size, 11.0);

        let updated = ws.execute(
            "export.settings.update",
            json!({"format":"PDF","styles":{"body":{"size":15.0}}}),
        );
        assert!(updated.ok, "{}", updated.message);

        let pdf = ws.execute("export.settings.get", json!({"format":"PDF"}));
        assert_eq!(pdf.data["styles"]["body"]["size"].as_f64().unwrap(), 15.0);
        assert_eq!(ws.project.settings_for(ExportKind::Pdf).styles.body.size, 15.0);

        let epub_after = ws.execute("export.settings.get", json!({"format":"EPUB"}));
        assert_eq!(
            epub_after.data["styles"]["body"]["size"].as_f64().unwrap(),
            epub_body_size,
            "editing PDF styles must not leak into EPUB"
        );
    }

    #[test]
    fn export_commands_reject_unknown_formats() {
        let mut ws = Workspace::demo();
        assert!(!ws.execute("export.settings.get", json!({"format":"BOGUS"})).ok);
        assert!(
            !ws.execute(
                "export.settings.update",
                json!({"format":"BOGUS","font_size":14.0})
            )
            .ok
        );
        assert!(
            !ws.execute(
                "export.run",
                json!({"format":"BOGUS","path":std::env::temp_dir().join("nope").display().to_string()})
            )
            .ok
        );
    }

    #[test]
    fn export_settings_require_a_format() {
        let mut ws = Workspace::demo();
        assert!(!ws.execute("export.settings.get", json!({})).ok);
        assert!(!ws.execute("export.settings.update", json!({})).ok);
    }

    #[test]
    fn style_update_accepts_alignment_and_paragraph_indents() {
        let mut ws = Workspace::demo();
        let updated = ws.execute(
            "style.update",
            json!({
                "body":{"align":"justify","first_line_indent":18,"right_indent":6.5}
            }),
        );
        assert!(updated.ok, "{}", updated.message);
        assert_eq!(updated.data["body"]["align"], "Justify");
        assert_eq!(
            updated.data["body"]["first_line_indent"].as_f64().unwrap(),
            18.0
        );
        assert_eq!(
            updated.data["body"]["right_indent"].as_f64().unwrap(),
            6.5
        );
        assert_eq!(ws.project.styles.body.align, Alignment::Justify);

        let bad = ws.execute("style.update", json!({"body":{"align":"Sideways"}}));
        assert!(!bad.ok);
        assert!(bad.message.to_lowercase().contains("align"), "{}", bad.message);
        assert_eq!(
            ws.project.styles.body.align,
            Alignment::Justify,
            "a rejected update must not change the style"
        );
    }

    #[test]
    fn style_get_and_update_round_trip() {
        let mut ws = Workspace::demo();
        let before = ws.execute("style.get", json!({}));
        assert!(before.ok);
        assert_eq!(before.data["body"]["font"], "");

        let updated = ws.execute(
            "style.update",
            json!({
                "body":{"font":"Georgia","size":12.5,"leading":1.6},
                "character":{"font":"Courier Prime","size":11.5,"leading":1.1,"indent":150.0}
            }),
        );
        assert!(updated.ok, "{}", updated.message);
        assert_eq!(updated.data["body"]["font"], "Georgia");
        assert_eq!(updated.data["body"]["size"].as_f64().unwrap(), 12.5);
        assert_eq!(updated.data["character"]["size"].as_f64().unwrap(), 11.5);
        assert_eq!(updated.data["character"]["indent"].as_f64().unwrap(), 150.0);
        assert_eq!(ws.project.styles.body.size, 12.5);
        assert_eq!(ws.project.styles.character.indent, 150.0);

        let again = ws.execute("style.get", json!({}));
        assert_eq!(again.data, updated.data);
    }

    #[test]
    fn folder_roundtrip_preserves_project() {
        let ws = Workspace::demo();
        let dir = std::env::temp_dir().join(portmanteau_core::new_id("api-folder"));
        storage::save_folder(&ws.project, &dir).expect("save folder");
        assert!(dir.join("project.json").is_file());
        assert!(dir.join("assets").is_dir());
        let reloaded = storage::load_folder(&dir).expect("load folder");
        assert_eq!(
            serde_json::to_string(&ws.project).unwrap(),
            serde_json::to_string(&reloaded).unwrap()
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn titles_and_text_in_other_languages_keep_readable_files_and_survive_a_save() {
        let mut ws = Workspace::demo();
        let made = ws.execute(
            "document.create",
            json!({"title":"Été à Kyoto","kind":"Chapter","medium":"Prose"}),
        );
        assert!(made.ok, "{}", made.message);
        let id = made.data["id"].as_str().expect("id").to_string();
        let body = "Il faisait beau — «ça va» ? 東京の夜\u{2028}second line";
        assert!(ws.execute("document.update", json!({"id": id, "text": body})).ok);
        let dir = std::env::temp_dir().join(portmanteau_core::new_id("api-i18n"));
        ws.save(Some(dir.clone())).expect("save");

        let file = std::fs::read_dir(dir.join("documents"))
            .unwrap()
            .map(|e| e.unwrap().path())
            .find(|p| p.to_string_lossy().contains("été-à-kyoto"))
            .expect("the file name keeps the letters of the title");
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("東京の夜"), "{text}");
        assert!(!text.contains('\u{2028}'), "a paragraph never spans two lines");
        assert!(text.lines().filter(|l| l.contains("style_id")).count() >= 1);

        let reopened = Workspace::open(&dir).expect("open");
        let doc = reopened.project.documents.iter().find(|d| d.id == id).expect("document");
        assert_eq!(doc.title, "Été à Kyoto");
        assert!(doc.content.plain_text().contains("東京の夜"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn project_details_are_set_by_command_and_survive_a_save() {
        let mut ws = Workspace::demo();
        let res = ws.execute(
            "project.update",
            json!({"contact":"Ada Marlowe\nada@example.com","draft_label":"Revised","draft_date":"1 May 2027"}),
        );
        assert!(res.ok, "{}", res.message);
        let info = ws.execute("project.info", json!({}));
        assert_eq!(info.data["contact"], "Ada Marlowe\nada@example.com");
        let dir = std::env::temp_dir().join(portmanteau_core::new_id("api-details"));
        ws.save(Some(dir.clone())).expect("save");
        let reopened = Workspace::open(&dir).expect("open");
        assert_eq!(reopened.project.contact, "Ada Marlowe\nada@example.com");
        assert_eq!(reopened.project.draft_label, "Revised");
        assert_eq!(reopened.project.draft_date, "1 May 2027");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn workspace_saves_and_opens_a_folder() {
        let mut ws = Workspace::demo();
        let dir = std::env::temp_dir().join(portmanteau_core::new_id("api-ws-folder"));
        ws.save(Some(dir.clone())).expect("save workspace");
        assert!(dir.is_dir());
        let reopened = Workspace::open(&dir).expect("open workspace");
        assert_eq!(
            serde_json::to_string(&ws.project).unwrap(),
            serde_json::to_string(&reopened.project).unwrap()
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_document_created_without_a_title_has_an_empty_title_and_a_placeholder_name() {
        let mut ws = Workspace::demo();
        let r = ws.execute("document.create", json!({"kind":"Chapter","medium":"Prose"}));
        assert!(r.ok, "{}", r.message);
        let id = r.data["id"].as_str().unwrap().to_string();
        let doc = ws.project.document(&id).unwrap();
        assert_eq!(doc.title, "");
        assert_eq!(doc.display_title(), "Untitled chapter");
    }

    #[test]
fn a_deleted_document_and_what_was_inside_it_can_be_restored() {
    let mut ws = Workspace::demo();
    let part = ws.project.documents.iter().find(|d| d.title.starts_with("Part One")).unwrap().id.clone();
    let before = ws.project.documents.len();
    let inside = ws.project.descendant_ids(&part).len();
    assert!(inside >= 1);
    let deleted = ws.execute("document.delete", json!({"id": part}));
    assert!(deleted.ok);
    assert_eq!(ws.project.documents.len(), before - inside - 1);
    let removed = deleted.data["removed"].clone();
    assert_eq!(removed.as_array().unwrap().len(), inside + 1);
    let restored = ws.execute("document.restore", json!({"documents": removed.clone()}));
    assert!(restored.ok, "{}", restored.message);
    assert_eq!(ws.project.documents.len(), before);
    assert_eq!(restored.data["ids"][0], json!(part));
    assert_eq!(ws.project.descendant_ids(&part).len(), inside);
    // Restoring twice finds everything already there.
    assert!(!ws.execute("document.restore", json!({"documents": removed})).ok);
    // A folder that is gone: the document goes to the Contents folder instead.
    let chapter = ws.project.descendant_ids(&part)[0].clone();
    let removed_chapter = ws.execute("document.delete", json!({"id": chapter}));
    let removed_part = ws.execute("document.delete", json!({"id": part}));
    assert!(removed_part.ok);
    assert!(ws.execute("document.restore", json!({"documents": removed_chapter.data["removed"]})).ok);
    let draft = ws.project.folder_id("Contents");
    assert_eq!(ws.project.document(&chapter).unwrap().parent, draft);
}

#[test]
fn single_changes_can_be_undone_from_a_snapshot_comparison() {
    let mut ws = Workspace::demo();
    let id = ws.project.documents.iter().find(|d| d.kind == DocKind::Chapter).unwrap().id.clone();
    ws.execute("document.update", json!({"id": id, "text": "One.\nTwo.\nThree."}));
    let snap = ws.execute("document.snapshot", json!({"id": id, "name": "Draft 1"}));
    assert!(snap.ok);
    let snap_id = ws.project.document(&id).unwrap().snapshots[0].id.clone();
    ws.execute("document.update", json!({"id": id, "text": "One.\nTWO!\nThree.\nFour."}));
    let diff = ws.execute("snapshot.diff", json!({"document_id": id, "id": snap_id}));
    assert!(diff.ok);
    assert_eq!(diff.data["changes"], json!(2));
    let hunks: Vec<_> = diff.data["lines"].as_array().unwrap().iter().filter_map(|l| l["hunk"].as_u64()).collect();
    assert_eq!(hunks, vec![0, 0, 1]);
    let snapshots_before = ws.project.document(&id).unwrap().snapshots.len();
    let undone = ws.execute("snapshot.revert", json!({"document_id": id, "id": snap_id, "changes": [0]}));
    assert!(undone.ok, "{}", undone.message);
    assert_eq!(ws.project.document(&id).unwrap().body_text(), "One.\nTwo.\nThree.\nFour.");
    assert_eq!(ws.project.document(&id).unwrap().snapshots.len(), snapshots_before + 1, "the text before is kept");
    assert!(!ws.execute("snapshot.revert", json!({"document_id": id, "id": snap_id, "changes": [9]})).ok);
}

#[test]
fn a_word_picture_is_stored_with_the_project_or_kept_until_the_first_save() {
    use std::io::Write;
    let mut buffer = Vec::new();
    {
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(&mut buffer));
        let options = zip::write::SimpleFileOptions::default();
        zip.start_file("word/document.xml", options).unwrap();
        zip.write_all(br#"<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><w:body><w:p><w:r><w:t>Text</w:t></w:r></w:p><w:p><w:r><w:drawing><wp:inline><wp:extent cx="1270000" cy="1270000"/><a:blip r:embed="rId1"/></wp:inline></w:drawing></w:r></w:p></w:body></w:document>"#).unwrap();
        zip.start_file("word/_rels/document.xml.rels", options).unwrap();
        zip.write_all(br#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/a.png"/></Relationships>"#).unwrap();
        zip.start_file("word/media/a.png", options).unwrap();
        zip.write_all(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 9, 9]).unwrap();
        zip.finish().unwrap();
    }
    let dir = std::env::temp_dir().join(new_id("wordpic"));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("book.docx");
    std::fs::write(&file, &buffer).unwrap();

    // Unsaved project: kept in memory, written by the first save.
    let mut ws = Workspace::demo();
    let done = ws.execute("document.import", json!({"path": file.display().to_string(), "split": false}));
    assert!(done.ok, "{}", done.message);
    assert_eq!(ws.memory_assets.len(), 1);
    assert!(ws.memory_assets[0].0.starts_with("assets/images/imp-"));
    let target = dir.join("saved.portmanteau");
    ws.save(Some(target.clone())).unwrap();
    assert!(std::fs::read_dir(target.join("assets/images")).unwrap().count() == 1);

    // Saved project: written straight into assets/images.
    let mut saved = Workspace::demo();
    saved.save(Some(dir.join("other.portmanteau"))).unwrap();
    assert!(saved.execute("document.import", json!({"path": file.display().to_string(), "split": false})).ok);
    assert_eq!(std::fs::read_dir(dir.join("other.portmanteau/assets/images")).unwrap().count(), 1);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn characters_are_added_from_script_cues_once() {
    let mut ws = Workspace::demo();
    let preview = ws.execute("item.from_cues", json!({"preview": true}));
    assert!(preview.ok);
    let names: Vec<String> = preview.data["characters"].as_array().unwrap().iter().map(|c| c["name"].as_str().unwrap().to_string()).collect();
    assert!(!names.is_empty(), "the demo's scripts have speakers");
    let before = ws.project.items.len();
    let first = ws.execute("item.from_cues", json!({}));
    assert!(first.ok);
    let added = first.data["added"].as_array().unwrap().len();
    assert!(ws.project.items.len() >= before);
    assert!(ws.project.items.len() - before == added);
    // Again: nothing new, and names that already exist (any case) are not repeated.
    let again = ws.execute("item.from_cues", json!({}));
    assert_eq!(again.data["added"].as_array().unwrap().len(), 0);
    let nothing = ws.execute("item.from_cues", json!({"documents": []}));
    assert_eq!(nothing.data["found"], json!(0));
}

#[test]
fn a_manuscript_can_be_imported_from_its_bytes_and_name_without_a_path() {
    use base64::Engine;
    let fountain = "Title: Tidewrack\nAuthor: Ada Marlowe\n\nINT. HARBOR - DAWN\n\nMARA\nWe missed the tide.\n";
    let encoded = base64::engine::general_purpose::STANDARD.encode(fountain);
    let mut ws = Workspace::demo();
    let before = ws.project.documents.len();
    let preview = ws.execute("document.import_preview", json!({"data": encoded, "name": "Tidewrack.fountain"}));
    assert!(preview.ok, "{}", preview.message);
    assert_eq!(ws.project.documents.len(), before, "a preview adds nothing");
    let done = ws.execute("document.import", json!({"data": encoded, "name": "Tidewrack.fountain"}));
    assert!(done.ok, "{}", done.message);
    assert_eq!(ws.project.documents.len(), before + 1);
    // Bad data and a missing name are refused, not guessed at.
    assert!(!ws.execute("document.import", json!({"data": "!!not base64!!", "name": "x.fountain"})).ok);
    assert!(!ws.execute("document.import", json!({"data": encoded})).ok, "no name, no format to go by");
}

#[test]
fn an_import_can_go_into_a_sub_folder() {
    let mut ws = Workspace::demo();
    let draft = ws.project.folder_id("Contents").unwrap();
    let part = ws.execute("document.create", json!({"parent": draft, "title": "Act One", "kind": "Folder"}));
    assert!(part.ok, "{}", part.message);
    let part_id = part.data["id"].as_str().unwrap().to_string();
    let done = ws.execute(
        "document.import",
        json!({"text": "INT. ROOM - DAY\n\nOne.\n\nEXT. STREET - DAY\n\nTwo.\n", "format": "fountain", "parent": part_id}),
    );
    assert!(done.ok, "{}", done.message);
    let inside = ws.project.children(Some(&part_id));
    assert_eq!(inside.len(), 2, "both scenes landed in the sub-folder");
    assert_eq!(inside[0].title, "INT. ROOM - DAY");
}

#[test]
    fn set_cover_keeps_a_copy_in_a_saved_project_and_clears_with_an_empty_path() {
        let dir = std::env::temp_dir().join(portmanteau_core::new_id("set-cover"));
        std::fs::create_dir_all(&dir).unwrap();
        let picture = dir.join("front.jpg");
        std::fs::write(&picture, b"JPGDATA").unwrap();
        let mut ws = Workspace::new_project("Covered", ProjectKind::Novel);

        // Unsaved: points at the file where it is.
        let r = ws.execute("project.set_cover", json!({"path": picture.display().to_string()}));
        assert!(r.ok, "{}", r.message);
        assert_eq!(ws.project.cover_image, picture.display().to_string());

        // Saved: the project keeps its own copy.
        let folder = dir.join("book.portmanteau");
        let saved = ws.execute("project.save", json!({"path": folder.display().to_string()}));
        assert!(saved.ok, "{}", saved.message);
        let r = ws.execute("project.set_cover", json!({"path": picture.display().to_string()}));
        assert!(r.ok, "{}", r.message);
        assert_eq!(ws.project.cover_image, "assets/images/cover.jpg");
        assert_eq!(std::fs::read(folder.join("assets/images/cover.jpg")).unwrap(), b"JPGDATA");

        assert!(!ws.execute("project.set_cover", json!({"path": dir.join("x.txt").display().to_string()})).ok);
        assert!(!ws.execute("project.set_cover", json!({"path": dir.join("missing.png").display().to_string()})).ok);
        assert!(ws.execute("project.set_cover", json!({"path": ""})).ok);
        assert!(ws.project.cover_image.is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_style_change_reaches_a_format_with_its_own_settings() {
        let mut ws = Workspace::demo();
        assert!(ws.execute("export.settings.update", json!({"format":"PDF","styles":{"body":{"size":14}}})).ok);
        let edit = json!({"sheet":"prose","id":"body","format":{"border_left":true,"size":10}});
        assert!(ws.execute("style.edit", edit).ok);
        let pdf = ws.project.settings_for(ExportKind::Pdf).styles.body;
        assert!(pdf.border_left, "a setting the format never changed follows the style");
        assert_eq!(pdf.size, 14.0, "the format's own size stays");
    }


    #[test]
    fn a_new_project_opens_with_a_blank_page_in_contents() {
        for (kind, doc_kind) in [("Novel", DocKind::Chapter), ("Film", DocKind::Scene), ("Theatre", DocKind::Scene)] {
            let mut ws = Workspace::demo();
            assert!(ws.execute("project.new", json!({"title": "New", "kind": kind})).ok);
            let contents = ws.project.folder_id("Contents");
            let pages = ws.project.children(contents.as_deref());
            assert_eq!(pages.len(), 1, "{kind}");
            assert_eq!(pages[0].kind, doc_kind);
            assert_eq!(pages[0].medium, ws.project.kind.default_medium());
            if pages[0].medium.is_script() {
                let heading = portmanteau_core::rich_text::script_style_id(portmanteau_core::ElementKind::SceneHeading);
                assert_eq!(pages[0].content.paragraphs[0].style_id, heading);
            }
        }
    }

    #[test]
    fn a_first_page_keeps_its_title_and_styles() {
        let mut ws = Workspace::demo();
        let page = json!({"title": "Scene 1", "paragraphs": [{"style": "transition", "text": "FADE IN:"}, {"style": "action", "text": "Action..."}]});
        assert!(ws.execute("project.new", json!({"title": "New", "kind": "Film", "first_page": page})).ok);
        let contents = ws.project.folder_id("Contents");
        let doc = ws.project.children(contents.as_deref())[0];
        assert_eq!(doc.title, "Scene 1");
        assert_eq!(doc.content.paragraphs.len(), 2);
        assert_eq!(doc.content.paragraphs[0].style_id, "transition");
        assert_eq!(doc.content.paragraphs[1].plain_text(), "Action...");
    }

    #[test]
    fn compiled_files_go_into_the_project_folder_and_survive_saving() {
        let dir = std::env::temp_dir().join(format!("pm-exports-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut ws = Workspace::demo();
        let unsaved = ws.execute("export.run", json!({"format":"Markdown"}));
        assert!(!unsaved.ok, "nowhere to put it yet: {}", unsaved.message);
        let folder = dir.join("Book.portmanteau");
        ws.save(Some(folder.clone())).unwrap();
        let done = ws.execute("export.run", json!({"format":"Markdown"}));
        assert!(done.ok, "{}", done.message);
        // The demo holds a book and scripts, so each kind is a file of its own.
        let files: Vec<PathBuf> = done.data["files"].as_array().unwrap().iter().map(|f| PathBuf::from(f.as_str().unwrap())).collect();
        assert!(files.len() > 1, "{files:?}");
        assert!(files.iter().all(|f| f.starts_with(folder.join("exports")) && f.is_file()), "{files:?}");
        let written = files[0].clone();
        let relative = ws.execute("export.run", json!({"format":"Markdown","path":"drafts","scope":"prose"}));
        assert!(PathBuf::from(relative.data["path"].as_str().unwrap()).starts_with(folder.join("drafts")));
        ws.save(None).unwrap();
        assert!(written.is_file(), "saving keeps the compiled files");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ignored_words_belong_to_the_project() {
        let mut ws = Workspace::demo();
        let check = |ws: &mut Workspace| ws.execute("spell.check", json!({"text": "A zorbatrixqx word."})).data["count"].as_u64().unwrap();
        assert_eq!(check(&mut ws), 1);
        assert!(ws.execute("spell.ignore", json!({"word": "zorbatrixqx"})).ok);
        assert_eq!(check(&mut ws), 0);
        assert_eq!(ws.project.ignored_words, ["zorbatrixqx"]);
        // It is part of the project file, so it survives a save and a reopen.
        let json = serde_json::to_string(&ws.project).unwrap();
        let back: portmanteau_core::Project = serde_json::from_str(&json).unwrap();
        assert_eq!(back.ignored_words, ["zorbatrixqx"]);
    }
    #[test]
    fn a_document_splits_at_a_heading_and_merges_back() {
        let mut ws = Workspace::demo();
        let chapter = ws.execute("document.create", json!({"title": "One", "kind": "Chapter", "medium": "Prose"})).data["id"].as_str().unwrap().to_string();
        ws.execute("document.update", json!({"id": chapter, "text": "First.\nSecond.\nThird."}));
        assert!(!ws.execute("document.split", json!({"id": chapter, "paragraph": 0})).ok, "the first paragraph cannot start a new document");
        let split = ws.execute("document.split", json!({"id": chapter, "paragraph": 2}));
        assert!(split.ok, "{}", split.message);
        let second = split.data["id"].as_str().unwrap().to_string();
        let text = |ws: &Workspace, id: &str| ws.project.document(id).unwrap().content.plain_text();
        assert_eq!(text(&ws, &chapter), "First.\nSecond.");
        assert_eq!(text(&ws, &second), "Third.");
        assert_eq!(ws.project.document(&second).unwrap().title, "Third.");
        let order: Vec<&str> = ws.project.children(ws.project.document(&chapter).unwrap().parent.as_deref()).iter().map(|d| d.id.as_str()).collect();
        let at = order.iter().position(|d| *d == chapter).unwrap();
        assert_eq!(order[at + 1], second, "the new document follows the original");
        let merged = ws.execute("document.merge", json!({"id": second}));
        assert!(merged.ok, "{}", merged.message);
        assert_eq!(merged.data["paragraph"], 2);
        assert_eq!(text(&ws, &chapter), "First.\nSecond.\nThird.");
        assert!(ws.project.document(&second).is_none());
        assert!(!ws.project.document(&chapter).unwrap().snapshots.is_empty(), "the merge is undoable from a snapshot");
    }
    #[test]
    fn a_checkpoint_can_be_compared_with_the_project() {
        let mut ws = Workspace::demo();
        let chapter = ws.execute("document.create", json!({"title": "One", "kind": "Chapter"})).data["id"].as_str().unwrap().to_string();
        ws.execute("document.update", json!({"id": chapter, "text": "Before."}));
        let cp = ws.execute("project.checkpoint", json!({"label": "start"})).data["id"].as_str().unwrap().to_string();
        ws.execute("document.update", json!({"id": chapter, "text": "Before.\nAfter."}));
        let fresh = ws.execute("document.create", json!({"title": "Two", "kind": "Chapter"})).data["id"].as_str().unwrap().to_string();
        let diff = ws.execute("checkpoint.diff", json!({"id": cp, "document": chapter}));
        assert!(diff.ok, "{}", diff.message);
        let states: Vec<(&str, &str)> = diff.data["documents"].as_array().unwrap().iter().map(|d| (d["id"].as_str().unwrap(), d["state"].as_str().unwrap())).collect();
        assert!(states.contains(&(chapter.as_str(), "changed")) && states.contains(&(fresh.as_str(), "added")));
        assert_eq!(diff.data["added"], 1);
        assert!(!ws.execute("checkpoint.diff", json!({"id": "nope"})).ok);
    }
    #[test]
    fn a_project_keeps_its_own_label_list() {
        let mut ws = Workspace::demo();
        assert!(ws.project.labels.contains(&"Opening".to_string()), "a new project starts with the usual labels");
        assert!(ws.execute("project.update", json!({"labels": [" Cliffhanger ", "cliffhanger", "", "Flashback"]})).ok);
        assert_eq!(ws.project.labels, ["Cliffhanger", "Flashback"]);
        assert_eq!(ws.execute("project.info", json!({})).data["labels"], json!(["Cliffhanger", "Flashback"]));
    }
    /// A new chapter holding these paragraphs.
    fn commented_chapter(ws: &mut Workspace, paragraphs: &[&str]) -> String {
        let id = ws.execute("document.create", json!({"title": "One", "kind": "Chapter"})).data["id"].as_str().unwrap().to_string();
        let paragraphs: Vec<Value> = paragraphs.iter().map(|t| json!({"style_id": "body", "content": [{"type": "text", "text": t}]})).collect();
        assert!(ws.execute("document.update", json!({"id": id, "content": {"paragraphs": paragraphs}})).ok);
        id
    }

    fn add_comment(ws: &mut Workspace, id: &str, passage: &str, text: &str) -> String {
        let all = ws.project.document(id).unwrap().content.editor_text();
        let start = all[..all.find(passage).expect("passage")].chars().count();
        let reply = ws.execute("comment.add", json!({"id": id, "start": start, "end": start + passage.chars().count(), "text": text}));
        assert!(reply.ok, "{}", reply.message);
        reply.data["id"].as_str().unwrap().to_string()
    }

    fn comments_of(ws: &mut Workspace, id: &str) -> Vec<Value> {
        ws.execute("comment.list", json!({"id": id})).data.as_array().unwrap().clone()
    }

    #[test]
    fn comments_ride_on_the_text_and_are_listed() {
        let mut ws = Workspace::demo();
        let chapter = commented_chapter(&mut ws, &["Été 🌊 worrying end."]);
        let comment = add_comment(&mut ws, &chapter, "worrying", "Check this word");
        add_comment(&mut ws, &chapter, "rrying end", "Overlaps the first");
        let listed = comments_of(&mut ws, &chapter);
        assert_eq!(listed.len(), 2);
        assert_eq!((listed[0]["id"].as_str(), listed[0]["start"].as_u64(), listed[0]["end"].as_u64()), (Some(comment.as_str()), Some(6), Some(14)));
        assert_eq!(listed[0]["passage"], "worrying");
        assert_eq!(listed[1]["passage"], "rrying end");
        // Comment text is never part of the text that exports or counts.
        let doc = ws.project.document(&chapter).unwrap();
        assert_eq!(doc.content.plain_text(), "Été 🌊 worrying end.");
        assert_eq!(doc.words(), 3);
        let dir = std::env::temp_dir().join(format!("pm-comments-{}", std::process::id()));
        let out = ws.execute("export.run", json!({"format": "TXT", "path": dir.display().to_string()}));
        assert!(out.ok, "{}", out.message);
        let all: String = std::fs::read_dir(&dir).unwrap().flatten().map(|e| std::fs::read_to_string(e.path()).unwrap()).collect();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(all.contains("worrying end") && !all.contains("Check this word"), "{all}");

        assert!(ws.execute("comment.reply", json!({"id": chapter, "comment": comment, "text": "Done"})).ok);
        assert!(ws.execute("comment.update", json!({"id": chapter, "comment": comment, "resolved": true})).ok);
        let listed = comments_of(&mut ws, &chapter);
        assert_eq!(listed[0]["replies"][0]["text"], "Done");
        assert_eq!(listed[0]["resolved"], true);
        let rows = ws.execute("document.list", json!({})).data;
        assert_eq!(rows.as_array().unwrap().iter().find(|r| r["id"] == chapter.as_str()).unwrap()["open_comments"], 1);
        assert!(ws.execute("comment.delete", json!({"id": chapter, "comment": comment})).ok);
        assert_eq!(comments_of(&mut ws, &chapter).len(), 1);
        for bad in [json!({"id": chapter, "start": 0, "end": 0, "text": "x"}), json!({"id": chapter, "start": 0, "end": 999, "text": "x"}), json!({"id": chapter, "start": 0, "end": 3, "text": "  "})] {
            assert!(!ws.execute("comment.add", bad).ok);
        }
    }

    #[test]
    fn a_comment_can_cross_paragraphs_and_is_kept_when_its_passage_goes() {
        let mut ws = Workspace::demo();
        let chapter = commented_chapter(&mut ws, &["The first line.", "The second line."]);
        add_comment(&mut ws, &chapter, "line.\nThe", "Across");
        assert_eq!(comments_of(&mut ws, &chapter)[0]["passage"], "line.\nThe");
        // The editor saves the text without the passage: the comment is detached, not lost.
        let content = json!({"paragraphs": [{"style_id": "body", "content": [{"type": "text", "text": "Other words."}]}]});
        assert!(ws.execute("document.update", json!({"id": chapter, "content": content})).ok);
        let listed = comments_of(&mut ws, &chapter);
        assert_eq!((listed[0]["attached"].as_bool(), listed[0]["quote"].as_str()), (Some(false), Some("line.\nThe")));
        // An id with no record (a comment deleted while the editor still held it) is dropped on save.
        let content = json!({"paragraphs": [{"style_id": "body", "content": [{"type": "text", "text": "Other words.", "comments": ["cmt-gone"]}]}]});
        assert!(ws.execute("document.update", json!({"id": chapter, "content": content})).ok);
        assert!(ws.project.document(&chapter).unwrap().content.comment_ranges().is_empty());
    }

    #[test]
    fn comments_follow_split_merge_and_snapshots() {
        let mut ws = Workspace::demo();
        let chapter = commented_chapter(&mut ws, &["Alpha one.", "Beta two."]);
        let stays = add_comment(&mut ws, &chapter, "Alpha", "a");
        let moves = add_comment(&mut ws, &chapter, "two", "b");
        let spans = add_comment(&mut ws, &chapter, "one.\nBeta", "c");
        let new = ws.execute("document.split", json!({"id": chapter, "paragraph": 1})).data["id"].as_str().unwrap().to_string();
        let ids = |ws: &mut Workspace, id: &str| comments_of(ws, id).iter().map(|c| c["id"].as_str().unwrap().to_string()).collect::<Vec<_>>();
        assert_eq!(ids(&mut ws, &chapter), [stays.clone(), spans.clone()]);
        assert_eq!(ids(&mut ws, &new), [moves.clone()]);
        assert_eq!(comments_of(&mut ws, &new)[0]["passage"], "two");
        assert!(ws.project.document(&new).unwrap().content.comment_ranges().iter().all(|r| r.0 == moves));
        assert!(ws.execute("document.merge", json!({"id": new})).ok);
        assert_eq!(ids(&mut ws, &chapter), [stays.clone(), spans.clone(), moves.clone()]);
        // A snapshot holds only text: ids of comments deleted since do not come back.
        assert!(ws.execute("document.snapshot", json!({"id": chapter, "name": "s"})).ok);
        let snap = ws.project.document(&chapter).unwrap().snapshots[0].id.clone();
        assert!(ws.execute("comment.delete", json!({"id": chapter, "comment": stays})).ok);
        assert!(ws.execute("snapshot.restore", json!({"document_id": chapter, "id": snap})).ok);
        assert!(ws.project.document(&chapter).unwrap().content.comment_ranges().iter().all(|r| r.0 != stays));
    }

    /// A project with a marker word in every private place, and the chapter to share.
    fn secretive() -> (Workspace, String) {
        use portmanteau_core::*;
        let mut ws = Workspace::demo();
        let chapter = commented_chapter(&mut ws, &["The shared chapter text."]);
        add_comment(&mut ws, &chapter, "shared", "zzcomment");
        let comment = ws.project.document(&chapter).unwrap().comments[0].id.clone();
        ws.execute("comment.reply", json!({"id": chapter, "comment": comment, "text": "zzreply"}));
        let other = commented_chapter(&mut ws, &["zzunselected words"]);
        ws.execute("document.update", json!({"id": other, "title": "zzothertitle"}));
        ws.execute("document.update", json!({"id": chapter, "synopsis": "zzsynopsis", "notes": "zznotes", "label": "zzlabel", "status": "zzstatus"}));
        ws.execute("document.snapshot", json!({"id": chapter, "name": "zzsnapshot"}));
        ws.execute("research.add", json!({"title": "zzresearch", "body": "zzresearchbody", "kind": "Note", "source": "zzsource"}));
        ws.execute("item.add", json!({"kind": "Character", "title": "zzitem", "notes": "zzitemnotes", "tags": ["zztag"]}));
        ws.execute("project.update", json!({"logline": "zzlogline", "contact": "zzcontact", "genre": "zzgenre", "labels": ["zzprojectlabel"], "draft_label": "zzdraft"}));
        ws.execute("project.checkpoint", json!({"label": "zzcheckpoint"}));
        ws.execute("stats.record", json!({"hour": "2026-11-26T14", "doc": chapter, "typing_secs": 4242, "added": 4343}));
        ws.project.ignored_words.push("zzignored".into());
        ws.project.export.output_path = "zzexportpath".into();
        ws.project.export.cover_image = "zzcoverpath".into();
        ws.project.cover_image = "assets/images/zzcover.png".into();
        ws.project.formats.push(ws.project.export.clone());
        ws.memory_assets.push(("assets/images/zzunused.png".into(), b"zzpicturebytes".to_vec()));
        ws.project.reviews.push(ReviewRecord { reader: "zzotherreader".into(), id: "review-1".into(), base: "zzbase".into(), ..Default::default() });
        (ws, chapter)
    }

    /// Every file name and every file's text in a zip.
    fn unzipped(bytes: &[u8]) -> String {
        use std::io::Read;
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        let mut all = String::new();
        for i in 0..zip.len() {
            let mut file = zip.by_index(i).unwrap();
            all.push_str(&file.name().unwrap());
            let mut data = Vec::new();
            file.read_to_end(&mut data).unwrap();
            all.push_str(&String::from_utf8_lossy(&data));
        }
        all
    }

    #[test]
    fn a_review_copy_of_chapters_holds_nothing_private() {
        let (ws, chapter) = secretive();
        for can_edit in [false, true] {
            let (bytes, record) = ws.review_zip_bytes(&json!({"reader": "Sam", "documents": [chapter], "can_edit": can_edit})).unwrap();
            let all = unzipped(&bytes);
            assert!(!all.contains("zz"), "private text got into the copy: {}", &all[all.find("zz").unwrap().saturating_sub(200)..][..300.min(all.len())]);
            assert!(!all.contains("4343"), "writing statistics got in");
            assert!(all.contains("The shared chapter text."));
            assert_eq!(record.documents, vec![chapter.clone()]);
            assert_eq!(record.base.is_empty(), !can_edit);
            let copy = Workspace::from_zip_bytes(&bytes).unwrap();
            assert_ne!(copy.project.id, ws.project.id);
            assert_eq!(copy.project.review.as_ref().unwrap().project_id, ws.project.id);
            assert_eq!(copy.project.documents.iter().filter(|d| d.title == "Contents").count(), 1);
        }
    }

    #[test]
    fn a_whole_project_copy_leaves_out_history_and_other_readers() {
        let (mut ws, chapter) = secretive();
        // A comment that came from another reader must not be passed on.
        ws.project.document_mut(&chapter).unwrap().comments[0].review_id = Some("review-1".into());
        let (bytes, _) = ws.review_zip_bytes(&json!({"reader": "Sam", "whole": true, "can_edit": true})).unwrap();
        let all = unzipped(&bytes);
        for kept in ["zzsynopsis", "zznotes", "zzresearchbody", "zzitemnotes", "zzunselected"] {
            assert!(all.contains(kept), "{kept} is part of the project");
        }
        for private in ["zzsnapshot", "zzcheckpoint", "4343", "zzotherreader", "zzbase", "zzexportpath", "zzcomment", "zzreply"] {
            assert!(!all.contains(private), "{private} must stay at home");
        }
    }

    #[test]
    fn a_review_copy_is_recorded_only_when_written_and_survives_saving() {
        let (mut ws, chapter) = secretive();
        ws.project.reviews.clear();
        assert!(!ws.execute("review.create", json!({"reader": " ", "documents": [chapter], "path": "/tmp/nowhere.zip"})).ok);
        assert!(ws.project.reviews.is_empty());
        let dir = std::env::temp_dir().join(format!("pm-review-{}", std::process::id()));
        let zip = dir.join("copy.zip");
        let reply = ws.execute("review.create", json!({"reader": "Sam", "documents": [chapter], "can_edit": true, "path": zip.display().to_string()}));
        assert!(reply.ok, "{}", reply.message);
        let base = ws.project.reviews[0].base.clone();
        assert!(!base.is_empty());
        let folder = dir.join("p.portmanteau");
        ws.save(Some(folder.clone())).unwrap();
        assert_eq!(Workspace::open(&folder).unwrap().project.reviews[0].base, base);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A copy of `chapter` opened as `reader` would.
    fn copy_for(ws: &mut Workspace, chapter: &str, reader: &str) -> Workspace {
        let (bytes, record) = ws.review_zip_bytes(&json!({"reader": reader, "documents": [chapter]})).unwrap();
        ws.keep_review(record);
        Workspace::from_zip_bytes(&bytes).unwrap()
    }

    fn sent_back(copy: &Workspace) -> Value {
        use base64::Engine;
        json!({"data": base64::engine::general_purpose::STANDARD.encode(review::comments_file(&copy.project).unwrap())})
    }

    #[test]
    fn attached_files_come_back_with_an_edited_copy() {
        let dir = std::env::temp_dir().join(portmanteau_core::new_id("api-attach"));
        std::fs::create_dir_all(&dir).unwrap();
        for name in ["old.pdf", "map.pdf"] {
            std::fs::write(dir.join(name), name).unwrap();
        }
        let mut ws = Workspace::demo();
        ws.save(Some(dir.join("mine.portmanteau"))).unwrap();
        let chapter = commented_chapter(&mut ws, &["Text."]);
        let note = ws.execute("research.add", json!({"title": "Tides", "body": "Old"})).data["id"].as_str().unwrap().to_string();
        let (bytes, record) = ws.review_zip_bytes(&json!({"reader": "Sam", "documents": [chapter], "can_edit": true, "whole": true})).unwrap();
        ws.keep_review(record);
        let mut sam = Workspace::from_zip_bytes(&bytes).unwrap();
        sam.save(Some(dir.join("theirs.portmanteau"))).unwrap();
        let new = sam.execute("research.add", json!({"title": "Harbour", "body": "New"})).data["id"].as_str().unwrap().to_string();
        for (id, file) in [(&note, "old.pdf"), (&new, "map.pdf")] {
            let done = sam.execute("research.attach", json!({"id": id, "path": dir.join(file).display().to_string()}));
            assert!(done.ok, "{}", done.message);
        }
        let back = returned(&sam);
        let proposal = ws.execute("review.changes", back.clone());
        let ids: Vec<Value> = proposal.data["changes"].as_array().unwrap().iter().map(|c| c["id"].clone()).collect();
        let mut apply = back;
        apply["accept"] = json!(ids);
        let applied = ws.execute("review.apply", apply);
        assert!(applied.ok, "{}", applied.message);
        for (id, file) in [(&note, "old.pdf"), (&new, "map.pdf")] {
            assert_eq!(ws.project.document(id).unwrap().research.as_ref().unwrap().attachments, [file]);
            assert_eq!(std::fs::read_to_string(ws.research_file_path(id, file).expect("the file")).unwrap(), file);
        }
        // Left out on request: neither listed in the copy nor inside it.
        for (wanted, held) in [(true, 2), (false, 0)] {
            let (bytes, _) = ws.review_zip_bytes(&json!({"reader": "Kim", "can_edit": true, "whole": true, "attachments": wanted})).unwrap();
            let unpacked = archive::unpack_zip(&bytes).unwrap();
            assert_eq!(unpacked.assets.iter().filter(|(p, _)| p.starts_with("assets/research/")).count(), held);
            assert_eq!(unpacked.project.documents.iter().flat_map(|d| d.research.iter().flat_map(|r| &r.attachments)).count(), held);
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_shared_project_takes_no_leftover_files_and_hides_no_change() {
        let mut ws = Workspace::demo();
        let chapter = commented_chapter(&mut ws, &["The tide went out."]);
        ws.memory_assets.push(("assets/images/deleted-long-ago.png".into(), vec![1]));
        let (bytes, record) = ws.review_zip_bytes(&json!({"reader": "Sam", "documents": [chapter], "can_edit": true, "whole": true})).unwrap();
        assert!(archive::unpack_zip(&bytes).unwrap().assets.iter().all(|(p, _)| !p.contains("deleted-long-ago")));
        ws.keep_review(record);

        // A link slipped onto unchanged words, and a word made italic, are both said.
        let mut sam = Workspace::from_zip_bytes(&bytes).unwrap();
        let mut content = sam.project.document(&chapter).unwrap().content.clone();
        let InlineContent::Text(run) = &mut content.paragraphs[0].content[0] else { panic!("text") };
        run.link = Some("https://example.com/x".into());
        sam.project.document_mut(&chapter).unwrap().content = content.clone();
        let proposal = ws.execute("review.changes", returned(&sam));
        let change = &proposal.data["changes"][0];
        assert!(change["after"].as_str().unwrap().contains("<https://example.com/x>"), "{change}");
        assert_eq!(change["formatting"], false);

        let InlineContent::Text(run) = &mut content.paragraphs[0].content[0] else { panic!("text") };
        run.link = None;
        run.marks.push(InlineMark::Italic);
        sam.project.document_mut(&chapter).unwrap().content = content;
        let proposal = ws.execute("review.changes", returned(&sam));
        assert_eq!(proposal.data["changes"][0]["formatting"], true, "{}", proposal.data);
    }

    #[test]
    fn a_reader_gets_their_own_conversations_back_and_nobody_elses() {
        let mut ws = Workspace::demo();
        ws.project.author = "Ada".into();
        let chapter = commented_chapter(&mut ws, &["The tide went out.", "It did not come back."]);
        let mut sam = copy_for(&mut ws, &chapter, "Sam");
        let mut kim = copy_for(&mut ws, &chapter, "Kim");
        let asked = add_comment(&mut sam, &chapter, "tide", "Which tide?");
        add_comment(&mut kim, &chapter, "back", "Lovely");
        assert!(ws.execute("review.import", sent_back(&sam)).ok);
        assert!(ws.execute("review.import", sent_back(&kim)).ok);
        ws.execute("comment.reply", json!({"id": chapter, "comment": asked, "text": "The spring one."}));
        let note = add_comment(&mut ws, &chapter, "went", "Note to self");

        // Someone else's words: a reply in Sam's thread, and a comment from a Word editor.
        let other = add_comment(&mut ws, &chapter, "out", "From Word");
        let comments = &mut ws.project.document_mut(&chapter).unwrap().comments;
        comments.iter_mut().find(|c| c.id == other).unwrap().author = "Bob".into();
        let mut reply = portmanteau_core::Reply::new("Only Kim says this");
        reply.author = "Kim".into();
        comments.iter_mut().find(|c| c.id == asked).unwrap().replies.push(reply);
        let (bytes, _) = ws.review_zip_bytes(&json!({"reader": "Sam", "documents": [chapter], "own_comments": true})).unwrap();
        let copy = Workspace::from_zip_bytes(&bytes).unwrap();
        let all = serde_json::to_string(&copy.project).unwrap();
        assert!(!all.contains("Only Kim says this") && !all.contains("From Word") && !all.contains("Bob"), "{all}");
        ws.execute("comment.delete", json!({"id": chapter, "comment": other}));
        ws.project.document_mut(&chapter).unwrap().comments.iter_mut().find(|c| c.id == asked).unwrap().replies.retain(|r| r.author != "Kim");

        // The next round, typing the name a little differently.
        let mut again = copy_for(&mut ws, &chapter, "sam ");
        let held = comments_of(&mut again, &chapter);
        assert_eq!(held.len(), 1, "{held:?}");
        assert_eq!((held[0]["author"].as_str(), held[0]["passage"].as_str()), (Some(""), Some("tide")));
        assert_eq!(held[0]["replies"][0]["author"], "Ada");

        // In the copy, what arrived can only be answered; the writer's decisions stay the writer's.
        for (command, extra) in [("comment.delete", json!({})), ("comment.update", json!({"text": "Changed"})), ("comment.update", json!({"resolved": true}))] {
            let mut payload = json!({"id": chapter, "comment": asked});
            payload.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
            assert!(!again.execute(command, payload).ok, "{command}");
        }
        assert_eq!((held[0]["can_change"].as_bool(), held[0]["can_resolve"].as_bool()), (Some(false), Some(false)));
        let fresh = add_comment(&mut again, &chapter, "out", "Typo here");
        assert!(again.execute("comment.update", json!({"id": chapter, "comment": fresh, "text": "Typo here!"})).ok);
        assert!(again.execute("comment.delete", json!({"id": chapter, "comment": fresh})).ok);
        again.execute("comment.reply", json!({"id": chapter, "comment": asked, "text": "Thought so."}));
        let back = ws.execute("review.import", sent_back(&again));
        assert_eq!((back.data["added"].as_u64(), back.data["updated"].as_u64()), (Some(0), Some(1)), "{}", back.message);
        let listed = comments_of(&mut ws, &chapter);
        assert_eq!(listed.len(), 3);
        let thread = listed.iter().find(|c| c["id"] == asked.as_str()).unwrap();
        let replies: Vec<(&str, &str)> = thread["replies"].as_array().unwrap().iter().map(|r| (r["author"].as_str().unwrap(), r["text"].as_str().unwrap())).collect();
        assert_eq!(replies, [("", "The spring one."), ("sam", "Thought so.")]);

        // The writer's own go only when asked for, and one deleted meanwhile stays deleted.
        let (bytes, record) = ws.review_zip_bytes(&json!({"reader": "Sam", "documents": [chapter], "own_comments": true})).unwrap();
        ws.keep_review(record);
        let with_notes = Workspace::from_zip_bytes(&bytes).unwrap();
        assert!(with_notes.project.document(&chapter).unwrap().comments.iter().any(|c| c.id == note && c.author == "Ada"));
        ws.execute("comment.delete", json!({"id": chapter, "comment": note}));
        assert!(ws.execute("review.import", sent_back(&with_notes)).ok);
        assert!(comments_of(&mut ws, &chapter).iter().all(|c| c["id"] != note.as_str()));

        // A copy they may change carries the conversation without looking like a change.
        let (bytes, record) = ws.review_zip_bytes(&json!({"reader": "Sam", "documents": [chapter], "can_edit": true})).unwrap();
        ws.keep_review(record);
        let editor = Workspace::from_zip_bytes(&bytes).unwrap();
        let proposal = ws.execute("review.changes", returned(&editor));
        assert!(proposal.ok, "{}", proposal.message);
        assert_eq!(proposal.data["changes"].as_array().unwrap().len(), 0, "{}", proposal.data);
    }

    #[test]
    fn comments_come_home_from_two_readers_and_only_once() {
        let mut ws = Workspace::demo();
        let chapter = commented_chapter(&mut ws, &["The tide went out.", "It did not come back."]);
        let mut sam = copy_for(&mut ws, &chapter, "Sam");
        let mut kim = copy_for(&mut ws, &chapter, "Kim");
        let first = add_comment(&mut sam, &chapter, "tide", "Which tide?");
        add_comment(&mut kim, &chapter, "tide", "Lovely");

        // The author adds a paragraph above while the readers are reading.
        let mut doc = ws.execute("document.get", json!({"id": chapter})).data["content"].clone();
        doc["paragraphs"].as_array_mut().unwrap().insert(0, json!({"style_id": "body", "content": [{"type": "text", "text": "A new opening."}]}));
        assert!(ws.execute("document.update", json!({"id": chapter, "content": doc})).ok);

        let revision = ws.revision;
        let done = ws.execute("review.import", sent_back(&sam));
        assert!(done.ok, "{}", done.message);
        assert!(ws.revision > revision, "open windows must hear of it");
        assert_eq!((done.data["added"].as_u64(), done.data["detached"].as_u64()), (Some(1), Some(0)));
        assert!(ws.execute("review.import", sent_back(&kim)).ok);
        let listed = comments_of(&mut ws, &chapter);
        assert_eq!(listed.iter().map(|c| (c["author"].as_str().unwrap(), c["passage"].as_str().unwrap())).collect::<Vec<_>>(), [("Sam", "tide"), ("Kim", "tide")]);
        assert_eq!(ws.project.checkpoints[0].label, "Before comments from Kim");

        // The same file again changes nothing; an edited and a new comment come through.
        let checkpoints = ws.project.checkpoints.len();
        assert_eq!(ws.execute("review.import", sent_back(&sam)).data["added"], 0);
        assert_eq!(ws.project.checkpoints.len(), checkpoints);
        ws.execute("comment.update", json!({"id": chapter, "comment": first, "resolved": true}));
        sam.execute("comment.update", json!({"id": chapter, "comment": first, "text": "Which tide, though?"}));
        add_comment(&mut sam, &chapter, "back", "Why not?");
        let done = ws.execute("review.import", sent_back(&sam)).data;
        assert_eq!((done["added"].as_u64(), done["updated"].as_u64()), (Some(1), Some(1)));
        let listed = comments_of(&mut ws, &chapter);
        let mine = listed.iter().find(|c| c["id"] == first.as_str()).unwrap();
        assert_eq!((mine["text"].as_str(), mine["resolved"].as_bool()), (Some("Which tide, though?"), Some(true)));

        // A dismissed comment stays away.
        assert!(ws.execute("comment.delete", json!({"id": chapter, "comment": first})).ok);
        let done = ws.execute("review.import", sent_back(&sam)).data;
        assert_eq!((done["added"].as_u64(), done["skipped"].as_u64()), (Some(0), Some(1)));
        // The author's text was never touched.
        assert_eq!(ws.project.document(&chapter).unwrap().content.plain_text(), "A new opening.\nThe tide went out.\nIt did not come back.");
    }

    #[test]
    fn comments_on_rewritten_or_deleted_chapters_are_not_lost() {
        let mut ws = Workspace::demo();
        let chapter = commented_chapter(&mut ws, &["The tide went out."]);
        let mut sam = copy_for(&mut ws, &chapter, "Sam");
        add_comment(&mut sam, &chapter, "tide", "Which tide?");
        ws.execute("document.update", json!({"id": chapter, "content": {"paragraphs": [{"style_id": "body", "content": [{"type": "text", "text": "Nothing alike."}]}]}}));
        assert_eq!(ws.execute("review.import", sent_back(&sam)).data["detached"], 1);
        assert_eq!(comments_of(&mut ws, &chapter)[0]["quote"], "tide");

        let mut kim = copy_for(&mut ws, &chapter, "Kim");
        add_comment(&mut kim, &chapter, "alike", "Hm");
        ws.execute("document.delete", json!({"id": chapter}));
        let done = ws.execute("review.import", sent_back(&kim)).data;
        assert_eq!(done["missing"][0]["quote"], "alike");
    }

    #[test]
    fn a_wrong_or_damaged_comments_file_changes_nothing() {
        use base64::Engine;
        let mut ws = Workspace::demo();
        let chapter = commented_chapter(&mut ws, &["The tide went out."]);
        let mut sam = copy_for(&mut ws, &chapter, "Sam");
        add_comment(&mut sam, &chapter, "tide", "Which tide?");
        let good: Value = serde_json::from_slice(&review::comments_file(&sam.project).unwrap()).unwrap();
        let before = serde_json::to_string(&ws.project).unwrap();
        let mut bad_id = good.clone();
        bad_id["documents"][0]["comments"][0]["id"] = json!("cmt-../../x");
        let mut other = good.clone();
        other["project_id"] = json!("proj-other");
        let mut long = good.clone();
        long["documents"][0]["comments"][0]["text"] = json!("x".repeat(20_001));
        for file in [bad_id.to_string(), other.to_string(), long.to_string(), "{".into(), " ".repeat(6 * 1024 * 1024)] {
            let reply = ws.execute("review.import", json!({"data": base64::engine::general_purpose::STANDARD.encode(file)}));
            assert!(!reply.ok);
        }
        assert_eq!(serde_json::to_string(&ws.project).unwrap(), before);
        // And a copy cannot import comments into itself.
        assert!(!sam.execute("review.import", sent_back(&sam)).ok);
    }

    #[test]
    fn a_comments_file_cannot_choose_its_name_or_reach_beyond_its_copy() {
        use base64::Engine;
        let send = |file: &Value| json!({"data": base64::engine::general_purpose::STANDARD.encode(file.to_string())});
        let mut ws = Workspace::demo();
        let chapter = commented_chapter(&mut ws, &["The tide went out."]);
        let private = commented_chapter(&mut ws, &["Not shared."]);
        let own = add_comment(&mut ws, &chapter, "out", "My note");
        let mut sam = copy_for(&mut ws, &chapter, "Sam");
        let theirs = add_comment(&mut sam, &chapter, "tide", "Which tide?");
        sam.execute("comment.reply", json!({"id": chapter, "comment": theirs, "text": "Still asking"}));
        let good: Value = serde_json::from_slice(&review::comments_file(&sam.project).unwrap()).unwrap();

        let mut unknown = good.clone();
        unknown["review_id"] = json!("review-12345678");
        assert!(!ws.execute("review.import", send(&unknown)).ok, "a copy that was never sent");

        let mut forged = good.clone();
        forged["reader"] = json!("Your Editor");
        forged["documents"][0]["comments"][0]["replies"][0]["author"] = json!("Your Editor");
        // A second comment aimed at a chapter Sam was never sent, and a reply to the author's own.
        let mut beyond = forged["documents"][0].clone();
        beyond["id"] = json!(private);
        beyond["comments"][0]["id"] = json!("cmt-aaaa1111");
        forged["documents"].as_array_mut().unwrap().push(beyond);
        let mut at_mine = forged["documents"][0]["comments"][0].clone();
        at_mine["id"] = json!(own);
        forged["documents"][0]["comments"].as_array_mut().unwrap().push(at_mine);
        let done = ws.execute("review.import", send(&forged)).data;
        assert_eq!((done["added"].as_u64(), done["skipped"].as_u64()), (Some(1), Some(2)));
        assert!(comments_of(&mut ws, &private).is_empty());
        let listed = comments_of(&mut ws, &chapter);
        let added = listed.iter().find(|c| c["id"] == theirs.as_str()).unwrap();
        assert_eq!((added["author"].as_str(), added["replies"][0]["author"].as_str()), (Some("Sam"), Some("Sam")));
        assert!(listed.iter().find(|c| c["id"] == own.as_str()).unwrap()["replies"].as_array().unwrap().is_empty());
    }

    /// A copy of `chapter` that may be edited, opened as the co-writer would.
    fn editable_copy(ws: &mut Workspace, chapter: &str, whole: bool) -> Workspace {
        let (bytes, record) = ws.review_zip_bytes(&json!({"reader": "Sam", "documents": [chapter], "can_edit": true, "whole": whole})).unwrap();
        ws.keep_review(record);
        Workspace::from_zip_bytes(&bytes).unwrap()
    }

    fn returned(copy: &Workspace) -> Value {
        use base64::Engine;
        json!({"data": base64::engine::general_purpose::STANDARD.encode(copy.review_return_bytes().unwrap())})
    }

    fn set_lines(ws: &mut Workspace, id: &str, lines: &[&str]) {
        let paragraphs: Vec<Value> = lines.iter().map(|t| json!({"style_id": "body", "content": [{"type": "text", "text": t}]})).collect();
        let reply = ws.execute("document.update", json!({"id": id, "content": {"paragraphs": paragraphs}}));
        assert!(reply.ok, "{}", reply.message);
    }

    fn lines_of(ws: &Workspace, id: &str) -> String {
        ws.project.document(id).unwrap().content.plain_text()
    }

    fn changes(ws: &mut Workspace, file: &Value) -> Vec<Value> {
        let reply = ws.execute("review.changes", file.clone());
        assert!(reply.ok, "{}", reply.message);
        reply.data["changes"].as_array().unwrap().clone()
    }

    fn ids(list: &[Value], keep: impl Fn(&Value) -> bool) -> Vec<Value> {
        list.iter().filter(|c| keep(c)).map(|c| c["id"].clone()).collect()
    }

    #[test]
    fn their_edits_are_offered_and_the_authors_are_kept() {
        let mut ws = Workspace::demo();
        let chapter = commented_chapter(&mut ws, &["One.", "Two.", "Three.", "Four."]);
        let mut sam = editable_copy(&mut ws, &chapter, false);
        set_lines(&mut sam, &chapter, &["One, by Sam.", "Two.", "Three by Sam.", "Four.", "Five by Sam."]);
        set_lines(&mut ws, &chapter, &["One.", "Two, by me.", "Three by me.", "Four."]);
        let note = add_comment(&mut ws, &chapter, "Four", "Check");

        let before = serde_json::to_string(&ws.project).unwrap();
        let file = returned(&sam);
        let list = changes(&mut ws, &file);
        assert_eq!(serde_json::to_string(&ws.project).unwrap(), before, "listing changes nothing");
        let brief: Vec<(&str, &str, bool)> = list.iter().map(|c| (c["before"].as_str().unwrap(), c["after"].as_str().unwrap(), c["conflict"].as_bool().unwrap())).collect();
        assert_eq!(brief, [("One.", "One, by Sam.", false), ("Three by me.", "Three by Sam.", true), ("", "Five by Sam.", false)]);

        let mut apply = file.clone();
        apply["accept"] = Value::Array(ids(&list, |c| c["conflict"] == false));
        let done = ws.execute("review.apply", apply);
        assert!(done.ok, "{}", done.message);
        assert_eq!(lines_of(&ws, &chapter), "One, by Sam.\nTwo, by me.\nThree by me.\nFour.\nFive by Sam.");
        assert_eq!(ws.project.checkpoints[0].label, "Before changes from Sam");
        assert_eq!(comments_of(&mut ws, &chapter).iter().find(|c| c["id"] == note.as_str()).unwrap()["passage"], "Four");
        // What was turned down is not offered again; a later edit of theirs is.
        assert!(changes(&mut ws, &file).is_empty());
        set_lines(&mut sam, &chapter, &["One, by Sam.", "Two, Sam too.", "Three by Sam.", "Four.", "Five by Sam."]);
        let next = changes(&mut ws, &returned(&sam));
        assert_eq!(next.len(), 1);
        assert_eq!((next[0]["after"].as_str(), next[0]["conflict"].as_bool()), (Some("Two, Sam too."), Some(true)));
    }

    #[test]
    fn a_whole_project_comes_back_with_new_chapters_notes_and_characters() {
        let mut ws = Workspace::demo();
        let chapter = commented_chapter(&mut ws, &["One."]);
        let doomed = commented_chapter(&mut ws, &["Old."]);
        let parent = ws.project.document(&chapter).unwrap().parent.clone();
        let mut sam = editable_copy(&mut ws, &chapter, true);
        let new = sam.execute("document.create", json!({"parent": parent, "title": "Sam's chapter", "kind": "Chapter"})).data["id"].as_str().unwrap().to_string();
        set_lines(&mut sam, &new, &["Hello."]);
        sam.execute("document.update", json!({"id": chapter, "title": "Renamed", "synopsis": "What happens"}));
        sam.execute("document.delete", json!({"id": doomed}));
        sam.execute("item.add", json!({"kind": "Character", "title": "Newcomer"}));
        add_comment(&mut sam, &chapter, "One", "I like this");

        let file = returned(&sam);
        let list = changes(&mut ws, &file);
        let mut kinds: Vec<&str> = list.iter().map(|c| c["kind"].as_str().unwrap()).collect();
        kinds.sort();
        assert_eq!(kinds, ["delete", "field", "field", "item_new", "new"], "{list:?}");
        assert!(list.iter().all(|c| c["conflict"] == false));
        let mut apply = file.clone();
        apply["accept"] = Value::Array(ids(&list, |_| true));
        assert!(ws.execute("review.apply", apply).ok);
        assert_eq!(lines_of(&ws, &new), "Hello.");
        assert_eq!(ws.project.document(&chapter).unwrap().title, "Renamed");
        assert!(ws.project.document(&doomed).is_none());
        assert!(ws.project.items.iter().any(|i| i.title == "Newcomer"));
        assert_eq!(comments_of(&mut ws, &chapter)[0]["author"], "Sam");
        assert_eq!(ws.project.documents.iter().filter(|d| d.title == "Research").count(), 1);
        assert!(changes(&mut ws, &file).is_empty());
    }

    #[test]
    fn a_returned_copy_cannot_reach_what_was_not_sent_or_touch_the_fixed_folders() {
        let mut ws = Workspace::demo();
        let chapter = commented_chapter(&mut ws, &["One."]);
        let private = commented_chapter(&mut ws, &["Secret."]);
        let draft = ws.project.documents.iter().find(|d| d.is_special_folder() && d.title == "Contents").unwrap().id.clone();
        let items = ws.project.items.len();
        let mut sam = editable_copy(&mut ws, &chapter, false);
        // A doctored copy: claims to be the whole project, carries a chapter it was never
        // sent, a database entry, and a renamed Contents folder.
        sam.project.review.as_mut().unwrap().whole = true;
        let mut extra = ws.project.document(&private).unwrap().clone();
        extra.content = RichDocument::from_plain_text("Overwritten.", "body");
        sam.project.documents.push(extra);
        sam.project.items.push(portmanteau_core::DatabaseItem::new(portmanteau_core::ItemKind::Character, "Intruder"));
        if let Some(d) = sam.project.documents.iter_mut().find(|d| d.title == "Contents") {
            d.id = draft.clone();
            d.title = "Mine now".into();
        }
        for round in 0..2 {
            let list = changes(&mut ws, &returned(&sam));
            assert!(list.is_empty(), "round {round}: {list:?}");
            let mut apply = returned(&sam);
            apply["accept"] = json!([]);
            assert!(ws.execute("review.apply", apply).ok);
        }
        assert_eq!(lines_of(&ws, &private), "Secret.");
        assert_eq!(ws.project.items.len(), items);
        assert_eq!(ws.project.document(&draft).unwrap().title, "Contents");
    }

    #[test]
    fn a_returned_copy_must_be_one_that_was_sent() {
        let mut ws = Workspace::demo();
        let chapter = commented_chapter(&mut ws, &["One."]);
        let mut sam = editable_copy(&mut ws, &chapter, false);
        set_lines(&mut sam, &chapter, &["Changed."]);
        let file = returned(&sam);
        assert!(!sam.execute("review.changes", file.clone()).ok, "not inside a copy");
        let mut other = Workspace::demo();
        assert!(!other.execute("review.changes", file.clone()).ok);
        ws.project.reviews.clear();
        assert!(!ws.execute("review.apply", file).ok);
        assert_eq!(lines_of(&ws, &chapter), "One.");
    }

    #[test]
    fn a_copy_and_what_comes_back_can_travel_as_data() {
        let mut ws = Workspace::demo();
        let chapter = commented_chapter(&mut ws, &["One."]);
        let made = ws.execute("review.create", json!({"reader": "Sam", "documents": [chapter], "as_data": true}));
        assert!(made.ok, "{}", made.message);
        let id = made.data["review_id"].as_str().unwrap();
        assert!(ws.project.reviews.iter().any(|r| r.id == id));
        use base64::Engine;
        let mut sam = Workspace::from_zip_bytes(&base64::engine::general_purpose::STANDARD.decode(made.data["data"].as_str().unwrap()).unwrap()).unwrap();
        add_comment(&mut sam, &chapter, "One", "Hm");
        let back = sam.execute("review.return", json!({"as_data": true}));
        let done = ws.execute("review.import", json!({"data": back.data["data"]}));
        assert_eq!(done.data["added"], 1, "{}", done.message);
    }

    #[test]
    fn comments_go_out_to_word_and_come_back_once() {
        let mut ws = Workspace::demo();
        ws.project.author = "Ada Marlowe".into();
        let chapter = commented_chapter(&mut ws, &["The tide went out at noon.", "Nobody saw it go."]);
        let mine = add_comment(&mut ws, &chapter, "tide", "Which tide?");
        ws.execute("comment.reply", json!({"id": chapter, "comment": mine, "text": "The spring one."}));
        let spanning = add_comment(&mut ws, &chapter, "noon.\nNobody", "Too abrupt");
        ws.execute("export.settings.update", json!({"format": "DOCX", "include_comments": true}));
        let path = std::env::temp_dir().join(format!("pm-word-{}.docx", std::process::id()));
        let done = ws.execute("export.run", json!({"format": "DOCX", "path": path.display().to_string()}));
        assert!(done.ok, "{}", done.message);
        let read = portmanteau_import::docx_comments(&std::fs::read(&path).unwrap()).unwrap();
        let brief: Vec<(&str, &str, &str, usize)> = read.comments.iter().map(|c| (c.author.as_str(), c.quote.as_str(), c.text.as_str(), c.replies.len())).collect();
        assert_eq!(brief, [("Ada Marlowe", "tide", "Which tide?", 1), ("Ada Marlowe", "noon.\nNobody", "Too abrupt", 0)]);

        // Their own comments coming home add nothing.
        let same = ws.execute("review.import", json!({"path": path.display().to_string()}));
        assert_eq!((same.data["added"].as_u64(), same.data["updated"].as_u64()), (Some(0), Some(0)), "{}", same.message);

        // In a project that lost them (or an editor's new ones) they land on the same words.
        for id in [&mine, &spanning] {
            ws.execute("comment.delete", json!({"id": chapter, "comment": id}));
        }
        let back = ws.execute("review.import", json!({"path": path.display().to_string()}));
        assert_eq!(back.data["added"], 2, "{}", back.message);
        let listed = comments_of(&mut ws, &chapter);
        let passages: Vec<&str> = listed.iter().map(|c| c["passage"].as_str().unwrap()).collect();
        assert_eq!(passages, ["tide", "noon.\nNobody"]);
        // Once lost, a file cannot bring them back as the writer's own word: anyone can type a name.
        assert_eq!(listed[0]["author"], "Ada Marlowe (Word)");
        assert_eq!(listed[0]["replies"][0]["text"], "The spring one.");
        let again = ws.execute("review.import", json!({"path": path.display().to_string()}));
        assert_eq!(again.data["added"], 0);
    }

    #[test]
    fn a_comment_only_copy_takes_comments_and_nothing_else() {
        let (ws, chapter) = secretive();
        let (bytes, _) = ws.review_zip_bytes(&json!({"reader": "Sam", "documents": [chapter]})).unwrap();
        let mut copy = Workspace::from_zip_bytes(&bytes).unwrap();
        for (command, payload) in [
            ("document.update", json!({"id": chapter, "text": "changed"})),
            ("document.delete", json!({"id": chapter})),
            ("search.replace", json!({"query": "shared", "replacement": "x"})),
            ("review.create", json!({"reader": "x", "documents": [chapter], "path": "/tmp/x.zip"})),
            ("export.run", json!({"format": "TXT", "path": "/tmp/x"})),
        ] {
            assert!(!copy.execute(command, payload).ok, "{command} must be refused");
        }
        assert_eq!(copy.execute("document.get", json!({"id": chapter})).data["content"]["paragraphs"][0]["content"][0]["text"], "The shared chapter text.");
        add_comment(&mut copy, &chapter, "chapter", "Lovely");
        assert_eq!(comments_of(&mut copy, &chapter).len(), 1);
        // Leaving the copy is always possible.
        assert!(copy.execute("project.new", json!({"title": "Mine"})).ok);
    }

    #[test]
    fn comments_survive_saving_and_reopening() {
        let mut ws = Workspace::demo();
        let chapter = commented_chapter(&mut ws, &["Plain words only."]);
        add_comment(&mut ws, &chapter, "words", "One");
        add_comment(&mut ws, &chapter, "words", "Two");
        let dir = std::env::temp_dir().join(format!("pm-comment-save-{}.portmanteau", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        ws.save(Some(dir.clone())).unwrap();
        let mut back = Workspace::open(&dir).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(comments_of(&mut back, &chapter), comments_of(&mut ws, &chapter));
        assert_eq!(comments_of(&mut back, &chapter).len(), 2);
    }
}
