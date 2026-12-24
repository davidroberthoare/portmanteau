//! Portmanteau domain model: projects, binder, documents, script elements,
//! research, story development, versions and export settings.

use serde::{Deserialize, Serialize};
use uuid::Uuid;
use crate::{Comment, ParagraphStyle, ReviewInfo, ReviewRecord, RichDocument, StyleSheet};

pub use crate::script::ElementKind;
pub use crate::text::{count_words, reading_minutes, truncate_words};

pub fn new_id(prefix: &str) -> String {
    format!("{}-{}", prefix, &Uuid::new_v4().simple().to_string()[..8])
}

fn default_interface_language() -> String {
    "en".into()
}

fn default_theme() -> String {
    "light".into()
}

fn default_ui_scale() -> f32 {
    1.0
}

/// The labels every new project starts with.
pub fn default_labels() -> Vec<String> {
    ["Opening", "Development", "Reveal", "Script", "Stage"].map(String::from).to_vec()
}

fn default_ui_font() -> String {
    "Liberation Sans".into()
}

fn default_prose_stylesheet() -> String {
    "prose".into()
}

fn default_style_sheets() -> Vec<StyleSheet> {
    StyleSheet::industry_defaults(&ElementStyles::default())
}

fn screenplay_export_defaults(mut settings: ExportSettings) -> ExportSettings {
    settings.paper = PaperSize::Letter;
    settings
}

pub fn now_stamp() -> String {
    chrono::Local::now().format("%Y-%m-%d %H:%M").to_string()
}

pub fn today() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

// ---------------------------------------------------------------------------
// Enumerations
// ---------------------------------------------------------------------------

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum ProjectKind {
    Novel,
    Film,
    Television,
    Theatre,
    Mixed,
}

impl ProjectKind {
    pub fn label(self) -> &'static str {
        match self {
            ProjectKind::Novel => "Novel",
            ProjectKind::Film => "Film",
            ProjectKind::Television => "Television",
            ProjectKind::Theatre => "Theatre",
            ProjectKind::Mixed => "Mixed media",
        }
    }
    pub fn all() -> [ProjectKind; 5] {
        [
            ProjectKind::Novel,
            ProjectKind::Film,
            ProjectKind::Television,
            ProjectKind::Theatre,
            ProjectKind::Mixed,
        ]
    }
    pub fn default_medium(self) -> Medium {
        match self {
            ProjectKind::Novel => Medium::Prose,
            ProjectKind::Film => Medium::Screenplay,
            ProjectKind::Television => Medium::TvScript,
            ProjectKind::Theatre => Medium::StagePlay,
            ProjectKind::Mixed => Medium::Prose,
        }
    }
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Medium {
    Prose,
    Screenplay,
    StagePlay,
    TvScript,
    Note,
}

impl Medium {
    pub fn label(self) -> &'static str {
        match self {
            Medium::Prose => "Prose",
            Medium::Screenplay => "Screenplay",
            Medium::StagePlay => "Stage play",
            Medium::TvScript => "TV script",
            Medium::Note => "Note",
        }
    }
    pub fn is_script(self) -> bool {
        matches!(
            self,
            Medium::Screenplay | Medium::StagePlay | Medium::TvScript
        )
    }
    pub fn all() -> [Medium; 5] {
        [
            Medium::Prose,
            Medium::Screenplay,
            Medium::StagePlay,
            Medium::TvScript,
            Medium::Note,
        ]
    }
    /// The id of the built-in stylesheet a document of this medium starts with.
    pub fn default_stylesheet_id(self) -> &'static str {
        match self {
            Medium::Screenplay => "film-screenplay",
            Medium::TvScript => "tv-script",
            Medium::StagePlay => "stage-play",
            Medium::Prose | Medium::Note => "prose",
        }
    }

    pub fn default_element(self) -> ElementKind {
        match self {
            Medium::StagePlay => ElementKind::StageDirection,
            Medium::Screenplay | Medium::TvScript => ElementKind::Action,
            _ => ElementKind::General,
        }
    }
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum DocKind {
    Folder,
    Chapter,
    Scene,
    Text,
    Research,
    Character,
    FrontMatter,
    BackMatter,
}

impl DocKind {
    pub fn label(self) -> &'static str {
        match self {
            DocKind::Folder => "Folder",
            DocKind::Chapter => "Chapter",
            DocKind::Scene => "Scene",
            DocKind::Text => "Text",
            DocKind::Research => "Research",
            DocKind::Character => "Character",
            DocKind::FrontMatter => "Front matter",
            DocKind::BackMatter => "Back matter",
        }
    }
    pub fn is_folder(self) -> bool {
        matches!(self, DocKind::Folder)
    }
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Block {
    pub kind: ElementKind,
    pub text: String,
    /// A character cue that speaks at the same time as the speaker just above
    /// (dual dialogue: Fountain's `^`). Its dialogue and parentheticals follow it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub dual: bool,
}

impl Block {
    pub fn new(kind: ElementKind, text: impl Into<String>) -> Self {
        Self {
            kind,
            text: text.into(),
            dual: false,
        }
    }
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Document {
    pub id: String,
    pub parent: Option<String>,
    pub order: i32,
    pub title: String,
    pub kind: DocKind,
    pub medium: Medium,
    /// Project stylesheet selected for this document. Medium chooses an initial
    /// default, but the content representation is shared across all media.
    #[serde(default = "default_prose_stylesheet")]
    pub style_sheet_id: String,
    pub content: RichDocument,
    pub synopsis: RichDocument,
    pub notes: RichDocument,
    /// Comments on the body text; the text runs point to them by id.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<Comment>>", optional))]
    pub comments: Vec<Comment>,
    pub label: String,
    pub status: String,
    pub include_in_export: bool,
    /// Print the document's title as a heading in the compiled book. Off by
    /// default for front and back matter; a chapter may also start without one.
    #[serde(default = "default_true")]
    pub show_title: bool,
    /// Listed in the compiled Contents (a document can print without being listed).
    #[serde(default = "default_true")]
    pub list_in_contents: bool,
    pub word_target: u32,
    pub created: String,
    pub updated: String,
    pub snapshots: Vec<Snapshot>,
    pub pinned: bool,
    /// Present on research notes (documents in the Research folder).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub research: Option<ResearchMeta>,
    /// Work since this document's last automatic snapshot.
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub counter: crate::history::VersionCounter,
}

impl Document {
    /// One of the four top-level folders every project has (Draft, Research,
    /// Front Matter, Back Matter): placed by the compile engines, so never
    /// renamed, moved or deleted.
    /// Change the title. The four fixed folders (Contents, Research, Front Matter,
    /// Back Matter) keep their names, so this refuses and returns false for them.
    /// Every screen that edits a title goes through here.
    pub fn rename(&mut self, title: impl Into<String>) -> bool {
        if self.is_special_folder() {
            return false;
        }
        self.title = title.into();
        true
    }

    pub fn is_special_folder(&self) -> bool {
        self.parent.is_none()
            && self.kind.is_folder()
            && matches!(self.title.as_str(), "Contents" | "Research" | "Front Matter" | "Back Matter")
    }

    pub fn new(
        parent: Option<String>,
        order: i32,
        title: impl Into<String>,
        kind: DocKind,
        medium: Medium,
    ) -> Self {
        let stamp = now_stamp();
        Self {
            id: new_id("doc"),
            parent,
            order,
            title: title.into(),
            kind,
            medium,
            style_sheet_id: medium.default_stylesheet_id().into(),
            content: RichDocument::empty(if medium.is_script() {
                "action"
            } else {
                "body"
            }),
            synopsis: RichDocument::empty("body"),
            notes: RichDocument::empty("body"),
            comments: Vec::new(),
            label: String::new(),
            status: "To do".into(),
            include_in_export: true,
            show_title: !matches!(kind, DocKind::FrontMatter | DocKind::BackMatter),
            list_in_contents: true,
            word_target: 0,
            created: stamp.clone(),
            updated: stamp,
            snapshots: Vec::new(),
            counter: Default::default(),
            pinned: false,
            research: None,
        }
    }

    pub fn with_text(mut self, text: impl Into<String>) -> Self {
        self.set_plain_text(text);
        self
    }

    pub fn with_script(mut self, blocks: Vec<Block>) -> Self {
        self.set_script_blocks(blocks);
        self
    }

    pub fn set_plain_text(&mut self, text: impl Into<String>) {
        let default_style = if self.medium.is_script() {
            "action"
        } else {
            "body"
        };
        let text = text.into();
        self.content = RichDocument::from_plain_text(&text, default_style);
    }

    pub fn set_script_blocks(&mut self, blocks: Vec<Block>) {
        self.content = RichDocument::from_script_blocks(&blocks);
    }

    pub fn with_synopsis(mut self, synopsis: impl Into<String>) -> Self {
        self.set_synopsis_text(synopsis);
        self
    }

    pub fn set_synopsis_text(&mut self, synopsis: impl Into<String>) {
        self.synopsis = RichDocument::from_plain_text(&synopsis.into(), "body");
    }

    pub fn set_notes_text(&mut self, notes: impl Into<String>) {
        self.notes = RichDocument::from_plain_text(&notes.into(), "body");
    }

    pub fn with_meta(
        mut self,
        label: impl Into<String>,
        status: impl Into<String>,
        target: u32,
    ) -> Self {
        self.label = label.into();
        self.status = status.into();
        self.word_target = target;
        self
    }

    /// Authoritative body text, whatever the medium.
    pub fn body_text(&self) -> String {
        self.content.plain_text()
    }

    /// The title to show where one is needed: the document's own, or a
    /// placeholder ("Untitled chapter") when the writer has not named it yet.
    /// English; the app translates it (`ui::display_title`).
    /// The title as the compiled book prints it: nothing when the document
    /// does not show its title.
    pub fn heading_title(&self) -> &str {
        if self.show_title { self.title.trim() } else { "" }
    }

    pub fn display_title(&self) -> String {
        if self.title.trim().is_empty() {
            self.untitled_label().to_owned()
        } else {
            self.title.clone()
        }
    }

    /// "Untitled scene", "Untitled chapter" or plain "Untitled", by kind.
    pub fn untitled_label(&self) -> &'static str {
        match self.kind {
            DocKind::Scene => "Untitled scene",
            DocKind::Chapter => "Untitled chapter",
            _ => "Untitled",
        }
    }

    pub fn words(&self) -> u32 {
        count_words(&self.content.text_only())
    }

    pub fn touch(&mut self) {
        self.updated = now_stamp();
    }

    /// Takes away text pointers to comments this document no longer has.
    pub fn drop_orphan_comment_marks(&mut self) {
        let known: std::collections::HashSet<&str> = self.comments.iter().map(|c| c.id.as_str()).collect();
        self.content.keep_comments(&|id| known.contains(id));
    }

    /// This note's research details, created on first use.
    pub fn research_meta(&mut self) -> &mut ResearchMeta {
        self.research.get_or_insert_with(ResearchMeta::default)
    }

    pub fn snapshot(&mut self, name: impl Into<String>, note: impl Into<String>) {
        let snap = Snapshot {
            id: new_id("snap"),
            name: name.into(),
            created: now_stamp(),
            note: note.into(),
            content: self.content.clone(),
            words: self.words(),
            auto: false,
        };
        self.snapshots.insert(0, snap);
    }

    /// A snapshot the app takes before changing text itself. It thins out with age.
    pub fn safety_snapshot(&mut self, name: impl Into<String>, note: impl Into<String>) {
        self.snapshot(name, note);
        self.snapshots[0].auto = true;
    }

    pub fn restore_snapshot(&mut self, snapshot_id: &str) -> bool {
        if let Some(snap) = self.snapshots.iter().find(|s| s.id == snapshot_id).cloned() {
            self.content = snap.content;
            self.touch();
            true
        } else {
            false
        }
    }

    /// Turn a prose document into blocks, or blocks back into prose.
    pub fn convert_medium(&mut self, medium: Medium) {
        if medium == self.medium {
            return;
        }
        let body = self.body_text();
        self.medium = medium;
        self.style_sheet_id = medium.default_stylesheet_id().into();
        if medium.is_script() {
            let blocks = crate::script::parse_loose(&body);
            self.content = RichDocument::from_script_blocks(&blocks);
        } else {
            self.content = RichDocument::from_plain_text(&body, "body");
        }
        self.touch();
    }
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Snapshot {
    pub id: String,
    pub name: String,
    pub created: String,
    pub note: String,
    pub content: RichDocument,
    pub words: u32,
    /// Made by the app, so it thins out with age; the writer's own are kept.
    #[serde(default)]
    pub auto: bool,
}

impl Snapshot {
    /// Reconstruct the saved body for comparison with the current document.
    /// A script snapshot stores typed blocks; a prose snapshot stores text.
    pub fn body_text(&self) -> String {
        self.content.plain_text()
    }
}

/// The kind of record held in the story database.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum ItemKind {
    Character,
    Place,
    Event,
    Prop,
    Custom,
}

impl ItemKind {
    pub fn label(self) -> &'static str {
        match self {
            ItemKind::Character => "Character",
            ItemKind::Place => "Place",
            ItemKind::Event => "Event",
            ItemKind::Prop => "Prop",
            ItemKind::Custom => "Custom",
        }
    }

    pub fn all() -> [ItemKind; 5] {
        [
            ItemKind::Character,
            ItemKind::Place,
            ItemKind::Event,
            ItemKind::Prop,
            ItemKind::Custom,
        ]
    }
}

/// A story-database record: a character, place, event, prop or custom item.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct DatabaseItem {
    pub id: String,
    pub kind: ItemKind,
    pub title: String,
    pub notes: RichDocument,
    pub tags: Vec<String>,
    pub color: u8,
}

impl DatabaseItem {
    pub fn new(kind: ItemKind, title: impl Into<String>) -> Self {
        Self {
            id: new_id("item"),
            kind,
            title: title.into(),
            notes: RichDocument::empty("body"),
            tags: Vec::new(),
            color: 0,
        }
    }
}

/// One place a database item is named or linked in the writing.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq)]
pub struct Appearance {
    pub doc_id: String,
    pub title: String,
    /// The first place in the document's text: its paragraph and the character
    /// offset in it. `None` when the item is only named in the synopsis or notes.
    pub place: Option<(usize, usize)>,
    /// The words around it.
    pub excerpt: String,
    /// Found by an `@` link rather than by its name.
    pub by_link: bool,
    pub in_research: bool,
}

/// The names to look for: the whole title, and a character's first name.
fn item_names(item: &DatabaseItem) -> Vec<Vec<char>> {
    let title = item.title.trim();
    let mut names = Vec::new();
    if !title.is_empty() {
        names.push(title.to_lowercase().chars().collect());
        if item.kind == ItemKind::Character {
            if let Some(first) = title.split_whitespace().next().filter(|w| w.chars().count() >= 3 && w.len() < title.len()) {
                names.push(first.to_lowercase().chars().collect());
            }
        }
    }
    names
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '\'' || c == '’'
}

/// The first whole-word, case-insensitive occurrence of any name, as a char offset.
fn find_name(text: &[char], names: &[Vec<char>]) -> Option<usize> {
    let lower: Vec<char> = text.iter().flat_map(|c| c.to_lowercase()).collect();
    if lower.len() != text.len() {
        return None; // case mapping changed the length; offsets would be wrong
    }
    let mut best: Option<usize> = None;
    for name in names.iter().filter(|n| !n.is_empty()) {
        let mut i = 0;
        while i + name.len() <= lower.len() {
            if lower[i..i + name.len()] == name[..]
                && (i == 0 || !is_word_char(lower[i - 1]))
                && (i + name.len() == lower.len() || !is_word_char(lower[i + name.len()]))
            {
                best = Some(best.map_or(i, |b| b.min(i)));
                break;
            }
            i += 1;
        }
    }
    best
}

fn excerpt_around(text: &[char], at: usize) -> String {
    let start = at.saturating_sub(28);
    let end = (at + 48).min(text.len());
    let body: String = text[start..end].iter().collect::<String>().replace('\n', " ");
    format!("{}{}{}", if start > 0 { "…" } else { "" }, body.trim(), if end < text.len() { "…" } else { "" })
}

/// What makes a binder document a research note: a category, where it came
/// from, and the files kept with it. The note's text is the document's own.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct ResearchMeta {
    /// "Note", "Interview", "Data", "Archive", "Image" or "Place" (see
    /// `RESEARCH_KINDS`): used to filter, colour and label notes.
    pub kind: String,
    /// Where it came from: a reference, a person and date, a place.
    #[serde(default)]
    pub source: String,
    /// Attachment basenames. The bytes live beside the project in
    /// `assets/research/<document-id>/<basename>`; the model only remembers names.
    #[serde(default)]
    pub attachments: Vec<String>,
}

impl Default for ResearchMeta {
    fn default() -> Self {
        Self { kind: "Note".into(), source: String::new(), attachments: Vec::new() }
    }
}

/// The categories a research note can have, in the order they are offered.
pub const RESEARCH_KINDS: [&str; 6] = ["Note", "Interview", "Data", "Archive", "Image", "Place"];

/// What the writer is aiming for. A zero means "no goal of that kind".
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct WritingGoals {
    /// Words added per day.
    pub daily_words: u32,
    /// Words added per week (Monday to Sunday).
    pub weekly_words: u32,
    /// Minutes of typing per day.
    pub daily_minutes: u32,
    /// Minutes of typing per week.
    pub weekly_minutes: u32,
    /// Show the progress meter in the top bar.
    pub show_meter: bool,
    /// Show gentle messages and badges.
    pub encouragement: bool,
}

impl Default for WritingGoals {
    fn default() -> Self {
        Self {
            daily_words: 500,
            weekly_words: 0,
            daily_minutes: 0,
            weekly_minutes: 0,
            show_meter: true,
            encouragement: true,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Checkpoint {
    pub id: String,
    pub label: String,
    pub created: String,
    pub kind: String,
    pub words: u32,
    /// The project without its texts, snapshots and history.
    pub payload: String,
    /// Each document's text, by name, in `Project::history`.
    #[serde(default)]
    pub contents: std::collections::BTreeMap<String, String>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct ExportFormat;

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum ExportKind {
    Pdf,
    Epub,
    Docx,
    Fdx,
    Fountain,
    Html,
    Markdown,
    Txt,
    Bundle,
}

impl ExportKind {
    /// Whether this format sets the text in the style's own look (font, size,
    /// spacing, bold…). The plain-text formats (Markdown, TXT, Fountain, Final
    /// Draft, bundle) only follow All caps: they have no fonts or page.
    pub fn applies_text_look(self) -> bool {
        matches!(self, ExportKind::Pdf | ExportKind::Epub | ExportKind::Docx | ExportKind::Html)
    }

    /// Whether this format can carry a link in the text. (Plain text, Fountain
    /// and Final Draft have no links.)
    pub fn writes_hyperlinks(self) -> bool {
        matches!(
            self,
            ExportKind::Html | ExportKind::Epub | ExportKind::Markdown | ExportKind::Docx | ExportKind::Pdf
        )
    }

    pub fn label(self) -> &'static str {
        match self {
            ExportKind::Pdf => "PDF",
            ExportKind::Epub => "EPUB",
            ExportKind::Docx => "Word (.docx)",
            ExportKind::Fdx => "Final Draft (.fdx)",
            ExportKind::Fountain => "Fountain",
            ExportKind::Html => "HTML",
            ExportKind::Markdown => "Markdown",
            ExportKind::Txt => "Plain text",
            ExportKind::Bundle => "Project bundle",
        }
    }
    pub fn short(self) -> &'static str {
        match self {
            ExportKind::Docx => "DOCX",
            ExportKind::Fdx => "FDX",
            ExportKind::Markdown => "MD",
            ExportKind::Txt => "TXT",
            ExportKind::Html => "HTML",
            ExportKind::Bundle => "ZIP",
            _ => self.label(),
        }
    }
    pub fn extension(self) -> &'static str {
        match self {
            ExportKind::Pdf => "pdf",
            ExportKind::Epub => "epub",
            ExportKind::Docx => "docx",
            ExportKind::Fdx => "fdx",
            ExportKind::Fountain => "fountain",
            ExportKind::Html => "html",
            ExportKind::Markdown => "md",
            ExportKind::Txt => "txt",
            ExportKind::Bundle => "zip",
        }
    }
    pub fn description(self) -> &'static str {
        match self {
            ExportKind::Pdf => "Print-ready manuscript or screenplay",
            ExportKind::Epub => "Reflowable ebook for readers and stores",
            ExportKind::Docx => "Editable manuscript for editors",
            ExportKind::Fdx => "Industry-standard screenplay exchange",
            ExportKind::Fountain => "Plain-text screenplay with formatting",
            ExportKind::Html => "Single web page with clean CSS",
            ExportKind::Markdown => "Portable plain text with structure",
            ExportKind::Txt => "UTF-8 plain text, unformatted",
            ExportKind::Bundle => "Project, snapshots and notes in one archive",
        }
    }
    pub fn all() -> [ExportKind; 9] {
        [
            ExportKind::Pdf,
            ExportKind::Epub,
            ExportKind::Docx,
            ExportKind::Fdx,
            ExportKind::Fountain,
            ExportKind::Html,
            ExportKind::Markdown,
            ExportKind::Txt,
            ExportKind::Bundle,
        ]
    }
}

/// The page a format is set on: office sheets and the usual book trim sizes.
/// `Custom` takes its size from `ExportSettings::custom_paper_mm`.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum PaperSize {
    A4,
    Letter,
    A5,
    Trade5x8,
    Trade5_25x8,
    Trade5_5x8_5,
    Trade6x9,
    BFormat,
    Custom,
}

impl PaperSize {
    pub fn label(self) -> &'static str {
        match self {
            PaperSize::A4 => "A4",
            PaperSize::Letter => "US Letter",
            PaperSize::A5 => "A5",
            PaperSize::Trade5x8 => "5 × 8 in",
            PaperSize::Trade5_25x8 => "5.25 × 8 in",
            PaperSize::Trade5_5x8_5 => "5.5 × 8.5 in",
            PaperSize::Trade6x9 => "6 × 9 in",
            PaperSize::BFormat => "B-format (129 × 198 mm)",
            PaperSize::Custom => "Custom size",
        }
    }
    /// Width and height in millimetres. `Custom` has no size of its own: ask
    /// `ExportSettings::paper_mm`.
    pub fn mm(self) -> (f32, f32) {
        match self {
            PaperSize::A4 => (210.0, 297.0),
            PaperSize::Letter => (215.9, 279.4),
            PaperSize::A5 => (148.0, 210.0),
            PaperSize::Trade5x8 => (127.0, 203.2),
            PaperSize::Trade5_25x8 => (133.35, 203.2),
            PaperSize::Trade5_5x8_5 => (139.7, 215.9),
            PaperSize::Trade6x9 => (152.4, 228.6),
            PaperSize::BFormat => (129.0, 198.0),
            PaperSize::Custom => (152.4, 228.6),
        }
    }
    pub fn all() -> [PaperSize; 9] {
        [
            PaperSize::Letter,
            PaperSize::A4,
            PaperSize::A5,
            PaperSize::Trade5x8,
            PaperSize::Trade5_25x8,
            PaperSize::Trade5_5x8_5,
            PaperSize::Trade6x9,
            PaperSize::BFormat,
            PaperSize::Custom,
        ]
    }
}

/// Horizontal alignment for a paragraph, modelled after a word processor's
/// paragraph dialog. Serialises as `"Left"`, `"Center"`, `"Right"` or
/// `"Justify"`.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[derive(Default)]
pub enum Alignment {
    #[default]
    Left,
    Center,
    Right,
    Justify,
}

impl Alignment {
    pub fn label(self) -> &'static str {
        match self {
            Alignment::Left => "Left",
            Alignment::Center => "Center",
            Alignment::Right => "Right",
            Alignment::Justify => "Justify",
        }
    }

    pub fn all() -> [Alignment; 4] {
        [
            Alignment::Left,
            Alignment::Center,
            Alignment::Right,
            Alignment::Justify,
        ]
    }
}


/// Type for one kind of manuscript element. Every output format starts from
/// the project's element styles when it has no saved settings of its own.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct ElementStyle {
    pub font: String,     // family name ("" means inherit/unset)
    pub size: f32,        // points
    pub leading: f32,     // line-height multiple
    pub indent: f32,      // left indent, points
    #[serde(default)]
    pub first_line_indent: f32, // first-line indent, points
    #[serde(default)]
    pub right_indent: f32, // right indent, points
    pub before: f32,      // space before, points
    pub after: f32,       // space after, points
    #[serde(default)]
    pub align: Alignment,
    /// Render this element in all caps. Conventional for character cues,
    /// scene headings, transitions and act markers; off for action, dialogue
    /// and prose.
    #[serde(default)]
    pub uppercase: bool,
    /// Render this element in italics (Samuel French stage directions).
    #[serde(default)]
    pub italic: bool,
    #[serde(default)]
    pub bold: bool,
    #[serde(default)]
    pub underline: bool,
    #[serde(default)]
    pub strikethrough: bool,
    /// Which sides of the paragraph are ruled: a box, a side bar, a rule below…
    #[serde(default)]
    pub border_top: bool,
    #[serde(default)]
    pub border_right: bool,
    #[serde(default)]
    pub border_bottom: bool,
    #[serde(default)]
    pub border_left: bool,
    /// Thickness of the rule, points.
    #[serde(default = "default_border_width")]
    pub border_width: f32,
    /// Room between the rule and the text, points. The text keeps its indent;
    /// the rule sits outside it.
    #[serde(default = "default_border_padding")]
    pub border_padding: f32,
    /// The first letter is set large, sunk into the first lines (prose only).
    #[serde(default)]
    pub drop_cap: bool,
}

fn default_border_width() -> f32 {
    0.75
}

fn default_border_padding() -> f32 {
    4.0
}

impl ElementStyle {
    /// Whether any side is ruled.
    pub fn has_border(&self) -> bool {
        self.border_top || self.border_right || self.border_bottom || self.border_left
    }

    /// The same style without box or drop cap, for text derived from a
    /// paragraph (a caption, the rest of a drop-capped line).
    pub fn without_ornaments(mut self) -> Self {
        self.border_top = false;
        self.border_right = false;
        self.border_bottom = false;
        self.border_left = false;
        self.drop_cap = false;
        self
    }
}

impl Default for ElementStyle {
    fn default() -> Self {
        Self {
            font: String::new(),
            size: 11.0,
            leading: 1.4,
            indent: 0.0,
            first_line_indent: 0.0,
            right_indent: 0.0,
            before: 0.0,
            after: 0.0,
            align: Alignment::Left,
            uppercase: false,
            italic: false,
            bold: false,
            underline: false,
            strikethrough: false,
            border_top: false,
            border_right: false,
            border_bottom: false,
            border_left: false,
            border_width: default_border_width(),
            border_padding: default_border_padding(),
            drop_cap: false,
        }
    }
}

fn centred(style: ElementStyle) -> ElementStyle {
    ElementStyle {
        align: Alignment::Center,
        ..style
    }
}

fn base_element(font: &str, size: f32, leading: f32) -> ElementStyle {
    ElementStyle {
        font: font.into(),
        size,
        leading,
        ..ElementStyle::default()
    }
}

/// A writer-defined element type stored beside the built-in ones. The name is
/// shown in the style editor and the preview picker; the style is the same
/// structure every built-in element uses.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct CustomStyle {
    pub name: String,
    pub style: ElementStyle,
}

/// The project-wide base type for every kind of manuscript element. Formats
/// that have no saved settings of their own are seeded from `body` (prose) or
/// `action` (script).
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct ElementStyles {
    pub title_page_title: ElementStyle,
    pub title_page_subtitle: ElementStyle,
    pub title_page_author: ElementStyle,
    pub chapter_heading: ElementStyle,
    pub body: ElementStyle,
    pub scene_heading: ElementStyle,
    pub action: ElementStyle,
    pub character: ElementStyle,
    pub parenthetical: ElementStyle,
    pub dialogue: ElementStyle,
    pub transition: ElementStyle,
    pub act: ElementStyle,
    pub scene: ElementStyle,
    pub stage_direction: ElementStyle,
    pub general: ElementStyle,
    /// Common U.S. screenplay paragraph types beyond the core dialogue trio.
    #[serde(default)]
    pub extension: ElementStyle,
    #[serde(default)]
    pub intercut: ElementStyle,
    #[serde(default)]
    pub subheading: ElementStyle,
    /// Writer-defined styles ("Epigraph", "Pull quote", …). Stored with the
    /// built-ins so they persist in global settings, the project and each
    /// format's settings through serde.
    #[serde(default)]
    pub custom: Vec<CustomStyle>,
}

impl ElementStyles {
    /// This is an output format's own copy of the styles, and the project's
    /// went from `old` to `new`: take each changed setting that the copy had
    /// not made different, so a format only keeps what it was told to keep.
    pub fn follow(&mut self, old: &Self, new: &Self) {
        use serde_json::Value;
        fn merge(copy: &mut Value, old: &Value, new: &Value) {
            match (copy, old, new) {
                (Value::Object(copy), Value::Object(old), Value::Object(new)) => {
                    for (key, value) in copy.iter_mut() {
                        if let (Some(old), Some(new)) = (old.get(key), new.get(key)) {
                            merge(value, old, new);
                        }
                    }
                }
                // The writer's own styles are matched by name, not by place.
                (Value::Array(copy), Value::Array(old), Value::Array(new)) => {
                    for item in copy.iter_mut() {
                        let name = item.get("name").cloned();
                        let named = |list: &[Value]| list.iter().find(|v| v.get("name").cloned() == name).cloned();
                        if let (Some(old), Some(new)) = (named(old), named(new)) {
                            merge(item, &old, &new);
                        }
                    }
                }
                (copy, old, new) => {
                    if old != new && copy == old {
                        *copy = new.clone();
                    }
                }
            }
        }
        let json = |styles: &Self| serde_json::to_value(styles).unwrap_or(Value::Null);
        let mut copy = json(self);
        merge(&mut copy, &json(old), &json(new));
        if let Ok(styles) = serde_json::from_value(copy) {
            *self = styles;
        }
    }
}

impl Default for ElementStyles {
    fn default() -> Self {
        // Prose styles leave the font blank ("inherit"), so they follow the
        // format's global font (`ExportSettings.font`); script styles name Courier.
        let serif = "";
        let mono = "Courier New";
        Self {
            // A title block is centred in every format; the writer can change
            // it per format in Compile.
            title_page_title: ElementStyle {
                bold: true,
                after: 18.0,
                ..centred(base_element(serif, 24.0, 1.2))
            },
            title_page_subtitle: ElementStyle {
                after: 24.0,
                ..centred(base_element(serif, 14.0, 1.3))
            },
            title_page_author: centred(base_element(serif, 12.0, 1.4)),
            chapter_heading: ElementStyle {
                bold: true,
                before: 12.0,
                after: 8.0,
                ..base_element(serif, 16.0, 1.2)
            },
            body: ElementStyle {
                first_line_indent: 14.0,
                // A little air between paragraphs, so Enter alone shows a break.
                after: 6.0,
                ..base_element(serif, 11.0, 1.4)
            },
            // US Letter, 12 pt Courier, 6 lines per inch, 1.5" left / 1" right
            // margins. Indents are measured from the left text margin (1.5"),
            // so the character cue sits at 3.7" and dialogue at 2.5".
            scene_heading: ElementStyle {
                before: 24.0,
                uppercase: true,
                ..base_element(mono, 12.0, 1.0)
            },
            action: ElementStyle {
                before: 12.0,
                ..base_element(mono, 12.0, 1.0)
            },
            character: ElementStyle {
                indent: 158.4,
                before: 12.0,
                uppercase: true,
                ..base_element(mono, 12.0, 1.0)
            },
            parenthetical: ElementStyle {
                indent: 115.2,
                right_indent: 136.8,
                ..base_element(mono, 12.0, 1.0)
            },
            dialogue: ElementStyle {
                indent: 72.0,
                right_indent: 108.0,
                ..base_element(mono, 12.0, 1.0)
            },
            transition: ElementStyle {
                before: 12.0,
                uppercase: true,
                align: Alignment::Right,
                ..base_element(mono, 12.0, 1.0)
            },
            act: ElementStyle {
                before: 12.0,
                uppercase: true,
                ..base_element(mono, 12.0, 1.0)
            },
            scene: base_element(mono, 12.0, 1.0),
            stage_direction: base_element(mono, 12.0, 1.0),
            general: base_element(mono, 12.0, 1.0),
            extension: ElementStyle {
                indent: 158.4,
                uppercase: true,
                ..base_element(mono, 12.0, 1.0)
            },
            intercut: ElementStyle {
                before: 12.0,
                uppercase: true,
                ..base_element(mono, 12.0, 1.0)
            },
            subheading: ElementStyle {
                before: 12.0,
                uppercase: true,
                ..base_element(mono, 12.0, 1.0)
            },
            custom: Vec::new(),
        }
    }
}

impl ElementStyles {
    /// Look up a built-in element by its JSON/model name.
    pub fn element(&self, name: &str) -> Option<&ElementStyle> {
        Some(match name {
            "title_page_title" => &self.title_page_title,
            "title_page_subtitle" => &self.title_page_subtitle,
            "title_page_author" => &self.title_page_author,
            "chapter_heading" => &self.chapter_heading,
            "body" => &self.body,
            "scene_heading" => &self.scene_heading,
            "action" => &self.action,
            "character" => &self.character,
            "parenthetical" => &self.parenthetical,
            "dialogue" => &self.dialogue,
            "transition" => &self.transition,
            "act" => &self.act,
            "scene" => &self.scene,
            "stage_direction" => &self.stage_direction,
            "general" => &self.general,
            "extension" => &self.extension,
            "intercut" => &self.intercut,
            "subheading" => &self.subheading,
            _ => return None,
        })
    }

    /// Look up a writer-defined style by its display name.
    pub fn custom_named(&self, name: &str) -> Option<&CustomStyle> {
        self.custom.iter().find(|style| style.name == name)
    }

    /// The style backing one screenplay element kind. This is the single
    /// mapping the editor, preview and every export writer share.
    pub fn style_for_kind(&self, kind: ElementKind) -> &ElementStyle {
        match kind {
            ElementKind::SceneHeading => &self.scene_heading,
            ElementKind::Action | ElementKind::Shot => &self.action,
            ElementKind::Character => &self.character,
            ElementKind::Parenthetical => &self.parenthetical,
            ElementKind::Dialogue | ElementKind::Lyric => &self.dialogue,
            ElementKind::Transition => &self.transition,
            ElementKind::Act => &self.act,
            ElementKind::Scene => &self.scene,
            ElementKind::StageDirection => &self.stage_direction,
            ElementKind::General => &self.general,
            ElementKind::Extension => &self.extension,
            ElementKind::Intercut => &self.intercut,
            ElementKind::Subheading => &self.subheading,
        }
    }

    pub fn style_for_kind_mut(&mut self, kind: ElementKind) -> &mut ElementStyle {
        match kind {
            ElementKind::SceneHeading => &mut self.scene_heading,
            ElementKind::Action | ElementKind::Shot => &mut self.action,
            ElementKind::Character => &mut self.character,
            ElementKind::Parenthetical => &mut self.parenthetical,
            ElementKind::Dialogue | ElementKind::Lyric => &mut self.dialogue,
            ElementKind::Transition => &mut self.transition,
            ElementKind::Act => &mut self.act,
            ElementKind::Scene => &mut self.scene,
            ElementKind::StageDirection => &mut self.stage_direction,
            ElementKind::General => &mut self.general,
            ElementKind::Extension => &mut self.extension,
            ElementKind::Intercut => &mut self.intercut,
            ElementKind::Subheading => &mut self.subheading,
        }
    }

    /// Project/export styles inherit the visible formatting from the active
    /// writing sheets, so preview and exported pages agree with the editor.
    pub fn update_from_sheets(&mut self, sheets: &[StyleSheet]) {
        for sheet in sheets {
            if StyleSheet::is_independent_script_sheet(&sheet.id) {
                continue;
            }
            for style in &sheet.styles {
                if let Some(kind) = style.semantic_kind {
                    *self.style_for_kind_mut(kind) = style.format.clone();
                } else if matches!(style.id.as_str(), "body" | "chapter-heading") && sheet.id == "prose" {
                    if style.id == "body" {
                        self.body = style.format.clone();
                    } else {
                        self.chapter_heading = style.format.clone();
                    }
                } else if !matches!(style.id.as_str(), "image" | "image-caption") {
                    if let Some(custom) = self.custom.iter_mut().find(|custom| custom.name == style.name) {
                        custom.style = style.format.clone();
                    } else {
                        self.custom.push(CustomStyle {
                            name: style.name.clone(),
                            style: style.format.clone(),
                        });
                    }
                }
            }
        }
    }

    /// Look up one element by its JSON/model name.
    pub fn element_mut(&mut self, name: &str) -> Option<&mut ElementStyle> {
        Some(match name {
            "title_page_title" => &mut self.title_page_title,
            "title_page_subtitle" => &mut self.title_page_subtitle,
            "title_page_author" => &mut self.title_page_author,
            "chapter_heading" => &mut self.chapter_heading,
            "body" => &mut self.body,
            "scene_heading" => &mut self.scene_heading,
            "action" => &mut self.action,
            "character" => &mut self.character,
            "parenthetical" => &mut self.parenthetical,
            "dialogue" => &mut self.dialogue,
            "transition" => &mut self.transition,
            "act" => &mut self.act,
            "scene" => &mut self.scene,
            "stage_direction" => &mut self.stage_direction,
            "general" => &mut self.general,
            "extension" => &mut self.extension,
            "intercut" => &mut self.intercut,
            "subheading" => &mut self.subheading,
            _ => return None,
        })
    }
}

/// Global defaults that live outside any one project. The Display tab of the
/// Settings screen edits these and can copy them into the open project. The
/// editors themselves draw from the default element styles, so there is no
/// separate on-screen size preference.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct AppSettings {
    #[serde(default)]
    pub styles: ElementStyles,
    /// Program-wide stylesheet templates copied into projects when they are
    /// created. Existing project sheets remain independent.
    #[serde(default = "default_style_sheets")]
    pub style_sheets: Vec<StyleSheet>,
    /// Show the spelling panel and check words in the editors.
    #[serde(default = "default_true")]
    pub spellcheck: bool,
    /// Show the end of the previous document above the editor and the start
    /// of the next one below it, to click or Page Down into.
    #[serde(default = "default_true")]
    pub show_neighbours: bool,
    /// Pressing Enter at the end of a scene or chapter heading starts a new
    /// document with that heading at the top.
    #[serde(default = "default_true")]
    pub split_on_heading: bool,
    /// The typeface of the interface (menus, buttons, side panels): one of the
    /// bundled fonts, "Liberation Sans" by default.
    #[serde(default = "default_ui_font")]
    pub ui_font: String,
    /// The Grammar panel also lists style suggestions (wordiness, repeated
    /// words, readability), not only mistakes.
    #[serde(default)]
    pub grammar_style: bool,
    /// The writer's personal dictionary, shared by every project.
    #[serde(default)]
    pub custom_words: Vec<String>,
    /// When automatic snapshots and checkpoints are taken (`history.rs`).
    #[serde(default)]
    pub versions: crate::history::VersionRules,
    /// Spelling dictionary code, matching `spellcheck::LANGUAGES`.
    #[serde(default = "default_language")]
    pub language: String,
    /// Whether the binder panel is visible in the Write workspace. Remembered
    /// across launches so the writer's layout survives a restart.
    #[serde(default = "default_true")]
    pub show_binder: bool,
    /// Whether the inspector panel is visible in the Write workspace.
    #[serde(default = "default_true")]
    pub show_inspector: bool,
    /// Interface text scale (1.0 = default). Affects chrome, not manuscripts.
    #[serde(default = "default_ui_scale")]
    pub ui_scale: f32,
    /// Id of the interface theme (a built-in's name or a themes-folder file name).
    #[serde(default = "default_theme")]
    pub theme: String,
    /// Code of the interface language (`en`, `fr`, or a file in the languages folder).
    #[serde(default = "default_interface_language")]
    pub interface_language: String,
    /// False until the first launch has settled the interface language (by
    /// detecting the system's, or by asking), so that happens only once.
    #[serde(default)]
    pub language_chosen: bool,
    /// Update notices (the one use the program makes of the network).
    #[serde(default)]
    pub updates: UpdatePrefs,
    /// The project that was open when the app last closed, reopened at launch.
    #[serde(default)]
    pub last_project: Option<String>,
    /// Recently opened projects, newest first.
    #[serde(default)]
    pub recent_projects: Vec<String>,
    /// Text zoom of the writing surface.
    #[serde(default = "default_ui_scale")]
    pub editor_zoom: f32,
    /// Corkboard card scale.
    #[serde(default = "default_ui_scale")]
    pub corkboard_zoom: f32,
    /// Write opens in the read-only Paged view rather than Continuous.
    #[serde(default)]
    pub paged_view: bool,
    /// The output format the Compile screen last showed ("PDF", "EPUB", …).
    #[serde(default)]
    pub compile_format: String,
    /// The window's inner size in points, restored at launch.
    #[serde(default)]
    pub window_size: Option<[f32; 2]>,
    /// What the writer chose last time in the import review.
    #[serde(default)]
    pub import: ImportPrefs,
    /// Where the writer left each saved project (its screen, document, zoom
    /// and caret), newest first, so reopening it goes back there.
    #[serde(default)]
    pub project_views: Vec<ProjectView>,
}

/// The speaker named by a character cue: "MARA (V.O.)" is "Mara".
fn cue_name(cue: &str) -> Option<String> {
    let mut name = cue.trim().trim_end_matches('^').trim();
    if let Some(open) = name.find('(') {
        name = name[..open].trim();
    }
    let name = name.trim_matches(|c: char| !c.is_alphanumeric() && c != '\'' && c != '’').trim();
    if name.is_empty() || name.chars().count() > 40 {
        return None;
    }
    let has_lower = name.chars().any(char::is_lowercase);
    if has_lower {
        return Some(name.to_string());
    }
    // ALL CAPITALS: "MARA VENN" becomes "Mara Venn".
    let shown: Vec<String> = name
        .split_whitespace()
        .map(|word| {
            let mut chars = word.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + &chars.as_str().to_lowercase(),
                None => String::new(),
            }
        })
        .collect();
    Some(shown.join(" "))
}

/// Where footnotes and endnotes print.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum NotesAt {
    /// A "Notes" list at the end of each chapter, numbered from 1 in each.
    #[default]
    EndOfChapter,
    /// At the foot of the page the marker is on (PDF; other formats use endnotes).
    FootOfPage,
}

impl NotesAt {
    pub fn all() -> [NotesAt; 2] {
        [NotesAt::EndOfChapter, NotesAt::FootOfPage]
    }
    pub fn key(self) -> &'static str {
        match self {
            NotesAt::EndOfChapter => "end",
            NotesAt::FootOfPage => "foot",
        }
    }
    pub fn from_key(key: &str) -> Option<NotesAt> {
        Self::all().into_iter().find(|n| n.key().eq_ignore_ascii_case(key.trim()))
    }
}

/// How a Contents entry is worded.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum TocEntries {
    /// As the chapter headings print ("Chapter 3", or the title).
    #[default]
    Headings,
    /// The document's own title, whatever the heading says.
    Titles,
    /// A running number and the title ("3. The Tide").
    Numbered,
}

impl TocEntries {
    pub fn all() -> [TocEntries; 3] {
        [TocEntries::Headings, TocEntries::Titles, TocEntries::Numbered]
    }
    pub fn key(self) -> &'static str {
        match self {
            TocEntries::Headings => "headings",
            TocEntries::Titles => "titles",
            TocEntries::Numbered => "numbered",
        }
    }
    pub fn from_key(key: &str) -> Option<TocEntries> {
        Self::all().into_iter().find(|e| e.key().eq_ignore_ascii_case(key.trim()))
    }
}

/// One starter page for a new project's front or back matter.
pub struct StarterPage {
    pub front: bool,
    pub title: String,
    pub text: String,
    /// Printed when compiling (false until the writer has filled it in).
    pub include: bool,
}

/// How one saved project was left: restored when it is opened again.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
pub struct ProjectView {
    /// The project's folder.
    pub path: String,
    /// The screen (a view's name, e.g. "Write").
    #[serde(default)]
    pub view: String,
    /// The document that was open.
    #[serde(default)]
    pub selected: Option<String>,
    #[serde(default)]
    pub editor_zoom: f32,
    /// Write was in the Paged view.
    #[serde(default)]
    pub paged: bool,
    /// The inspector's tab ("Document", "Notes", "History").
    #[serde(default)]
    pub inspector_tab: String,
    /// The caret: document id, paragraph, characters into the paragraph.
    #[serde(default)]
    pub caret: Option<(String, usize, usize)>,
}

impl AppSettings {
    /// How many projects' screens are remembered.
    const PROJECT_VIEWS_KEPT: usize = 30;

    pub fn view_for(&self, path: &str) -> Option<&ProjectView> {
        self.project_views.iter().find(|v| v.path == path)
    }

    /// Note how a project was left (it moves to the front of the list).
    pub fn remember_view(&mut self, view: ProjectView) {
        if self.project_views.first() == Some(&view) {
            return;
        }
        self.project_views.retain(|existing| existing.path != view.path);
        self.project_views.insert(0, view);
        self.project_views.truncate(Self::PROJECT_VIEWS_KEPT);
    }
}

/// Import choices remembered for next time.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct ImportPrefs {
    /// Cut a long file into several documents at its headings.
    #[serde(default = "default_true")]
    pub split: bool,
    /// Offer to put the file's title page details into the project.
    #[serde(default = "default_true")]
    pub apply_details: bool,
    /// Paragraph-style mappings, by import format ("docx", "fdx"): the source
    /// style name to a target token (`heading:1`, `style:body`, `skip`, …).
    /// Applied automatically the next time a file of that format is reviewed.
    #[serde(default)]
    pub style_maps: std::collections::BTreeMap<String, std::collections::BTreeMap<String, String>>,
    /// The folder the file browser last used.
    #[serde(default)]
    pub folder: Option<String>,
}

impl Default for ImportPrefs {
    fn default() -> Self {
        Self { split: true, apply_details: true, style_maps: Default::default(), folder: None }
    }
}

impl Default for AppSettings {
    fn default() -> Self {
        let styles = ElementStyles::default();
        Self {
            styles: styles.clone(),
            style_sheets: StyleSheet::industry_defaults(&styles),
            spellcheck: true,
            show_neighbours: true,
            split_on_heading: true,
            ui_font: default_ui_font(),
            grammar_style: false,
            custom_words: Vec::new(),
            versions: Default::default(),
            language: default_language(),
            show_binder: true,
            show_inspector: true,
            ui_scale: default_ui_scale(),
            theme: default_theme(),
            interface_language: default_interface_language(),
            language_chosen: false,
            updates: UpdatePrefs::default(),
            last_project: None,
            recent_projects: Vec::new(),
            editor_zoom: default_ui_scale(),
            corkboard_zoom: default_ui_scale(),
            paged_view: false,
            compile_format: String::new(),
            window_size: None,
            import: ImportPrefs::default(),
            project_views: Vec::new(),
        }
    }
}

/// How the app checks for new versions of itself.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct UpdatePrefs {
    /// Check once a day at startup. The Help menu check always works.
    #[serde(default = "default_true")]
    pub auto_check: bool,
    /// When the last check ran, in Unix seconds.
    #[serde(default)]
    pub last_checked: Option<i64>,
    /// A version the writer chose not to be told about again.
    #[serde(default)]
    pub skipped_version: Option<String>,
}

impl Default for UpdatePrefs {
    fn default() -> Self {
        Self { auto_check: true, last_checked: None, skipped_version: None }
    }
}

impl AppSettings {
    /// Note that a project was opened or saved: it becomes the one to reopen
    /// at launch and moves to the front of the recent list (at most eight).
    pub fn remember_project(&mut self, path: &str) {
        self.last_project = Some(path.to_string());
        self.recent_projects.retain(|existing| existing != path);
        self.recent_projects.insert(0, path.to_string());
        self.recent_projects.truncate(8);
    }

    /// Add any built-in stylesheet that a config saved by an older build lacks.
    pub fn ensure_style_sheets(&mut self) {
        StyleSheet::ensure_industry_defaults(&mut self.style_sheets, &self.styles);
    }

    /// Build the style sheets a newly created project receives. The existing
    /// program-wide style sheets are copied into the project; project edits
    /// never write back to this template.
    pub fn style_sheets_for_new_project(&self) -> Vec<StyleSheet> {
        if self.style_sheets.is_empty() {
            default_style_sheets()
        } else {
            self.style_sheets.clone()
        }
    }

    pub fn element_styles_for_new_project(&self) -> ElementStyles {
        let mut styles = self.styles.clone();
        styles.update_from_sheets(&self.style_sheets_for_new_project());
        styles
    }

    /// Keep the element styles reflected in the built-in stylesheet entries
    /// while preserving each style's name and next-style rule.
    pub fn sync_sheet_formats_from_element_styles(&mut self) {
        sync_sheet_formats(&self.styles, &mut self.style_sheets);
    }

    pub fn sync_element_styles_from_sheets(&mut self) {
        self.styles.update_from_sheets(&self.style_sheets);
    }
}

/// Copy the element styles' looks into the style sheets' entries (the
/// editors read the sheets, the exports the element styles).
pub fn sync_sheet_formats(styles: &ElementStyles, sheets: &mut [StyleSheet]) {
    for sheet in sheets {
        // The TV and stage sheets are separate formats with their own
        // look; the shared element styles only describe film.
        if StyleSheet::is_independent_script_sheet(&sheet.id) {
            continue;
        }
        for style in &mut sheet.styles {
            if let Some(kind) = style.semantic_kind {
                style.format = styles.style_for_kind(kind).clone();
            } else if sheet.id == "prose" {
                match style.id.as_str() {
                    "body" => style.format = styles.body.clone(),
                    "chapter-heading" => style.format = styles.chapter_heading.clone(),
                    _ => {}
                }
            }
            if style.semantic_kind.is_none() && !matches!(style.id.as_str(), "body" | "chapter-heading" | "image" | "image-caption") {
                if let Some(custom) = styles.custom_named(&style.name) {
                    style.format = custom.style.clone();
                }
            }
        }
    }
}

fn default_true() -> bool {
    true
}

fn default_language() -> String {
    "en_CA".to_string()
}

/// How page numbers are written in a compiled PDF.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum NumberFormat {
    Arabic,
    RomanLower,
    RomanUpper,
}

impl NumberFormat {
    pub fn label(self) -> &'static str {
        match self {
            NumberFormat::Arabic => "1, 2, 3",
            NumberFormat::RomanLower => "i, ii, iii",
            NumberFormat::RomanUpper => "I, II, III",
        }
    }
    pub fn all() -> [NumberFormat; 3] {
        [
            NumberFormat::Arabic,
            NumberFormat::RomanLower,
            NumberFormat::RomanUpper,
        ]
    }
    pub fn format(self, n: u32) -> String {
        match self {
            NumberFormat::Arabic => n.to_string(),
            NumberFormat::RomanLower => roman_numeral(n).to_lowercase(),
            NumberFormat::RomanUpper => roman_numeral(n),
        }
    }
}

/// Small classical Roman numeral helper for page numbers. Values outside the
/// classical 1–3999 range fall back to the Arabic digits so the writer never
/// loses a number.
fn roman_numeral(mut n: u32) -> String {
    if n == 0 || n > 3999 {
        return n.to_string();
    }
    const VALUES: [(u32, &str); 13] = [
        (1000, "M"),
        (900, "CM"),
        (500, "D"),
        (400, "CD"),
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ];
    let mut out = String::new();
    for (value, glyph) in VALUES {
        while n >= value {
            out.push_str(glyph);
            n -= value;
        }
    }
    out
}

/// Where a page number sits on the page.
/// The six places text can sit on a page: left, centre and right in the
/// header and in the footer. Each holds plain text with `{fields}` (see
/// `HEADER_FIELDS`), written as it is typed.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug, Default)]
pub struct PageSlots {
    pub header: [String; 3],
    pub footer: [String; 3],
}

impl PageSlots {
    pub fn is_empty(&self) -> bool {
        self.header.iter().chain(self.footer.iter()).all(|s| s.trim().is_empty())
    }
}

/// What a header or footer slot may contain, as `(field, what it prints)`.
pub const HEADER_FIELDS: [(&str, &str); 6] = [
    ("{page}", "page number"),
    ("{pages}", "total pages"),
    ("{title}", "book title"),
    ("{author}", "author"),
    ("{chapter}", "chapter title"),
    ("{chapter_number}", "chapter number"),
];

/// Headers and footers for one stretch of pages: right-hand (odd) pages, left-hand
/// (even) pages when they differ, and the first page of the stretch when it
/// differs.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug, Default)]
pub struct PageFurniture {
    pub odd: PageSlots,
    pub even: PageSlots,
    pub first: PageSlots,
}

/// How the front or back matter gets its headers and footers.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum RegionMode {
    /// The same headers and footers as the body.
    #[default]
    SameAsBody,
    /// Its own.
    Custom,
    /// None at all.
    None,
}

impl RegionMode {
    pub fn label(self) -> &'static str {
        match self {
            RegionMode::SameAsBody => "Same as the body",
            RegionMode::Custom => "Custom",
            RegionMode::None => "None",
        }
    }
    pub fn all() -> [RegionMode; 3] {
        [RegionMode::SameAsBody, RegionMode::Custom, RegionMode::None]
    }
}

/// Front matter and back matter are their own regions of the book.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct RegionFurniture {
    pub mode: RegionMode,
    pub furniture: PageFurniture,
    pub number_format: NumberFormat,
    /// Start counting again at 1 where this region begins.
    pub restart_numbering: bool,
}

impl Default for RegionFurniture {
    fn default() -> Self {
        Self {
            mode: RegionMode::SameAsBody,
            furniture: PageFurniture::default(),
            number_format: NumberFormat::Arabic,
            restart_numbering: false,
        }
    }
}

/// Headers, footers and page numbers for the paged formats. Prose books use
/// the templates; a script prints its own page number at the top right and
/// reads only `page_numbers`, `number_format` and `start_number`.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct HeaderFooter {
    /// Master switch for page numbers: off, `{page}` prints nothing.
    pub page_numbers: bool,
    pub number_format: NumberFormat,
    /// The number of the first physical page (the title page counts).
    pub start_number: u32,
    /// Start the body at page 1 after any front matter.
    pub restart_body_numbering: bool,
    /// Left-hand pages use `even`, right-hand pages `odd`.
    pub different_odd_even: bool,
    /// The first page of each region uses `first`.
    pub different_first_page: bool,
    /// Leave the header off the page where a chapter opens.
    pub no_header_on_chapter_openers: bool,
    /// Baseline of the header from the top edge, points.
    pub header_spacing: f32,
    /// Baseline of the footer from the bottom edge, points.
    pub footer_spacing: f32,
    pub size: f32,
    /// The body of the book.
    pub body: PageFurniture,
    pub front: RegionFurniture,
    pub back: RegionFurniture,
}

impl Default for HeaderFooter {
    fn default() -> Self {
        let mut body = PageFurniture::default();
        body.odd.footer[1] = "{page}".into();
        Self {
            page_numbers: true,
            number_format: NumberFormat::Arabic,
            start_number: 1,
            restart_body_numbering: false,
            different_odd_even: false,
            different_first_page: false,
            no_header_on_chapter_openers: true,
            header_spacing: 36.0,
            footer_spacing: 30.0,
            size: 9.0,
            body,
            front: RegionFurniture::default(),
            back: RegionFurniture::default(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct ExportSettings {
    pub kind: ExportKind,
    pub paper: PaperSize,
    pub font: String,
    pub font_size: f32,
    pub line_spacing: f32,
    #[serde(default)]
    pub header_footer: HeaderFooter,
    #[serde(default)]
    pub cover_image: String,
    pub include_title_page: bool,
    pub include_toc: bool,
    /// Put the Contents after this front-matter document (its id); `None`, or a
    /// document that is not compiled, means straight after the title page.
    #[serde(default)]
    pub toc_after: Option<String>,
    /// The heading above the table of contents; blank means "Contents".
    #[serde(default)]
    pub toc_title: String,
    /// Print each entry's page number (PDF; the other formats list titles only).
    #[serde(default = "default_true")]
    pub toc_page_numbers: bool,
    /// Join an entry to its page number with a row of dots (PDF).
    #[serde(default)]
    pub toc_leaders: bool,
    /// How each Contents entry is worded.
    #[serde(default)]
    pub toc_entries: TocEntries,
    /// Where notes print: at the end of each chapter, or (PDF) at the foot of the
    /// page their marker is on. Other formats always use endnotes.
    #[serde(default)]
    pub notes_at: NotesAt,
    pub include_chapter_numbers: bool,
    pub include_scene_numbers: bool,
    pub include_synopsis: bool,
    pub include_notes: bool,
    /// Put the comments in the file (Word only), for an editor to answer.
    #[serde(default)]
    pub include_comments: bool,
    /// Write links in the text as links, in the formats that can carry them
    /// (see `ExportKind::writes_hyperlinks`).
    #[serde(default = "default_true")]
    pub include_hyperlinks: bool,
    pub output_path: String,
    /// Per-format output filename, joined to `output_path` on compile. Blank
    /// falls back to the export engine's standard name.
    #[serde(default)]
    pub output_filename: String,
    /// Per-element styles for this output format. A format that has never been
    /// configured is seeded from the project's base styles, then diverges.
    #[serde(default)]
    pub styles: ElementStyles,
    /// Which kind of manuscript to compile; `None` follows the first included
    /// document.
    #[serde(default)]
    pub compile_type: Option<crate::CompileType>,
    #[serde(default)]
    #[serde(deserialize_with = "crate::compile::saved_scope")]
    pub scope: crate::CompileScope,
    /// Script types only: write one file per script instead of one combined file.
    #[serde(default)]
    pub each_separately: bool,
    /// Page margins in points for this output format. `None` is automatic:
    /// prose uses the book default and scripts use their style sheet's margins
    /// (scaled to the paper). Every writer resolves this through
    /// `portmanteau_export::layout::page_margins`, so no writer owns a margin
    /// constant of its own.
    #[serde(default)]
    pub margins: Option<crate::rich_text::PageMargins>,
    /// Book margins: `margins.left` is the inside (binding) edge and
    /// `margins.right` the outside edge, swapped on left-hand pages. Prose in
    /// the paged formats (PDF, DOCX) only.
    #[serde(default)]
    pub mirror_margins: bool,
    /// Each body chapter opens on a right-hand (odd-numbered) page, leaving a
    /// blank left-hand page when needed. Prose PDF only.
    #[serde(default)]
    pub chapters_start_right: bool,
    /// Put a cover in the formats that can carry one (EPUB).
    #[serde(default = "default_true")]
    pub include_cover: bool,
    /// Where the project lives on disk, set for the duration of an export so a
    /// project-relative cover path can be found. Never saved.
    #[serde(skip)]
    pub asset_root: Option<std::path::PathBuf>,
    /// Width and height in millimetres when `paper` is `Custom`.
    #[serde(default = "default_custom_paper_mm")]
    pub custom_paper_mm: (f32, f32),
}

fn default_custom_paper_mm() -> (f32, f32) {
    PaperSize::Trade6x9.mm()
}

impl ExportSettings {
    /// The heading printed above the table of contents.
    pub fn toc_heading(&self) -> &str {
        let title = self.toc_title.trim();
        if title.is_empty() { "Contents" } else { title }
    }

    /// The page size in millimetres, taking the custom size into account.
    pub fn paper_mm(&self) -> (f32, f32) {
        if self.paper == PaperSize::Custom {
            (self.custom_paper_mm.0.clamp(50.0, 600.0), self.custom_paper_mm.1.clamp(50.0, 600.0))
        } else {
            self.paper.mm()
        }
    }
}

impl Default for ExportSettings {
    fn default() -> Self {
        Self {
            kind: ExportKind::Pdf,
            // Portmanteau is written for a North American desk: US Letter is
            // the default page for every new output format. A5, A4 and the
            // trade paperback trim remain available per format.
            paper: PaperSize::Letter,
            font: "Liberation Serif".into(),
            font_size: 11.0,
            line_spacing: 1.4,
            header_footer: HeaderFooter::default(),
            cover_image: String::new(),
            include_title_page: true,
            include_toc: true,
            toc_after: None,
            toc_title: String::new(),
            toc_page_numbers: true,
            toc_leaders: false,
            toc_entries: TocEntries::default(),
            notes_at: NotesAt::default(),
            include_chapter_numbers: true,
            include_scene_numbers: true,
            include_synopsis: false,
            include_notes: false,
            include_comments: false,
            include_hyperlinks: true,
            output_path: String::new(),
            output_filename: String::new(),
            styles: ElementStyles::default(),
            compile_type: None,
            scope: crate::CompileScope::Everything,
            each_separately: false,
            margins: None,
            mirror_margins: false,
            chapters_start_right: false,
            include_cover: true,
            asset_root: None,
            custom_paper_mm: default_custom_paper_mm(),
        }
    }
}

// ---------------------------------------------------------------------------
// Project
// ---------------------------------------------------------------------------

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Project {
    pub schema: u32,
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub author: String,
    pub genre: String,
    pub logline: String,
    /// Who to write to about this work: name, address, email, phone, one per
    /// line. Printed bottom-left on a script's title page.
    #[serde(default)]
    pub contact: String,
    /// The draft's name on a script cover ("Draft", "Shooting script").
    #[serde(default)]
    pub draft_label: String,
    /// The draft's date as the writer wants it printed. Blank means today's
    /// date at the moment of export.
    #[serde(default)]
    pub draft_date: String,
    pub kind: ProjectKind,
    pub created: String,
    pub updated: String,
    pub documents: Vec<Document>,
    #[serde(default)]
    pub items: Vec<DatabaseItem>,
    /// The labels a document can carry in this project (Opening, Reveal…), one
    /// colour-free word each. The writer edits the list on the Project page.
    #[serde(default = "default_labels")]
    pub labels: Vec<String>,
    /// Words the writer told the spell checker to leave alone in this project.
    /// They travel with the project (and its zip), not with the writer's settings.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ignored_words: Vec<String>,
    pub checkpoints: Vec<Checkpoint>,
    /// The texts checkpoints refer to, each version once (`history.rs`).
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub history: std::collections::BTreeMap<String, String>,
    /// The days (`YYYY-MM-DD`, oldest first) on which any text was edited.
    #[serde(default)]
    pub writing_days: Vec<String>,
    /// Work since the last automatic checkpoint.
    #[serde(default)]
    pub counter: crate::history::VersionCounter,
    /// Typing and reading time and words added, in hourly buckets (`activity.rs`).
    #[serde(default)]
    pub activity: Vec<crate::activity::ActivityRecord>,
    #[serde(default)]
    pub goals: WritingGoals,
    /// The book's cover picture: a path inside the project (`assets/images/…`)
    /// or an absolute path. Formats that carry a cover use it unless their own
    /// settings name another picture.
    #[serde(default)]
    pub cover_image: String,
    /// Where the project lives on disk, set by whoever opens or saves it (never
    /// stored): pictures in the text are read from `<folder>/assets`.
    #[serde(skip)]
    pub asset_root: Option<std::path::PathBuf>,
    pub export: ExportSettings,
    #[serde(default)]
    pub styles: ElementStyles,
    /// Project-owned prose and screenplay paragraph style sheets.
    #[serde(default = "default_style_sheets")]
    pub style_sheets: Vec<StyleSheet>,
    #[serde(default)]
    pub formats: Vec<ExportSettings>,
    /// Review copies sent to readers.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reviews: Vec<ReviewRecord>,
    /// Present in a review copy.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review: Option<ReviewInfo>,
}

impl Project {
    pub fn new(title: impl Into<String>, kind: ProjectKind) -> Self {
        let stamp = now_stamp();
        let styles = ElementStyles::default();
        let export = if kind.default_medium().is_script() {
            screenplay_export_defaults(ExportSettings::default())
        } else {
            ExportSettings::default()
        };
        let mut project = Self {
            schema: 1,
            id: new_id("proj"),
            title: title.into(),
            subtitle: String::new(),
            author: "Your name".into(),
            genre: String::new(),
            logline: String::new(),
            contact: String::new(),
            draft_label: "Draft".into(),
            draft_date: String::new(),
            kind,
            created: stamp.clone(),
            updated: stamp,
            documents: Vec::new(),
            items: Vec::new(),
            labels: default_labels(),
            ignored_words: Vec::new(),
            checkpoints: Vec::new(),
            history: Default::default(),
            writing_days: Vec::new(),
            counter: Default::default(),
            activity: Vec::new(),
            goals: WritingGoals { daily_words: 1200, ..WritingGoals::default() },
            cover_image: String::new(),
            asset_root: None,
            export,
            style_sheets: StyleSheet::industry_defaults(&styles),
            styles,
            formats: Vec::new(),
            reviews: Vec::new(),
            review: None,
        };
        project.ensure_folders();
        project
    }

    /// Make sure the four top-level folders exist: Contents, Research, Front
    /// Matter and Back Matter. They are special: the compile engines place
    /// the book by them, so they cannot be renamed, moved or deleted.
    pub fn ensure_folders(&mut self) {
        for (title, medium) in [
            ("Contents", Medium::Prose),
            ("Research", Medium::Note),
            ("Front Matter", Medium::Prose),
            ("Back Matter", Medium::Prose),
        ] {
            let present = self
                .documents
                .iter()
                .any(|d| d.parent.is_none() && d.kind.is_folder() && d.title == title);
            if !present {
                self.add_document(None, title, DocKind::Folder, medium);
            }
        }
    }

    /// Is this one of the four special top-level folders?
    pub fn is_special_folder(&self, id: &str) -> bool {
        self.document(id).is_some_and(Document::is_special_folder)
    }

    /// The special folder a document sits in (or is), by title.
    pub fn special_root_title<'a>(&'a self, doc: &'a Document) -> Option<&'a str> {
        let mut current = doc;
        let mut guard = 0;
        while let Some(parent) = current.parent.as_deref().and_then(|id| self.document(id)) {
            current = parent;
            guard += 1;
            if guard > self.documents.len() {
                return None;
            }
        }
        current
            .is_special_folder()
            .then_some(current.title.as_str())
    }

    /// A document's kind follows where it sits: whatever is in the Front
    /// Matter folder is front matter, whatever is in Back Matter is back
    /// matter, and a document moved out of them becomes an ordinary chapter or
    /// scene again. The compile engines read the kind, so a page the writer
    /// drops into a matter folder is placed at the front or back of the book.
    /// Add starter pages to the Front Matter and Back Matter folders of a new
    /// project, each a few lines with `[blanks]` to fill in.
    pub fn add_starter_matter(&mut self, pages: &[StarterPage]) {
        for page in pages {
            let (folder, kind) = if page.front { ("Front Matter", DocKind::FrontMatter) } else { ("Back Matter", DocKind::BackMatter) };
            let parent = self.folder_id(folder);
            let id = self.add_document(parent, page.title.clone(), kind, Medium::Prose);
            if let Some(doc) = self.document_mut(&id) {
                doc.set_plain_text(&page.text);
                doc.include_in_export = page.include;
            }
        }
    }

    pub fn normalize_matter(&mut self) {
        let wanted: Vec<(usize, DocKind)> = self
            .documents
            .iter()
            .enumerate()
            .filter(|(_, doc)| !doc.kind.is_folder())
            .filter_map(|(index, doc)| {
                let kind = match self.special_root_title(doc) {
                    Some("Front Matter") => DocKind::FrontMatter,
                    Some("Back Matter") => DocKind::BackMatter,
                    _ if matches!(doc.kind, DocKind::FrontMatter | DocKind::BackMatter) => {
                        if doc.medium.is_script() { DocKind::Scene } else { DocKind::Chapter }
                    }
                    _ => return None,
                };
                (kind != doc.kind).then_some((index, kind))
            })
            .collect();
        for (index, kind) in wanted {
            let doc = &mut self.documents[index];
            let was_matter = matches!(doc.kind, DocKind::FrontMatter | DocKind::BackMatter);
            let is_matter = matches!(kind, DocKind::FrontMatter | DocKind::BackMatter);
            doc.kind = kind;
            // Matter pages start without a printed title; a page that leaves
            // the matter folders gets one back.
            if was_matter != is_matter {
                doc.show_title = !is_matter;
            }
        }
    }

    pub fn sync_element_styles_from_sheets(&mut self) {
        self.styles.update_from_sheets(&self.style_sheets);
    }

    /// After the project's element styles were edited: show the change in the
    /// style sheets the editors read.
    pub fn sync_sheet_formats_from_element_styles(&mut self) {
        sync_sheet_formats(&self.styles, &mut self.style_sheets);
    }

    /// Add any built-in stylesheet the project lacks (TV, stage).
    pub fn ensure_style_sheets(&mut self) {
        StyleSheet::ensure_industry_defaults(&mut self.style_sheets, &self.styles);
    }

    /// Point every paragraph whose style no longer exists in its document's
    /// sheet (a style the writer removed) at the sheet's default style.
    pub fn repair_paragraph_styles(&mut self) {
        let sheets = self.style_sheets.clone();
        for doc in &mut self.documents {
            let Some(sheet) = sheets.iter().find(|sheet| sheet.id == doc.style_sheet_id) else { continue };
            for paragraph in &mut doc.content.paragraphs {
                if sheet.style(&paragraph.style_id).is_none() {
                    paragraph.style_id = sheet.default_style.clone();
                }
            }
        }
    }

    /// The effective format for one paragraph style. `configured` holds an
    /// output format's saved element styles: a value that deliberately differs
    /// from the project base wins, while an untouched value defers to the
    /// project stylesheet so appearance edits reach previews and exporters
    /// without waiting for a compile save.
    pub fn paragraph_format_for(
        &self,
        style: &ParagraphStyle,
        configured: &ElementStyles,
    ) -> ElementStyle {
        let (base, saved) = match style.id.as_str() {
            "body" => (&self.styles.body, &configured.body),
            "chapter-heading" => (&self.styles.chapter_heading, &configured.chapter_heading),
            _ => {
                if let Some(kind) = style.semantic_kind {
                    (
                        self.styles.style_for_kind(kind),
                        configured.style_for_kind(kind),
                    )
                } else if let Some(custom) = self.styles.custom_named(&style.name) {
                    match configured.custom_named(&style.name) {
                        Some(saved) => (&custom.style, &saved.style),
                        None => (&custom.style, &custom.style),
                    }
                } else {
                    (&style.format, &style.format)
                }
            }
        };
        if saved == base {
            style.format.clone()
        } else {
            saved.clone()
        }
    }

    /// The stylesheet that owns a document's paragraphs. A project normally
    /// holds at least the industry defaults, but an older or hand-built project
    /// may describe a document without one. Falling back to the medium's
    /// standard sheet keeps the editor and every export writer agreed.
    pub fn style_sheet_for(&self, doc: &Document) -> StyleSheet {
        self.style_sheets
            .iter()
            .find(|sheet| sheet.id == doc.style_sheet_id)
            .cloned()
            .unwrap_or_else(|| {
                StyleSheet::for_medium(doc.medium, &self.styles)
            })
    }

    /// Per-output-format settings. A format that has never been configured is
    /// seeded from the project's element styles rather than sharing one global blob.
    pub fn settings_for(&self, kind: ExportKind) -> ExportSettings {
        let mut settings = self.settings_without_root(kind);
        settings.asset_root = self.asset_root.clone();
        settings
    }

    fn settings_without_root(&self, kind: ExportKind) -> ExportSettings {
        if let Some(settings) = self.formats.iter().find(|s| s.kind == kind) {
            return settings.clone();
        }
        let mut settings = ExportSettings {
            kind,
            styles: self.styles.clone(),
            ..ExportSettings::default()
        };
        if self.kind.default_medium().is_script() {
            settings = screenplay_export_defaults(settings);
        }
        let base = if self.kind.default_medium().is_script() {
            &self.styles.action
        } else {
            &self.styles.body
        };
        settings.font = base.font.clone();
        settings.font_size = base.size;
        settings.line_spacing = base.leading;
        settings
    }

    /// Replace the settings for a format, or append them when it is new.
    pub fn set_settings(&mut self, settings: ExportSettings) {
        if let Some(slot) = self.formats.iter_mut().find(|s| s.kind == settings.kind) {
            *slot = settings;
        } else {
            self.formats.push(settings);
        }
    }

    pub fn touch(&mut self) {
        self.updated = now_stamp();
    }

    pub fn document(&self, id: &str) -> Option<&Document> {
        self.documents.iter().find(|d| d.id == id)
    }

    /// Where a database item shows up in the writing: every document (research
    /// notes included) that names it or links to it, in binder order, with the
    /// first such place in the document's own text. A character is also found by
    /// its first name (a screenplay cue says MARA for Mara Venn). Matching is
    /// whole-word and ignores case.
    pub fn appearances_of(&self, item: &DatabaseItem) -> Vec<Appearance> {
        let names = item_names(item);
        let link = format!("item:{}", item.id);
        let mut found = Vec::new();
        for doc in self.ordered_documents().into_iter().filter(|d| !d.kind.is_folder()) {
            let mut best: Option<(usize, usize, usize, String, bool)> = None; // (doc-wide start, paragraph, offset, excerpt, by link)
            let mut consider = |start: usize, paragraph: usize, offset: usize, excerpt: String, by_link: bool| {
                if best.as_ref().is_none_or(|b| start < b.0) {
                    best = Some((start, paragraph, offset, excerpt, by_link));
                }
            };
            let mut base = 0usize;
            for (index, paragraph) in doc.content.paragraphs.iter().enumerate() {
                let text = paragraph.editor_text();
                let chars: Vec<char> = text.chars().collect();
                if let Some(at) = find_name(&chars, &names) {
                    consider(base + at, index, at, excerpt_around(&chars, at), false);
                }
                base += chars.len() + 1;
            }
            for (range, target) in doc.content.links() {
                if target == link {
                    let position = doc.content.position_at(range.start);
                    let text: Vec<char> = doc.content.paragraphs[position.paragraph].editor_text().chars().collect();
                    consider(range.start, position.paragraph, position.offset, excerpt_around(&text, position.offset), true);
                }
            }
            match best {
                Some((_, paragraph, offset, excerpt, by_link)) => found.push(Appearance {
                    doc_id: doc.id.clone(),
                    title: doc.title.clone(),
                    place: Some((paragraph, offset)),
                    excerpt,
                    by_link,
                    in_research: self.in_research(doc),
                }),
                None => {
                    // Not in the text itself: named in its synopsis or notes.
                    let aside = format!("{}\n{}", doc.synopsis.plain_text(), doc.notes.plain_text());
                    let chars: Vec<char> = aside.chars().collect();
                    if let Some(at) = find_name(&chars, &names) {
                        found.push(Appearance {
                            doc_id: doc.id.clone(),
                            title: doc.title.clone(),
                            place: None,
                            excerpt: excerpt_around(&chars, at),
                            by_link: false,
                            in_research: self.in_research(doc),
                        });
                    }
                }
            }
        }
        found
    }

    /// The other database items whose notes link to this one.
    pub fn items_linking_to(&self, item: &DatabaseItem) -> Vec<&DatabaseItem> {
        let link = format!("item:{}", item.id);
        self.items
            .iter()
            .filter(|other| other.id != item.id && other.notes.links().iter().any(|(_, target)| *target == link))
            .collect()
    }

    /// Every research note, in binder order: a document inside the Research
    /// folder that is not itself a folder.
    pub fn research_docs(&self) -> Vec<&Document> {
        self.ordered_documents()
            .into_iter()
            .filter(|doc| !doc.kind.is_folder() && self.in_research(doc))
            .collect()
    }

    pub fn document_mut(&mut self, id: &str) -> Option<&mut Document> {
        self.documents.iter_mut().find(|d| d.id == id)
    }

    pub fn folder_id(&self, title: &str) -> Option<String> {
        self.documents
            .iter()
            .find(|d| d.title == title && d.kind.is_folder())
            .map(|d| d.id.clone())
    }

    pub fn children(&self, parent: Option<&str>) -> Vec<&Document> {
        let mut list: Vec<&Document> = self
            .documents
            .iter()
            .filter(|d| d.parent.as_deref() == parent)
            .collect();
        list.sort_by_key(|d| d.order);
        list
    }

    /// Where a new binder document goes: the folder the selected document is
    /// in (or the selected folder itself), else the top of the Contents folder tree.
    /// Research has its own page, so it is never the answer.
    pub fn new_document_home(&self, selected: Option<&str>) -> Option<String> {
        let near = selected.and_then(|id| self.document(id)).and_then(|d| {
            let folder = if d.kind.is_folder() { Some(d.id.clone()) } else { d.parent.clone() };
            let folder_doc = folder.as_deref().and_then(|id| self.document(id))?;
            let in_research = self.in_research(folder_doc) || (folder_doc.parent.is_none() && folder_doc.title == "Research");
            (!in_research).then(|| folder_doc.id.clone())
        });
        near.or_else(|| self.folder_id("Contents"))
    }

    pub fn next_order(&self, parent: Option<&str>) -> i32 {
        self.documents
            .iter()
            .filter(|d| d.parent.as_deref() == parent)
            .map(|d| d.order)
            .max()
            .unwrap_or(-1)
            + 1
    }

    pub fn add_document(
        &mut self,
        parent: Option<String>,
        title: impl Into<String>,
        kind: DocKind,
        medium: Medium,
    ) -> String {
        let order = self.next_order(parent.as_deref());
        let doc = Document::new(parent, order, title, kind, medium);
        let id = doc.id.clone();
        self.documents.push(doc);
        self.normalize_matter();
        self.touch();
        id
    }

    pub fn insert(&mut self, doc: Document) -> String {
        let id = doc.id.clone();
        self.documents.push(doc);
        self.normalize_matter();
        self.touch();
        id
    }

    /// The characters named by the cues of the script documents in `scope`
    /// (every script document when `None`), with how many times each speaks, most
    /// often first. A cue's extension ("(V.O.)", "(CONT'D)") and a dual-dialogue
    /// mark ("^") are dropped; an all-capitals name is shown in capitals-first
    /// form ("MARA VENN" becomes "Mara Venn"). Names that differ only in case are one.
    pub fn character_cues(&self, scope: Option<&[String]>) -> Vec<(String, usize)> {
        let mut counts: Vec<(String, String, usize)> = Vec::new(); // (key, shown, count)
        for doc in &self.documents {
            if doc.kind.is_folder() || !doc.medium.is_script() {
                continue;
            }
            if scope.is_some_and(|ids| !ids.contains(&doc.id)) {
                continue;
            }
            let sheet = self.style_sheet_for(doc);
            for block in doc.content.to_script_blocks(&sheet) {
                if block.kind != crate::ElementKind::Character {
                    continue;
                }
                let Some(shown) = cue_name(&block.text) else { continue };
                let key = shown.to_lowercase();
                match counts.iter_mut().find(|(k, ..)| *k == key) {
                    Some((_, _, n)) => *n += 1,
                    None => counts.push((key, shown, 1)),
                }
            }
        }
        counts.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| a.1.cmp(&b.1)));
        counts.into_iter().map(|(_, shown, n)| (shown, n)).collect()
    }

    /// Add a Character to the story database for each cue name that has none yet
    /// (compared without regard to case). Returns the names added.
    pub fn add_cue_characters(&mut self, scope: Option<&[String]>) -> Vec<String> {
        let mut added = Vec::new();
        for (name, speeches) in self.character_cues(scope) {
            let known = self.items.iter().any(|item| item.kind == ItemKind::Character && item.title.trim().eq_ignore_ascii_case(&name));
            if known {
                continue;
            }
            let mut item = DatabaseItem::new(ItemKind::Character, name.clone());
            item.notes.set_plain_text(
                format!("Added from the script's cues: speaks {speeches} time{}.", if speeches == 1 { "" } else { "s" }),
                "body",
            );
            self.items.push(item);
            added.push(name);
        }
        if !added.is_empty() {
            self.touch();
        }
        added
    }

    /// Put back documents that `delete_document` removed (a document and what
    /// was inside it, as the delete command returned them). Ones whose id is
    /// already here are skipped; one whose folder is gone goes to the top of the
    /// Draft. A research note comes back without its attached files (deleting
    /// the note removed them). Returns the ids put back, the first being the
    /// document that was deleted.
    pub fn restore_documents(&mut self, docs: Vec<Document>) -> Vec<String> {
        let mut restored = Vec::new();
        let draft = self.folder_id("Contents");
        let known: std::collections::HashSet<String> =
            self.documents.iter().map(|d| d.id.clone()).collect();
        // A repeated id in the list is taken once.
        let mut seen = std::collections::HashSet::new();
        let docs: Vec<Document> = docs.into_iter().filter(|d| !known.contains(&d.id) && seen.insert(d.id.clone())).collect();
        let parent_of: std::collections::HashMap<&str, Option<&str>> =
            docs.iter().map(|d| (d.id.as_str(), d.parent.as_deref())).collect();
        // A parent is kept only when following the chain of parents through the
        // documents being restored ends at a document already in the project, or
        // at the top, without going round in a circle. A document that fails
        // that test goes to the top of the Contents folder, so the list can never make a loop.
        let anchored = |start: &str| -> bool {
            let mut current = start;
            for _ in 0..=parent_of.len() {
                match parent_of.get(current) {
                    Some(Some(parent)) => {
                        if known.contains(*parent) {
                            return true;
                        }
                        current = parent;
                    }
                    Some(None) => return true,
                    None => return known.contains(current),
                }
            }
            false
        };
        let verdicts: Vec<bool> = docs
            .iter()
            .map(|d| match d.parent.as_deref() {
                None => true,
                Some(parent) => anchored(parent) && parent != d.id,
            })
            .collect();
        for (mut doc, parent_ok) in docs.into_iter().zip(verdicts) {
            if !parent_ok {
                doc.parent = draft.clone();
                doc.order = self.children(doc.parent.as_deref()).len() as i32;
            }
            if let Some(research) = doc.research.as_mut() {
                research.attachments.clear();
            }
            restored.push(doc.id.clone());
            self.documents.push(doc);
        }
        self.normalize_matter();
        if !restored.is_empty() {
            self.touch();
        }
        restored
    }

    pub fn delete_document(&mut self, id: &str) {
        if self.is_special_folder(id) {
            return;
        }
        let mut doomed = vec![id.to_string()];
        let mut i = 0;
        while i < doomed.len() {
            let current = doomed[i].clone();
            for child in self.documents.iter().filter(|d| d.parent.as_deref() == Some(&current)) {
                doomed.push(child.id.clone());
            }
            i += 1;
        }
        self.documents.retain(|d| !doomed.contains(&d.id));
        self.touch();
    }

    /// Move a document one place up or down among its siblings.
    /// Returns false at the edge of the list.
    pub fn move_document(&mut self, id: &str, direction: i32) -> bool {
        let Some(doc) = self.document(id).filter(|d| !d.is_special_folder()) else {
            return false;
        };
        let parent = doc.parent.clone();
        let siblings: Vec<String> = self
            .children(parent.as_deref())
            .iter()
            .map(|d| d.id.clone())
            .collect();
        let Some(pos) = siblings.iter().position(|s| s == id) else {
            return false;
        };
        let new_pos = pos as i32 + direction;
        if new_pos < 0 || new_pos as usize >= siblings.len() {
            return false;
        }
        let other = siblings[new_pos as usize].clone();
        let this_order = self.document(id).map(|d| d.order).unwrap_or(pos as i32);
        let other_order = self
            .document(&other)
            .map(|d| d.order)
            .unwrap_or(new_pos);
        if let Some(d) = self.document_mut(id) {
            d.order = other_order;
            d.touch();
        }
        if let Some(d) = self.document_mut(&other) {
            d.order = this_order;
            d.touch();
        }
        self.touch();
        true
    }

    /// Move a document into another folder, or to the project root.
    /// A folder cannot be moved inside itself.
    pub fn reparent_document(&mut self, id: &str, parent: Option<String>) -> bool {
        if parent.as_deref() == Some(id) || self.is_special_folder(id) {
            return false;
        }
        if let Some(target) = parent.as_deref() {
            if self.descendant_ids(id).iter().any(|d| d == target) {
                return false;
            }
            if self.document(target).is_none() {
                return false;
            }
        }
        let order = self.next_order(parent.as_deref());
        let Some(doc) = self.document_mut(id) else {
            return false;
        };
        doc.parent = parent;
        doc.order = order;
        doc.touch();
        self.normalize_matter();
        self.touch();
        true
    }

    /// Put `id` into folder `parent` (None = the top level) at position
    /// `index` among that folder's other children (0 = first; an index past
    /// the end means last). Moving within the same folder is a plain reorder.
    /// Refuses a missing document or folder, a folder dropped into itself or
    /// into its own subtree.
    pub fn place_document(&mut self, id: &str, parent: Option<String>, index: usize) -> bool {
        if self.document(id).is_none() || self.is_special_folder(id) {
            return false;
        }
        if let Some(target) = parent.as_deref() {
            if target == id
                || self.document(target).is_none()
                || self.descendant_ids(id).iter().any(|d| d == target)
            {
                return false;
            }
        }
        let mut siblings: Vec<String> = self
            .children(parent.as_deref())
            .iter()
            .map(|d| d.id.clone())
            .filter(|s| s != id)
            .collect();
        siblings.insert(index.min(siblings.len()), id.to_string());
        if let Some(doc) = self.document_mut(id) {
            doc.parent = parent;
            doc.touch();
        }
        for (order, sibling) in siblings.iter().enumerate() {
            if let Some(doc) = self.document_mut(sibling) {
                doc.order = order as i32;
            }
        }
        self.normalize_matter();
        self.touch();
        true
    }

    /// Place `id` immediately AFTER `target` among the target's siblings,
    /// adopting the target's parent. Used by the corkboard's drag-and-drop.
    ///
    /// Refuses when the two ids are the same, either document is missing, or
    /// `id` is an ancestor of `target` (a folder cannot be dropped inside its
    /// own subtree).
    pub fn move_after(&mut self, id: &str, target: &str) -> bool {
        if id == target || self.is_special_folder(id) {
            return false;
        }
        let Some(new_parent) = self.document(target).map(|d| d.parent.clone()) else {
            return false;
        };
        if self.document(id).is_none() {
            return false;
        }
        if self.descendant_ids(id).iter().any(|d| d == target) {
            return false;
        }

        // Build the destination sibling list without the moved document, so a
        // same-parent move is a single reorder rather than a duplicate.
        let mut siblings: Vec<String> = self
            .children(new_parent.as_deref())
            .iter()
            .map(|d| d.id.clone())
            .filter(|s| s != id)
            .collect();
        let Some(pos) = siblings.iter().position(|s| s == target) else {
            return false;
        };
        siblings.insert(pos + 1, id.to_string());

        if let Some(doc) = self.document_mut(id) {
            doc.parent = new_parent;
        }
        for (index, sibling) in siblings.iter().enumerate() {
            if let Some(doc) = self.document_mut(sibling) {
                doc.order = index as i32;
            }
        }
        if let Some(doc) = self.document_mut(id) {
            doc.touch();
        }
        self.normalize_matter();
        self.touch();
        true
    }

    pub fn descendant_ids(&self, id: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut stack = vec![id.to_string()];
        while let Some(current) = stack.pop() {
            for child in self.documents.iter().filter(|d| d.parent.as_deref() == Some(&current)) {
                out.push(child.id.clone());
                stack.push(child.id.clone());
            }
        }
        out
    }

    pub fn ordered_documents(&self) -> Vec<&Document> {
        fn walk<'a>(p: &'a Project, parent: Option<&str>, out: &mut Vec<&'a Document>) {
            for doc in p.children(parent) {
                out.push(doc);
                walk(p, Some(&doc.id), out);
            }
        }
        let mut out = Vec::new();
        walk(self, None, &mut out);
        out
    }

    /// The text document before (`forward` false) or after the given one in
    /// reading order: the binder's order, skipping folders, research notes and
    /// documents left out of the compile. Crosses folder boundaries.
    pub fn neighbour_document(&self, id: &str, forward: bool) -> Option<&Document> {
        let readable: Vec<&Document> = self
            .ordered_documents()
            .into_iter()
            .filter(|d| d.id == id || (d.include_in_export && !d.kind.is_folder() && !self.in_research(d)))
            .collect();
        let at = readable.iter().position(|d| d.id == id)?;
        if forward {
            readable.get(at + 1).copied()
        } else {
            at.checked_sub(1).and_then(|i| readable.get(i).copied())
        }
    }

    pub fn manuscript_documents(&self) -> Vec<&Document> {
        self.ordered_documents()
            .into_iter()
            .filter(|d| d.include_in_export && !d.kind.is_folder())
            .filter(|d| !self.in_research(d))
            .collect()
    }

    pub fn words(&self) -> u32 {
        self.manuscript_documents().iter().map(|d| d.words()).sum()
    }

    /// Words added today.
    pub fn today_words(&self) -> u32 {
        let day = today();
        crate::activity::total(&self.activity, |r| r.hour.starts_with(&day)).added
    }

    /// Note work done: typing and reading time, words added, edited, deleted.
    /// `hour` is the local `YYYY-MM-DDTHH` it happened in.
    pub fn record_activity(&mut self, hour: &str, doc: &str, delta: crate::activity::ActivityTotals) {
        let words = delta.added.saturating_add(delta.edited).saturating_add(delta.deleted);
        let counted = self.documents.iter_mut().find(|d| d.id == doc).map(|d| &mut d.counter);
        for counter in [Some(&mut self.counter), counted].into_iter().flatten() {
            counter.words = counter.words.saturating_add(words);
            counter.secs = counter.secs.saturating_add(delta.typing_secs);
        }
        crate::activity::record(&mut self.activity, hour, doc, delta);
    }

    pub fn locations(&self) -> Vec<String> {
        let mut seen: Vec<String> = Vec::new();
        for doc in &self.documents {
            let sheet = self
                .style_sheets
                .iter()
                .find(|sheet| sheet.id == doc.style_sheet_id);
            for paragraph in &doc.content.paragraphs {
                let kind = sheet
                    .and_then(|sheet| sheet.style(&paragraph.style_id))
                    .and_then(|style| style.semantic_kind);
                if kind == Some(ElementKind::SceneHeading) {
                    let text = paragraph.text_only();
                    let loc = text
                        .split(['-', '—'])
                        .next()
                        .unwrap_or("")
                        .trim();
                    if !loc.is_empty() && !seen.iter().any(|item| item == loc) {
                        seen.push(loc.to_owned());
                    }
                }
            }
        }
        seen
    }

}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restoring_a_checkpoint_keeps_the_folder_and_the_activity_log() {
        let mut p = Project::new("T", ProjectKind::Novel);
        let id = p.checkpoint("c", "manual");
        p.asset_root = Some("/tmp/somewhere".into());
        p.record_activity(
            "2026-01-01T10",
            "doc-x",
            crate::activity::ActivityTotals { added: 5, ..Default::default() },
        );
        assert!(p.restore_checkpoint(&id));
        assert_eq!(p.asset_root.as_deref(), Some(std::path::Path::new("/tmp/somewhere")));
        assert!(!p.activity.is_empty());
    }

    #[test]
    fn new_project_has_scaffold() {
        let p = Project::new("Test", ProjectKind::Novel);
        assert_eq!(p.documents.len(), 4);
        assert!(p.folder_id("Contents").is_some());
        assert!(p.style_sheets.iter().any(|sheet| sheet.id == "prose"));
        assert!(
            p.style_sheets
                .iter()
                .any(|sheet| sheet.id == "film-screenplay")
        );
    }

    #[test]
    fn new_documents_select_a_stylesheet_by_medium() {
        let prose = Document::new(None, 0, "Chapter", DocKind::Chapter, Medium::Prose);
        let screenplay = Document::new(
            None,
            0,
            "Scene",
            DocKind::Scene,
            Medium::Screenplay,
        );
        assert_eq!(prose.style_sheet_id, "prose");
        assert_eq!(screenplay.style_sheet_id, "film-screenplay");
    }

    #[test]
    fn global_element_defaults_seed_new_project_style_sheets() {
        let mut settings = AppSettings::default();
        settings.style_sheets[0].styles[0].format.size = 13.0;
        let sheets = settings.style_sheets_for_new_project();
        let body = sheets
            .iter()
            .find(|sheet| sheet.id == "prose")
            .and_then(|sheet| sheet.style("body"))
            .expect("the prose sheet should include a body style");
        assert_eq!(body.format.size, 13.0);

        let mut project_copy = sheets;
        project_copy[0].styles[0].format.size = 17.0;
        assert_eq!(settings.style_sheets[0].styles[0].format.size, 13.0);
    }

    #[test]
    fn element_styles_and_stylesheets_stay_in_sync_both_ways() {
        let mut settings = AppSettings::default();
        settings.styles.body.size = 15.0;
        settings.styles.character.indent = 44.0;
        settings.sync_sheet_formats_from_element_styles();
        let prose = settings
            .style_sheets
            .iter()
            .find(|sheet| sheet.id == "prose")
            .and_then(|sheet| sheet.style("body"))
            .expect("prose body style");
        assert_eq!(prose.format.size, 15.0);
        let cue = settings
            .style_sheets
            .iter()
            .find(|sheet| sheet.id == "film-screenplay")
            .and_then(|sheet| sheet.style("character"))
            .expect("character style");
        assert_eq!(cue.format.indent, 44.0);
        assert_eq!(cue.next_style.as_deref(), Some("dialogue"));

        settings
            .style_sheets
            .iter_mut()
            .find(|sheet| sheet.id == "prose")
            .unwrap()
            .styles[0]
            .format
            .size = 18.0;
        settings.sync_element_styles_from_sheets();
        assert_eq!(settings.styles.body.size, 18.0);
    }

    #[test]
    fn app_settings_without_layout_fields_default_to_visible_panels() {
        let settings: AppSettings = serde_json::from_str("{}").expect("empty settings parse");
        assert!(settings.show_binder, "the binder should start visible");
        assert!(settings.show_inspector, "the inspector should start visible");
    }

    #[test]
    fn new_formats_default_to_us_letter() {
        // The product is used on a North American desk. A writer can still
        // choose A4, A5 or the trade paperback trim for any format.
        for kind in ProjectKind::all() {
            let project = Project::new("Test", kind);
            for export in [
                ExportKind::Pdf,
                ExportKind::Docx,
                ExportKind::Epub,
            ] {
                assert_eq!(
                    project.settings_for(export).paper,
                    PaperSize::Letter,
                    "{kind:?} {export:?}"
                );
            }
        }
    }

    #[test]
    fn film_project_export_defaults_use_screenplay_page_numbering() {
        let project = Project::new("Feature", ProjectKind::Film);
        let settings = project.settings_for(ExportKind::Pdf);
        assert_eq!(settings.paper, PaperSize::Letter);
        assert!(settings.header_footer.page_numbers);
    }

    #[test]
    fn snapshot_restore_roundtrip() {
        let mut p = Project::new("Test", ProjectKind::Novel);
        let parent = p.folder_id("Contents");
        let id = p.add_document(parent, "Chapter", DocKind::Chapter, Medium::Prose);
        p.document_mut(&id).unwrap().set_plain_text("one two three");
        p.document_mut(&id).unwrap().snapshot("First pass", "rough");
        p.document_mut(&id).unwrap().set_plain_text("changed");
        let snap = p.document(&id).unwrap().snapshots[0].id.clone();
        assert!(p.document_mut(&id).unwrap().restore_snapshot(&snap));
        assert_eq!(p.document(&id).unwrap().body_text(), "one two three");
    }

    #[test]
    fn checkpoint_restores_project() {
        let mut p = Project::new("Test", ProjectKind::Novel);
        p.title = "Original".into();
        let cp = p.checkpoint("Before edit", "manual");
        p.title = "Changed".into();
        assert!(p.restore_checkpoint(&cp));
        assert_eq!(p.title, "Original");
    }

    #[test]
    fn documents_move_within_their_parent() {
        let mut p = Project::new("Test", ProjectKind::Novel);
        let parent = p.folder_id("Contents");
        let first = p.add_document(parent.clone(), "First", DocKind::Chapter, Medium::Prose);
        let second = p.add_document(parent, "Second", DocKind::Chapter, Medium::Prose);
        assert!(p.move_document(&second, -1));
        let order: Vec<String> = p
            .children(p.folder_id("Contents").as_deref())
            .iter()
            .map(|d| d.title.clone())
            .collect();
        assert_eq!(order, vec!["Second", "First"]);
        assert!(!p.move_document(&second, -1));
        assert!(p.move_document(&first, -1));
    }

    #[test]
    fn move_after_places_a_document_directly_after_its_target() {
        let mut p = Project::new("Test", ProjectKind::Novel);
        let draft = p.folder_id("Contents");
        let a = p.add_document(draft.clone(), "A", DocKind::Chapter, Medium::Prose);
        let b = p.add_document(draft.clone(), "B", DocKind::Chapter, Medium::Prose);
        let c = p.add_document(draft.clone(), "C", DocKind::Chapter, Medium::Prose);

        // Same parent: C after A leaves A, C, B.
        assert!(p.move_after(&c, &a));
        let order: Vec<String> = p
            .children(draft.as_deref())
            .iter()
            .map(|d| d.title.clone())
            .collect();
        assert_eq!(order, vec!["A", "C", "B"]);

        // Across parents: a new folder adopts the moved document.
        let other = p.add_document(draft.clone(), "Other", DocKind::Folder, Medium::Prose);
        let d = p.add_document(Some(other.clone()), "D", DocKind::Text, Medium::Prose);
        let e = p.add_document(Some(other.clone()), "E", DocKind::Text, Medium::Prose);
        assert!(p.move_after(&b, &d));
        let moved: Vec<String> = p
            .children(Some(&other))
            .iter()
            .map(|d| d.title.clone())
            .collect();
        assert_eq!(moved, vec!["D", "B", "E"]);
        assert_eq!(p.document(&b).unwrap().parent.as_deref(), Some(other.as_str()));

        // The moved order is contiguous, and invalid targets are refused.
        assert!(p.move_after(&e, &a));
        assert_eq!(
            p.document(&e).unwrap().parent.as_deref(),
            draft.as_deref()
        );
        assert!(!p.move_after(&a, &a));
        assert!(!p.move_after(&a, "doc-missing"));
        assert!(!p.move_after("doc-missing", &a));
        assert!(!p.move_after(&other, &d));
    }

    #[test]
    fn reparent_refuses_cycles() {
        let mut p = Project::new("Test", ProjectKind::Novel);
        let parent = p.folder_id("Contents");
        let folder = p.add_document(parent, "Act One", DocKind::Folder, Medium::Prose);
        let scene = p.add_document(Some(folder.clone()), "Scene", DocKind::Text, Medium::Prose);
        assert!(p.reparent_document(&scene, Some(folder.clone())));
        assert!(!p.reparent_document(&folder, Some(scene)));
    }

    #[test]
    fn snapshot_body_text_uses_blocks_for_scripts() {
        let mut p = Project::new("Test", ProjectKind::Film);
        let parent = p.folder_id("Contents");
        let id = p.add_document(parent, "Scene", DocKind::Scene, Medium::Screenplay);
        let doc = p.document_mut(&id).unwrap();
        doc.set_script_blocks(vec![Block::new(
            ElementKind::Action,
            "The tide went out.",
        )]);
        doc.snapshot("First", "");
        assert_eq!(p.document(&id).unwrap().snapshots[0].body_text(), "The tide went out.");
    }

    #[test]
    fn element_styles_defaults_match_the_base_type() {
        let styles = ElementStyles::default();
        assert_eq!(styles.body.font, "", "prose styles inherit the global font");
        assert_eq!(styles.body.size, 11.0);
        assert_eq!(styles.body.leading, 1.4);
        assert_eq!(styles.body.first_line_indent, 14.0);
        assert_eq!(styles.body.align, Alignment::Left);
        assert_eq!(styles.chapter_heading.size, 16.0);
        assert_eq!(styles.chapter_heading.before, 12.0);
        assert_eq!(styles.chapter_heading.after, 8.0);
        assert_eq!(styles.character.font, "Courier New");
        assert_eq!(styles.character.size, 12.0);
        assert_eq!(styles.character.leading, 1.0);
        assert_eq!(styles.character.indent, 158.4);
        assert_eq!(styles.parenthetical.indent, 115.2);
        assert_eq!(styles.parenthetical.right_indent, 136.8);
        assert_eq!(styles.dialogue.indent, 72.0);
        assert_eq!(styles.dialogue.right_indent, 108.0);
        assert_eq!(styles.transition.align, Alignment::Right);
        assert!(styles.extension.uppercase);
        assert!(styles.intercut.uppercase);
        assert!(styles.subheading.uppercase);
    }

    #[test]
    fn element_style_alignment_and_indents_round_trip() {
        let style = ElementStyle {
            align: Alignment::Center,
            first_line_indent: 18.0,
            right_indent: 6.0,
            ..ElementStyle::default()
        };

        let json = serde_json::to_string(&style).unwrap();
        let restored: ElementStyle = serde_json::from_str(&json).unwrap();
        assert_eq!(restored, style);
        assert_eq!(restored.align, Alignment::Center);
        assert_eq!(restored.first_line_indent, 18.0);
        assert_eq!(restored.right_indent, 6.0);

        // A style saved before these fields existed must still load with the
        // documented defaults.
        let mut value = serde_json::to_value(&style).unwrap();
        let object = value.as_object_mut().unwrap();
        object.remove("align");
        object.remove("first_line_indent");
        object.remove("right_indent");
        let old: ElementStyle = serde_json::from_value(value).unwrap();
        assert_eq!(old.align, Alignment::Left);
        assert_eq!(old.first_line_indent, 0.0);
        assert_eq!(old.right_indent, 0.0);
    }

    #[test]
    fn settings_for_seeds_a_missing_format_from_style() {
        let mut p = Project::new("Test", ProjectKind::Novel);
        p.styles.body.font = "Georgia".into();
        p.styles.body.size = 13.0;
        assert!(p.formats.is_empty());
        let seeded = p.settings_for(ExportKind::Pdf);
        assert_eq!(seeded.kind, ExportKind::Pdf);
        assert_eq!(seeded.font, "Georgia");
        assert_eq!(seeded.font_size, 13.0);
        assert!(p.formats.is_empty(), "seeding must not write through");

        p.set_settings(seeded.clone());
        let stored = p.settings_for(ExportKind::Pdf);
        assert_eq!(stored, seeded);
        assert_eq!(p.formats.len(), 1);
    }

    #[test]
    fn set_settings_upserts_per_format() {
        let mut p = Project::new("Test", ProjectKind::Novel);
        let mut pdf = p.settings_for(ExportKind::Pdf);
        p.set_settings(pdf.clone());
        let mut epub = p.settings_for(ExportKind::Epub);
        p.set_settings(epub.clone());
        assert_eq!(p.formats.len(), 2);

        pdf.font_size = 18.0;
        p.set_settings(pdf.clone());
        assert_eq!(p.formats.len(), 2, "same kind replaces, does not duplicate");
        assert_eq!(p.settings_for(ExportKind::Pdf), pdf);
        assert_eq!(p.settings_for(ExportKind::Epub), epub);

        epub.font_size = 14.0;
        p.set_settings(epub.clone());
        assert_eq!(p.settings_for(ExportKind::Pdf), pdf);
        assert_eq!(p.settings_for(ExportKind::Epub), epub);
    }

    #[test]
    fn old_project_json_without_round_two_fields_still_loads() {
        let p = Project::new("Legacy", ProjectKind::Novel);
        let mut value = serde_json::to_value(&p).unwrap();
        let object = value.as_object_mut().unwrap();
        object.remove("styles");
        object.remove("formats");
        let export = object.get_mut("export").unwrap().as_object_mut().unwrap();
        export.remove("header_footer");
        export.remove("cover_image");

        let restored: Project = serde_json::from_value(value).unwrap();
        assert_eq!(restored.styles, ElementStyles::default());
        assert!(restored.formats.is_empty());
        assert!(restored.export.header_footer.page_numbers);
        assert!(restored.export.header_footer.body.odd.footer[1] == "{page}");
        assert_eq!(restored.export.cover_image, "");
    }

    #[test]
    fn custom_styles_round_trip_and_lookup() {
        let mut styles = ElementStyles::default();
        assert!(styles.custom.is_empty());
        assert!(styles.custom_named("Epigraph").is_none());

        let style = ElementStyle {
            font: "Liberation Serif".into(),
            size: 10.0,
            align: Alignment::Center,
            ..ElementStyle::default()
        };
        styles.custom.push(CustomStyle {
            name: "Epigraph".into(),
            style,
        });

        let json = serde_json::to_string(&styles).unwrap();
        let restored: ElementStyles = serde_json::from_str(&json).unwrap();
        assert_eq!(restored, styles);
        let epigraph = restored.custom_named("Epigraph").unwrap();
        assert_eq!(epigraph.style.size, 10.0);
        assert_eq!(epigraph.style.align, Alignment::Center);

        // Projects saved before custom styles existed still load.
        let mut value = serde_json::to_value(&styles).unwrap();
        value.as_object_mut().unwrap().remove("custom");
        let old: ElementStyles = serde_json::from_value(value).unwrap();
        assert!(old.custom.is_empty());
    }
}

#[cfg(test)]
mod appearance_tests {
    use super::*;

    fn project_with(text: &str) -> (Project, DatabaseItem, String) {
        let mut p = Project::new("Test", ProjectKind::Novel);
        let item = DatabaseItem::new(ItemKind::Character, "Mara Venn");
        let id = p.add_document(p.folder_id("Contents"), "Chapter", DocKind::Chapter, Medium::Prose);
        p.document_mut(&id).unwrap().content = RichDocument::from_plain_text(text, "body");
        p.items.push(item.clone());
        (p, item, id)
    }

    #[test]
    fn an_item_is_found_by_its_name_or_a_characters_first_name_at_the_first_place() {
        let (p, item, id) = project_with("The tide came in.\nThen MARA stood up. Mara Venn smiled.");
        let found = p.appearances_of(&item);
        assert_eq!(found.len(), 1);
        let a = &found[0];
        assert_eq!(a.doc_id, id);
        // Second paragraph, after "Then ".
        assert_eq!(a.place, Some((1, 5)));
        assert!(a.excerpt.contains("MARA stood up"), "{}", a.excerpt);
        assert!(!a.by_link && !a.in_research);
    }

    #[test]
    fn matching_is_whole_word_and_a_place_is_not_found_by_a_first_name() {
        let (p, item, _) = project_with("The Maraud was loud. Maras everywhere.");
        assert!(p.appearances_of(&item).is_empty(), "Maraud and Maras are other words");
        let mut place = DatabaseItem::new(ItemKind::Place, "Cold Harbor");
        place.id = "place-1".into();
        let mut p = p;
        p.document_mut(&p.documents.iter().find(|d| d.title == "Chapter").unwrap().id.clone()).unwrap().content =
            RichDocument::from_plain_text("Cold weather at the harbor.", "body");
        assert!(p.appearances_of(&place).is_empty(), "only the whole title (or a character's first name) counts");
    }

    #[test]
    fn a_link_counts_even_where_the_words_differ_and_notes_only_hits_have_no_place() {
        let (mut p, item, id) = project_with("She waved to the surveyor.");
        {
            let doc = p.document_mut(&id).unwrap();
            doc.content.set_link(8..14, Some(&format!("item:{}", item.id)));
        }
        let found = p.appearances_of(&item);
        assert_eq!(found.len(), 1);
        assert!(found[0].by_link);
        assert_eq!(found[0].place, Some((0, 8)));

        let other = p.add_document(p.folder_id("Contents"), "Scene", DocKind::Scene, Medium::Prose);
        p.document_mut(&other).unwrap().set_notes_text("Remember to check Mara Venn's timeline.");
        let found = p.appearances_of(&item);
        assert_eq!(found.len(), 2);
        assert_eq!(found[1].title, "Scene");
        assert_eq!(found[1].place, None, "named in the notes, not the text");
    }

    #[test]
    fn items_that_link_to_this_one_are_listed() {
        let (mut p, item, _) = project_with("x");
        let mut other = DatabaseItem::new(ItemKind::Place, "Cold Harbor");
        other.notes = RichDocument::from_plain_text("Home of Mara.", "body");
        other.notes.set_link(8..12, Some(&format!("item:{}", item.id)));
        p.items.push(other.clone());
        let linking = p.items_linking_to(&item);
        assert_eq!(linking.len(), 1);
        assert_eq!(linking[0].title, "Cold Harbor");
        assert!(p.items_linking_to(&other).is_empty());
    }
}

#[cfg(test)]
mod new_document_home_tests {
    use super::*;

    #[test]
    fn checkpoints_do_not_nest() {
        let mut p = Project::new("Backups", ProjectKind::Novel);
        let first = p.checkpoint("one", "manual");
        let size_one = p.checkpoints.iter().find(|c| c.id == first).unwrap().payload.len();
        let newest = p.checkpoints.first().unwrap();
        assert!(newest.payload.len() < size_one * 2, "a checkpoint no longer carries the others");
        assert!(!newest.payload.contains("\"payload\""));
    }

    #[test]
    fn new_documents_go_beside_the_selection_never_into_research() {
        let mut p = Project::new("T", ProjectKind::Novel);
        let draft = p.folder_id("Contents").unwrap();
        let research = p.folder_id("Research").unwrap();
        let part = p.add_document(Some(draft.clone()), "Part", DocKind::Folder, Medium::Prose);
        let chapter = p.add_document(Some(part.clone()), "Ch", DocKind::Chapter, Medium::Prose);
        let note = p.add_document(Some(research.clone()), "Note", DocKind::Research, Medium::Note);
        assert_eq!(p.new_document_home(Some(&chapter)), Some(part.clone()));
        assert_eq!(p.new_document_home(Some(&part)), Some(part));
        assert_eq!(p.new_document_home(None), Some(draft.clone()));
        assert_eq!(p.new_document_home(Some(&note)), Some(draft.clone()));
        assert_eq!(p.new_document_home(Some(&research)), Some(draft));
    }
}

#[cfg(test)]
mod restore_tests {
    use super::*;

    #[test]
    fn restoring_documents_can_never_make_a_loop_of_parents() {
        let mut p = Project::new("T", ProjectKind::Novel);
        let draft = p.folder_id("Contents");
        let mut a = Document::new(None, 0, "A", DocKind::Folder, Medium::Prose);
        let mut b = Document::new(None, 0, "B", DocKind::Folder, Medium::Prose);
        a.id = "doc-a".into();
        b.id = "doc-b".into();
        a.parent = Some("doc-b".into());
        b.parent = Some("doc-a".into());
        let mut selfish = Document::new(None, 0, "S", DocKind::Chapter, Medium::Prose);
        selfish.id = "doc-s".into();
        selfish.parent = Some("doc-s".into());
        let before = p.documents.len();
        let back = p.restore_documents(vec![a.clone(), b, selfish, a]);
        assert_eq!(back.len(), 3, "the repeated id is taken once");
        assert_eq!(p.documents.len(), before + 3);
        for id in ["doc-a", "doc-b", "doc-s"] {
            assert_eq!(p.document(id).unwrap().parent, draft, "{id} is re-homed");
        }
        // The tree can be walked: no document is its own ancestor.
        assert!(p.descendant_ids("doc-a").is_empty());
    }
}

#[cfg(test)]
mod cue_tests {
    use super::*;

    #[test]
    fn a_cue_names_its_speaker_without_extensions() {
        assert_eq!(cue_name("MARA (V.O.)").as_deref(), Some("Mara"));
        assert_eq!(cue_name("MARA VENN (CONT'D)").as_deref(), Some("Mara Venn"));
        assert_eq!(cue_name("  JOSEPH ^ ").as_deref(), Some("Joseph"));
        assert_eq!(cue_name("Mr. Hale").as_deref(), Some("Mr. Hale"));
        assert_eq!(cue_name("(V.O.)"), None);
        assert_eq!(cue_name(&"X".repeat(60)), None);
    }
}

#[cfg(test)]
mod neighbour_tests {
    use super::*;

    #[test]
    fn neighbours_cross_folders_and_skip_research_and_excluded() {
        let mut p = Project::new("T", ProjectKind::Novel);
        let draft = p.folder_id("Contents").unwrap();
        let research = p.folder_id("Research").unwrap();
        let part1 = p.add_document(Some(draft.clone()), "One", DocKind::Folder, Medium::Prose);
        let a = p.add_document(Some(part1), "A", DocKind::Chapter, Medium::Prose);
        let part2 = p.add_document(Some(draft.clone()), "Two", DocKind::Folder, Medium::Prose);
        let hidden = p.add_document(Some(part2.clone()), "Hidden", DocKind::Chapter, Medium::Prose);
        let b = p.add_document(Some(part2), "B", DocKind::Chapter, Medium::Prose);
        p.add_document(Some(research), "Note", DocKind::Research, Medium::Note);
        p.document_mut(&hidden).unwrap().include_in_export = false;
        assert_eq!(p.neighbour_document(&a, true).map(|d| d.id.clone()), Some(b.clone()));
        assert_eq!(p.neighbour_document(&b, false).map(|d| d.id.clone()), Some(a.clone()));
        assert!(p.neighbour_document(&b, true).is_none());
        assert!(p.neighbour_document(&a, false).is_none());
    }
}
