//! Shared edits: what a co-writer changed, told apart from what the author changed,
//! and applied only where the author says so.
//!
//! Three versions are compared: **base** (the copy as it was sent, or as last agreed),
//! **mine** (the author's project now) and **theirs** (what came back). The text of a
//! chapter is compared paragraph by paragraph; titles and the like one field at a time.
//! Nothing is guessed: where both changed the same thing it is a conflict.

use std::collections::{HashMap, HashSet};

use portmanteau_core::revision::{hunks_by, Hunk};
use portmanteau_core::*;
use serde::Serialize;

use crate::review;

/// One thing the other person changed.
#[derive(Serialize, Clone, Debug)]
pub struct Change {
    /// Stable for the same three versions.
    pub id: String,
    /// "text", "field", "new", "delete", "restore", "move", "order", "item", "item_new" or "item_delete".
    pub kind: &'static str,
    /// The chapter or database item concerned.
    pub title: String,
    /// For "field": which one ("title", "synopsis", "notes", "label", "status"…).
    pub field: &'static str,
    /// What the author has now.
    pub before: String,
    /// What they want instead.
    pub after: String,
    /// Both changed it.
    pub conflict: bool,
    /// What differs cannot be seen in `before` and `after`: only formatting.
    pub formatting: bool,
}

/// How to carry one change out.
enum Step {
    Text { doc: String, mine: std::ops::Range<usize>, paragraphs: Vec<RichParagraph> },
    Field { doc: String, field: &'static str, theirs: Box<Document> },
    Attach { doc: String, names: Vec<String> },
    Add { doc: Box<Document> },
    Delete { doc: String },
    Move { doc: String, parent: Option<String> },
    Order { parent: Option<String>, sequence: Vec<String> },
    Item { item: Box<DatabaseItem> },
    ItemDelete { id: String },
}

/// Paragraphs as they are compared: formatting counts, comment marks and links into
/// the rest of the project (which a copy of chapters does not have) do not.
fn keys(doc: &RichDocument) -> Vec<String> {
    let plain = doc.for_review(&|_| false);
    plain.paragraphs.iter().map(|p| serde_json::to_string(p).unwrap_or_default()).collect()
}

/// Text as the writer would read it, for showing a change. Whatever accepting it
/// would bring in is spelled out: note text, web addresses, pictures.
fn shown(paragraphs: &[RichParagraph]) -> String {
    let line = |paragraph: &RichParagraph| {
        let mut out = String::new();
        let mut link: Option<&str> = None;
        for item in &paragraph.content {
            let here = match item {
                InlineContent::Text(run) => run.link.as_deref().filter(|l| !l.starts_with("item:") && !l.starts_with(portmanteau_core::rich_text::NOTE_LINK)),
                _ => None,
            };
            // One address after the whole stretch it covers, however many runs that is.
            if link != here {
                if let Some(done) = link {
                    out.push_str(&format!(" <{done}>"));
                }
                link = here;
            }
            match item {
                InlineContent::Text(run) => out.push_str(&run.text),
                InlineContent::HardBreak => out.push('\n'),
                InlineContent::Image(image) => {
                    let file = image.asset_id.rsplit('/').next().unwrap_or_default();
                    let words = [file, &image.caption, &image.alt_text].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
                    out.push_str(&format!("▣ [{words}]"));
                }
                InlineContent::Note(note) => out.push_str(&format!(" [* {}]", shown(&note.content.paragraphs))),
            }
        }
        if let Some(done) = link {
            out.push_str(&format!(" <{done}>"));
        }
        out
    };
    paragraphs.iter().map(line).collect::<Vec<_>>().join("\n")
}

fn whole_text(doc: &RichDocument) -> String {
    shown(&doc.paragraphs)
}

/// Whether two ranges of base paragraphs touch in a way that needs a person to decide.
fn clash(a: &std::ops::Range<usize>, b: &std::ops::Range<usize>) -> bool {
    if a.is_empty() || b.is_empty() {
        a.start <= b.end && b.start <= a.end
    } else {
        a.start < b.end && b.start < a.end
    }
}

/// Where base paragraph boundary `at` is in the other version. `at` must not be inside a change.
fn map(hunks: &[Hunk], at: usize, end: bool) -> usize {
    let mut shift = 0isize;
    for h in hunks {
        let past = if end { h.old.end <= at } else { h.old.end <= at && !(h.old.is_empty() && h.old.start == at) };
        if past {
            shift += h.new.len() as isize - h.old.len() as isize;
        }
    }
    (at as isize + shift) as usize
}

/// Where as many paragraphs replace as were there, each is its own change, so one
/// person's edit to a paragraph does not tie up the ones beside it.
fn paragraph_by_paragraph(hunks: Vec<Hunk>) -> Vec<Hunk> {
    hunks
        .into_iter()
        .flat_map(|h| {
            if h.old.len() == h.new.len() {
                h.old.clone().zip(h.new.clone()).map(|(o, n)| Hunk { old: o..o + 1, new: n..n + 1 }).collect()
            } else {
                vec![h]
            }
        })
        .collect()
}

/// The changes to one chapter's text.
fn text_changes(title: &str, id: &str, base: &RichDocument, mine: &RichDocument, theirs: &RichDocument, out: &mut Vec<(Change, Step)>) {
    let (base_keys, mine_keys, their_keys) = (keys(base), keys(mine), keys(theirs));
    let my_hunks = paragraph_by_paragraph(hunks_by(&base_keys, &mine_keys));
    let their_hunks = paragraph_by_paragraph(hunks_by(&base_keys, &their_keys));
    let mut done = 0;
    while done < their_hunks.len() {
        // Grow one stretch of the base until no change on either side crosses its edge.
        let mut range = their_hunks[done].old.clone();
        let mut mine_here = false;
        loop {
            let before = range.clone();
            for h in &their_hunks[done..] {
                if clash(&range, &h.old) {
                    range = range.start.min(h.old.start)..range.end.max(h.old.end);
                }
            }
            for h in &my_hunks {
                if clash(&range, &h.old) {
                    mine_here = true;
                    range = range.start.min(h.old.start)..range.end.max(h.old.end);
                }
            }
            if range == before {
                break;
            }
        }
        while done < their_hunks.len() && clash(&range, &their_hunks[done].old) {
            done += 1;
        }
        let mine_range = map(&my_hunks, range.start, false)..map(&my_hunks, range.end, true);
        let their_range = map(&their_hunks, range.start, false)..map(&their_hunks, range.end, true);
        let mine_range = mine_range.start.min(mine_range.end)..mine_range.end;
        if mine_keys[mine_range.clone()] == their_keys[their_range.clone()] {
            continue; // both made the same change
        }
        let replacement = theirs.paragraphs[their_range].to_vec();
        let (before, after) = (shown(&mine.paragraphs[mine_range.clone()]), shown(&replacement));
        out.push((

            Change {
                id: format!("{id}|text|{}", range.start),
                kind: "text",
                title: title.to_string(),
                field: "",
                formatting: before == after,
                before,
                after,
                conflict: mine_here,
            },
            Step::Text { doc: id.to_string(), mine: mine_range, paragraphs: replacement },
        ));
    }
}

const FIELDS: &[&str] = &["title", "synopsis", "notes", "label", "status", "include_in_export", "show_title", "list_in_contents", "word_target"];

fn attached(doc: &Document) -> &[String] {
    doc.research.as_ref().map_or(&[], |r| &r.attachments)
}

/// A field's value to compare, and to show.
fn field(doc: &Document, name: &str) -> (String, String) {
    let yes = |b: bool| if b { "✓" } else { "✗" }.to_string();
    let same = |s: String| (s.clone(), s);
    match name {
        "title" => same(doc.title.clone()),
        "synopsis" => (keys(&doc.synopsis).concat(), whole_text(&doc.synopsis)),
        "notes" => (keys(&doc.notes).concat(), whole_text(&doc.notes)),
        "label" => same(doc.label.clone()),
        "status" => same(doc.status.clone()),
        "include_in_export" => same(yes(doc.include_in_export)),
        "show_title" => same(yes(doc.show_title)),
        "list_in_contents" => same(yes(doc.list_in_contents)),
        _ => same(doc.word_target.to_string()),
    }
}

/// Whether they changed anything about a document since `base`.
fn changed(base: &Document, now: &Document) -> bool {
    keys(&base.content) != keys(&now.content) || FIELDS.iter().any(|f| field(base, f).0 != field(now, f).0)
}

/// The id of a document from their file, if it has the shape ours do.
fn sound_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 60 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// The returned file says what it likes; only what was sent, and what is new, is heard.
/// Whether the database travelled comes from this project's own record.
fn confine(mine: &Project, base: &Project, theirs: &mut Project, whole: bool) {
    let shared: HashSet<&str> = base.documents.iter().map(|d| d.id.as_str()).collect();
    theirs.documents.retain(|d| shared.contains(d.id.as_str()) || mine.document(&d.id).is_none());
    if whole {
        let sent: HashSet<&str> = base.items.iter().map(|i| i.id.as_str()).collect();
        theirs.items.retain(|i| sent.contains(i.id.as_str()) || !mine.items.iter().any(|m| m.id == i.id));
    } else {
        theirs.items.clear();
    }
}

fn compare(base: &Project, mine: &Project, theirs: &Project, whole: bool) -> Vec<(Change, Step)> {
    let mut out = Vec::new();
    let find = |project: &'_ Project, id: &str| -> Option<Document> { project.document(id).cloned() };
    // Their fixed folders are mine, whatever ids a copy gave them.
    let mut folder_of: HashMap<String, String> = HashMap::new();
    for doc in theirs.documents.iter().filter(|d| d.is_special_folder()) {
        if let Some(own) = mine.documents.iter().find(|d| d.is_special_folder() && d.title == doc.title) {
            folder_of.insert(doc.id.clone(), own.id.clone());
        }
    }
    let parent_in_mine = |parent: &Option<String>| parent.as_ref().map(|p| folder_of.get(p).cloned().unwrap_or_else(|| p.clone()));

    // Documents they added or changed, in their reading order (folders before what is in them).
    for theirs_doc in theirs.ordered_documents() {
        let id = theirs_doc.id.clone();
        // The fixed folders are the author's: not renamed or moved, whatever a file claims.
        let fixed = |p: &Project| p.document(&id).is_some_and(Document::is_special_folder);
        if !sound_id(&id) || theirs_doc.is_special_folder() || fixed(mine) || fixed(base) {
            continue;
        }
        let mine_doc = find(mine, &id);
        let base_doc = find(base, &id);
        let name = mine_doc.as_ref().map_or(&theirs_doc.title, |d| &d.title).clone();
        let added = |kind: &'static str, conflict: bool| {
            let mut doc = theirs_doc.clone();
            doc.parent = parent_in_mine(&doc.parent);
            doc.snapshots.clear();
            doc.comments.clear();
            doc.content.keep_comments(&|_| false);
            // Attached files are named, so the writer sees what comes with it.
            let mut after = whole_text(&doc.content);
            for name in attached(&doc) {
                after.push_str(&format!("\n[{name}]"));
            }
            let source = doc.research.as_ref().map_or(String::new(), |r| r.source.clone());
            for extra in [whole_text(&doc.synopsis), whole_text(&doc.notes), doc.label.clone(), doc.status.clone(), source] {
                if !extra.is_empty() {
                    after.push_str(&format!("\n\n{extra}"));
                }
            }
            (
                Change { id: format!("{}|{kind}", doc.id), kind, title: doc.title.clone(), field: "", before: String::new(), after, conflict, formatting: false },
                Step::Add { doc: Box::new(doc) },
            )
        };
        match (base_doc, mine_doc) {
            (None, None) => out.push(added("new", false)),
            // Deleted here; only worth asking about if they worked on it.
            (Some(b), None) if changed(&b, theirs_doc) => out.push(added("restore", true)),
            (Some(b), Some(m)) => {
                if !m.kind.is_folder() {
                    text_changes(&name, &id, &b.content, &m.content, &theirs_doc.content, &mut out);
                }
                for &f in FIELDS {
                    let (old, _) = field(&b, f);
                    let (my, my_shown) = field(&m, f);
                    let (their, their_shown) = field(theirs_doc, f);
                    if their == old || their == my {
                        continue;
                    }
                    out.push((
                        Change { id: format!("{id}|{f}"), kind: "field", title: name.clone(), field: f, formatting: my_shown == their_shown, before: my_shown, after: their_shown, conflict: my != old },
                        Step::Field { doc: id.clone(), field: f, theirs: Box::new(theirs_doc.clone()) },
                    ));
                }
                // Files they attached. What they removed stays: a file is never deleted for them.
                let new: Vec<String> = attached(theirs_doc).iter().filter(|n| !attached(&b).contains(n) && !attached(&m).contains(n)).cloned().collect();
                if !new.is_empty() {
                    let have = attached(&m).join("\n");
                    let after = attached(&m).iter().chain(&new).cloned().collect::<Vec<_>>().join("\n");
                    out.push((
                        Change { id: format!("{id}|attachments"), kind: "field", title: name.clone(), field: "attachments", before: have, after, conflict: false, formatting: false },
                        Step::Attach { doc: id.clone(), names: new },
                    ));
                }
                let (was, now, here) = (parent_in_mine(&b.parent), parent_in_mine(&theirs_doc.parent), m.parent.clone());
                if was != now && here != now {
                    let folder = |p: &Option<String>| p.as_deref().and_then(|p| mine.document(p).or_else(|| theirs.document(p))).map(|d| d.title.clone()).unwrap_or_default();
                    out.push((
                        Change { id: format!("{id}|move"), kind: "move", title: name.clone(), field: "", before: folder(&here), after: folder(&now), conflict: here != was, formatting: false },
                        Step::Move { doc: id.clone(), parent: now },
                    ));
                }
            }
            _ => {}
        }
    }

    // Documents they removed.
    for b in &base.documents {
        if theirs.document(&b.id).is_some() || b.is_special_folder() {
            continue;
        }
        let Some(m) = mine.document(&b.id) else { continue };
        out.push((
            Change { id: format!("{}|delete", b.id), kind: "delete", title: m.title.clone(), field: "", before: whole_text(&m.content), after: String::new(), conflict: changed(b, m), formatting: false },
            Step::Delete { doc: b.id.clone() },
        ));
    }

    // The order within a folder.
    let folders: HashSet<Option<String>> = theirs.documents.iter().map(|d| d.parent.clone()).collect();
    let mut folders: Vec<Option<String>> = folders.into_iter().collect();
    folders.sort();
    for folder in folders {
        let here = parent_in_mine(&folder);
        let sequence = |project: &Project, parent: &Option<String>| -> Vec<String> {
            let mut docs: Vec<&Document> = project.documents.iter().filter(|d| d.parent == *parent && !d.is_special_folder()).collect();
            docs.sort_by_key(|d| d.order);
            docs.into_iter().map(|d| d.id.clone()).collect()
        };
        let base_folder = base.documents.iter().find(|d| d.parent == folder).map(|_| folder.clone()).unwrap_or_else(|| folder.clone());
        let (was, mine_now, their_now) = (sequence(base, &base_folder), sequence(mine, &here), sequence(theirs, &folder));
        let common: HashSet<&String> = was.iter().filter(|id| mine_now.contains(id) && their_now.contains(id)).collect();
        let only = |list: &[String]| -> Vec<String> { list.iter().filter(|id| common.contains(id)).cloned().collect() };
        let (was, mine_now, their_now) = (only(&was), only(&mine_now), only(&their_now));
        if their_now == was || their_now == mine_now {
            continue;
        }
        let name = |id: &String| mine.document(id).map(|d| d.title.clone()).unwrap_or_default();
        let listing = |list: &[String]| list.iter().map(name).collect::<Vec<_>>().join("\n");
        let key = here.clone().unwrap_or_default();
        let title = here.as_deref().and_then(|p| mine.document(p)).map(|d| d.title.clone()).unwrap_or_default();
        out.push((
            Change { id: format!("{key}|order"), kind: "order", title, field: "", before: listing(&mine_now), after: listing(&their_now), conflict: mine_now != was, formatting: false },
            Step::Order { parent: here, sequence: their_now },
        ));
    }

    // The story database travels only with the whole project.
    if whole {
        let item_key = |i: &DatabaseItem| format!("{}\n{:?}\n{}\n{}", i.title, i.kind, i.tags.join(","), keys(&i.notes).concat());
        let item_shown = |i: &DatabaseItem| [i.title.clone(), i.tags.join(", "), whole_text(&i.notes)].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n");
        for t in theirs.items.iter().filter(|i| sound_id(&i.id)) {
            let b = base.items.iter().find(|i| i.id == t.id);
            let m = mine.items.iter().find(|i| i.id == t.id);
            let (kind, conflict) = match (b, m) {
                (None, None) => ("item_new", false),
                (Some(b), Some(m)) if item_key(t) != item_key(b) && item_key(t) != item_key(m) => ("item", item_key(m) != item_key(b)),
                (Some(b), None) if item_key(t) != item_key(b) => ("item_new", true),
                _ => continue,
            };
            let (before, after) = (m.map(item_shown).unwrap_or_default(), item_shown(t));
            out.push((
                Change { id: format!("{}|{kind}", t.id), kind, title: t.title.clone(), field: "", formatting: before == after, before, after, conflict },
                Step::Item { item: Box::new(t.clone()) },
            ));
        }
        for b in &base.items {
            if theirs.items.iter().any(|i| i.id == b.id) {
                continue;
            }
            let Some(m) = mine.items.iter().find(|i| i.id == b.id) else { continue };
            out.push((
                Change { id: format!("{}|item_delete", b.id), kind: "item_delete", title: m.title.clone(), field: "", before: item_shown(m), after: String::new(), conflict: item_key(m) != item_key(b), formatting: false },
                Step::ItemDelete { id: b.id.clone() },
            ));
        }
    }
    out
}

/// A returned copy, checked against the record of what was sent.
struct Returned {
    whole: bool,
    theirs: Project,
    base: Project,
    record: usize,
    reader: String,
}

fn check(mine: &Project, mut theirs: Project) -> Result<Returned, String> {
    let info = theirs.review.as_ref().ok_or_else(|| "That zip is not a copy that was shared from here".to_string())?;
    if info.project_id != mine.id {
        return Err("That copy belongs to a different project".into());
    }
    let record = mine
        .reviews
        .iter()
        .position(|r| r.id == info.id && r.can_edit)
        .ok_or_else(|| "This project has no record of sharing that copy for editing".to_string())?;
    let base: Project = serde_json::from_str(&mine.reviews[record].base).map_err(|_| "The record of what was sent is missing or damaged".to_string())?;
    let reader = mine.reviews[record].reader.clone();
    let whole = mine.reviews[record].whole;
    confine(mine, &base, &mut theirs, whole);
    Ok(Returned { whole, theirs, base, record, reader })
}

/// What can be shown before anything is decided.
#[derive(Serialize)]
pub struct Proposal {
    pub reader: String,
    pub changes: Vec<Change>,
    /// New comments and replies, which are added along with whatever is accepted.
    pub comments: usize,
}

pub fn propose(mine: &Project, theirs: Project) -> Result<Proposal, String> {
    let returned = check(mine, theirs)?;
    let changes = compare(&returned.base, mine, &returned.theirs, returned.whole).into_iter().map(|(change, _)| change).collect();
    // Count on a throwaway copy, so nothing here changes.
    let mut trial = mine.clone();
    let comments = merge_comments(&mut trial, &returned)?;
    Ok(Proposal { reader: returned.reader, changes, comments })
}

#[derive(Serialize)]
pub struct Applied {
    pub reader: String,
    pub accepted: usize,
    pub comments: usize,
    /// Chapters that changed.
    pub documents: Vec<String>,
}

/// New comments and replies from their copy. A comment the author has deleted stays deleted.
fn merge_comments(project: &mut Project, returned: &Returned) -> Result<usize, String> {
    let mut theirs = returned.theirs.clone();
    let dismissed: HashSet<&str> = returned.base.documents.iter().flat_map(|d| &d.comments).map(|c| c.id.as_str())
        .filter(|id| !project.documents.iter().any(|d| d.comments.iter().any(|c| c.id == *id)))
        .collect();
    for doc in &mut theirs.documents {
        doc.comments.retain(|c| !dismissed.contains(c.id.as_str()));
    }
    if theirs.documents.iter().all(|d| d.comments.is_empty()) {
        return Ok(0);
    }
    let file = review::comments_file(&theirs)?;
    let done = review::merge_comments(project, &file)?;
    Ok(done.added + done.updated)
}

/// Carry out the accepted changes. Everything not accepted is turned down: what was
/// returned becomes the new base, so it is not offered again.
pub fn apply(mine: &mut Project, theirs: Project, accept: &[String]) -> Result<Applied, String> {
    let returned = check(mine, theirs)?;
    let mut steps: Vec<(Change, Step)> = compare(&returned.base, mine, &returned.theirs, returned.whole).into_iter().filter(|(c, _)| accept.contains(&c.id)).collect();
    let mut applied = Applied { reader: returned.reader.clone(), accepted: steps.len(), comments: 0, documents: Vec::new() };
    mine.checkpoint(format!("Before changes from {}", returned.reader), "review");

    // Where the author's comments are now, to find them again if their paragraph is replaced.
    let old: Vec<(String, String, Vec<(String, usize, usize)>)> = mine.documents.iter().map(|d| (d.id.clone(), d.content.editor_text(), d.content.comment_ranges())).collect();

    // Later paragraphs first, so earlier ranges stay right.
    steps.sort_by_key(|(_, step)| match step {
        Step::Add { .. } => (0, 0),
        Step::Text { mine, .. } => (1, usize::MAX - mine.start),
        Step::Field { .. } | Step::Attach { .. } | Step::Item { .. } => (2, 0),
        Step::Move { .. } => (3, 0),
        Step::Order { .. } => (4, 0),
        Step::Delete { .. } | Step::ItemDelete { .. } => (5, 0),
    });
    for (_, step) in steps {
        match step {
            Step::Text { doc, mine: range, paragraphs } => {
                if let Some(d) = mine.document_mut(&doc) {
                    d.content.paragraphs.splice(range, paragraphs);
                    d.content.keep_comments(&|id| d.comments.iter().any(|c| c.id == id));
                    if d.content.paragraphs.is_empty() {
                        d.content = RichDocument::from_plain_text("", "body");
                    }
                    applied.documents.push(doc);
                }
            }
            Step::Field { doc, field, theirs } => {
                let claims = field == "title" && mine.document(&doc).is_some_and(|d| Document { title: theirs.title.clone(), ..d.clone() }.is_special_folder());
                if let Some(d) = mine.document_mut(&doc).filter(|_| !claims) {
                    match field {
                        "title" => d.title = theirs.title,
                        "synopsis" => d.synopsis = theirs.synopsis,
                        "notes" => d.notes = theirs.notes,
                        "label" => d.label = theirs.label,
                        "status" => d.status = theirs.status,
                        "include_in_export" => d.include_in_export = theirs.include_in_export,
                        "show_title" => d.show_title = theirs.show_title,
                        "list_in_contents" => d.list_in_contents = theirs.list_in_contents,
                        _ => d.word_target = theirs.word_target,
                    }
                    applied.documents.push(doc);
                }
            }
            Step::Attach { doc, names } => {
                if let Some(d) = mine.document_mut(&doc) {
                    d.research_meta().attachments.extend(names);
                    applied.documents.push(doc);
                }
            }
            Step::Add { mut doc } => {
                // A folder that was not accepted: the chapter goes to the Contents folder instead.
                if doc.parent.as_deref().is_some_and(|p| mine.document(p).is_none()) {
                    doc.parent = mine.documents.iter().find(|d| d.is_special_folder() && d.title == "Contents").map(|d| d.id.clone());
                }
                doc.order = mine.documents.iter().filter(|d| d.parent == doc.parent).map(|d| d.order + 1).max().unwrap_or(0);
                applied.documents.push(doc.id.clone());
                mine.documents.push(*doc);
            }
            Step::Move { doc, parent } => {
                let inside = |mut at: Option<String>| {
                    for _ in 0..=mine.documents.len() {
                        match at {
                            Some(id) if id == doc => return true,
                            Some(id) => at = mine.document(&id).and_then(|d| d.parent.clone()),
                            None => return false,
                        }
                    }
                    true
                };
                let claims = mine.document(&doc).is_some_and(|d| Document { parent: parent.clone(), ..d.clone() }.is_special_folder());
                if !claims && parent.as_deref().is_none_or(|p| mine.document(p).is_some()) && !inside(parent.clone()) {
                    let order = mine.documents.iter().filter(|d| d.parent == parent).map(|d| d.order + 1).max().unwrap_or(0);
                    if let Some(d) = mine.document_mut(&doc) {
                        d.parent = parent;
                        d.order = order;
                        applied.documents.push(doc);
                    }
                }
            }
            Step::Order { parent, sequence } => {
                let mut siblings: Vec<(i32, String)> = mine.documents.iter().filter(|d| d.parent == parent).map(|d| (d.order, d.id.clone())).collect();
                siblings.sort();
                // Their order fills the places the shared chapters hold; the others stay put.
                let mut next = sequence.iter().filter(|id| siblings.iter().any(|(_, s)| s == *id));
                for (order, (_, id)) in siblings.iter().enumerate() {
                    let here = if sequence.contains(id) { next.next().unwrap_or(id) } else { id };
                    if let Some(d) = mine.document_mut(here) {
                        d.order = order as i32;
                    }
                }
            }
            Step::Delete { doc } => {
                let parent = mine.document(&doc).and_then(|d| d.parent.clone());
                // Anything inside that they did not delete (the author's own) moves up.
                for child in mine.documents.iter_mut().filter(|d| d.parent.as_deref() == Some(doc.as_str())) {
                    child.parent = parent.clone();
                }
                mine.documents.retain(|d| d.id != doc);
            }
            Step::Item { item } => match mine.items.iter_mut().find(|i| i.id == item.id) {
                Some(own) => *own = *item,
                None => mine.items.push(*item),
            },
            Step::ItemDelete { id } => mine.items.retain(|i| i.id != id),
        }
    }

    for (id, text, ranges) in old {
        let Some(doc) = mine.document_mut(&id) else { continue };
        let attached: HashSet<String> = doc.content.comment_ranges().into_iter().map(|r| r.0).collect();
        for (comment, start, end) in ranges {
            if attached.contains(&comment) {
                continue;
            }
            let passage: String = text.chars().skip(start).take(end - start).collect();
            let (before, after) = context(&text, start, end);
            if let Some((start, end)) = locate(&doc.content.editor_text(), start, &passage, &before, &after) {
                doc.content.mark_comment(start, end, &comment);
            }
        }
    }
    applied.comments = merge_comments(mine, &returned)?;

    applied.documents.sort();
    applied.documents.dedup();
    for id in &applied.documents {
        if let Some(doc) = mine.document_mut(id) {
            doc.touch();
        }
    }
    mine.ensure_folders();
    mine.normalize_matter();

    let mut agreed = returned.theirs;
    agreed.checkpoints.clear();
    agreed.history.clear();
    agreed.activity.clear();
    agreed.reviews.clear();
    for doc in &mut agreed.documents {
        doc.snapshots.clear();
    }
    mine.reviews[returned.record].base = serde_json::to_string(&agreed).map_err(|e| e.to_string())?;
    mine.touch();
    Ok(applied)
}

