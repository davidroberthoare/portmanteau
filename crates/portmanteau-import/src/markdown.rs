//! Markdown prose: headings, paragraphs, emphasis and web links.
//!
//! A level-1 heading (`# Title`) starts a new document and names it; if the
//! file has none, level-2 headings do. Deeper headings stay in the text as bold
//! lines. `**bold**`, `*italic*` / `_italic_`, `~~strike~~` and `[text](https://…)`
//! links are carried; pictures, tables, raw HTML and footnotes are set aside
//! with a note, and list items keep a bullet or number as plain text (the text
//! model has no lists). A `---` block at the very top is read for `title:` and
//! `author:`.

use portmanteau_core::{DocKind, InlineContent, InlineMark, Medium, RichDocument, RichParagraph, TextRun};

use std::collections::HashMap;

use crate::{ImportedDocument, Notes, Parsed, Split};

pub(crate) fn import(text: &str, split: Split, notes: &mut Notes) -> Parsed {
    let mut title = None;
    let mut author = None;
    let body = strip_front_matter(text, &mut title, &mut author);
    let mut defs: HashMap<String, String> = HashMap::new();
    let blocks = blocks(&body, notes, &mut defs);
    // Headings split the file at the shallowest level that appears: `#`, else `##`.
    let split_level = if split == Split::Auto {
        [1u8, 2].into_iter().find(|level| blocks.iter().any(|b| matches!(b, Block::Heading(l, _) if l == level)))
    } else {
        None
    };

    let new_doc = |name: String| ImportedDocument {
        title: name,
        kind: DocKind::Chapter,
        medium: Medium::Prose,
        content: RichDocument::default(),
        synopsis: String::new(),
    };
    let mut documents: Vec<ImportedDocument> = Vec::new();
    let mut current = new_doc(String::new());
    for block in blocks {
        match block {
            Block::Heading(level, text) if Some(level) == split_level => {
                if !current.content.paragraphs.is_empty() || !current.title.is_empty() {
                    documents.push(current);
                }
                current = new_doc(strip_marks(&text));
            }
            Block::Heading(_, text) => {
                let mut content = inline(&text, notes, &mut defs);
                for item in &mut content {
                    if let InlineContent::Text(run) = item {
                        if !run.marks.contains(&InlineMark::Bold) {
                            run.marks.push(InlineMark::Bold);
                        }
                    }
                }
                current.content.paragraphs.push(RichParagraph { parallel: false, drop_cap: false, border: false, style_id: "body".into(), content });
            }
            Block::Plain(text) => {
                current.content.paragraphs.push(RichParagraph { parallel: false, drop_cap: false, border: false,
                    style_id: "body".into(),
                    content: vec![InlineContent::Text(TextRun::plain(text))],
                });
            }
            Block::Text(text, break_after_lines) => {
                let mut content = Vec::new();
                for (n, line) in text.split('\n').enumerate() {
                    if n > 0 {
                        if break_after_lines {
                            content.push(InlineContent::HardBreak);
                        } else {
                            content.push(InlineContent::Text(TextRun::plain(" ")));
                        }
                    }
                    content.extend(inline(line, notes, &mut defs));
                }
                current.content.paragraphs.push(RichParagraph { parallel: false, drop_cap: false, border: false, style_id: "body".into(), content });
            }
        }
    }
    if !current.content.paragraphs.is_empty() || !current.title.is_empty() || documents.is_empty() {
        documents.push(current);
    }
    // A single `# Title` over the whole text names the work, not a one-chapter book.
    Parsed { title, author, contact: None, draft_date: None, documents, images: Vec::new(), styles: Vec::new() }
}

enum Block {
    Heading(u8, String),
    /// Text kept exactly as written (a scene break's asterisks are not emphasis).
    Plain(String),
    /// Paragraph text; its lines are joined with a space, or kept as line
    /// breaks when the writer ended them with two spaces or a backslash.
    Text(String, bool),
}

fn strip_front_matter(text: &str, title: &mut Option<String>, author: &mut Option<String>) -> String {
    let mut lines = text.lines();
    if lines.next().map(str::trim) != Some("---") {
        return text.to_string();
    }
    let rest: Vec<&str> = lines.collect();
    let Some(end) = rest.iter().position(|l| matches!(l.trim(), "---" | "...")) else {
        return text.to_string();
    };
    for line in &rest[..end] {
        if let Some((key, value)) = line.split_once(':') {
            let value = value.trim().trim_matches(['"', '\'']).to_string();
            match key.trim().to_ascii_lowercase().as_str() {
                "title" if !value.is_empty() => *title = Some(value),
                "author" if !value.is_empty() => *author = Some(value),
                _ => {}
            }
        }
    }
    rest[end + 1..].join("\n")
}

fn blocks(text: &str, notes: &mut Notes, defs: &mut HashMap<String, String>) -> Vec<Block> {
    let mut out = Vec::new();
    let mut lines: Vec<String> = Vec::new();
    let mut hard = false;
    let mut in_code = false;
    let flush = |lines: &mut Vec<String>, hard: &mut bool, out: &mut Vec<Block>| {
        if !lines.is_empty() {
            out.push(Block::Text(lines.join("\n"), *hard));
            lines.clear();
            *hard = false;
        }
    };
    for raw in text.lines() {
        let line = raw.trim_end_matches('\r');
        let trimmed = line.trim();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            flush(&mut lines, &mut hard, &mut out);
            in_code = !in_code;
            continue;
        }
        if in_code {
            if !trimmed.is_empty() {
                out.push(Block::Text(trimmed.to_string(), false));
            }
            continue;
        }
        if trimmed.is_empty() {
            flush(&mut lines, &mut hard, &mut out);
            continue;
        }
        // ATX headings.
        let hashes = trimmed.chars().take_while(|c| *c == '#').count();
        if (1..=6).contains(&hashes) && trimmed[hashes..].starts_with(' ') {
            flush(&mut lines, &mut hard, &mut out);
            out.push(Block::Heading(hashes as u8, trimmed[hashes..].trim().trim_end_matches('#').trim().to_string()));
            continue;
        }
        // Scene break / rule.
        if trimmed.len() >= 3 && trimmed.chars().all(|c| matches!(c, '-' | '*' | '_' | ' ')) && trimmed.chars().filter(|c| *c != ' ').count() >= 3 {
            flush(&mut lines, &mut hard, &mut out);
            out.push(Block::Plain("* * *".into()));
            continue;
        }
        if trimmed.starts_with('<') && trimmed.ends_with('>') {
            notes.dropped("HTML element", 1);
            continue;
        }
        if trimmed.starts_with('|') && trimmed.ends_with('|') {
            notes.dropped("table row", 1);
            continue;
        }
        // A footnote's text: `[^id]: text` (used where `[^id]` appears).
        if let Some(rest) = trimmed.strip_prefix("[^") {
            if let Some((id, text)) = rest.split_once("]:") {
                // A note's text is capped, and each definition is used once (below),
                // so a few lines cannot be multiplied into a huge document.
                defs.insert(id.trim().to_string(), text.trim().chars().take(MAX_NOTE_CHARS).collect());
                continue;
            }
        }
        // Quotes and lists: the text is kept, the marker becomes plain text.
        let (is_item, content) = list_item(trimmed);
        if is_item {
            flush(&mut lines, &mut hard, &mut out);
            out.push(Block::Text(content, false));
            continue;
        }
        let content = trimmed.strip_prefix('>').map(str::trim_start).unwrap_or(trimmed);
        if line.ends_with("  ") || line.ends_with('\\') {
            hard = true;
        }
        lines.push(content.trim_end_matches('\\').to_string());
    }
    flush(&mut lines, &mut hard, &mut out);
    out
}

/// "- item", "* item", "+ item" become "• item"; "1. item" keeps its number.
fn list_item(line: &str) -> (bool, String) {
    for marker in ["- ", "* ", "+ "] {
        if let Some(rest) = line.strip_prefix(marker) {
            return (true, format!("• {}", rest.trim()));
        }
    }
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    if (1..=3).contains(&digits) {
        let rest = &line[digits..];
        if let Some(rest) = rest.strip_prefix(". ").or_else(|| rest.strip_prefix(") ")) {
            return (true, format!("{}. {}", &line[..digits], rest.trim()));
        }
    }
    (false, String::new())
}

/// The text of a line with emphasis marks removed (for a heading's title).
fn strip_marks(text: &str) -> String {
    let mut notes = Notes::default();
    inline(text, &mut notes, &mut HashMap::new())
        .into_iter()
        .filter_map(|item| match item {
            InlineContent::Text(run) => Some(run.text),
            _ => None,
        })
        .collect()
}

/// Links nested inside link labels are read this many levels deep; deeper
/// brackets are plain text (a hostile file could otherwise nest without end).
const MAX_LINK_DEPTH: u8 = 4;
/// The longest footnote text read, in characters.
const MAX_NOTE_CHARS: usize = 20_000;
/// A link's label and address are looked for this far ahead, so a line full of
/// unmatched `[` cannot make reading quadratic, and a line longer than
/// `MAX_LINK_LINE` carries no links at all.
const LINK_LOOKAHEAD: usize = 2000;
const MAX_LINK_LINE: usize = 20_000;

/// One line of inline Markdown as text runs with marks and links.
fn inline(text: &str, notes: &mut Notes, defs: &mut HashMap<String, String>) -> Vec<InlineContent> {
    inline_at(text, notes, defs, 0)
}

fn inline_at(text: &str, notes: &mut Notes, defs: &mut HashMap<String, String>, depth: u8) -> Vec<InlineContent> {
    let chars: Vec<char> = text.chars().collect();
    let links_allowed = depth < MAX_LINK_DEPTH && chars.len() <= MAX_LINK_LINE;
    let mut out: Vec<InlineContent> = Vec::new();
    let mut buffer = String::new();
    let (mut bold, mut italic, mut strike) = (false, false, false);
    let link: Option<String> = None;
    let flush = |buffer: &mut String, out: &mut Vec<InlineContent>, bold: bool, italic: bool, strike: bool, link: &Option<String>| {
        if buffer.is_empty() {
            return;
        }
        let mut marks = Vec::new();
        if bold {
            marks.push(InlineMark::Bold);
        }
        if italic {
            marks.push(InlineMark::Italic);
        }
        if strike {
            marks.push(InlineMark::Strikethrough);
        }
        let mut run = TextRun::with_marks(std::mem::take(buffer), marks);
        run.link = link.clone();
        out.push(InlineContent::Text(run));
    };
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        match c {
            '\\' if next.is_some_and(|n| "\\`*_{}[]()#+-.!~>|".contains(n)) => {
                buffer.push(next.unwrap_or('\\'));
                i += 2;
            }
            '*' | '_' if next == Some(c) => {
                flush(&mut buffer, &mut out, bold, italic, strike, &link);
                bold = !bold;
                i += 2;
            }
            // An underscore inside a word (snake_case) is just a character.
            '_' if i > 0 && chars[i - 1].is_alphanumeric() && next.is_some_and(char::is_alphanumeric) => {
                buffer.push(c);
                i += 1;
            }
            '*' | '_' => {
                flush(&mut buffer, &mut out, bold, italic, strike, &link);
                italic = !italic;
                i += 1;
            }
            '~' if next == Some('~') => {
                flush(&mut buffer, &mut out, bold, italic, strike, &link);
                strike = !strike;
                i += 2;
            }
            '`' => {
                i += 1;
            }
            '!' if next == Some('[') && links_allowed => {
                // A picture: skip to the end of its (target).
                if let Some(end) = find_link_end(&chars, i + 1) {
                    notes.dropped("picture", 1);
                    i = end;
                } else {
                    buffer.push(c);
                    i += 1;
                }
            }
            // A footnote reference `[^id]`: the note's text is the matching definition.
            '[' if next == Some('^') && chars.len() <= MAX_LINK_LINE => {
                let end = chars[i..chars.len().min(i + 64)].iter().position(|c| *c == ']');
                match end {
                    Some(offset) => {
                        let id: String = chars[i + 2..i + offset].iter().collect();
                        flush(&mut buffer, &mut out, bold, italic, strike, &link);
                        // Taken out: a second reference to the same note is not copied.
                        match defs.remove(id.trim()) {
                            Some(text) => out.push(InlineContent::Note(portmanteau_core::NoteObject::from_text(&text))),
                            None => notes.dropped("footnote", 1),
                        }
                        i += offset + 1;
                    }
                    None => {
                        buffer.push(c);
                        i += 1;
                    }
                }
            }
            '[' if links_allowed => match find_link(&chars, i) {
                Some((label_end, url, end)) => {
                    flush(&mut buffer, &mut out, bold, italic, strike, &link);
                    let lower = url.to_ascii_lowercase();
                    let carried = (lower.starts_with("http://") || lower.starts_with("https://")).then(|| url.clone());
                    let label: String = chars[i + 1..label_end].iter().collect();
                    let mut inner = inline_at(&label, notes, defs, depth + 1);
                    for item in &mut inner {
                        if let InlineContent::Text(run) = item {
                            run.link = carried.clone();
                            if bold && !run.marks.contains(&InlineMark::Bold) {
                                run.marks.push(InlineMark::Bold);
                            }
                            if italic && !run.marks.contains(&InlineMark::Italic) {
                                run.marks.push(InlineMark::Italic);
                            }
                        }
                    }
                    out.extend(inner);
                    i = end;
                }
                None => {
                    buffer.push(c);
                    i += 1;
                }
            },
            _ => {
                buffer.push(c);
                i += 1;
            }
        }
    }
    flush(&mut buffer, &mut out, bold, italic, strike, &link);
    out
}

/// For `[label](url)` starting at `start`: where the label ends, the url, and
/// the index just past the closing parenthesis.
fn find_link(chars: &[char], start: usize) -> Option<(usize, String, usize)> {
    let mut depth = 0;
    let mut label_end = None;
    let window = &chars[start..chars.len().min(start + LINK_LOOKAHEAD)];
    for (offset, c) in window.iter().enumerate() {
        match c {
            '[' => depth += 1,
            ']' => {
                depth -= 1;
                if depth == 0 {
                    label_end = Some(start + offset);
                    break;
                }
            }
            _ => {}
        }
    }
    let label_end = label_end?;
    if chars.get(label_end + 1) != Some(&'(') {
        return None;
    }
    let after = &chars[label_end + 2..];
    let close = after[..after.len().min(LINK_LOOKAHEAD)].iter().position(|c| *c == ')')?;
    let target: String = chars[label_end + 2..label_end + 2 + close].iter().collect();
    // "url "title"" keeps only the url.
    let url = target.split_whitespace().next().unwrap_or("").to_string();
    Some((label_end, url, label_end + 2 + close + 1))
}

fn find_link_end(chars: &[char], start: usize) -> Option<usize> {
    find_link(chars, start).map(|(_, _, end)| end)
}
