//! Review copies: a project, or chosen chapters of one, sent to someone else as an
//! ordinary project zip.
//!
//! The copy is built **up from an empty project**, taking only what is listed here, so a field
//! added to the project later cannot leak into it. History (checkpoints, snapshots), writing
//! statistics, the record of other readers and export paths never go.

use std::collections::{BTreeSet, HashSet};

use portmanteau_import::{WordComment, WordComments};
use portmanteau_core::*;
use serde::{Deserialize, Serialize};

use crate::{archive, storage::PackageFiles};

const MAX_MESSAGE_CHARS: usize = 5_000;
const MAX_NAME_CHARS: usize = 200;

/// Whether `doc` is a research note or sits in the Research folder.
pub(crate) fn is_research(project: &Project, doc: &Document) -> bool {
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
    if matches!(command, "review.import" | "review.changes" | "review.apply") {
        return Some("Open this in the original project");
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
    /// With the whole project: the files attached to research notes go too.
    pub attachments: bool,
    /// The writer's own comments go too (the whole project always has them).
    pub own_comments: bool,
}

/// Names are all that tells one reader from another.
fn same_reader(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

/// The comments of `doc` for a copy sent to `reader`: their own earlier conversations,
/// the writer's when asked for, never anyone else's comment or reply. Here "no name"
/// is the writer; in the copy it means the reader, so the writer's are signed and
/// theirs are not.
fn comments_for(project: &Project, doc: &Document, share: &Share) -> Vec<Comment> {
    let reader = share.reader.trim();
    let theirs: HashSet<&str> = project.reviews.iter().filter(|r| same_reader(&r.reader, reader)).map(|r| r.id.as_str()).collect();
    let author = Some(project.author.trim()).filter(|a| !a.is_empty()).unwrap_or("Author");
    doc.comments
        .iter()
        .filter_map(|comment| {
            let mine = match comment.review_id.as_deref() {
                Some(id) if theirs.contains(id) => false,
                Some(_) => return None,
                None if comment.author.is_empty() && (share.whole || share.own_comments) => true,
                // Named but from no copy: it came from a Word file. Only back to that person.
                None if !comment.author.is_empty() && same_reader(&comment.author, reader) => false,
                None => return None,
            };
            let mut new = comment.clone();
            new.review_id = None;
            if mine {
                sign(&mut new.author, author);
            } else {
                new.author.clear();
            }
            // Someone else may have answered in this thread; that stays here.
            new.replies.retain(|r| r.author.is_empty() || same_reader(&r.author, reader));
            for reply in &mut new.replies {
                if reply.author.is_empty() {
                    reply.author = author.to_string();
                } else {
                    reply.author.clear();
                }
            }
            Some(new)
        })
        .collect()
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
        received: Vec::new(),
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

    // The author's own folders replace the new project's, so there are never two called "Contents".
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
            new.counter = Default::default();
            if let Some(research) = new.research.as_mut().filter(|_| !share.attachments) {
                research.attachments.clear();
            }
            new.comments = comments_for(project, doc, share);
            new.drop_orphan_comment_marks();
            new
        } else {
            let medium = if text { doc.medium } else { Medium::Prose };
            let mut new = Document::new(doc.parent.clone(), doc.order, doc.title.clone(), doc.kind, medium);
            new.id = doc.id.clone();
            if text {
                new.style_sheet_id = doc.style_sheet_id.clone();
                new.show_title = doc.show_title;
                new.content = doc.content.for_review(&|id| shared.contains(id));
                // Stripping the text takes every comment mark; put back the ones that go.
                new.comments = comments_for(project, doc, share);
                for (id, start, end) in doc.content.comment_ranges() {
                    if new.comments.iter().any(|c| c.id == id) {
                        new.content.mark_comment(start, end, &id);
                    }
                }
            }
            new
        };
        new.parent = doc.parent.clone();
        copy.documents.push(new);
    }
    copy.ensure_folders();
    let received = copy.documents.iter().flat_map(|d| d.comments.iter().map(|c| c.id.clone())).collect();
    if let Some(info) = copy.review.as_mut() {
        info.received = received;
    }
    Ok(copy)
}

fn sign(author: &mut String, name: &str) {
    if author.is_empty() {
        *author = name.to_string();
    }
}

/// The package paths of every picture the project's text shows.
pub fn pictures_of(project: &Project) -> BTreeSet<String> {
    let mut used = BTreeSet::new();
    for doc in &project.documents {
        pictures(&doc.content, &mut used);
    }
    used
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

/// The zip of a review copy: its files plus only the pictures and attachments it
/// shows or lists. A project folder keeps files that were deleted from the text, and
/// those never go.
pub fn review_zip(copy: &Project, assets: PackageFiles) -> Result<Vec<u8>, String> {
    let mut used = BTreeSet::new();
    for doc in &copy.documents {
        pictures(&doc.content, &mut used);
        pictures(&doc.synopsis, &mut used);
        pictures(&doc.notes, &mut used);
        let folder = crate::storage::safe_component(&doc.id);
        used.extend(doc.research.iter().flat_map(|r| &r.attachments).map(|name| format!("assets/research/{folder}/{name}")));
    }
    for item in &copy.items {
        pictures(&item.notes, &mut used);
    }
    if !copy.cover_image.is_empty() {
        used.insert(format!("assets/{}", copy.cover_image.trim_start_matches("assets/")));
    }
    archive::pack_zip(copy, assets.into_iter().filter(|(path, _)| used.contains(path)).collect())
}

const FORMAT: &str = "portmanteau-comments";
pub const MAX_FILE: usize = 5 * 1024 * 1024;
/// A Word file with comments may also hold pictures.
pub const MAX_WORD_FILE: usize = 50 * 1024 * 1024;
const MAX_COMMENTS: usize = 5_000;
const MAX_TITLE_CHARS: usize = 1_000;

/// The small file a reader sends back: their comments and short quotes, never whole chapters.
#[derive(Serialize, Deserialize)]
struct CommentsFile {
    format: String,
    version: u32,
    review_id: String,
    project_id: String,
    /// For people reading the file; the name used is the one on the author's record.
    reader: String,
    documents: Vec<FileDocument>,
}

#[derive(Serialize, Deserialize)]
struct FileDocument {
    id: String,
    title: String,
    comments: Vec<FileComment>,
}

#[derive(Serialize, Deserialize)]
struct FileComment {
    id: String,
    created: String,
    text: String,
    #[serde(default)]
    replies: Vec<Reply>,
    start: usize,
    quote: String,
    before: String,
    after: String,
}

/// An edited copy as the zip to send back: the copy without its own history.
pub fn edited_zip(copy: &Project, assets: PackageFiles) -> Result<Vec<u8>, String> {
    let mut out = copy.clone();
    out.checkpoints.clear();
    out.history.clear();
    out.writing_days.clear();
    out.counter = Default::default();
    out.activity.clear();
    out.reviews.clear();
    for doc in &mut out.documents {
        doc.snapshots.clear();
        doc.counter = Default::default();
    }
    review_zip(&out, assets)
}

/// The comments of a review copy as the file to send back.
pub fn comments_file(copy: &Project) -> Result<Vec<u8>, String> {
    let info = copy.review.as_ref().ok_or_else(|| "This is not a copy someone sent you".to_string())?;
    let mut documents = Vec::new();
    for doc in &copy.documents {
        if doc.comments.is_empty() {
            continue;
        }
        let ranges = doc.content.comment_ranges();
        let text = doc.content.editor_text();
        let chars: Vec<char> = text.chars().collect();
        let comments = doc
            .comments
            .iter()
            .map(|c| {
                let range = ranges.iter().find(|(id, ..)| *id == c.id);
                let (start, quote, (before, after)) = match range {
                    Some(&(_, start, end)) => (start, chars[start..end].iter().collect(), context(&text, start, end)),
                    None => (0, c.quote.clone(), Default::default()),
                };
                FileComment { id: c.id.clone(), created: c.created.clone(), text: c.text.clone(), replies: c.replies.clone(), start, quote, before, after }
            })
            .collect();
        documents.push(FileDocument { id: doc.id.clone(), title: doc.title.clone(), comments });
    }
    if documents.is_empty() {
        return Err("There are no comments to send yet".into());
    }
    let file = CommentsFile { format: FORMAT.into(), version: 1, review_id: info.id.clone(), project_id: info.project_id.clone(), reader: info.reader.clone(), documents };
    serde_json::to_vec_pretty(&file).map_err(|e| e.to_string())
}

/// Whether an id from a file has the shape one of ours would.
fn good_id(id: &str, prefix: &str) -> bool {
    id.len() <= 40 && id.strip_prefix(prefix).and_then(|rest| rest.strip_prefix('-')).is_some_and(|rest| !rest.is_empty() && rest.chars().all(|c| c.is_ascii_alphanumeric()))
}

/// The file is from someone else: everything in it is checked before anything is changed.
fn read_comments_file(project: &Project, bytes: &[u8]) -> Result<CommentsFile, String> {
    const DAMAGED: &str = "That is not a comments file from Portmanteau, or it is damaged";
    if bytes.len() > MAX_FILE {
        return Err("That file is too large to be a comments file".into());
    }
    let file: CommentsFile = serde_json::from_slice(bytes).map_err(|_| DAMAGED.to_string())?;
    if file.format != FORMAT || file.version != 1 || !good_id(&file.review_id, "review") {
        return Err(DAMAGED.into());
    }
    if file.project_id != project.id {
        return Err("These comments are for a different project".into());
    }
    let short = |text: &str, max: usize| text.chars().count() <= max;
    let comments = file.documents.iter().flat_map(|d| &d.comments);
    let count = comments.clone().map(|c| 1 + c.replies.len()).sum::<usize>();
    let sound = count <= MAX_COMMENTS
        && short(&file.reader, MAX_NAME_CHARS)
        && file.documents.iter().all(|d| short(&d.id, 40) && short(&d.title, MAX_TITLE_CHARS))
        && comments.clone().all(|c| {
            good_id(&c.id, "cmt")
                && short(&c.created, 40)
                && short(&c.text, MAX_COMMENT_CHARS)
                && short(&c.quote, MAX_COMMENT_CHARS)
                && short(&c.before, 200)
                && short(&c.after, 200)
                && c.replies.iter().all(|r| good_id(&r.id, "reply") && short(&r.created, 40) && short(&r.text, MAX_COMMENT_CHARS))
        });
    if !sound {
        return Err(DAMAGED.into());
    }
    Ok(file)
}

/// What opening a reader's comments did.
#[derive(Serialize, Default)]
pub struct Imported {
    pub reader: String,
    pub added: usize,
    pub updated: usize,
    /// Deleted here earlier, or clashing with a comment from someone else.
    pub skipped: usize,
    /// Added, but their passage could not be found.
    pub detached: usize,
    /// Comments on chapters that no longer exist: (title, quote, text).
    pub missing: Vec<Missing>,
    /// The chapters that got something new.
    pub documents: Vec<String>,
    /// Something the writer should know about the file (tracked changes left out).
    pub warning: String,
}

#[derive(Serialize)]
pub struct Missing {
    pub title: String,
    pub quote: String,
    pub text: String,
}

/// Add a reader's comments to the project. The text itself is never changed.
pub fn import_comments(project: &mut Project, bytes: &[u8]) -> Result<Imported, String> {
    add_comments(project, bytes, true)
}

/// The same, inside a change that has already taken its own checkpoint.
pub fn merge_comments(project: &mut Project, bytes: &[u8]) -> Result<Imported, String> {
    add_comments(project, bytes, false)
}

fn add_comments(project: &mut Project, bytes: &[u8], checkpoint: bool) -> Result<Imported, String> {
    let file = read_comments_file(project, bytes)?;
    // Only a copy this project sent: its record says who it was for and which chapters
    // it held. The file's own idea of the reader's name is never used.
    let record = project
        .reviews
        .iter()
        .find(|r| r.id == file.review_id)
        .ok_or_else(|| "This project has no record of sharing that copy, so its comments cannot be accepted".to_string())?;
    let reader = record.reader.clone();
    let shared: Option<HashSet<String>> = (!record.whole).then(|| record.documents.iter().cloned().collect());
    let sent: HashSet<String> = record.sent.iter().cloned().collect();
    let dismissed: HashSet<String> = project.reviews.iter().flat_map(|r| r.dismissed.iter().cloned()).collect();

    let mut out = Imported { reader: reader.clone(), ..Default::default() };
    let mut next = project.documents.clone();
    for doc in &file.documents {
        for comment in &doc.comments {
            let outside = shared.as_ref().is_some_and(|ids| !ids.contains(&doc.id));
            if outside || dismissed.contains(&comment.id) {
                out.skipped += 1;
                continue;
            }
            let replies = comment.replies.iter().map(|r| {
                let mut reply = r.clone();
                reply.author = reader.clone();
                reply
            });
            let here = next.iter_mut().find(|d| d.comments.iter().any(|c| c.id == comment.id));
            if let Some(target) = here {
                let id = target.id.clone();
                let mine = target.comments.iter_mut().find(|c| c.id == comment.id).expect("just found");
                // Only what this copy held, or what an earlier file from it added.
                if !sent.contains(&comment.id) && mine.review_id.as_deref() != Some(file.review_id.as_str()) {
                    out.skipped += 1;
                    continue;
                }
                let mut changed = false;
                // Their words are theirs to change; the author's own comment only gains replies.
                if mine.review_id.is_some() && mine.text != comment.text {
                    mine.text = comment.text.clone();
                    changed = true;
                }
                for reply in replies {
                    if !mine.replies.iter().any(|r| r.id == reply.id) {
                        mine.replies.push(reply);
                        changed = true;
                    }
                }
                if changed {
                    out.updated += 1;
                    out.documents.push(id);
                }
                continue;
            }
            // Sent out and since deleted here: it stays deleted.
            if sent.contains(&comment.id) {
                out.skipped += 1;
                continue;
            }
            let Some(target) = next.iter_mut().find(|d| d.id == doc.id) else {
                out.missing.push(Missing { title: doc.title.clone(), quote: comment.quote.clone(), text: comment.text.clone() });
                continue;
            };
            let found = locate(&target.content.editor_text(), comment.start, &comment.quote, &comment.before, &comment.after);
            if !found.is_some_and(|(start, end)| target.content.mark_comment(start, end, &comment.id)) {
                out.detached += 1;
            }
            target.comments.push(Comment {
                id: comment.id.clone(),
                author: reader.clone(),
                created: comment.created.clone(),
                text: comment.text.clone(),
                quote: comment.quote.clone(),
                resolved: false,
                replies: replies.collect(),
                review_id: Some(file.review_id.clone()),
            });
            out.added += 1;
            out.documents.push(target.id.clone());
        }
    }
    out.documents.dedup();
    if out.added + out.updated == 0 {
        return Ok(out);
    }
    if checkpoint {
        project.checkpoint(format!("Before comments from {reader}"), "review");
    }
    for doc in &mut next {
        if out.documents.contains(&doc.id) {
            doc.touch();
        }
    }
    project.documents = next;
    project.touch();
    Ok(out)
}

/// Where in the project a passage from outside is: the document and character range.
/// The surroundings decide between several matches; without them, only a passage
/// that occurs once is placed.
fn find_passage(project: &Project, quote: &str, before: &str, after: &str) -> Option<(String, usize, usize)> {
    if quote.trim().is_empty() {
        return None;
    }
    let shared = |a: &mut dyn Iterator<Item = char>, b: &mut dyn Iterator<Item = char>| a.zip(b).take_while(|(x, y)| x == y).count();
    let length = quote.chars().count();
    let mut found: Vec<(usize, String, usize)> = Vec::new();
    for doc in &project.documents {
        let text = doc.content.editor_text();
        for (byte, _) in text.match_indices(quote) {
            let score = shared(&mut text[..byte].chars().rev(), &mut before.chars().rev())
                + shared(&mut text[byte + quote.len()..].chars(), &mut after.chars());
            found.push((score, doc.id.clone(), text[..byte].chars().count()));
        }
    }
    let only = found.len() == 1;
    let (score, id, start) = found.into_iter().max_by_key(|f| f.0)?;
    (only || score >= 8).then_some((id, start, start + length))
}

/// An id that is the same each time the same Word comment is read, so it is added once.
fn word_id(comment: &WordComment) -> String {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in [&comment.author, &comment.created, &comment.text, &comment.quote].iter().flat_map(|s| s.bytes().chain([0])) {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
    }
    format!("cmt-w{hash:016x}")
}

/// Add the comments of a Word file to the chapters whose words they are on. The text
/// is never changed, and a checkpoint is taken first.
pub fn import_word(project: &mut Project, file: WordComments) -> Result<Imported, String> {
    let cut = |text: &str, max: usize| text.chars().take(max).collect::<String>();
    let mut out = Imported::default();
    if file.tracked_changes {
        out.warning = "tracked".into();
    }
    if file.comments.is_empty() {
        return Err("That Word file has no comments in it".into());
    }
    out.reader = file.comments.iter().map(|c| c.author.trim()).find(|a| !a.is_empty()).map_or_else(|| "Word".into(), |a| cut(a, MAX_NAME_CHARS));
    project.checkpoint(format!("Before comments from {}", out.reader), "review");
    let own = project.author.trim().to_string();
    // A file can claim any name, so nothing new from it counts as the writer's own (an
    // empty author). What the writer said themselves is recognised below by its words.
    let name = |author: &str| match author.trim() {
        "" => "Word".to_string(),
        a if a == own => format!("{} (Word)", cut(a, MAX_NAME_CHARS)),
        a => cut(a, MAX_NAME_CHARS),
    };
    for comment in file.comments.into_iter().take(MAX_COMMENTS) {
        let id = word_id(&comment);
        let replies: Vec<Reply> = comment
            .replies
            .iter()
            .map(|r| Reply { id: new_id("reply"), author: name(&r.author), created: r.created.clone(), text: cut(&r.text, MAX_MESSAGE_CHARS) })
            .collect();
        // The same comment already here (read before, or the writer's own come back).
        let have = project.documents.iter_mut().find_map(|d| {
            let doc = d.id.clone();
            d.comments.iter_mut().find(|c| c.id == id || (c.text == comment.text && c.quote == comment.quote)).map(|c| (doc, c))
        });
        if let Some((doc, have)) = have {
            let mut fresh = false;
            for reply in replies {
                if !have.replies.iter().any(|r| r.text == reply.text) {
                    have.replies.push(reply);
                    fresh = true;
                }
            }
            if fresh {
                out.updated += 1;
                out.documents.push(doc);
            }
            continue;
        }
        let place = find_passage(project, &comment.quote, &comment.before, &comment.after);
        let Some((doc_id, start, end)) = place else {
            out.missing.push(Missing { title: String::new(), quote: cut(&comment.quote, MAX_TITLE_CHARS), text: cut(&comment.text, MAX_MESSAGE_CHARS) });
            continue;
        };
        if let Some(doc) = project.document_mut(&doc_id) {
            let mut new = Comment::new(cut(&comment.text, MAX_MESSAGE_CHARS), comment.quote.clone());
            new.id = id.clone();
            new.author = name(&comment.author);
            if !comment.created.is_empty() {
                new.created = comment.created.clone();
            }
            new.resolved = comment.resolved;
            new.replies = replies;
            doc.comments.push(new);
            doc.content.mark_comment(start, end, &id);
            out.added += 1;
            out.documents.push(doc_id);
        }
    }
    out.documents.dedup();
    if out.added + out.updated > 0 {
        project.touch();
    }
    Ok(out)
}
