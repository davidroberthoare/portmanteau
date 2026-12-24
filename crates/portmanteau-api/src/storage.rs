//! Folder-package persistence.
//!
//! A project is a directory ending in `.portmanteau`. `project.json` is the
//! manifest: the whole `Project` with its long bodies emptied. Each document
//! (research notes included), snapshot and checkpoint body lives in its own small file.
//! Filenames are derived from record fields, never stored in the model, so the
//! domain core stays free of filesystem concerns.

use std::path::Path;

use portmanteau_core::*;

use crate::compact;

/// A safe single path component derived from an id. Keeps only ASCII
/// alphanumerics and `-`, so a hostile id such as `../../evil` cannot escape
/// the package. Normal ids (`doc-xxxxxxxx`, `cp-xxxxxxxx`) are unaffected.
pub(crate) fn safe_component(s: &str) -> String {
    let out: String = s
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .collect();
    if out.is_empty() {
        "x".into()
    } else {
        out
    }
}

fn document_name(doc: &Document) -> String {
    format!(
        "{:02}-{}-{}.rich.json",
        doc.order,
        slugify_or(&doc.title, "untitled"),
        safe_component(&doc.id)
    )
}

fn item_name(index: usize, item: &DatabaseItem) -> String {
    format!(
        "{:02}-{}-{}.rich.json",
        index,
        slugify_or(&item.title, "untitled"),
        safe_component(&item.id)
    )
}

fn snapshot_stem(snap: &Snapshot) -> String {
    format!("{}-{}", safe_component(&snap.id), slugify_or(&snap.name, "untitled"))
}

fn write_file(path: &Path, body: impl AsRef<[u8]>) -> Result<(), String> {
    std::fs::write(path, body).map_err(|e| format!("Could not write {}: {e}", path.display()))
}

/// Copy an existing directory tree into the freshly built package. Used for
/// `assets/`: attachment binaries live there and are not part of the manifest.
fn copy_dir(from: &Path, to: &Path) -> Result<(), String> {
    std::fs::create_dir_all(to).map_err(|e| format!("Could not create {}: {e}", to.display()))?;
    let entries =
        std::fs::read_dir(from).map_err(|e| format!("Could not read {}: {e}", from.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("Could not read {}: {e}", from.display()))?;
        let target = to.join(entry.file_name());
        let file_type = entry
            .file_type()
            .map_err(|e| format!("Could not inspect {}: {e}", entry.path().display()))?;
        if file_type.is_symlink() {
            continue;
        }
        if file_type.is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), &target).map_err(|e| {
                format!(
                    "Could not copy {} to {}: {e}",
                    entry.path().display(),
                    target.display()
                )
            })?;
        }
    }
    Ok(())
}

fn reset_dir(path: &Path) -> Result<(), String> {
    if path.exists() {
        std::fs::remove_dir_all(path)
            .map_err(|e| format!("Could not clear {}: {e}", path.display()))?;
    }
    std::fs::create_dir_all(path)
        .map_err(|e| format!("Could not create {}: {e}", path.display()))
}

/// A project as the files of its folder package: package-relative paths with
/// forward slashes (`project.json`, `documents/…`, …) and their bytes. Pure: no
/// disk, so the same list feeds a folder on disk, a zip, or browser storage.
/// Attachment binaries under `assets/` are not included; they are not part of
/// the manifest.
pub type PackageFiles = Vec<(String, Vec<u8>)>;

/// The files that make up `project`. See [`PackageFiles`].
pub fn package_files(project: &Project) -> Result<PackageFiles, String> {
    let mut files: PackageFiles = Vec::new();

    let mut manifest = project.clone();
    for doc in &mut manifest.documents {
        doc.content = RichDocument::default();
        doc.synopsis = RichDocument::default();
        doc.notes = RichDocument::default();
        for snap in &mut doc.snapshots {
            snap.content = RichDocument::default();
        }
    }
    for item in &mut manifest.items {
        item.notes = RichDocument::default();
    }
    for cp in &mut manifest.checkpoints {
        cp.payload.clear();
        cp.contents.clear();
    }
    manifest.history.clear();
    for review in &mut manifest.reviews {
        review.base.clear();
    }
    let manifest_text =
        serde_json::to_string_pretty(&manifest).map_err(|e| format!("Could not serialise: {e}"))?;
    files.push(("project.json".into(), manifest_text.into_bytes()));

    for doc in &project.documents {
        let body = compact::document_bodies(&doc.content, &doc.synopsis, &doc.notes);
        files.push((format!("documents/{}", document_name(doc)), body.into_bytes()));
    }

    for (index, item) in project.items.iter().enumerate() {
        let body = compact::rich_document(&item.notes);
        files.push((format!("items/{}", item_name(index, item)), body.into_bytes()));
    }

    for doc in &project.documents {
        for snap in &doc.snapshots {
            let body = compact::rich_document(&snap.content);
            files.push((
                format!("snapshots/{}/{}.rich.json", safe_component(&doc.id), snapshot_stem(snap)),
                body.into_bytes(),
            ));
        }
    }

    for cp in &project.checkpoints {
        let text =
            serde_json::to_string_pretty(cp).map_err(|e| format!("Could not serialise: {e}"))?;
        files.push((format!("checkpoints/{}.json", safe_component(&cp.id)), text.into_bytes()));
    }
    for (name, body) in &project.history {
        files.push((format!("history/{}.json", safe_component(name)), body.clone().into_bytes()));
    }
    for review in project.reviews.iter().filter(|r| !r.base.is_empty()) {
        files.push((format!("reviews/{}.json", safe_component(&review.id)), review.base.clone().into_bytes()));
    }
    Ok(files)
}

/// Write the full package into `dir`, replacing its managed directories.
/// `dir` is expected to be a fresh temporary directory when called from
/// `save_folder`.
fn write_package(project: &Project, dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("Could not create {}: {e}", dir.display()))?;
    for managed in ["documents", "items", "snapshots", "checkpoints", "history", "reviews"] {
        reset_dir(&dir.join(managed))?;
    }
    std::fs::create_dir_all(dir.join("assets"))
        .map_err(|e| format!("Could not create assets: {e}"))?;
    for (path, bytes) in package_files(project)? {
        let target = dir.join(&path);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Could not create {}: {e}", parent.display()))?;
        }
        write_file(&target, bytes)?;
    }
    Ok(())
}

/// A unique suffix for the temporary and backup sibling directories. No
/// external crate is needed; the process id plus the current time in
/// nanoseconds is enough to keep concurrent saves apart.
fn unique_suffix() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{}-{}", std::process::id(), nanos)
}

/// Write a project as a folder package atomically.
///
/// The package is built in a fresh sibling directory and only swapped into
/// place once it is complete, so an interruption cannot destroy the existing
/// project.
///
/// `assets_from` is the folder whose `assets/` carry across (the project's
/// current folder; for Save As that is not `dir`). `None` keeps what `dir`
/// already holds.
pub fn save_folder_from(
    project: &Project,
    dir: &Path,
    assets_from: Option<&Path>,
) -> Result<(), String> {
    let parent = match dir.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    std::fs::create_dir_all(parent)
        .map_err(|e| format!("Could not create {}: {e}", parent.display()))?;
    let name = dir
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "project".into());
    let suffix = unique_suffix();
    let temp = parent.join(format!(".{name}.tmp-{suffix}"));
    let backup = parent.join(format!(".{name}.bak-{suffix}"));

    if temp.exists() {
        let _ = std::fs::remove_dir_all(&temp);
    }
    if let Err(e) = write_package(project, &temp) {
        let _ = std::fs::remove_dir_all(&temp);
        return Err(e);
    }

    // The package is rebuilt from scratch, so carry the attachment binaries
    // across before the swap. `project.json` only stores their basenames.
    let existing_assets = assets_from.unwrap_or(dir).join("assets");
    if existing_assets.is_dir() {
        if let Err(e) = copy_dir(&existing_assets, &temp.join("assets")) {
            let _ = std::fs::remove_dir_all(&temp);
            return Err(e);
        }
    }

    let had_existing = dir.exists();
    if had_existing {
        if backup.exists() {
            let _ = std::fs::remove_dir_all(&backup);
        }
        if let Err(e) = std::fs::rename(dir, &backup) {
            let _ = std::fs::remove_dir_all(&temp);
            return Err(format!("Could not replace {}: {e}", dir.display()));
        }
    }

    match std::fs::rename(&temp, dir) {
        Ok(()) => {
            if had_existing {
                // Compiled files are not part of the package: move them back. If
                // that fails the old folder is kept rather than lost with them.
                let kept = backup.join("exports");
                if !kept.is_dir() || std::fs::rename(&kept, dir.join("exports")).is_ok() {
                    let _ = std::fs::remove_dir_all(&backup);
                }
            }
            Ok(())
        }
        Err(e) => {
            if had_existing {
                let _ = std::fs::rename(&backup, dir);
            }
            let _ = std::fs::remove_dir_all(&temp);
            Err(format!("Could not replace {}: {e}", dir.display()))
        }
    }
}

/// [`save_folder_from`] keeping the `assets/` already inside `dir`.
pub fn save_folder(project: &Project, dir: &Path) -> Result<(), String> {
    save_folder_from(project, dir, None)
}

/// Read a folder package, re-attaching bodies from their derived filenames.
/// A missing body file is left empty; a missing manifest is an error.
pub fn load_folder(dir: &Path) -> Result<Project, String> {
    project_from_files(&|path| std::fs::read(dir.join(path)).ok())
}

/// Rebuild a project from package files. `read` returns the bytes of a
/// package-relative path (as in [`package_files`]), or `None` if absent.
pub fn project_from_files(read: &dyn Fn(&str) -> Option<Vec<u8>>) -> Result<Project, String> {
    let text = read("project.json")
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .ok_or_else(|| "Not a Portmanteau project: could not read project.json".to_string())?;
    let mut project: Project =
        serde_json::from_str(&text).map_err(|e| format!("Not a Portmanteau project: {e}"))?;
    let read_text = |path: &str| read(path).and_then(|bytes| String::from_utf8(bytes).ok());

    for doc in &mut project.documents {
        if let Some(body) = read_text(&format!("documents/{}", document_name(doc))) {
            let (content, synopsis, notes) = compact::read_document_bodies(&body)
                .map_err(|e| format!("Could not read rich text for {}: {e}", doc.title))?;
            doc.content = content;
            doc.synopsis = synopsis;
            doc.notes = notes;
        }
    }

    // A project file from elsewhere is untrusted: an attachment name that is
    // not a bare file name could point outside the note's folder.
    for doc in &mut project.documents {
        if let Some(meta) = &mut doc.research {
            meta.attachments.retain(|name| crate::is_safe_attachment_name(name));
        }
    }

    for (index, item) in project.items.iter_mut().enumerate() {
        if let Some(body) = read_text(&format!("items/{}", item_name(index, item))) {
            item.notes = compact::read_rich_document(&body)
                .map_err(|e| format!("Could not read rich text for item {}: {e}", item.title))?;
        }
    }

    for doc in &mut project.documents {
        let stem_dir = safe_component(&doc.id);
        for snap in &mut doc.snapshots {
            let path = format!("snapshots/{stem_dir}/{}.rich.json", snapshot_stem(snap));
            if let Some(body) = read_text(&path) {
                snap.content = compact::read_rich_document(&body)
                    .map_err(|e| format!("Could not read snapshot {}: {e}", snap.name))?;
            }
        }
    }

    for cp in &mut project.checkpoints {
        let path = format!("checkpoints/{}.json", safe_component(&cp.id));
        if let Some(body) = read_text(&path) {
            if let Ok(full) = serde_json::from_str::<Checkpoint>(&body) {
                (cp.payload, cp.contents) = (full.payload, full.contents);
            }
        }
    }
    let names: std::collections::BTreeSet<&String> = project.checkpoints.iter().flat_map(|c| c.contents.values()).collect();
    project.history = names
        .into_iter()
        .filter_map(|name| Some((name.clone(), read_text(&format!("history/{}.json", safe_component(name)))?)))
        .collect();

    for review in &mut project.reviews {
        if let Some(body) = read_text(&format!("reviews/{}.json", safe_component(&review.id))) {
            review.base = body;
        }
    }

    // The four fixed folders always exist, and front/back matter follow where
    // they sit.
    project.ensure_folders();
    project.normalize_matter();
    Ok(project)
}
