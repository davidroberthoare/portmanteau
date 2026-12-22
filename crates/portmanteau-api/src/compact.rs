//! The on-disk layout of rich text.
//!
//! Same data as the serde form of [`RichDocument`], written so a person (and
//! git) can read it: one paragraph per line, a run of plain text as a bare JSON
//! string, a paragraph that is one plain run has that string as its `content`,
//! and empty synopsis and notes are left out.
//!
//! ```text
//! {
//!   "body": {
//!     "paragraphs": [
//!       {"style_id": "body", "content": ["The tide had gone out, and ", {"type":"text","text":"nobody","marks":["italic"]}, " came to look for her."]},
//!       {"style_id": "body", "content": "She waited."}
//!     ]
//!   }
//! }
//! ```
//!
//! Reading accepts both this and the plain serde form. Text is written as
//! UTF-8, never as `\uXXXX`, so accents and other scripts stay readable; the
//! few characters some editors treat as line ends (U+0085, U+2028, U+2029) are
//! escaped so a paragraph never spans two lines.

use portmanteau_core::{InlineContent, RichDocument, RichParagraph};
use serde_json::Value;

/// A JSON string literal for `text`.
fn string(text: &str) -> String {
    serde_json::to_string(text).unwrap_or_else(|_| "\"\"".into())
}

/// One inline item on a single line: plain text as a bare string, a note with
/// its own text nested the same way, anything else as serde writes it.
fn inline(item: &InlineContent) -> String {
    match item {
        InlineContent::Text(run) if run.is_plain() => string(&run.text),
        InlineContent::Note(note) => {
            format!("{{\"type\": \"note\", \"content\": {}}}", document_line(&note.content))
        }
        other => serde_json::to_string(other).unwrap_or_else(|_| "null".into()),
    }
}

fn paragraph(p: &RichParagraph) -> String {
    let parallel = if p.parallel { ", \"parallel\": true" } else { "" };
    if let [InlineContent::Text(run)] = p.content.as_slice() {
        if run.is_plain() {
            return format!("{{\"style_id\": {}, \"content\": {}{parallel}}}", string(&p.style_id), string(&run.text));
        }
    }
    let items: Vec<String> = p.content.iter().map(inline).collect();
    format!("{{\"style_id\": {}, \"content\": [{}]{parallel}}}", string(&p.style_id), items.join(", "))
}

/// A whole document on one line (used inside a note).
fn document_line(doc: &RichDocument) -> String {
    let paragraphs: Vec<String> = doc.paragraphs.iter().map(paragraph).collect();
    format!("{{\"paragraphs\": [{}]}}", paragraphs.join(", "))
}

/// A document with one paragraph per line, every line indented by `indent`
/// (the opening brace is not: the caller places it).
fn document_block(doc: &RichDocument, indent: &str) -> String {
    if doc.paragraphs.is_empty() {
        return "{\"paragraphs\": []}".into();
    }
    let lines: Vec<String> =
        doc.paragraphs.iter().map(|p| format!("{indent}    {}", paragraph(p))).collect();
    format!("{{\n{indent}  \"paragraphs\": [\n{}\n{indent}  ]\n{indent}}}", lines.join(",\n"))
}

/// Escape the characters that some editors would show as a line break.
fn finish(mut text: String) -> String {
    for (raw, escaped) in [('\u{85}', "\\u0085"), ('\u{2028}', "\\u2028"), ('\u{2029}', "\\u2029")] {
        if text.contains(raw) {
            text = text.replace(raw, escaped);
        }
    }
    text.push('\n');
    text
}

/// A rich-text file: one document (an item's notes, a snapshot).
pub fn rich_document(doc: &RichDocument) -> String {
    finish(document_block(doc, ""))
}

/// A document file: the body, and the synopsis and notes when they have text.
pub fn document_bodies(content: &RichDocument, synopsis: &RichDocument, notes: &RichDocument) -> String {
    let mut parts = vec![format!("  \"body\": {}", document_block(content, "  "))];
    if !synopsis.paragraphs.is_empty() {
        parts.push(format!("  \"synopsis\": {}", document_block(synopsis, "  ")));
    }
    if !notes.paragraphs.is_empty() {
        parts.push(format!("  \"notes\": {}", document_block(notes, "  ")));
    }
    finish(format!("{{\n{}\n}}", parts.join(",\n")))
}

/// Turn bare strings back into text runs (and a paragraph whose `content` is
/// one string into a list holding that run), in `doc` and in the notes inside it.
fn expand(doc: &mut Value) {
    let Some(paragraphs) = doc.get_mut("paragraphs").and_then(Value::as_array_mut) else {
        return;
    };
    for paragraph in paragraphs {
        if let Some(Value::String(text)) = paragraph.get_mut("content") {
            let text = std::mem::take(text);
            paragraph["content"] = serde_json::json!([text]);
        }
        let Some(items) = paragraph.get_mut("content").and_then(Value::as_array_mut) else {
            continue;
        };
        for item in items {
            match item {
                Value::String(text) => {
                    let text = std::mem::take(text);
                    *item = serde_json::json!({"type": "text", "text": text});
                }
                Value::Object(map) => {
                    if let Some(inner) = map.get_mut("content") {
                        expand(inner);
                    }
                }
                _ => {}
            }
        }
    }
}

fn rich_from_value(mut value: Value) -> Result<RichDocument, String> {
    expand(&mut value);
    serde_json::from_value(value).map_err(|e| e.to_string())
}

pub fn read_rich_document(text: &str) -> Result<RichDocument, String> {
    rich_from_value(serde_json::from_str(text).map_err(|e| e.to_string())?)
}

/// The body, synopsis and notes of a document file; a part left out is empty.
pub fn read_document_bodies(text: &str) -> Result<(RichDocument, RichDocument, RichDocument), String> {
    let mut value: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let mut part = |name: &str| match value.get_mut(name) {
        Some(v) => rich_from_value(v.take()),
        None => Ok(RichDocument::default()),
    };
    Ok((part("body")?, part("synopsis")?, part("notes")?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use portmanteau_core::{ImageObject, InlineMark, NoteObject, TextRun};

    fn p(items: Vec<InlineContent>) -> RichParagraph {
        RichParagraph { parallel: false, style_id: "body".into(), content: items }
    }

    fn text(s: &str) -> InlineContent {
        InlineContent::Text(TextRun::plain(s))
    }

    fn sample() -> RichDocument {
        let mut linked = TextRun::plain("the harbour map");
        linked.link = Some("note:doc-1a2b3c4d".into());
        RichDocument {
            paragraphs: vec![
                p(vec![
                    text("The tide had gone out, and "),
                    InlineContent::Text(TextRun::with_marks("nobody", vec![InlineMark::Italic])),
                    text(" came to look for her."),
                ]),
                p(vec![text("See "), InlineContent::Text(linked), InlineContent::HardBreak, text("Next line")]),
                p(vec![]),
                p(vec![
                    text("A note"),
                    InlineContent::Note(NoteObject {
                        content: RichDocument {
                            paragraphs: vec![p(vec![text("inside "), InlineContent::Text(TextRun::with_marks("bold", vec![InlineMark::Bold]))])],
                        },
                    }),
                    InlineContent::Image(ImageObject { asset_id: "img-1".into(), ..Default::default() }),
                ]),
            ],
        }
    }

    #[test]
    fn a_document_round_trips() {
        let doc = sample();
        let back = read_rich_document(&rich_document(&doc)).expect("reads");
        assert_eq!(back, doc);
    }

    #[test]
    fn one_paragraph_per_line_with_bare_strings() {
        let out = rich_document(&sample());
        assert!(out.contains("{\"style_id\": \"body\", \"content\": [\"The tide had gone out, and \", {\"type\":\"text\",\"text\":\"nobody\",\"marks\":[\"italic\"]}, \" came to look for her.\"]}"), "{out}");
        assert_eq!(out.lines().filter(|l| l.contains("style_id")).count(), 4, "{out}");
        assert!(!out.contains("\"type\":\"text\",\"text\":\"The tide"), "plain runs are bare strings");
    }

    #[test]
    fn a_paragraph_of_one_plain_run_has_a_string_for_content() {
        let doc = RichDocument { paragraphs: vec![p(vec![text("Just this.")]), p(vec![text("a"), text("b")])] };
        let out = rich_document(&doc);
        assert!(out.contains("{\"style_id\": \"body\", \"content\": \"Just this.\"}"), "{out}");
        assert!(out.contains("\"content\": [\"a\", \"b\"]"), "{out}");
        assert_eq!(read_rich_document(&out).unwrap(), doc);
    }

    #[test]
    fn empty_synopsis_and_notes_are_left_out() {
        let body = sample();
        let file = document_bodies(&body, &RichDocument::default(), &RichDocument::default());
        assert!(!file.contains("synopsis") && !file.contains("notes\""), "{file}");
        let (c, s, n) = read_document_bodies(&file).expect("reads");
        assert_eq!((c, s, n), (body.clone(), RichDocument::default(), RichDocument::default()));

        let synopsis = RichDocument { paragraphs: vec![p(vec![text("Short.")])] };
        let file = document_bodies(&body, &synopsis, &synopsis);
        let (c, s, n) = read_document_bodies(&file).expect("reads");
        assert_eq!((c, s.clone(), n), (body, synopsis.clone(), synopsis));
    }

    #[test]
    fn other_scripts_stay_readable_and_lines_stay_whole() {
        let doc = RichDocument {
            paragraphs: vec![
                p(vec![text("Été à Kyoto — «ça va» ? 東京の夜 Привет مرحبا שלום 🌊")]),
                p(vec![text("a\u{2028}b\u{2029}c\u{85}d \"quoted\" \\ back\tslash")]),
            ],
        };
        let out = rich_document(&doc);
        assert!(out.contains("Été à Kyoto — «ça va» ? 東京の夜 Привет مرحبا שלום 🌊"), "{out}");
        assert!(!out.contains("\\u00e9"), "accents are not escaped");
        for bad in ['\u{85}', '\u{2028}', '\u{2029}'] {
            assert!(!out.contains(bad), "{bad:?} must be escaped");
        }
        assert_eq!(out.lines().filter(|l| l.contains("style_id")).count(), 2);
        assert_eq!(read_rich_document(&out).expect("reads"), doc);
    }

    #[test]
    fn the_plain_serde_form_still_reads() {
        let doc = sample();
        let verbose = serde_json::to_string_pretty(&doc).unwrap();
        assert_eq!(read_rich_document(&verbose).expect("reads"), doc);
    }

    #[test]
    fn a_comment_on_plain_text_is_kept() {
        let mut noted = TextRun::plain("worrying");
        noted.comment = Some("Check this word".into());
        let doc = RichDocument {
            paragraphs: vec![
                p(vec![InlineContent::Text(noted.clone())]),
                p(vec![text("A "), InlineContent::Text(noted), text(" line.")]),
            ],
        };
        assert_eq!(read_rich_document(&rich_document(&doc)).expect("reads"), doc);
    }

    #[test]
    fn an_empty_document_round_trips() {
        let empty = RichDocument::default();
        assert_eq!(read_rich_document(&rich_document(&empty)).unwrap(), empty);
        let (c, _, _) = read_document_bodies(&document_bodies(&empty, &empty, &empty)).unwrap();
        assert_eq!(c, empty);
    }
}
