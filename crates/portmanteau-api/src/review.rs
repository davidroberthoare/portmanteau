//! Review copies: a project, or chosen chapters of one, sent to someone else as an
//! ordinary project zip.
//!
//! The copy is built **up from an empty project**, taking only what is listed here, so a field
//! added to the project later cannot leak into it. History (checkpoints, snapshots), writing
//! statistics, the record of other readers and export paths never go.

use std::collections::{BTreeSet, HashSet};

use portmanteau_core::*;

use crate::{archive, storage::PackageFiles};

const MAX_MESSAGE_CHARS: usize = 5_000;
const MAX_NAME_CHARS: usize = 200;

/// Whether `doc` is a research note or sits in the Research folder.
fn is_research(project: &Project, doc: &Document) -> bool {
    doc.research.is_some()
        || ancestors(project, doc).iter().chain([&doc]).any(|d| d.is_special_folder() && d.title == "Research")
}

/// The folders (and documents) above `doc`, nearest first.
fn ancestors<'a>(project: &'a Project, doc: &Document) -> Vec<&'a Document> {
    let mut out: Vec<&Document> = Vec::new();
    let mut next = doc.parent.as_deref();
    while let Some(parent) = next.and_then(|id| project.document(id)) {
        if out.len() > project.documents.len() {
            break; // a loop in a damaged project
        }
        out.push(parent);
        next = parent.parent.as_deref();
    }
    out
}

/// What a comment-only copy allows: reading, commenting, sending the comments
/// back, and leaving.
const ALLOWED: &[&str] = &[
    "commands", "comment.add", "comment.delete", "comment.list", "comment.reply", "comment.update", "document.get", "document.list",
    "item.list", "note.list", "project.info", "project.new", "project.open", "project.open_zip", "project.pack", "project.save",
    "review.return", "search.find", "spell.language", "stats", "style.css", "style.get", "style.sheets",
];

/// Why `command` may not run on `project`, if it is a review copy that forbids it.
/// This stops accidental changes; it is not copy protection.
pub fn refusal(project: &Project, command: &str) -> Option<&'static str> {
    let info = project.review.as_ref()?;
    if command == "review.create" {
        return Some("A copy someone sent you cannot be shared on");
    }
    (!info.can_edit && !ALLOWED.contains(&command)).then_some("This copy is for reading and commenting")
}

/// What to put in a review copy.
pub struct Share<'a> {
    pub reader: &'a str,
    pub message: &'a str,
    /// They may change the text, not only comment on it.
    pub can_edit: bool,
    /// The whole project (notes, research, story database…), not only chapters' text.
    pub whole: bool,
    /// The chapters, when not the whole project.
    pub documents: &'a [String],
}

/// The review copy described by `share`. Folders among the ids are ignored: the folders
/// above each chosen document come along by themselves.
pub fn review_copy(project: &Project, share: &Share) -> Result<Project, String> {
    let reader = share.reader.trim();
    if reader.is_empty() {
        return Err("Give the reader's name".into());
    }
    if reader.chars().count() > MAX_NAME_CHARS || share.message.chars().count() > MAX_MESSAGE_CHARS {
        return Err("The name or message is too long".into());
    }
    let mut chosen: Vec<&Document> = Vec::new();
    if share.whole {
        chosen.extend(project.documents.iter());
    } else {
        for id in share.documents {
            let doc = project.document(id).ok_or_else(|| "Document not found".to_string())?;
            if is_research(project, doc) {
                return Err("Research notes cannot be shared with chapters; share the whole project instead".into());
            }
            if !doc.kind.is_folder() && !chosen.iter().any(|d| d.id == doc.id) {
                chosen.push(doc);
            }
        }
    }
    if chosen.is_empty() {
        return Err("Choose at least one chapter to share".into());
    }
    let shared: HashSet<&str> = chosen.iter().map(|d| d.id.as_str()).collect();

    let mut copy = Project::new(project.title.clone(), project.kind);
    copy.subtitle = project.subtitle.clone();
    copy.author = project.author.clone();
    copy.styles = project.styles.clone();
    copy.style_sheets = project.style_sheets.clone();
    copy.review = Some(ReviewInfo {
        id: new_id("review"),
        project_id: project.id.clone(),
        reader: reader.to_string(),
        message: share.message.trim().to_string(),
        created: now_stamp(),
        can_edit: share.can_edit,
        whole: share.whole,
    });
    if share.whole {
        copy.genre = project.genre.clone();
        copy.logline = project.logline.clone();
        copy.contact = project.contact.clone();
        copy.draft_label = project.draft_label.clone();
        copy.draft_date = project.draft_date.clone();
        copy.items = project.items.clone();
        copy.labels = project.labels.clone();
        copy.ignored_words = project.ignored_words.clone();
        copy.cover_image = project.cover_image.clone();
    }

    // The author's own folders replace the new project's, so there are never two called "Draft".
    copy.documents.clear();
    let above: BTreeSet<&str> = chosen.iter().flat_map(|d| ancestors(project, d)).map(|d| d.id.as_str()).collect();
    for doc in &project.documents {
        let text = shared.contains(doc.id.as_str());
        if !text && !above.contains(doc.id.as_str()) {
            continue;
        }
        let mut new = if share.whole {
            let mut new = doc.clone();
            new.snapshots.clear();
            // Another reader's comments are theirs, not for passing on.
            new.comments.retain(|c| c.review_id.is_none());
            new.drop_orphan_comment_marks();
            // In their copy "no name" means them, so the author's get the author's name.
            let author = Some(project.author.trim()).filter(|a| !a.is_empty()).unwrap_or("Author");
            for comment in &mut new.comments {
                sign(&mut comment.author, author);
                comment.replies.iter_mut().for_each(|r| sign(&mut r.author, author));
            }
            new
        } else {
            let medium = if text { doc.medium } else { Medium::Prose };
            let mut new = Document::new(doc.parent.clone(), doc.order, doc.title.clone(), doc.kind, medium);
            new.id = doc.id.clone();
            if text {
                new.style_sheet_id = doc.style_sheet_id.clone();
                new.show_title = doc.show_title;
                new.content = doc.content.for_review(&|id| shared.contains(id));
            }
            new
        };
        new.parent = doc.parent.clone();
        copy.documents.push(new);
    }
    copy.ensure_folders();
    Ok(copy)
}

fn sign(author: &mut String, name: &str) {
    if author.is_empty() {
        *author = name.to_string();
    }
}

/// Every picture the copy's text shows, as package paths (`assets/images/…`).
fn pictures(doc: &RichDocument, out: &mut BTreeSet<String>) {
    for paragraph in &doc.paragraphs {
        for item in &paragraph.content {
            match item {
                InlineContent::Image(image) => {
                    let id = image.asset_id.trim_start_matches("assets/");
                    out.insert(format!("assets/{id}"));
                }
                InlineContent::Note(note) => pictures(&note.content, out),
                InlineContent::Text(_) | InlineContent::HardBreak => {}
            }
        }
    }
}

/// The zip of a review copy: its files plus, unless it is the whole project, only
/// the pictures its text uses.
pub fn review_zip(copy: &Project, assets: PackageFiles) -> Result<Vec<u8>, String> {
    if copy.review.as_ref().is_some_and(|r| r.whole) {
        return archive::pack_zip(copy, assets);
    }
    let mut used = BTreeSet::new();
    for doc in &copy.documents {
        pictures(&doc.content, &mut used);
    }
    archive::pack_zip(copy, assets.into_iter().filter(|(path, _)| used.contains(path)).collect())
}
