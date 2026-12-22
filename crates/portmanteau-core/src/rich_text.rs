//! Shared rich-text content primitives for every long-form writing surface.
//!
//! Paragraphs retain semantic style ids, but they are data boundaries rather
//! than independent editing widgets. The editor presents the complete
//! `RichDocument` as one flow so selection and cursor movement can cross them.

use serde::{Deserialize, Serialize};
use std::ops::Range;

use crate::{ElementKind, ElementStyle, ElementStyles, Medium};

/// A named paragraph style. `semantic_kind` is an interchange hint for
/// screenplay formats; prose styles leave it unset.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct ParagraphStyle {
    pub id: String,
    pub name: String,
    pub format: ElementStyle,
    #[serde(default)]
    pub semantic_kind: Option<ElementKind>,
    #[serde(default)]
    pub next_style: Option<String>,
}

/// Page margins in points (72 per inch) for a script format.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub struct PageMargins {
    pub left: f32,
    pub right: f32,
    pub top: f32,
    pub bottom: f32,
}

impl Default for PageMargins {
    /// Film and TV: 1.5" binding edge, 1" elsewhere.
    fn default() -> Self {
        Self {
            left: 108.0,
            right: 72.0,
            top: 72.0,
            bottom: 72.0,
        }
    }
}

/// A project-owned set of paragraph styles for one writing mode.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct StyleSheet {
    #[serde(default)]
    pub margins: PageMargins,
    pub id: String,
    pub name: String,
    pub medium: Medium,
    pub default_style: String,
    pub styles: Vec<ParagraphStyle>,
}

impl StyleSheet {
    pub fn style(&self, id: &str) -> Option<&ParagraphStyle> {
        // A sheet from before dual dialogue has no style of its own for the
        // second speaker's cue: it is a Character cue in every other respect.
        self.styles
            .iter()
            .find(|style| style.id == id)
            .or_else(|| if id == DUAL_CHARACTER_STYLE { self.style("character") } else { None })
    }

    /// Novel manuscript defaults. Additional styles can be added and edited
    /// in the project without changing the program-wide template.
    pub fn novel_prose(defaults: &ElementStyles) -> Self {
        Self {
            margins: PageMargins::default(),
            id: "prose".into(),
            name: "Novel / Prose".into(),
            medium: Medium::Prose,
            default_style: "body".into(),
            styles: vec![
                ParagraphStyle {
                    id: "body".into(),
                    name: "Body".into(),
                    format: defaults.body.clone(),
                    semantic_kind: None,
                    next_style: Some("body".into()),
                },
                ParagraphStyle {
                    id: "chapter-heading".into(),
                    name: "Chapter Heading".into(),
                    format: defaults.chapter_heading.clone(),
                    semantic_kind: None,
                    next_style: Some("body".into()),
                },
                ParagraphStyle {
                    id: "image".into(),
                    name: "Image".into(),
                    format: ElementStyle {
                        align: crate::Alignment::Center,
                        before: 6.0,
                        after: 6.0,
                        ..defaults.body.clone()
                    },
                    semantic_kind: None,
                    next_style: Some("body".into()),
                },
                ParagraphStyle {
                    id: "image-caption".into(),
                    name: "Image Caption".into(),
                    format: ElementStyle {
                        align: crate::Alignment::Center,
                        size: 9.0,
                        ..defaults.body.clone()
                    },
                    semantic_kind: None,
                    next_style: Some("body".into()),
                },
            ],
        }
    }

    /// Feature-film screenplay defaults with editable next-style rules.
    pub fn film_screenplay(defaults: &ElementStyles) -> Self {
        Self::script_sheet(
            "film-screenplay",
            "Film Screenplay",
            Medium::Screenplay,
            defaults,
            &|kind| defaults.style_for_kind(kind).clone(),
        )
    }

    /// One-hour drama: film layout plus centred act headings (TEASER, ACT ONE).
    pub fn tv_script(defaults: &ElementStyles) -> Self {
        Self::script_sheet(
            "tv-script",
            "TV One-Hour Drama",
            Medium::TvScript,
            defaults,
            &|kind| match kind {
                ElementKind::Act => ElementStyle {
                    before: 24.0,
                    after: 12.0,
                    align: crate::Alignment::Center,
                    uppercase: true,
                    ..defaults.action.clone()
                },
                _ => defaults.style_for_kind(kind).clone(),
            },
        )
    }

    /// Samuel French stage manuscript: centred cues, full-width dialogue,
    /// italic stage directions set in from the left. Indents are measured from
    /// the left text margin.
    pub fn stage_play(defaults: &ElementStyles) -> Self {
        let base = defaults.action.clone();
        Self::script_sheet(
            "stage-play",
            "Stage Play (Samuel French)",
            Medium::StagePlay,
            defaults,
            &|kind| match kind {
                ElementKind::Act => ElementStyle {
                    before: 24.0,
                    after: 12.0,
                    align: crate::Alignment::Center,
                    uppercase: true,
                    ..base.clone()
                },
                ElementKind::Scene => ElementStyle {
                    before: 12.0,
                    after: 12.0,
                    align: crate::Alignment::Center,
                    uppercase: true,
                    ..base.clone()
                },
                ElementKind::StageDirection => ElementStyle {
                    indent: 108.0,
                    before: 12.0,
                    italic: true,
                    ..base.clone()
                },
                ElementKind::Character => ElementStyle {
                    before: 12.0,
                    align: crate::Alignment::Center,
                    uppercase: true,
                    ..base.clone()
                },
                ElementKind::Parenthetical => ElementStyle {
                    indent: 108.0,
                    right_indent: 108.0,
                    italic: true,
                    ..base.clone()
                },
                ElementKind::Dialogue => base.clone(),
                _ => base.clone(),
            },
        )
    }

    fn script_sheet(
        id: &str,
        name: &str,
        medium: Medium,
        defaults: &ElementStyles,
        format_for: &dyn Fn(ElementKind) -> ElementStyle,
    ) -> Self {
        let kinds = ElementKind::all(medium);
        let default_kind = medium.default_element();
        let known: Vec<&'static str> = kinds.iter().map(|k| script_style_id(*k)).collect();
        let default_id = script_style_id(default_kind);
        let mut styles: Vec<ParagraphStyle> = kinds
            .into_iter()
            .map(|kind| {
                let next = default_next_style(kind)
                    .filter(|next| known.contains(next))
                    .unwrap_or(default_id);
                ParagraphStyle {
                    id: script_style_id(kind).to_owned(),
                    name: kind.label().to_owned(),
                    format: {
                        let mut format = format_for(kind);
                        format.uppercase |= kind.is_uppercase();
                        format
                    },
                    semantic_kind: Some(kind),
                    next_style: Some(next.to_owned()),
                }
            })
            .collect();
        // The second speaker of dual dialogue: set like a cue, and followed by dialogue.
        if let Some(cue) = styles.iter().find(|s| s.id == "character").cloned() {
            styles.push(ParagraphStyle {
                id: DUAL_CHARACTER_STYLE.into(),
                name: "Dual Dialogue Cue".into(),
                next_style: Some(if known.contains(&"dialogue") { "dialogue".into() } else { default_id.to_owned() }),
                ..cue
            });
        }
        let body = format_for(default_kind);
        styles.push(ParagraphStyle {
            id: "image".into(),
            name: "Image".into(),
            format: ElementStyle {
                align: crate::Alignment::Center,
                before: 6.0,
                after: 6.0,
                ..defaults.action.clone()
            },
            semantic_kind: None,
            next_style: Some(default_id.to_owned()),
        });
        styles.push(ParagraphStyle {
            id: "image-caption".into(),
            name: "Image Caption".into(),
            format: ElementStyle {
                align: crate::Alignment::Center,
                size: 9.0,
                ..body
            },
            semantic_kind: None,
            next_style: Some(default_id.to_owned()),
        });
        Self {
            margins: if medium == Medium::StagePlay {
                PageMargins {
                    left: 72.0,
                    ..PageMargins::default()
                }
            } else {
                PageMargins::default()
            },
            id: id.into(),
            name: name.into(),
            medium,
            default_style: default_id.into(),
            styles,
        }
    }

    /// The built-in sheet for a document medium.
    pub fn for_medium(medium: Medium, defaults: &ElementStyles) -> Self {
        match medium {
            Medium::Screenplay => Self::film_screenplay(defaults),
            Medium::TvScript => Self::tv_script(&ElementStyles::default()),
            Medium::StagePlay => Self::stage_play(&ElementStyles::default()),
            Medium::Prose | Medium::Note => Self::novel_prose(defaults),
        }
    }

    /// TV and stage sheets own their formatting; the shared element styles
    /// only mirror prose and film.
    pub fn is_independent_script_sheet(id: &str) -> bool {
        matches!(id, "tv-script" | "stage-play")
    }

    pub fn industry_defaults(defaults: &ElementStyles) -> Vec<Self> {
        vec![
            Self::novel_prose(defaults),
            Self::film_screenplay(defaults),
            Self::tv_script(&ElementStyles::default()),
            Self::stage_play(&ElementStyles::default()),
        ]
    }

    /// Append built-in sheets missing from `sheets`, leaving existing ones alone.
    pub fn ensure_industry_defaults(sheets: &mut Vec<Self>, defaults: &ElementStyles) {
        for sheet in Self::industry_defaults(defaults) {
            if !sheets.iter().any(|existing| existing.id == sheet.id) {
                sheets.push(sheet);
            }
        }
    }
}

pub fn script_style_id(kind: ElementKind) -> &'static str {
    match kind {
        ElementKind::SceneHeading => "scene-heading",
        ElementKind::Action => "action",
        ElementKind::Character => "character",
        ElementKind::Parenthetical => "parenthetical",
        ElementKind::Dialogue => "dialogue",
        ElementKind::Transition => "transition",
        ElementKind::Shot => "shot",
        ElementKind::Act => "act",
        ElementKind::Scene => "scene",
        ElementKind::StageDirection => "stage-direction",
        ElementKind::Lyric => "lyric",
        ElementKind::General => "general",
        ElementKind::Extension => "extension",
        ElementKind::Intercut => "intercut",
        ElementKind::Subheading => "subheading",
    }
}

/// The paragraph style of a character cue that speaks at the same time as the
/// speaker above (dual dialogue). It is a Character in every other respect.
pub const DUAL_CHARACTER_STYLE: &str = "dual-character";

pub fn script_kind_for_style_id(style_id: &str) -> Option<ElementKind> {
    Some(match style_id {
        "scene-heading" => ElementKind::SceneHeading,
        "action" => ElementKind::Action,
        "character" | DUAL_CHARACTER_STYLE => ElementKind::Character,
        "parenthetical" => ElementKind::Parenthetical,
        "dialogue" => ElementKind::Dialogue,
        "transition" => ElementKind::Transition,
        "shot" => ElementKind::Shot,
        "act" => ElementKind::Act,
        "scene" => ElementKind::Scene,
        "stage-direction" => ElementKind::StageDirection,
        "lyric" => ElementKind::Lyric,
        "general" => ElementKind::General,
        "extension" => ElementKind::Extension,
        "intercut" => ElementKind::Intercut,
        "subheading" => ElementKind::Subheading,
        _ => return None,
    })
}


fn default_next_style(kind: ElementKind) -> Option<&'static str> {
    match kind {
        ElementKind::SceneHeading => Some("action"),
        ElementKind::Action => Some("action"),
        ElementKind::Character => Some("dialogue"),
        ElementKind::Parenthetical => Some("dialogue"),
        ElementKind::Dialogue => Some("character"),
        ElementKind::Transition => Some("scene-heading"),
        ElementKind::Shot => Some("action"),
        ElementKind::Act => Some("scene"),
        ElementKind::Scene => Some("stage-direction"),
        ElementKind::StageDirection => Some("character"),
        ElementKind::Lyric => Some("character"),
        ElementKind::General => Some("action"),
        ElementKind::Extension => Some("dialogue"),
        ElementKind::Intercut => Some("action"),
        ElementKind::Subheading => Some("action"),
    }
}

/// One ordered writing flow. Paragraph boundaries carry style, not separate
/// document identity or editor focus.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
pub struct RichDocument {
    pub paragraphs: Vec<RichParagraph>,
}

/// A paragraph styled by a project stylesheet.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct RichParagraph {
    pub style_id: String,
    pub content: Vec<InlineContent>,
    /// Set beside the paragraph before it, in two columns (an original and its
    /// translation, say). Only a pair is made: a third in a row stands alone.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub parallel: bool,
}

impl RichParagraph {
    /// Whether a picture shares this paragraph with text (or another picture).
    pub fn has_mixed_picture(&self) -> bool {
        let pictures = self.content.iter().filter(|i| matches!(i, InlineContent::Image(_))).count();
        pictures > 0
            && (pictures > 1 || self.content.iter().any(|i| matches!(i, InlineContent::Text(r) if !r.text.trim().is_empty())))
    }

    pub fn empty(style_id: impl Into<String>) -> Self {
        Self {
            style_id: style_id.into(),
            content: Vec::new(),
            parallel: false,
        }
    }

    pub fn plain_text(&self) -> String {
        self.text_only()
    }

    /// Replace the visible text in this paragraph, preserving its paragraph
    /// style. This is used for simple value edits such as accepting a character
    /// name; rich range edits use `RichDocument::replace_range`.
    pub fn set_plain_text(&mut self, text: impl Into<String>) {
        let text = text.into();
        self.content = if text.is_empty() {
            Vec::new()
        } else {
            vec![InlineContent::Text(TextRun::plain(text))]
        };
    }

    /// Text represented by this paragraph, using object-replacement markers
    /// for images so editor positions remain one logical character per object.
    pub fn editor_text(&self) -> String {
        let mut text = String::new();
        for item in &self.content {
            match item {
                InlineContent::Text(run) => text.push_str(&run.text),
                InlineContent::HardBreak => text.push(LINE_BREAK),
                InlineContent::Image(_) => text.push('\u{FFFC}'),
                InlineContent::Note(_) => text.push(NOTE_MARK),
            }
        }
        text
    }

    /// Plain text for search and word counts. Image alt text is deliberately
    /// separate from visible manuscript text; an export can decide whether to
    /// use it as a placeholder and warn about the conversion.
    pub fn text_only(&self) -> String {
        let mut text = String::new();
        for item in &self.content {
            match item {
                InlineContent::Text(run) => text.push_str(&run.text),
                InlineContent::HardBreak => text.push('\n'),
                InlineContent::Image(_) | InlineContent::Note(_) => {}
            }
        }
        text
    }

    pub fn has_image(&self) -> bool {
        self.content
            .iter()
            .any(|item| matches!(item, InlineContent::Image(_)))
    }
}

/// How a line break inside a paragraph (`InlineContent::HardBreak`) appears in
/// the editor's text: U+2028 LINE SEPARATOR, so it can be told from the "\n"
/// that separates paragraphs. Typing it (Shift+Return) inserts a HardBreak, and
/// the editor draws it as a line break.
pub const LINE_BREAK: char = '\u{2028}';

/// Inline content is shared by prose, scripts, notes, synopsis and research
/// text. A standalone image is represented by a paragraph containing an image
/// object; an inline image can sit among text runs.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum InlineContent {
    Text(TextRun),
    HardBreak,
    Image(ImageObject),
    /// A footnote or endnote: a marker in the text that holds the note's own text.
    Note(NoteObject),
}

/// How a note's marker appears in the editor's text: one private-use character
/// (never typed or pasted in; the editor draws it as the note's number).
pub const NOTE_MARK: char = '\u{E000}';

/// A footnote or endnote. Its number is not stored: it is the marker's place
/// in the document (see `RichDocument::notes`).
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
pub struct NoteObject {
    pub content: RichDocument,
}

impl NoteObject {
    pub fn from_text(text: &str) -> Self {
        Self { content: RichDocument::from_plain_text(text, "body") }
    }

    /// The note's text, paragraphs on separate lines.
    pub fn text(&self) -> String {
        self.content.plain_text()
    }
}

/// Where one note's marker is, and its number (1, 2, 3 … in reading order).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct NoteRef {
    pub paragraph: usize,
    /// Characters into the paragraph.
    pub offset: usize,
    pub number: usize,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
pub struct TextRun {
    pub text: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<InlineMark>,
    /// Where the text links to: a web address, or `note:<document id>` for
    /// another document in the project.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
    /// Ids of the comments on this stretch of text (`Document::comments`),
    /// sorted. Never printed. Runs with different comments stay separate runs.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<String>>", optional))]
    pub comments: Vec<String>,
}

impl TextRun {
    pub fn plain(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            marks: Vec::new(),
            link: None,
            comments: Vec::new(),
        }
    }

    pub fn with_marks(text: impl Into<String>, marks: Vec<InlineMark>) -> Self {
        Self {
            text: text.into(),
            marks,
            link: None,
            comments: Vec::new(),
        }
    }

    /// Text with nothing attached to it (no marks, link or comments): the form
    /// saved as a bare string.
    pub fn is_plain(&self) -> bool {
        self.marks.is_empty() && self.link.is_none() && self.comments.is_empty()
    }
}

/// The prefix that makes a link point at another document in the project.
pub const NOTE_LINK: &str = "note:";

/// Inline character formatting. Paragraph-level appearance belongs to the
/// paragraph's stylesheet entry.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(
    Serialize, Deserialize, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug,
)]
#[serde(rename_all = "snake_case")]
pub enum InlineMark {
    Bold,
    Italic,
    Underline,
    Strikethrough,
    /// A marker-pen background behind the text.
    Highlight,
}

/// Where a picture sits across the page.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "snake_case")]
pub enum PictureAlign {
    Left,
    #[default]
    Center,
    Right,
}

/// Space kept clear around a picture that text wraps past, in points.
pub const DEFAULT_PICTURE_PADDING: f32 = 10.0;

fn default_picture_padding() -> f32 {
    DEFAULT_PICTURE_PADDING
}

fn is_default_padding(value: &f32) -> bool {
    (*value - DEFAULT_PICTURE_PADDING).abs() < f32::EPSILON
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct ImageObject {
    /// Project-relative asset identifier, not an arbitrary filesystem path.
    pub asset_id: String,
    #[serde(default)]
    pub alt_text: String,
    #[serde(default)]
    pub caption: String,
    /// Optional display dimensions in points. Missing values use the editor's
    /// fitted default while the original asset remains unchanged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<f32>,
    /// Which side of the page a picture on its own paragraph sits on.
    #[serde(default, skip_serializing_if = "is_default_align")]
    pub align: PictureAlign,
    /// With `align` Left or Right: text runs on beside the picture instead of
    /// stopping above and resuming below it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub wrap: bool,
    /// Clear space around a wrapped picture, in points.
    #[serde(default = "default_picture_padding", skip_serializing_if = "is_default_padding")]
    pub padding: f32,
}

fn is_default_align(value: &PictureAlign) -> bool {
    *value == PictureAlign::Center
}

impl Default for ImageObject {
    fn default() -> Self {
        Self {
            asset_id: String::new(),
            alt_text: String::new(),
            caption: String::new(),
            width: None,
            height: None,
            align: PictureAlign::Center,
            wrap: false,
            padding: DEFAULT_PICTURE_PADDING,
        }
    }
}

impl RichDocument {
    /// Gives every picture a paragraph of its own: a paragraph that holds a picture and text (or
    /// two pictures) is cut at each picture. Exports draw a picture only when it stands alone, and
    /// the editor lets a writer type beside one, so this is applied before compiling.
    /// Returns whether anything changed.
    pub fn separate_pictures(&mut self) -> bool {
        if !self.paragraphs.iter().any(RichParagraph::has_mixed_picture) {
            return false;
        }
        let mut out = Vec::with_capacity(self.paragraphs.len() + 2);
        for paragraph in std::mem::take(&mut self.paragraphs) {
            if !paragraph.has_mixed_picture() {
                out.push(paragraph);
                continue;
            }
            let style = paragraph.style_id.clone();
            let mut run: Vec<InlineContent> = Vec::new();
            let flush = |run: &mut Vec<InlineContent>, out: &mut Vec<RichParagraph>| {
                let has_text = run.iter().any(|i| matches!(i, InlineContent::Text(r) if !r.text.trim().is_empty()));
                if has_text {
                    out.push(RichParagraph { style_id: style.clone(), content: std::mem::take(run), parallel: false });
                } else {
                    run.clear();
                }
            };
            for item in paragraph.content {
                if matches!(item, InlineContent::Image(_)) {
                    flush(&mut run, &mut out);
                    out.push(RichParagraph { style_id: style.clone(), content: vec![item], parallel: false });
                } else {
                    run.push(item);
                }
            }
            flush(&mut run, &mut out);
        }
        self.paragraphs = out;
        true
    }

    pub fn empty(style_id: impl Into<String>) -> Self {
        Self {
            paragraphs: vec![RichParagraph::empty(style_id)],
        }
    }

    /// Build styled paragraphs from plain text. Newlines are paragraph
    /// boundaries, including consecutive and trailing empty paragraphs.
    pub fn from_plain_text(text: &str, style_id: &str) -> Self {
        let paragraphs = text
            .split('\n')
            .map(|line| {
                let mut paragraph = RichParagraph::empty(style_id);
                if !line.is_empty() {
                    paragraph
                        .content
                        .push(InlineContent::Text(TextRun::plain(line)));
                }
                paragraph
            })
            .collect();
        Self { paragraphs }
    }

    pub fn set_plain_text(&mut self, text: impl Into<String>, style_id: &str) {
        let text = text.into();
        *self = Self::from_plain_text(&text, style_id);
    }

    pub fn from_script_blocks(blocks: &[crate::Block]) -> Self {
        let paragraphs = blocks
            .iter()
            .map(|block| {
                let style = if block.dual && block.kind == ElementKind::Character {
                    DUAL_CHARACTER_STYLE
                } else {
                    script_style_id(block.kind)
                };
                let mut paragraph = RichParagraph::empty(style);
                if !block.text.is_empty() {
                    paragraph
                        .content
                        .push(InlineContent::Text(TextRun::plain(&block.text)));
                }
                paragraph
            })
            .collect();
        Self { paragraphs }
    }

    pub fn from_fountain(text: &str, medium: Medium) -> Self {
        let blocks = crate::script::parse_fountain(text, medium);
        Self::from_script_blocks(&blocks)
    }

    /// Convert screenplay paragraphs back to the semantic element list used
    /// by Fountain and FDX writers. Unknown custom styles fall back to General
    /// until an import/export mapping profile supplies a semantic mapping.
    pub fn to_script_blocks(&self, sheet: &StyleSheet) -> Vec<crate::Block> {
        self.paragraphs
            .iter()
            .map(|paragraph| {
                let kind = sheet
                    .style(&paragraph.style_id)
                    .and_then(|style| style.semantic_kind)
                    .or_else(|| script_kind_for_style_id(&paragraph.style_id))
                    .unwrap_or(ElementKind::General);
                let mut block = crate::Block::new(kind, paragraph_plain_export_text(paragraph));
                block.dual = kind == ElementKind::Character && paragraph.style_id == DUAL_CHARACTER_STYLE;
                block
            })
            .collect()
    }

    pub fn to_fountain(&self, sheet: &StyleSheet, medium: Medium) -> String {
        let blocks = self.to_script_blocks(sheet);
        crate::script::to_fountain(&blocks, medium)
    }

    /// Flatten the flow to text for search, word counts and plain-text
    /// interchange. Images contribute their alt text, or a generic marker.
    pub fn plain_text(&self) -> String {
        self.paragraphs
            .iter()
            .map(|paragraph| {
                paragraph
                    .content
                    .iter()
                    .map(|item| match item {
                        InlineContent::Text(run) => run.text.clone(),
                        InlineContent::HardBreak => "\n".to_owned(),
                        InlineContent::Note(_) => String::new(),
                        InlineContent::Image(image) if image.alt_text.is_empty() => {
                            "[Image]".to_owned()
                        }
                        InlineContent::Image(image) => {
                            format!("[Image: {}]", image.alt_text)
                        }
                    })
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Flatten only actual text, retaining paragraph and hard line breaks but
    /// excluding image objects and their metadata from word counts.
    pub fn text_only(&self) -> String {
        self.paragraphs
            .iter()
            .map(RichParagraph::text_only)
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// A single position space for the future editor: paragraph boundaries
    /// become newlines and image objects occupy one object-replacement
    /// character, matching a rich-text editor's logical cursor model.
    pub fn editor_text(&self) -> String {
        self.paragraphs
            .iter()
            .map(RichParagraph::editor_text)
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Number of caret positions in the complete flow, counting paragraph
    /// boundaries and inline objects as one character each.
    pub fn char_count(&self) -> usize {
        self.editor_text().chars().count()
    }

    /// Convert a document-wide character offset into a paragraph-local
    /// position. Offsets are Unicode character indices, not UTF-8 bytes.
    pub fn position_at(&self, char_index: usize) -> TextPosition {
        let mut remaining = char_index.min(self.char_count());
        for (index, paragraph) in self.paragraphs.iter().enumerate() {
            let len = paragraph.editor_text().chars().count();
            if remaining <= len {
                return TextPosition {
                    paragraph: index,
                    offset: remaining,
                };
            }
            remaining -= len;
            if index + 1 < self.paragraphs.len() {
                // The paragraph separator is a real caret step. The position
                // immediately after it is the start of the next paragraph.
                if remaining == 1 {
                    return TextPosition {
                        paragraph: index + 1,
                        offset: 0,
                    };
                }
                remaining -= 1;
            }
        }
        let last = self.paragraphs.len().saturating_sub(1);
        TextPosition {
            paragraph: last,
            offset: self
                .paragraphs
                .get(last)
                .map(|paragraph| paragraph.editor_text().chars().count())
                .unwrap_or(0),
        }
    }

    /// Replace a selection expressed in the one document-wide character
    /// space. Paragraphs inside the selection are joined/deleted, while text
    /// and image objects outside it retain their inline formatting.
    ///
    /// Newlines in inserted text create paragraphs using each style's
    /// `next_style` rule; an unset or invalid rule repeats the current style.
    pub fn replace_range(
        &mut self,
        range: Range<usize>,
        inserted: &str,
        sheet: &StyleSheet,
    ) -> usize {
        self.replace_range_with_marks(range, inserted, &[], sheet)
    }

    pub fn replace_range_with_marks(
        &mut self,
        range: Range<usize>,
        inserted: &str,
        marks: &[InlineMark],
        sheet: &StyleSheet,
    ) -> usize {
        if self.paragraphs.is_empty() {
            self.paragraphs = Self::empty(sheet.default_style.clone()).paragraphs;
        }
        let max = self.char_count();
        let start = range.start.min(max);
        let end = range.end.max(start).min(max);
        let start_pos = self.position_at(start);
        let end_pos = self.position_at(end);
        let original = std::mem::take(&mut self.paragraphs);
        let start_paragraph = &original[start_pos.paragraph];
        let end_paragraph = &original[end_pos.paragraph];
        let (left, _) = split_content(&start_paragraph.content, start_pos.offset);
        let (_, right) = split_content(&end_paragraph.content, end_pos.offset);
        let first_style = start_paragraph.style_id.clone();
        // Typing inside a link extends it; typing at its edge does not.
        let link = inherited_link(&left, &right);
        let link = link.as_deref();

        let parts: Vec<&str> = inserted.split('\n').collect();
        let mut output = Vec::with_capacity(
            start_pos.paragraph + parts.len() + original.len() - end_pos.paragraph,
        );
        output.extend(original[..start_pos.paragraph].iter().cloned());

        let mut current_style = first_style.clone();
        let mut first_content = left;
        append_text(&mut first_content, parts[0], marks, link);
        if parts.len() == 1 {
            append_content(&mut first_content, right);
            output.push(RichParagraph { parallel: false,
                style_id: first_style,
                content: first_content,
            });
        } else {
            output.push(RichParagraph { parallel: false,
                style_id: current_style.clone(),
                content: first_content,
            });
            for part in parts.iter().skip(1).take(parts.len() - 2) {
                current_style = next_style_id(sheet, &current_style);
                let mut content = Vec::new();
                append_text(&mut content, part, marks, link);
                output.push(RichParagraph { parallel: false,
                    style_id: current_style.clone(),
                    content,
                });
            }
            current_style = next_style_id(sheet, &current_style);
            let mut final_content = Vec::new();
            append_text(&mut final_content, parts[parts.len() - 1], marks, link);
            append_content(&mut final_content, right);
            output.push(RichParagraph { parallel: false,
                style_id: current_style,
                content: final_content,
            });
        }

        output.extend(
            original
                .iter()
                .skip(end_pos.paragraph + 1)
                .cloned(),
        );
        if output.is_empty() {
            output.push(RichParagraph::empty(sheet.default_style.clone()));
        }
        self.paragraphs = output;
        start + inserted.chars().count()
    }

    /// Link (or, with `None`, unlink) the text in a document-wide character
    /// range. Paragraph styles and images are left alone. Returns whether
    /// anything changed.
    pub fn set_link(&mut self, range: Range<usize>, link: Option<&str>) -> bool {
        let start = range.start.min(range.end).min(self.char_count());
        let end = range.start.max(range.end).min(self.char_count());
        if start == end {
            return false;
        }
        let mut changed = false;
        let mut document_offset = 0usize;
        for paragraph in &mut self.paragraphs {
            let paragraph_len = content_char_count(&paragraph.content);
            let local_start = start.saturating_sub(document_offset).min(paragraph_len);
            let local_end = end.saturating_sub(document_offset).min(paragraph_len);
            if local_start < local_end {
                let (left_and_middle, right) = split_content(&paragraph.content, local_end);
                let (left, mut middle) = split_content(&left_and_middle, local_start);
                let mut did_change = false;
                for item in &mut middle {
                    if let InlineContent::Text(run) = item {
                        let wanted = link.map(str::to_string);
                        if run.link != wanted {
                            run.link = wanted;
                            did_change = true;
                        }
                    }
                }
                if did_change {
                    let mut content = left;
                    append_content(&mut content, middle);
                    append_content(&mut content, right);
                    paragraph.content = content;
                    changed = true;
                }
            }
            document_offset += paragraph_len + 1;
        }
        changed
    }

    /// The link at a character offset, with the document-wide range of the
    /// whole linked stretch around it. An offset on the edge of a link counts
    /// as inside it only when `inclusive_end` is set (a caret just after it).
    pub fn link_at(&self, offset: usize, inclusive_end: bool) -> Option<(String, Range<usize>)> {
        let mut document_offset = 0usize;
        for paragraph in &self.paragraphs {
            let mut run_start = document_offset;
            for item in &paragraph.content {
                let length = match item {
                    InlineContent::Text(run) => run.text.chars().count(),
                    _ => 1,
                };
                let run_end = run_start + length;
                if let InlineContent::Text(run) = item {
                    if let Some(link) = &run.link {
                        let inside = offset >= run_start && (offset < run_end || (inclusive_end && offset == run_end));
                        if inside {
                            return Some((link.clone(), run_start..run_end));
                        }
                    }
                }
                run_start = run_end;
            }
            document_offset += content_char_count(&paragraph.content) + 1;
        }
        None
    }

    /// The marks that every character in `range` carries, for showing which
    /// buttons are "on". An empty range is a caret: the marks of the character
    /// just before it (typing continues in that style), or of the one after it
    /// at the start of a paragraph.
    pub fn marks_in(&self, range: Range<usize>) -> Vec<InlineMark> {
        let (start, end) = (range.start.min(range.end), range.start.max(range.end));
        let (from, to) = if start == end {
            let mut offset = 0usize;
            let mut found = None;
            for paragraph in &self.paragraphs {
                let length = content_char_count(&paragraph.content);
                if start >= offset && start <= offset + length {
                    // Within the paragraph: the character before the caret, else the first.
                    found = Some(if start > offset { (start - 1, start) } else { (start, start + 1) });
                    break;
                }
                offset += length + 1;
            }
            match found {
                Some(span) => span,
                None => return Vec::new(),
            }
        } else {
            (start, end)
        };
        let mut common: Option<Vec<InlineMark>> = None;
        let mut offset = 0usize;
        for paragraph in &self.paragraphs {
            let mut at = offset;
            for item in &paragraph.content {
                let length = match item {
                    InlineContent::Text(run) => run.text.chars().count(),
                    _ => 1,
                };
                if let InlineContent::Text(run) = item {
                    if length > 0 && at < to && at + length > from {
                        common = Some(match common {
                            None => run.marks.clone(),
                            Some(so_far) => so_far.into_iter().filter(|m| run.marks.contains(m)).collect(),
                        });
                    }
                }
                at += length;
            }
            offset += content_char_count(&paragraph.content) + 1;
        }
        common.unwrap_or_default()
    }

    /// Add and remove marks over a document-wide character range in one go
    /// (what "bold the text I just typed" needs). Returns whether anything changed.
    pub fn set_marks(&mut self, range: Range<usize>, add: &[InlineMark], remove: &[InlineMark]) -> bool {
        let start = range.start.min(range.end).min(self.char_count());
        let end = range.start.max(range.end).min(self.char_count());
        if start == end {
            return false;
        }
        let mut changed = false;
        let mut document_offset = 0usize;
        for paragraph in &mut self.paragraphs {
            let paragraph_len = content_char_count(&paragraph.content);
            let local_start = start.saturating_sub(document_offset).min(paragraph_len);
            let local_end = end.saturating_sub(document_offset).min(paragraph_len);
            if local_start < local_end {
                let (left_and_middle, right) = split_content(&paragraph.content, local_end);
                let (left, mut middle) = split_content(&left_and_middle, local_start);
                let mut did_change = false;
                for item in &mut middle {
                    if let InlineContent::Text(run) = item {
                        let before = run.marks.clone();
                        run.marks.retain(|m| !remove.contains(m));
                        for mark in add {
                            if !run.marks.contains(mark) {
                                run.marks.push(*mark);
                            }
                        }
                        run.marks.sort();
                        did_change |= run.marks != before;
                    }
                }
                if did_change {
                    let mut content = left;
                    append_content(&mut content, middle);
                    append_content(&mut content, right);
                    paragraph.content = content;
                    changed = true;
                }
            }
            document_offset += paragraph_len + 1;
        }
        changed
    }

    /// The style of the paragraph holding a character offset.
    pub fn style_at(&self, offset: usize) -> Option<&str> {
        self.paragraphs.get(self.position_at(offset).paragraph).map(|p| p.style_id.as_str())
    }

    /// Give every paragraph touched by `range` (or holding the caret, for an
    /// empty range) a paragraph style. Returns whether anything changed.
    pub fn set_paragraph_style(&mut self, range: Range<usize>, style_id: &str) -> bool {
        let (start, end) = (range.start.min(range.end), range.start.max(range.end));
        let first = self.position_at(start).paragraph;
        let last = self.position_at(end).paragraph;
        let mut changed = false;
        for paragraph in self.paragraphs.iter_mut().skip(first).take(last + 1 - first.min(last + 1)) {
            if paragraph.style_id != style_id {
                paragraph.style_id = style_id.to_string();
                changed = true;
            }
        }
        changed
    }

    /// Puts comment `id` on all text in a document-wide character range
    /// (paragraphs joined by one newline). False when the range holds no text.
    pub fn mark_comment(&mut self, start: usize, end: usize, id: &str) -> bool {
        let (start, end) = (start.min(end), start.max(end));
        let mut marked = false;
        let mut document_offset = 0usize;
        for paragraph in &mut self.paragraphs {
            let paragraph_len = content_char_count(&paragraph.content);
            let local_start = start.saturating_sub(document_offset).min(paragraph_len);
            let local_end = end.saturating_sub(document_offset).min(paragraph_len);
            if local_start < local_end {
                let (left_and_middle, right) = split_content(&paragraph.content, local_end);
                let (left, mut middle) = split_content(&left_and_middle, local_start);
                for item in &mut middle {
                    if let InlineContent::Text(run) = item {
                        if !run.comments.iter().any(|c| c == id) {
                            run.comments.push(id.to_string());
                            run.comments.sort();
                        }
                        marked = true;
                    }
                }
                let mut content = left;
                content.append(&mut middle);
                content.extend(right);
                paragraph.content = join_runs(content);
            }
            document_offset += paragraph_len + 1;
        }
        marked
    }

    /// Takes comment `id` off all text, footnotes included.
    pub fn unmark_comment(&mut self, id: &str) {
        self.keep_comments(&|other| other != id);
    }

    /// The text as it goes into a review copy of chapters only: no comment
    /// marks, no links to the story database, and links to other documents only
    /// where `keep_note` says that document goes too. Footnotes included.
    pub fn for_review(&self, keep_note: &dyn Fn(&str) -> bool) -> RichDocument {
        let mut out = self.clone();
        out.strip_for_review(keep_note);
        out
    }

    fn strip_for_review(&mut self, keep_note: &dyn Fn(&str) -> bool) {
        for paragraph in &mut self.paragraphs {
            for item in &mut paragraph.content {
                match item {
                    InlineContent::Text(run) => {
                        run.comments.clear();
                        if run.link.as_deref().is_some_and(|link| {
                            link.starts_with("item:") || link.strip_prefix(NOTE_LINK).is_some_and(|id| !keep_note(id))
                        }) {
                            run.link = None;
                        }
                    }
                    InlineContent::Note(note) => note.content.strip_for_review(keep_note),
                    InlineContent::HardBreak | InlineContent::Image(_) => {}
                }
            }
            paragraph.content = join_runs(std::mem::take(&mut paragraph.content));
        }
    }

    /// Removes every comment id that fails `keep`, footnotes included.
    pub fn keep_comments(&mut self, keep: &dyn Fn(&str) -> bool) {
        for paragraph in &mut self.paragraphs {
            let mut changed = false;
            for item in &mut paragraph.content {
                match item {
                    InlineContent::Text(run) => {
                        let before = run.comments.len();
                        run.comments.retain(|id| keep(id));
                        changed |= run.comments.len() != before;
                    }
                    InlineContent::Note(note) => note.content.keep_comments(keep),
                    InlineContent::HardBreak | InlineContent::Image(_) => {}
                }
            }
            if changed {
                paragraph.content = join_runs(std::mem::take(&mut paragraph.content));
            }
        }
    }

    /// Where each comment's text is: (id, first start, last end), in reading
    /// order, counted like `mark_comment`.
    pub fn comment_ranges(&self) -> Vec<(String, usize, usize)> {
        let mut out: Vec<(String, usize, usize)> = Vec::new();
        let mut offset = 0usize;
        for paragraph in &self.paragraphs {
            for item in &paragraph.content {
                let len = match item {
                    InlineContent::Text(run) => {
                        let len = run.text.chars().count();
                        for id in &run.comments {
                            match out.iter_mut().find(|(other, ..)| other == id) {
                                Some(found) => found.2 = offset + len,
                                None => out.push((id.clone(), offset, offset + len)),
                            }
                        }
                        len
                    }
                    InlineContent::HardBreak | InlineContent::Image(_) | InlineContent::Note(_) => 1,
                };
                offset += len;
            }
            offset += 1;
        }
        out
    }

    /// Every linked stretch, as a document-wide character range and its target.
    pub fn links(&self) -> Vec<(Range<usize>, String)> {
        let mut out = Vec::new();
        let mut document_offset = 0usize;
        for paragraph in &self.paragraphs {
            let mut at = document_offset;
            for item in &paragraph.content {
                let length = match item {
                    InlineContent::Text(run) => run.text.chars().count(),
                    _ => 1,
                };
                if let InlineContent::Text(run) = item {
                    if let Some(link) = &run.link {
                        out.push((at..at + length, link.clone()));
                    }
                }
                at += length;
            }
            document_offset += content_char_count(&paragraph.content) + 1;
        }
        out
    }

    /// Turn every web address in the text (`http://…`, `https://…`) into a
    /// link to itself. Text that is already linked is left alone. Returns how
    /// many addresses were linked.
    pub fn autolink_urls(&mut self) -> usize {
        self.autolink_urls_in(None)
    }

    /// `autolink_urls`, limited to addresses lying (even partly) inside `within`
    /// when it is given: what was just pasted, not the rest of the document.
    pub fn autolink_urls_in(&mut self, within: Option<Range<usize>>) -> usize {
        let plain: Vec<(usize, String)> = {
            let mut offset = 0usize;
            self.paragraphs
                .iter()
                .map(|p| {
                    let text = p.editor_text();
                    let item = (offset, text.clone());
                    offset += text.chars().count() + 1;
                    item
                })
                .collect()
        };
        let mut found: Vec<(Range<usize>, String)> = Vec::new();
        for (base, text) in plain {
            let chars: Vec<char> = text.chars().collect();
            let mut i = 0usize;
            while i < chars.len() {
                let rest: String = chars[i..].iter().take(8).collect();
                if rest.starts_with("http://") || rest.starts_with("https://") {
                    let mut end = i;
                    while end < chars.len() && !chars[end].is_whitespace() && !"<>\"".contains(chars[end]) {
                        end += 1;
                    }
                    // A sentence's own punctuation is not part of the address.
                    while end > i && ".,;:!?)]}'".contains(chars[end - 1]) {
                        end -= 1;
                    }
                    let range = base + i..base + end;
                    let touches = within.as_ref().is_none_or(|w| range.start < w.end && range.end > w.start);
                    if end > i + 8 && touches {
                        found.push((range, chars[i..end].iter().collect()));
                    }
                    i = end.max(i + 1);
                } else {
                    i += 1;
                }
            }
        }
        let mut linked = 0;
        for (range, url) in found {
            if self.link_at(range.start, false).is_none() && self.set_link(range, Some(&url)) {
                linked += 1;
            }
        }
        linked
    }

    /// Toggle an inline formatting mark over a document-wide character range.
    /// Paragraph styles and image objects are left intact.
    pub fn toggle_mark(&mut self, range: Range<usize>, mark: InlineMark) -> bool {
        let start = range.start.min(range.end).min(self.char_count());
        let end = range.start.max(range.end).min(self.char_count());
        if start == end {
            return false;
        }
        let mut changed = false;
        let mut document_offset = 0usize;
        for paragraph in &mut self.paragraphs {
            let paragraph_len = content_char_count(&paragraph.content);
            let local_start = start.saturating_sub(document_offset).min(paragraph_len);
            let local_end = end.saturating_sub(document_offset).min(paragraph_len);
            if local_start < local_end {
                let (left_and_middle, right) = split_content(&paragraph.content, local_end);
                let (left, middle) = split_content(&left_and_middle, local_start);
                let (middle, did_change) = toggle_content_mark(middle, mark);
                if did_change {
                    let mut content = left;
                    append_content(&mut content, middle);
                    append_content(&mut content, right);
                    paragraph.content = content;
                    changed = true;
                }
            }
            document_offset += paragraph_len + 1;
        }
        changed
    }

    /// The notes in reading order, with each one's place and number.
    pub fn notes(&self) -> Vec<NoteRef> {
        let mut out = Vec::new();
        for (paragraph, para) in self.paragraphs.iter().enumerate() {
            let mut offset = 0;
            for item in &para.content {
                match item {
                    InlineContent::Note(_) => {
                        out.push(NoteRef { paragraph, offset, number: out.len() + 1 });
                        offset += 1;
                    }
                    InlineContent::Text(run) => offset += run.text.chars().count(),
                    InlineContent::HardBreak | InlineContent::Image(_) => offset += 1,
                }
            }
        }
        out
    }

    /// The note with number `number` (from 1), if there is one.
    pub fn note(&self, number: usize) -> Option<&NoteObject> {
        self.paragraphs
            .iter()
            .flat_map(|p| p.content.iter())
            .filter_map(|item| match item {
                InlineContent::Note(note) => Some(note),
                _ => None,
            })
            .nth(number.checked_sub(1)?)
    }

    fn note_mut(&mut self, number: usize) -> Option<&mut NoteObject> {
        self.paragraphs
            .iter_mut()
            .flat_map(|p| p.content.iter_mut())
            .filter_map(|item| match item {
                InlineContent::Note(note) => Some(note),
                _ => None,
            })
            .nth(number.checked_sub(1)?)
    }

    /// Put a note's marker at editor position `at` (replacing a selection first
    /// if `range` is wider) with `text` as its text. Returns the note's number
    /// and the position just after the marker.
    pub fn insert_note(&mut self, range: Range<usize>, text: &str, sheet: &StyleSheet) -> (usize, usize) {
        let insertion = range.start.min(range.end).min(self.char_count());
        if range.start != range.end {
            self.replace_range(range, "", sheet);
        }
        let position = self.position_at(insertion);
        let paragraph = &mut self.paragraphs[position.paragraph];
        let (left, right) = split_content(&paragraph.content, position.offset);
        let mut content = left;
        content.push(InlineContent::Note(NoteObject::from_text(text)));
        append_content(&mut content, right);
        paragraph.content = content;
        let number = self.notes().iter().find(|n| (n.paragraph, n.offset) == (position.paragraph, position.offset)).map_or(1, |n| n.number);
        (number, insertion + 1)
    }

    /// Replace the text of note `number`. False if there is no such note.
    pub fn set_note_text(&mut self, number: usize, text: &str) -> bool {
        match self.note_mut(number) {
            Some(note) => {
                note.content = RichDocument::from_plain_text(text, "body");
                true
            }
            None => false,
        }
    }

    /// Remove note `number` (its marker leaves the text). False if there is none.
    pub fn remove_note(&mut self, number: usize) -> bool {
        let Some(found) = self.notes().into_iter().find(|n| n.number == number) else { return false };
        let content = &mut self.paragraphs[found.paragraph].content;
        let mut seen = 0;
        let mut at = None;
        for (index, item) in content.iter().enumerate() {
            let width = match item {
                InlineContent::Text(run) => run.text.chars().count(),
                _ => 1,
            };
            if matches!(item, InlineContent::Note(_)) && seen == found.offset {
                at = Some(index);
                break;
            }
            seen += width;
        }
        match at {
            Some(index) => {
                content.remove(index);
                true
            }
            None => false,
        }
    }

    /// Insert an image object, optionally as its own paragraph. The object
    /// stores only a project asset id and accessibility/print metadata.
    pub fn insert_image(
        &mut self,
        range: Range<usize>,
        image: ImageObject,
        standalone: bool,
        sheet: &StyleSheet,
    ) -> usize {
        let insertion = range.start.min(range.end).min(self.char_count());
        if range.start != range.end {
            self.replace_range(range, "", sheet);
        }
        let position = self.position_at(insertion);
        if !standalone {
            let paragraph = &mut self.paragraphs[position.paragraph];
            let (left, right) = split_content(&paragraph.content, position.offset);
            let mut content = left;
            content.push(InlineContent::Image(image));
            append_content(&mut content, right);
            paragraph.content = content;
            return insertion + 1;
        }

        let original = std::mem::take(&mut self.paragraphs);
        let paragraph = &original[position.paragraph];
        let (left, right) = split_content(&paragraph.content, position.offset);
        let mut output = original[..position.paragraph].to_vec();
        if !left.is_empty() {
            output.push(RichParagraph { parallel: false,
                style_id: paragraph.style_id.clone(),
                content: left,
            });
        }
        output.push(RichParagraph { parallel: false,
            style_id: if sheet.style("image").is_some() {
                "image".into()
            } else {
                paragraph.style_id.clone()
            },
            content: vec![InlineContent::Image(image.clone())],
        });
        // The caption stays on the picture (`ImageObject.caption`) and every
        // writer prints it; a separate caption paragraph would print twice.
        output.push(RichParagraph { parallel: false,
            style_id: paragraph.style_id.clone(),
            content: right,
        });
        output.extend(original.iter().skip(position.paragraph + 1).cloned());
        self.paragraphs = output;
        insertion + 1
    }

    /// Reconcile the value edited by a single text widget with this rich
    /// document. A common-prefix/suffix diff limits the replacement to the
    /// changed span, preserving paragraph styles, marks and images elsewhere.
    pub fn sync_editor_text(&mut self, new_text: &str, sheet: &StyleSheet) {
        self.sync_editor_text_with_caret(new_text, sheet, None);
    }

    /// Like `sync_editor_text`, but resolves an ambiguous diff with the caret
    /// the editor reports *after* the edit. Inserting "\n" before an existing
    /// "\n" (or deleting one of two equal characters) produces identical text
    /// whichever character was meant, and a plain prefix/suffix diff picks the
    /// wrong one: the new paragraph then splits the *following* paragraph and
    /// takes its style. The caret says where the edit really happened.
    pub fn sync_editor_text_with_caret(
        &mut self,
        new_text: &str,
        sheet: &StyleSheet,
        caret_after: Option<usize>,
    ) {
        let old: Vec<char> = self.editor_text().chars().collect();
        let new: Vec<char> = new_text.chars().collect();
        if let Some(caret) = caret_after {
            if new.len() > old.len() {
                let added = new.len() - old.len();
                if caret >= added && caret <= new.len() {
                    let start = caret - added;
                    if old[..start] == new[..start] && old[start..] == new[caret..] {
                        let inserted: String = new[start..caret].iter().collect();
                        self.replace_range(start..start, &inserted, sheet);
                        return;
                    }
                }
            } else if new.len() < old.len() {
                let removed = old.len() - new.len();
                if caret <= new.len()
                    && old[..caret] == new[..caret]
                    && old[caret + removed..] == new[caret..]
                {
                    self.replace_range(caret..caret + removed, "", sheet);
                    return;
                }
            }
        }
        let mut prefix = 0;
        while prefix < old.len() && prefix < new.len() && old[prefix] == new[prefix] {
            prefix += 1;
        }
        let mut suffix = 0;
        while suffix < old.len().saturating_sub(prefix)
            && suffix < new.len().saturating_sub(prefix)
            && old[old.len() - suffix - 1] == new[new.len() - suffix - 1]
        {
            suffix += 1;
        }
        let inserted: String = new[prefix..new.len() - suffix].iter().collect();
        self.replace_range(prefix..old.len() - suffix, &inserted, sheet);
    }

    pub fn is_empty(&self) -> bool {
        self.paragraphs.iter().all(|paragraph| {
            paragraph
                .content
                .iter()
                .all(|item| matches!(item, InlineContent::Text(run) if run.text.is_empty()))
        })
    }
}

fn paragraph_plain_export_text(paragraph: &RichParagraph) -> String {
    paragraph
        .content
        .iter()
        .map(|item| match item {
            InlineContent::Text(run) => run.text.clone(),
            InlineContent::HardBreak => "\n".to_owned(),
            InlineContent::Note(_) => String::new(),
            InlineContent::Image(image) if image.alt_text.is_empty() => {
                "[Image]".to_owned()
            }
            InlineContent::Image(image) => format!("[Image: {}]", image.alt_text),
        })
        .collect::<String>()
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub struct TextPosition {
    pub paragraph: usize,
    pub offset: usize,
}

fn next_style_id(sheet: &StyleSheet, current: &str) -> String {
    sheet
        .style(current)
        .and_then(|style| style.next_style.as_deref())
        .filter(|next| sheet.style(next).is_some())
        .unwrap_or(current)
        .to_owned()
}

fn content_char_count(content: &[InlineContent]) -> usize {
    content
        .iter()
        .map(|item| match item {
            InlineContent::Text(run) => run.text.chars().count(),
            InlineContent::HardBreak | InlineContent::Image(_) | InlineContent::Note(_) => 1,
        })
        .sum()
}

/// Split inline nodes at a Unicode character offset without losing marks or
/// image metadata.
fn split_content(
    content: &[InlineContent],
    char_offset: usize,
) -> (Vec<InlineContent>, Vec<InlineContent>) {
    let mut left = Vec::new();
    let mut right = Vec::new();
    let mut remaining = char_offset.min(content_char_count(content));
    let mut split_done = false;

    for item in content {
        if split_done {
            right.push(item.clone());
            continue;
        }
        let len = match item {
            InlineContent::Text(run) => run.text.chars().count(),
            InlineContent::HardBreak | InlineContent::Image(_) | InlineContent::Note(_) => 1,
        };
        if remaining >= len {
            left.push(item.clone());
            remaining -= len;
            if remaining == 0 {
                split_done = true;
            }
            continue;
        }

        match item {
            InlineContent::Text(run) => {
                let split_byte = run
                    .text
                    .char_indices()
                    .nth(remaining)
                    .map(|(byte, _)| byte)
                    .unwrap_or(run.text.len());
                if split_byte > 0 {
                    left.push(InlineContent::Text(TextRun {
                        text: run.text[..split_byte].to_owned(),
                        marks: run.marks.clone(),
                        link: run.link.clone(),
                        comments: run.comments.clone(),
                    }));
                }
                if split_byte < run.text.len() {
                    right.push(InlineContent::Text(TextRun {
                        text: run.text[split_byte..].to_owned(),
                        marks: run.marks.clone(),
                        link: run.link.clone(),
                        comments: run.comments.clone(),
                    }));
                }
            }
            InlineContent::HardBreak | InlineContent::Image(_) | InlineContent::Note(_) => {
                right.push(item.clone());
            }
        }
        split_done = true;
    }

    (left, right)
}

fn append_text(content: &mut Vec<InlineContent>, text: &str, marks: &[InlineMark], link: Option<&str>) {
    // The note marker is not a character to type or paste: notes are inserted as objects.
    if text.contains(NOTE_MARK) {
        let cleaned: String = text.chars().filter(|c| *c != NOTE_MARK).collect();
        return append_text(content, &cleaned, marks, link);
    }
    if text.is_empty() {
        return;
    }
    if text.contains(LINE_BREAK) {
        // A line break inside a paragraph (Shift+Return) is a HardBreak.
        for (index, piece) in text.split(LINE_BREAK).enumerate() {
            if index > 0 {
                content.push(InlineContent::HardBreak);
            }
            append_text(content, piece, marks, link);
        }
        return;
    }
    if let Some(InlineContent::Text(previous)) = content.last_mut() {
        if previous.marks == marks && previous.link.as_deref() == link && previous.comments.is_empty() {
            previous.text.push_str(text);
            return;
        }
    }
    content.push(InlineContent::Text(TextRun {
        text: text.to_string(),
        marks: marks.to_vec(),
        link: link.map(str::to_string),
        comments: Vec::new(),
    }));
}

/// The link that text inserted between `left` and `right` belongs to: one
/// only when the text on both sides is in the same link.
fn inherited_link(left: &[InlineContent], right: &[InlineContent]) -> Option<String> {
    let before = match left.last() {
        Some(InlineContent::Text(run)) => run.link.as_ref()?,
        _ => return None,
    };
    match right.first() {
        Some(InlineContent::Text(run)) if run.link.as_ref() == Some(before) => Some(before.clone()),
        _ => None,
    }
}

fn append_content(target: &mut Vec<InlineContent>, mut additional: Vec<InlineContent>) {
    for item in additional.drain(..) {
        match item {
            // Commented runs are kept as they are: `append_text` only knows marks and links.
            InlineContent::Text(run) if run.comments.is_empty() => append_text(target, &run.text, &run.marks, run.link.as_deref()),
            other => target.push(other),
        }
    }
}

/// Joins neighbouring text runs that look the same, the form the editor saves.
fn join_runs(content: Vec<InlineContent>) -> Vec<InlineContent> {
    let mut out: Vec<InlineContent> = Vec::new();
    for item in content {
        match (out.last_mut(), item) {
            (Some(InlineContent::Text(a)), InlineContent::Text(b))
                if a.marks == b.marks && a.link == b.link && a.comments == b.comments =>
            {
                a.text.push_str(&b.text);
            }
            (_, item) => out.push(item),
        }
    }
    out
}

fn toggle_content_mark(
    mut content: Vec<InlineContent>,
    mark: InlineMark,
) -> (Vec<InlineContent>, bool) {
    let all_marked = content
        .iter()
        .filter_map(|item| match item {
            InlineContent::Text(run) if !run.text.is_empty() => Some(run.marks.contains(&mark)),
            _ => None,
        })
        .all(|marked| marked);
    let mut changed = false;
    for item in &mut content {
        if let InlineContent::Text(run) = item {
            if all_marked {
                let before = run.marks.len();
                run.marks.retain(|existing| *existing != mark);
                changed |= before != run.marks.len();
            } else if !run.marks.contains(&mark) && !run.text.is_empty() {
                run.marks.push(mark);
                run.marks.sort();
                changed = true;
            }
        }
    }
    (content, changed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_text_creates_styled_paragraphs_and_preserves_empty_lines() {
        let document = RichDocument::from_plain_text("one\n\nthree\n", "prose.body");
        assert_eq!(
            document
                .paragraphs
                .iter()
                .map(|paragraph| paragraph.style_id.as_str())
                .collect::<Vec<_>>(),
            vec!["prose.body"; 4]
        );
        assert_eq!(document.plain_text(), "one\n\nthree\n");
        assert_eq!(document.editor_text(), "one\n\nthree\n");
    }

    #[test]
    fn inline_marks_are_attached_to_runs_without_changing_text() {
        let document = RichDocument {
            paragraphs: vec![RichParagraph { parallel: false,
                style_id: "prose.body".into(),
                content: vec![
                    InlineContent::Text(TextRun::plain("plain ")),
                    InlineContent::Text(TextRun::with_marks(
                        "emphasis",
                        vec![InlineMark::Bold, InlineMark::Italic],
                    )),
                ],
            }],
        };
        assert_eq!(document.plain_text(), "plain emphasis");
        assert_eq!(document.paragraphs[0].content.len(), 2);
        assert_eq!(
            match &document.paragraphs[0].content[1] {
                InlineContent::Text(run) => run.marks.clone(),
                _ => unreachable!(),
            },
            vec![InlineMark::Bold, InlineMark::Italic]
        );
    }

    #[test]
    fn images_have_an_editor_position_and_a_plain_text_placeholder() {
        let document = RichDocument {
            paragraphs: vec![RichParagraph { parallel: false,
                style_id: "prose.body".into(),
                content: vec![
                    InlineContent::Text(TextRun::plain("before")),
                    InlineContent::Image(ImageObject {
                        asset_id: "images/map-1.png".into(),
                        alt_text: "Harbor map".into(),
                        caption: "The old harbor".into(),
                        width: Some(240.0),
                        height: None,
..Default::default()
}),
                    InlineContent::Text(TextRun::plain("after")),
                ],
            }],
        };
        assert_eq!(document.editor_text(), "before\u{FFFC}after");
        assert_eq!(
            document.plain_text(),
            "before[Image: Harbor map]after"
        );
        assert_eq!(document.text_only(), "beforeafter");
    }

    #[test]
    fn image_in_a_paragraph_without_text_can_represent_a_standalone_image() {
        let paragraph = RichParagraph { parallel: false,
            style_id: "image".into(),
            content: vec![InlineContent::Image(ImageObject {
                asset_id: "images/scene.png".into(),
                alt_text: String::new(),
                caption: "Scene reference".into(),
                width: None,
                height: None,
..Default::default()
})],
        };
        assert!(paragraph.has_image());
        assert_eq!(paragraph.editor_text(), "\u{FFFC}");
    }

    #[test]
    fn standalone_image_insertion_adds_an_image_paragraph_and_caption() {
        let mut document = RichDocument::from_plain_text("before after", "body");
        let sheet = StyleSheet::novel_prose(&ElementStyles::default());
        document.insert_image(
            7..7,
            ImageObject {
                asset_id: "images/harbor.png".into(),
                alt_text: "Harbor at low tide".into(),
                caption: "The harbor, 1987".into(),
                width: None,
                height: None,
..Default::default()
},
            true,
            &sheet,
        );
        assert_eq!(
            document
                .paragraphs
                .iter()
                .map(|paragraph| paragraph.style_id.as_str())
                .collect::<Vec<_>>(),
            vec!["body", "image", "body"]
        );
        assert_eq!(
            document.text_only(),
            "before \n\nafter"
        );
        assert_eq!(document.paragraphs[1].editor_text(), "\u{FFFC}");
        assert_eq!(document.paragraphs.len(), 3);
    }

    #[test]
    fn fountain_roundtrip_preserves_screenplay_structure() {
        let blocks = vec![
            crate::Block::new(ElementKind::SceneHeading, "INT. HARBOR - DAWN"),
            crate::Block::new(ElementKind::Action, "The lamp swings over the chart."),
            crate::Block::new(ElementKind::Character, "MARA"),
            crate::Block::new(ElementKind::Dialogue, "We missed the tide."),
            crate::Block::new(ElementKind::Transition, "CUT TO:"),
        ];
        let sheet = StyleSheet::film_screenplay(&ElementStyles::default());
        let document = RichDocument::from_script_blocks(&blocks);
        let fountain = document.to_fountain(&sheet, Medium::Screenplay);
        let reparsed = RichDocument::from_fountain(&fountain, Medium::Screenplay);
        let kinds: Vec<ElementKind> = reparsed
            .to_script_blocks(&sheet)
            .iter()
            .map(|block| block.kind)
            .collect();
        assert_eq!(
            kinds,
            vec![
                ElementKind::SceneHeading,
                ElementKind::Action,
                ElementKind::Character,
                ElementKind::Dialogue,
                ElementKind::Transition,
            ]
        );
    }

    #[test]
    fn tv_and_stage_sheets_are_independent_formats() {
        let sheets = StyleSheet::industry_defaults(&ElementStyles::default());
        let tv = sheets.iter().find(|s| s.id == "tv-script").unwrap();
        let stage = sheets.iter().find(|s| s.id == "stage-play").unwrap();
        assert_eq!(tv.style("act").unwrap().format.align, crate::Alignment::Center);
        assert_eq!(tv.style("dialogue").unwrap().format.indent, 72.0);
        assert_eq!(stage.style("dialogue").unwrap().format.indent, 0.0);
        assert_eq!(stage.style("character").unwrap().format.align, crate::Alignment::Center);
        assert!(stage.style("stage-direction").unwrap().format.italic);
        assert_eq!(stage.default_style, "stage-direction");
        assert_eq!(stage.style("act").unwrap().next_style.as_deref(), Some("scene"));

        // Editing the shared film styles must not touch TV or stage.
        let mut styles = ElementStyles::default();
        styles.update_from_sheets(&sheets);
        assert_eq!(styles.dialogue.indent, 72.0);
        assert_eq!(styles.character.align, crate::Alignment::Left);

        let mut old = vec![StyleSheet::film_screenplay(&styles)];
        StyleSheet::ensure_industry_defaults(&mut old, &styles);
        assert_eq!(old.len(), 4);
    }

    #[test]
    fn industry_stylesheets_have_next_style_rules_and_canonical_character_case() {
        let defaults = ElementStyles::default();
        let sheets = StyleSheet::industry_defaults(&defaults);
        assert_eq!(sheets.len(), 4);
        assert_eq!(sheets[0].id, "prose");
        assert_eq!(sheets[0].default_style, "body");

        let screenplay = &sheets[1];
        assert_eq!(screenplay.id, "film-screenplay");
        assert_eq!(
            screenplay
                .style("character")
                .and_then(|style| style.next_style.as_deref()),
            Some("dialogue")
        );
        let character = screenplay.style("character").unwrap();
        assert!(character.format.uppercase);
        assert_eq!(character.semantic_kind, Some(ElementKind::Character));
        assert_eq!(character.format.indent, 158.4);
        assert_eq!(screenplay.style("dialogue").unwrap().format.indent, 72.0);
        assert_eq!(screenplay.style("dialogue").unwrap().format.right_indent, 108.0);
        assert_eq!(
            screenplay.style("parenthetical").unwrap().format.indent,
            115.2
        );
        assert_eq!(
            screenplay
                .style("parenthetical")
                .unwrap()
                .format
                .right_indent,
            136.8
        );
        assert_eq!(
            screenplay.style("transition").unwrap().format.align,
            crate::Alignment::Right
        );
        for id in ["extension", "intercut", "subheading", "shot"] {
            assert!(
                screenplay.style(id).is_some(),
                "screenplay defaults should contain {id}"
            );
        }
    }

    #[test]
    fn document_positions_cross_paragraph_boundaries() {
        let document = RichDocument::from_plain_text("abc\ndef", "body");
        assert_eq!(document.position_at(0), TextPosition { paragraph: 0, offset: 0 });
        assert_eq!(document.position_at(3), TextPosition { paragraph: 0, offset: 3 });
        assert_eq!(document.position_at(4), TextPosition { paragraph: 1, offset: 0 });
        assert_eq!(document.position_at(7), TextPosition { paragraph: 1, offset: 3 });
    }

    #[test]
    fn replacement_can_select_across_styled_paragraphs_and_preserve_unselected_marks() {
        let mut document = RichDocument {
            paragraphs: vec![
                RichParagraph { parallel: false,
                    style_id: "character".into(),
                    content: vec![InlineContent::Text(TextRun::with_marks(
                        "Mara",
                        vec![InlineMark::Italic],
                    ))],
                },
                RichParagraph { parallel: false,
                    style_id: "dialogue".into(),
                    content: vec![InlineContent::Text(TextRun::plain("says hello"))],
                },
            ],
        };
        let sheet = StyleSheet::film_screenplay(&ElementStyles::default());

        // Select "ra\nsa" across the Character/Dialogue boundary.
        let caret = document.replace_range(2..7, "X", &sheet);

        assert_eq!(caret, 3);
        assert_eq!(document.paragraphs.len(), 1);
        assert_eq!(document.paragraphs[0].style_id, "character");
        assert_eq!(document.editor_text(), "MaXys hello");
        match &document.paragraphs[0].content[0] {
            InlineContent::Text(run) => {
                assert_eq!(run.text, "Ma");
                assert_eq!(run.marks, vec![InlineMark::Italic]);
            }
            _ => panic!("the unselected marked text should remain first"),
        }
    }

    #[test]
    fn typing_the_line_break_character_inserts_a_hard_break_not_a_paragraph() {
        let sheet = StyleSheet::film_screenplay(&ElementStyles::default());
        let mut document = RichDocument::from_plain_text("ab", "body");
        document.replace_range(1..1, &LINE_BREAK.to_string(), &sheet);
        assert_eq!(document.paragraphs.len(), 1);
        assert_eq!(
            document.paragraphs[0].content,
            vec![
                InlineContent::Text(TextRun::plain("a")),
                InlineContent::HardBreak,
                InlineContent::Text(TextRun::plain("b")),
            ]
        );
        // The editor shows it as one character, distinct from a paragraph's newline,
        // and the text it reads back is the same document.
        assert_eq!(document.editor_text(), format!("a{LINE_BREAK}b"));
        assert_eq!(document.plain_text(), "a\nb");
        let edited = document.editor_text();
        document.sync_editor_text(&edited, &sheet);
        assert_eq!(document.paragraphs.len(), 1);
        // A real newline still starts a paragraph, after the break.
        document.replace_range(3..3, "\nc", &sheet);
        assert_eq!(document.paragraphs.len(), 2);
        assert_eq!(document.char_count(), 5);
        // Deleting the break joins the lines again.
        document.replace_range(1..2, "", &sheet);
        assert_eq!(document.paragraphs[0].content, vec![InlineContent::Text(TextRun::plain("ab"))]);
    }

    #[test]
    fn inserted_new_paragraphs_follow_the_stylesheet_next_style_rule() {
        let mut document = RichDocument {
            paragraphs: vec![RichParagraph { parallel: false,
                style_id: "character".into(),
                content: vec![InlineContent::Text(TextRun::plain("Mara Venn"))],
            }],
        };
        let sheet = StyleSheet::film_screenplay(&ElementStyles::default());
        document.replace_range(9..9, "\nHello.", &sheet);

        assert_eq!(
            document
                .paragraphs
                .iter()
                .map(|paragraph| paragraph.style_id.as_str())
                .collect::<Vec<_>>(),
            vec!["character", "dialogue"]
        );
        assert_eq!(document.editor_text(), "Mara Venn\nHello.");
    }

    #[test]
    fn enter_before_an_empty_paragraph_splits_the_caret_paragraph() {
        let sheet = StyleSheet::film_screenplay(&ElementStyles::default());
        let mut document = RichDocument {
            paragraphs: vec![
                RichParagraph { parallel: false,
                    style_id: "character".into(),
                    content: vec![InlineContent::Text(TextRun::plain("Elias"))],
                },
                RichParagraph::empty("scene-heading"),
            ],
        };
        // Enter at the end of "Elias": text goes "Elias\n" -> "Elias\n\n".
        document.sync_editor_text_with_caret("Elias\n\n", &sheet, Some(6));
        let styles: Vec<&str> = document
            .paragraphs
            .iter()
            .map(|paragraph| paragraph.style_id.as_str())
            .collect();
        assert_eq!(styles, vec!["character", "dialogue", "scene-heading"]);
    }

    #[test]
    fn deleting_an_image_object_does_not_consume_adjacent_text() {
        let mut document = RichDocument {
            paragraphs: vec![RichParagraph { parallel: false,
                style_id: "body".into(),
                content: vec![
                    InlineContent::Text(TextRun::plain("A")),
                    InlineContent::Image(ImageObject {
                        asset_id: "images/a.png".into(),
                        alt_text: "A".into(),
                        caption: String::new(),
                        width: None,
                        height: None,
..Default::default()
}),
                    InlineContent::Text(TextRun::plain("B")),
                ],
            }],
        };
        let sheet = StyleSheet::novel_prose(&ElementStyles::default());
        document.replace_range(1..2, "", &sheet);
        assert_eq!(document.editor_text(), "AB");
    }

    #[test]
    fn inline_marks_toggle_across_paragraph_boundaries() {
        let mut document = RichDocument::from_plain_text("one\ntwo", "body");
        assert!(document.toggle_mark(1..5, InlineMark::Bold));
        let marked: Vec<bool> = document
            .paragraphs
            .iter()
            .flat_map(|paragraph| paragraph.content.iter())
            .filter_map(|item| match item {
                InlineContent::Text(run) => Some(run.marks.contains(&InlineMark::Bold)),
                _ => None,
            })
            .collect();
        assert_eq!(marked, vec![false, true, true, false]);
        assert!(document.toggle_mark(1..5, InlineMark::Bold));
        assert!(document
            .paragraphs
            .iter()
            .flat_map(|paragraph| paragraph.content.iter())
            .all(|item| match item {
                InlineContent::Text(run) => !run.marks.contains(&InlineMark::Bold),
                _ => true,
            }));
    }
}

#[cfg(test)]
mod format_tests {
    use super::*;

    fn doc(text: &str) -> RichDocument {
        RichDocument::from_plain_text(text, "body")
    }

    #[test]
    fn marks_are_reported_for_a_selection_and_for_a_caret() {
        let mut d = doc("plain bold both");
        d.set_marks(6..15, &[InlineMark::Bold], &[]);
        d.set_marks(11..15, &[InlineMark::Italic], &[]);
        assert_eq!(d.marks_in(0..5), []);
        assert_eq!(d.marks_in(6..10), [InlineMark::Bold]);
        assert_eq!(d.marks_in(6..15), [InlineMark::Bold], "only what every character shares");
        assert_eq!(d.marks_in(11..15), [InlineMark::Bold, InlineMark::Italic]);
        // A caret takes the style of the character before it.
        assert_eq!(d.marks_in(8..8), [InlineMark::Bold]);
        assert_eq!(d.marks_in(6..6), [], "just after the plain space, typing is plain");
        assert_eq!(d.marks_in(0..0), []);
        let mut starts_bold = doc("bold start");
        starts_bold.set_marks(0..4, &[InlineMark::Bold], &[]);
        assert_eq!(starts_bold.marks_in(0..0), [InlineMark::Bold], "at a paragraph start, the first character");
    }

    #[test]
    fn marks_can_be_added_and_removed_together_without_touching_the_text() {
        let mut d = doc("one two three");
        assert!(d.set_marks(0..13, &[InlineMark::Bold, InlineMark::Underline], &[]));
        assert!(d.set_marks(4..7, &[], &[InlineMark::Bold]));
        assert_eq!(d.plain_text(), "one two three");
        assert_eq!(d.marks_in(0..3), [InlineMark::Bold, InlineMark::Underline]);
        assert_eq!(d.marks_in(4..7), [InlineMark::Underline]);
        assert!(!d.set_marks(4..7, &[], &[InlineMark::Bold]), "nothing left to remove");
    }

    #[test]
    fn paragraph_styles_apply_to_every_paragraph_the_selection_touches() {
        let mut d = doc("one\ntwo\nthree");
        assert!(d.set_paragraph_style(5..9, "heading"));
        let styles: Vec<_> = d.paragraphs.iter().map(|p| p.style_id.as_str()).collect();
        assert_eq!(styles, ["body", "heading", "heading"]);
        assert_eq!(d.style_at(5), Some("heading"));
        assert!(d.set_paragraph_style(0..0, "quote"), "an empty range is the caret's paragraph");
        assert_eq!(d.style_at(0), Some("quote"));
        assert!(!d.set_paragraph_style(0..0, "quote"));
    }
}

#[cfg(test)]
mod link_tests {
    use super::*;

    fn doc(text: &str) -> RichDocument {
        RichDocument::from_plain_text(text, "body")
    }

    fn links(doc: &RichDocument) -> Vec<(String, Option<String>)> {
        doc.paragraphs
            .iter()
            .flat_map(|p| &p.content)
            .filter_map(|item| match item {
                InlineContent::Text(run) => Some((run.text.clone(), run.link.clone())),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_range_can_be_linked_and_unlinked_without_touching_the_text() {
        let mut d = doc("See the harbour chart here.");
        assert!(d.set_link(8..21, Some("https://example.org/chart")));
        assert_eq!(d.plain_text(), "See the harbour chart here.");
        assert_eq!(
            links(&d),
            [
                ("See the ".into(), None),
                ("harbour chart".into(), Some("https://example.org/chart".into())),
                (" here.".into(), None)
            ]
        );
        assert_eq!(d.link_at(10, false), Some(("https://example.org/chart".into(), 8..21)));
        assert!(d.link_at(8 + 13, false).is_none(), "the end edge is outside");
        assert!(d.link_at(8 + 13, true).is_some(), "but a caret just after it is inside");
        assert!(d.set_link(8..21, None));
        assert_eq!(links(&d).len(), 1, "runs merge again once unlinked");
        assert!(!d.set_link(8..21, None), "nothing to change");
    }

    #[test]
    fn typing_inside_a_link_extends_it_and_typing_at_its_edge_does_not() {
        let sheet = StyleSheet::novel_prose(&ElementStyles::default());
        let mut d = doc("abc def ghi");
        d.set_link(4..7, Some("https://x.test"));
        d.replace_range(5..5, "ZZ", &sheet);
        assert_eq!(d.plain_text(), "abc dZZef ghi");
        assert_eq!(d.link_at(5, false).unwrap().1, 4..9, "the link grew with the text typed inside it");
        let mut edge = doc("abc def ghi");
        edge.set_link(4..7, Some("https://x.test"));
        edge.replace_range(7..7, "!", &sheet);
        assert_eq!(edge.link_at(4, false).unwrap().1, 4..7, "text typed after the link is not part of it");
    }

    #[test]
    fn links_survive_a_save_and_old_runs_without_one_still_read() {
        let mut d = doc("one two");
        d.set_link(0..3, Some("note:doc-1"));
        let json = serde_json::to_string(&d).unwrap();
        assert!(json.contains("note:doc-1"));
        let back: RichDocument = serde_json::from_str(&json).unwrap();
        assert_eq!(back, d);
        // A run with no link writes no link key, so files from before links existed read as before.
        let plain = doc("plain");
        let plain_json = serde_json::to_string(&plain).unwrap();
        assert!(!plain_json.contains("link"), "{plain_json}");
        assert_eq!(serde_json::from_str::<RichDocument>(&plain_json).unwrap(), plain);
    }

    #[test]
    fn only_addresses_in_the_pasted_range_are_linked() {
        let mut d = doc("old https://old.test and new https://new.test here");
        // The second address (chars 29..45) is the pasted part.
        assert_eq!(d.autolink_urls_in(Some(29..45)), 1);
        let linked: Vec<_> = d.links().into_iter().map(|(_, l)| l).collect();
        assert_eq!(linked, ["https://new.test"]);
    }

    #[test]
    fn web_addresses_are_linked_without_their_trailing_punctuation() {
        let mut d = doc("Read https://example.org/a-b?c=1, then (see http://example.com/x).\nNo link here.");
        assert_eq!(d.autolink_urls(), 2);
        let linked: Vec<_> = links(&d).into_iter().filter_map(|(t, l)| l.map(|l| (t, l))).collect();
        assert_eq!(
            linked,
            [
                ("https://example.org/a-b?c=1".into(), "https://example.org/a-b?c=1".into()),
                ("http://example.com/x".into(), "http://example.com/x".into())
            ]
        );
        assert_eq!(d.autolink_urls(), 0, "already linked text is left alone");
    }
}
