//! The comments in a Word file, each with the words it was put on, so they can be
//! placed back on the same words in a project. Nothing else is read.

use std::collections::HashMap;

use crate::docx::{attr, is, parse_xml, read_part};

const MAX_COMMENTS: usize = 5_000;
/// How much text on each side of a passage goes with it.
const CONTEXT: usize = 32;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct WordReply {
    pub author: String,
    /// "YYYY-MM-DD HH:MM", or empty.
    pub created: String,
    pub text: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct WordComment {
    pub author: String,
    pub created: String,
    pub text: String,
    pub resolved: bool,
    /// The words commented on (paragraphs joined by newlines) and what surrounds them.
    pub quote: String,
    pub before: String,
    pub after: String,
    pub replies: Vec<WordReply>,
}

#[derive(Debug, Default)]
pub struct WordComments {
    pub comments: Vec<WordComment>,
    /// The file has tracked changes, which are not brought in.
    pub tracked_changes: bool,
}

struct Said {
    id: String,
    author: String,
    created: String,
    text: String,
    /// The id Word links replies by (the last paragraph's).
    para: String,
}

/// "2026-12-22T10:05:00Z" as "2026-12-22 10:05".
fn stamp(date: &str) -> String {
    date.get(..16).map(|d| d.replace('T', " ")).unwrap_or_default()
}

pub fn docx_comments(bytes: &[u8]) -> Result<WordComments, String> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| format!("Could not open the Word file: {e}"))?;
    let body = read_part(&mut archive, "word/document.xml").text().ok_or("This is not a Word file Portmanteau can read")?;
    let document = parse_xml(&body).map_err(|e| format!("Could not read the Word file: {e}"))?;

    // The text as characters, and where each commented stretch starts and ends in it.
    let mut text: Vec<char> = Vec::new();
    let mut starts: HashMap<String, usize> = HashMap::new();
    let mut ends: HashMap<String, usize> = HashMap::new();
    let mut points: HashMap<String, (usize, usize)> = HashMap::new();
    let mut tracked_changes = false;
    let mut paragraph_start = 0;
    let mut first = true;
    for node in document.descendants().filter(|n| n.is_element()) {
        let name = node.tag_name().name();
        match name {
            "p" => {
                if !first {
                    text.push('\n');
                }
                first = false;
                paragraph_start = text.len();
            }
            "t" => text.extend(node.text().unwrap_or_default().chars()),
            "tab" if node.parent().is_some_and(|p| is(&p, "r")) => text.push('\t'),
            "br" if node.parent().is_some_and(|p| is(&p, "r")) && attr(&node, "type").is_none() => text.push('\u{2028}'),
            "ins" | "del" | "moveFrom" | "moveTo" => tracked_changes = true,
            "commentRangeStart" => {
                if let Some(id) = attr(&node, "id") {
                    starts.insert(id.to_string(), text.len());
                }
            }
            "commentRangeEnd" => {
                if let Some(id) = attr(&node, "id") {
                    ends.insert(id.to_string(), text.len());
                }
            }
            "commentReference" => {
                if let Some(id) = attr(&node, "id") {
                    points.insert(id.to_string(), (paragraph_start, text.len()));
                }
            }
            _ => {}
        }
    }

    let Some(xml) = read_part(&mut archive, "word/comments.xml").text() else {
        return Ok(WordComments { comments: Vec::new(), tracked_changes });
    };
    let parsed = parse_xml(&xml).map_err(|e| format!("Could not read the comments: {e}"))?;
    let said: Vec<Said> = parsed
        .descendants()
        .filter(|n| is(n, "comment"))
        .take(MAX_COMMENTS)
        .map(|node| {
            let paragraphs: Vec<_> = node.descendants().filter(|n| is(n, "p")).collect();
            let words = paragraphs
                .iter()
                .map(|p| p.descendants().filter(|n| is(n, "t")).filter_map(|n| n.text()).collect::<String>())
                .collect::<Vec<_>>()
                .join("\n");
            Said {
                id: attr(&node, "id").unwrap_or_default().to_string(),
                author: attr(&node, "author").unwrap_or_default().to_string(),
                created: stamp(attr(&node, "date").unwrap_or_default()),
                text: words.trim().to_string(),
                para: paragraphs.last().and_then(|p| attr(p, "paraId")).unwrap_or_default().to_string(),
            }
        })
        .collect();

    // Which comments answer which, and which are marked done.
    let mut parents: HashMap<String, String> = HashMap::new();
    let mut done: HashMap<String, bool> = HashMap::new();
    if let Some(xml) = read_part(&mut archive, "word/commentsExtended.xml").text() {
        if let Ok(extended) = parse_xml(&xml) {
            for node in extended.descendants().filter(|n| n.tag_name().name() == "commentEx") {
                let Some(para) = attr(&node, "paraId") else { continue };
                if let Some(parent) = attr(&node, "paraIdParent") {
                    parents.insert(para.to_string(), parent.to_string());
                }
                done.insert(para.to_string(), attr(&node, "done") == Some("1"));
            }
        }
    }

    let slice = |from: usize, to: usize| -> String { text[from.min(text.len())..to.min(text.len())].iter().collect() };
    let mut comments: Vec<WordComment> = Vec::new();
    let mut by_para: HashMap<&str, usize> = HashMap::new();
    let mut replies: Vec<&Said> = Vec::new();
    for comment in &said {
        if parents.contains_key(&comment.para) {
            replies.push(comment);
            continue;
        }
        let range = match (starts.get(&comment.id), ends.get(&comment.id)) {
            (Some(&s), Some(&e)) if s < e => Some((s, e)),
            // No stretch was chosen: take the paragraph the comment sits in.
            _ => points.get(&comment.id).copied(),
        };
        let (start, end) = range.unwrap_or((0, 0));
        by_para.insert(&comment.para, comments.len());
        comments.push(WordComment {
            author: comment.author.clone(),
            created: comment.created.clone(),
            text: comment.text.clone(),
            resolved: done.get(&comment.para).copied().unwrap_or(false),
            quote: slice(start, end),
            before: slice(start.saturating_sub(CONTEXT), start),
            after: slice(end, end + CONTEXT),
            replies: Vec::new(),
        });
    }
    for reply in replies {
        if let Some(&n) = parents.get(&reply.para).and_then(|p| by_para.get(p.as_str())) {
            comments[n].replies.push(WordReply { author: reply.author.clone(), created: reply.created.clone(), text: reply.text.clone() });
        }
    }
    Ok(WordComments { comments, tracked_changes })
}
