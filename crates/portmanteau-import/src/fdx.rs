//! Final Draft `.fdx`: the industry's XML screenplay format.
//!
//! The body is a flat run of `<Paragraph Type="…">` elements, each holding
//! styled `<Text>` pieces. Anything we have no home for — an unknown paragraph
//! type, an embedded image, a script note — is set aside with a warning rather
//! than failing the import.

use portmanteau_core::rich_text::script_style_id;
use portmanteau_core::{
    DocKind, ElementKind, InlineContent, InlineMark, Medium, RichDocument, RichParagraph, TextRun,
};
use roxmltree::Node;

use crate::mapping::{StyleLog, Target};
use crate::{ImportOptions, ImportedDocument, Notes, Parsed};

pub(crate) fn import(
    xml: &str,
    medium: Medium,
    options: &ImportOptions,
    notes: &mut Notes,
) -> Result<Parsed, String> {
    let document = crate::docx::parse_xml(xml)
        .map_err(|error| format!("Could not read the FDX file as XML: {error}"))?;
    if document.root_element().tag_name().name() != "FinalDraft" {
        return Err("This XML file is not a Final Draft document".into());
    }

    let (title, author) = title_page(&document);
    let mut paragraphs = Vec::new();
    let mut unknown: Vec<String> = Vec::new();
    let mut log = StyleLog::new(&options.style_map);
    let mut dual_group: Option<roxmltree::NodeId> = None;
    let mut dual_cues = 0;

    let content = document
        .root_element()
        .children()
        .find(|node| node.has_tag_name("Content"));
    if let Some(content) = content {
        // Dual dialogue may wrap ordinary paragraphs, so look inside any
        // paragraph; only the paragraphs of a script note are left to it.
        for node in content.descendants().filter(|n| n.has_tag_name("Paragraph")) {
            if node.ancestors().skip(1).any(|a| a.has_tag_name("ScriptNote")) {
                continue; // a note's own paragraph
            }
            let fdx_type = node.attribute("Type").unwrap_or("General");
            let kind = element_kind(fdx_type).unwrap_or_else(|| {
                if !unknown.iter().any(|t| t == fdx_type) {
                    unknown.push(fdx_type.to_string());
                }
                ElementKind::General
            });
            notes.dropped("embedded image", count(&node, "Image") + count(&node, "Movie"));
            notes.dropped("script note", count(&node, "ScriptNote"));

            let mut runs: Vec<InlineContent> = Vec::new();
            for text in node.children().filter(|child| child.has_tag_name("Text")) {
                let value = text.text().unwrap_or_default();
                // A newline inside the text is Final Draft's line break within a paragraph.
                for (index, line) in value.replace("\r\n", "\n").split('\n').enumerate() {
                    if index > 0 {
                        runs.push(InlineContent::HardBreak);
                    }
                    if !line.is_empty() {
                        runs.push(InlineContent::Text(TextRun::with_marks(line, marks(text.attribute("Style")))));
                    }
                }
            }
            // Spacing-only paragraphs carry no writing (a lone break is not writing either).
            if runs.iter().all(|item| matches!(item, InlineContent::HardBreak)) {
                runs.clear();
            }
            if runs.is_empty() {
                continue; // blank spacing paragraphs carry no writing
            }
            // The writer may have remapped this paragraph type. Headings and
            // titles make no sense inside a screenplay, so they fall back on
            // the type's own style.
            let own = script_style_id(kind);
            // Inside a <DualDialogue> the second speaker's cue speaks with the first.
            let dual_cue = kind == ElementKind::Character
                && node.ancestors().skip(1).find(|a| a.has_tag_name("DualDialogue")).is_some_and(|group| {
                    let id = group.id();
                    if dual_group != Some(id) {
                        dual_group = Some(id);
                        dual_cues = 0;
                    }
                    dual_cues += 1;
                    dual_cues == 2
                });
            let style_id = match log.resolve(fdx_type, Target::Style(own.into())) {
                Target::Skip => continue,
                Target::Style(id) => id,
                target @ Target::New(_) => target.token(),
                _ => own.to_string(),
            };
            let style_id = if dual_cue && style_id == own {
                portmanteau_core::rich_text::DUAL_CHARACTER_STYLE.to_string()
            } else {
                style_id
            };
            paragraphs.push(RichParagraph { parallel: false, drop_cap: false, border: false, style_id, content: runs });
        }
    }
    if !unknown.is_empty() {
        notes.say(format!(
            "Unknown Final Draft paragraph types were imported as General: {}",
            unknown.join(", ")
        ));
    }

    Ok(Parsed {
        title,
        author,
        contact: None,
        draft_date: None,
        documents: vec![ImportedDocument {
            title: String::new(),
            kind: DocKind::Scene,
            medium,
            content: RichDocument { paragraphs },
            synopsis: String::new(),
        }],
        images: Vec::new(),
        styles: log.finish(),
    })
}

fn count(node: &Node, tag: &str) -> usize {
    node.descendants().filter(|n| n.has_tag_name(tag)).count()
}

/// The title page is a few centred paragraphs: the title first, then a
/// "Written by" line, then the author.
fn title_page(document: &roxmltree::Document) -> (Option<String>, Option<String>) {
    let Some(page) = document.descendants().find(|n| n.has_tag_name("TitlePage")) else {
        return (None, None);
    };
    let lines: Vec<String> = page
        .descendants()
        .filter(|n| n.has_tag_name("Paragraph"))
        .map(|p| {
            p.descendants()
                .filter(|t| t.has_tag_name("Text"))
                .filter_map(|t| t.text())
                .collect::<String>()
                .trim()
                .to_string()
        })
        .filter(|line| !line.is_empty())
        .collect();
    let title = lines.first().cloned();
    let author = lines.iter().enumerate().find_map(|(index, line)| {
        let lower = line.to_lowercase();
        for prefix in ["written by ", "by "] {
            if lower.starts_with(prefix) {
                return Some(line[prefix.len()..].trim().to_string());
            }
        }
        // "Written by" alone on a line: the author is the next line.
        (index > 0 && (lower == "written by" || lower == "by"))
            .then(|| lines.get(index + 1).cloned())
            .flatten()
    });
    (title, author)
}

pub(crate) fn element_kind(fdx_type: &str) -> Option<ElementKind> {
    let normalized: String = fdx_type
        .chars()
        .filter(|c| !matches!(c, ' ' | '-' | '_'))
        .flat_map(char::to_lowercase)
        .collect();
    Some(match normalized.as_str() {
        "sceneheading" | "slugline" => ElementKind::SceneHeading,
        "action" => ElementKind::Action,
        "character" | "charactername" => ElementKind::Character,
        "parenthetical" => ElementKind::Parenthetical,
        "dialogue" => ElementKind::Dialogue,
        "transition" => ElementKind::Transition,
        "shot" => ElementKind::Shot,
        "extension" => ElementKind::Extension,
        "intercut" => ElementKind::Intercut,
        "subheading" => ElementKind::Subheading,
        "act" | "newact" | "endofact" => ElementKind::Act,
        "scene" => ElementKind::Scene,
        "stagedirection" => ElementKind::StageDirection,
        "lyric" | "lyrics" => ElementKind::Lyric,
        "general" => ElementKind::General,
        _ => return None,
    })
}

/// FDX writes combined styles as `Bold+Italic`.
fn marks(style: Option<&str>) -> Vec<InlineMark> {
    let lower = style.unwrap_or_default().to_lowercase();
    [
        ("bold", InlineMark::Bold),
        ("italic", InlineMark::Italic),
        ("underline", InlineMark::Underline),
        ("strike", InlineMark::Strikethrough),
    ]
    .into_iter()
    .filter(|(needle, _)| lower.contains(needle))
    .map(|(_, mark)| mark)
    .collect()
}
