//! Word `.docx`: a zip of XML parts.
//!
//! Read: `word/document.xml` (the text), `word/styles.xml` (what each paragraph
//! style *is*, so a renamed or localised "Heading 1" is still a heading) and
//! `docProps/core.xml` (title and author). Heading paragraphs cut the file
//! into documents. Web hyperlinks and PNG/JPEG pictures are carried (each
//! picture goes on a paragraph of its own, in reading order); footnotes, list
//! formatting and other picture types are not, and the warnings say how many.

use std::collections::HashMap;
use std::io::Read;

use portmanteau_core::rich_text::script_style_id;
use portmanteau_core::{
    script, DocKind, InlineContent, InlineMark, Medium, RichDocument, RichParagraph, TextRun,
};
use roxmltree::Node;

use crate::fdx::element_kind;
use crate::mapping::{StyleLog, Target};
use crate::{ImportOptions, ImportedDocument, ImportedImage, Notes, Parsed, Split};

/// No single picture, nor all of a file's pictures together, may exceed these
/// many bytes once unpacked.
const MAX_IMAGE_BYTES: u64 = 25 * 1024 * 1024;
const MAX_ALL_IMAGES_BYTES: u64 = 250 * 1024 * 1024;

const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";

/// A Word file is a zip from an unknown source, and a few kilobytes can
/// inflate to gigabytes. No part we read may exceed this many bytes once
/// decompressed; a real manuscript's text part is a small fraction of it.
const MAX_PART_BYTES: u64 = 64 * 1024 * 1024;

/// Upper bound on XML elements in one part, against deeply padded documents.
const MAX_XML_NODES: u32 = 4_000_000;

pub(crate) fn import(
    bytes: &[u8],
    medium: Medium,
    options: &ImportOptions,
    notes: &mut Notes,
) -> Result<Parsed, String> {
    let split = options.split;
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes))
        .map_err(|error| format!("Could not open the DOCX file: {error}"))?;
    let body_xml = match read_part(&mut archive, "word/document.xml") {
        ZipPart::Text(text) => text,
        ZipPart::Missing => return Err("This DOCX file has no word/document.xml".into()),
        ZipPart::Unreadable => {
            return Err("The text of this DOCX file (word/document.xml) could not be read; it may be damaged".into())
        }
        ZipPart::TooLarge => {
            return Err(format!(
                "The document text is larger than {} MB once unpacked; refusing to read it",
                MAX_PART_BYTES / (1024 * 1024)
            ))
        }
    };
    // Styles and properties are optional: a part that is missing or too large
    // is skipped (headings then fall back on their built-in names).
    let styles = read_part(&mut archive, "word/styles.xml")
        .text()
        .map(|xml| Styles::parse(&xml))
        .unwrap_or_default();
    let (core_title, core_author) = read_part(&mut archive, "docProps/core.xml")
        .text()
        .map(|xml| core_properties(&xml))
        .unwrap_or_default();

    let document = parse_xml(&body_xml)
        .map_err(|error| format!("Could not read the DOCX body: {error}"))?;
    notes.dropped("table", count(&document, "tbl"));
    let relations = read_relations(&mut archive, medium.is_script());
    let note_texts = read_notes(&mut archive);

    let mut reader = Reader {
        log: StyleLog::new(&options.style_map),
        styles: &styles,
        medium,
        title_paragraph: None,
        footnotes: 0,
        images: 0,
        list_items: 0,
        boxed_paragraphs: 0,
        relations: &relations,
        note_texts: &note_texts,
        used_notes: Default::default(),
        pending_images: Vec::new(),
        used_images: Vec::new(),
    };
    let mut parts: Vec<Part> = Vec::new();
    for paragraph in document.descendants().filter(|n| is(n, "p")) {
        let part = reader.paragraph(&paragraph);
        // A picture sits on a paragraph of its own, before the text it came with.
        for image in reader.pending_images.drain(..) {
            parts.push(Part::Paragraph(RichParagraph { parallel: false,
                style_id: "body".into(),
                content: vec![InlineContent::Image(image)],
            }));
        }
        if let Some(part) = part {
            parts.push(part);
        }
    }
    let Reader { title_paragraph, footnotes, images, list_items, boxed_paragraphs, log, used_images, .. } = reader;
    let mut carried: Vec<ImportedImage> = Vec::new();
    for picture in relations.pictures.values() {
        if used_images.contains(&picture.name) && !carried.iter().any(|known| known.name == picture.name) {
            carried.push(ImportedImage { name: picture.name.clone(), bytes: picture.bytes.clone() });
        }
    }
    notes.dropped("footnote or endnote", footnotes);
    notes.dropped("image", images);
    if boxed_paragraphs > 0 {
        notes.say("Paragraph borders were not imported; borders belong to paragraph styles (Settings › Styles)");
    }
    if list_items > 0 {
        notes.say("Bullets and numbering were not imported; list items became plain paragraphs");
    }

    let documents = split_documents(parts, medium, split);
    Ok(Parsed {
        title: title_paragraph.or(core_title),
        author: core_author,
        contact: None,
        draft_date: None,
        documents,
        images: carried,
        styles: log.finish(),
    })
}

/// What `word/_rels/document.xml.rels` points at: web links, and the pictures
/// (read now, within the size caps) that the text refers to by id.
struct Relations {
    links: HashMap<String, String>,
    pictures: HashMap<String, Picture>,
}

struct Picture {
    /// The name it will have in the project (`imp-<hash>.png`).
    name: String,
    bytes: Vec<u8>,
}

fn read_relations(archive: &mut zip::ZipArchive<std::io::Cursor<&[u8]>>, script: bool) -> Relations {
    let mut relations = Relations { links: HashMap::new(), pictures: HashMap::new() };
    let Some(xml) = read_part(archive, "word/_rels/document.xml.rels").text() else { return relations };
    let Ok(doc) = parse_xml(&xml) else { return relations };
    let mut total: u64 = 0;
    for rel in doc.descendants().filter(|n| n.is_element() && n.tag_name().name() == "Relationship") {
        let (Some(id), Some(target), Some(kind)) = (attr(&rel, "Id"), attr(&rel, "Target"), attr(&rel, "Type")) else { continue };
        if kind.ends_with("/hyperlink") && attr(&rel, "TargetMode") == Some("External") {
            let lower = target.to_ascii_lowercase();
            if lower.starts_with("http://") || lower.starts_with("https://") {
                relations.links.insert(id.to_string(), target.to_string());
            }
        } else if kind.ends_with("/image") && !script {
            // A target is relative to `word/`; one that climbs out of it is refused.
            if attr(&rel, "TargetMode") == Some("External") || target.contains("..") || target.starts_with('/') {
                continue;
            }
            let Some(bytes) = read_binary(archive, &format!("word/{target}"), MAX_IMAGE_BYTES) else { continue };
            total += bytes.len() as u64;
            if total > MAX_ALL_IMAGES_BYTES {
                break;
            }
            let extension = if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
                "png"
            } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
                "jpg"
            } else {
                continue; // GIF, EMF, WMF… are not carried
            };
            use std::hash::{Hash, Hasher};
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            bytes.hash(&mut hasher);
            let name = format!("imp-{:016x}.{extension}", hasher.finish());
            relations.pictures.insert(id.to_string(), Picture { name, bytes });
        }
    }
    relations
}

/// The text of every footnote and endnote, by `f:<id>` / `e:<id>`: the note's
/// paragraphs joined by newlines, without Word's own number mark.
fn read_notes(archive: &mut zip::ZipArchive<std::io::Cursor<&[u8]>>) -> HashMap<String, String> {
    let mut notes = HashMap::new();
    for (part, element, key) in [("word/footnotes.xml", "footnote", "f"), ("word/endnotes.xml", "endnote", "e")] {
        let Some(xml) = read_part(archive, part).text() else { continue };
        let Ok(doc) = parse_xml(&xml) else { continue };
        for note in doc.descendants().filter(|n| n.is_element() && n.tag_name().name() == element) {
            let Some(id) = attr(&note, "id") else { continue };
            // Word's separators (ids -1, 0) are layout, not notes.
            if attr(&note, "type").is_some() {
                continue;
            }
            let paragraphs: Vec<String> = note
                .descendants()
                .filter(|n| is(n, "p"))
                .map(|p| {
                    p.descendants()
                        .filter(|n| n.is_element() && n.tag_name().name() == "t")
                        .filter_map(|t| t.text())
                        .collect::<String>()
                        .trim()
                        .to_string()
                })
                .filter(|text| !text.is_empty())
                .collect();
            if !paragraphs.is_empty() {
                // Capped: a note is a few lines, not a document.
                notes.insert(format!("{key}:{id}"), paragraphs.join("\n").chars().take(20_000).collect());
            }
        }
    }
    notes
}

/// One entry's bytes, never more than `limit` of *decompressed* output.
fn read_binary(archive: &mut zip::ZipArchive<std::io::Cursor<&[u8]>>, name: &str, limit: u64) -> Option<Vec<u8>> {
    let file = archive.by_name(name).ok()?;
    let mut bytes = Vec::new();
    file.take(limit + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= limit).then_some(bytes)
}

pub(crate) fn is(node: &Node, name: &str) -> bool {
    node.is_element()
        && node.tag_name().name() == name
        && node.tag_name().namespace().is_none_or(|ns| ns == W)
}

fn count(document: &roxmltree::Document, name: &str) -> usize {
    document.descendants().filter(|n| is(n, name)).count()
}

/// The outcome of reading one zip entry.
pub(crate) enum ZipPart {
    Text(String),
    Missing,
    /// Present but not readable: damaged, or not UTF-8 text.
    Unreadable,
    TooLarge,
}

impl ZipPart {
    pub(crate) fn text(self) -> Option<String> {
        match self {
            ZipPart::Text(text) => Some(text),
            _ => None,
        }
    }
}

/// Read one entry, never more than `MAX_PART_BYTES` of *decompressed* output.
/// The size the zip header claims is the attacker's to choose, so the cap is
/// applied to the bytes that actually come out.
pub(crate) fn read_part(archive: &mut zip::ZipArchive<std::io::Cursor<&[u8]>>, name: &str) -> ZipPart {
    let Ok(file) = archive.by_name(name) else { return ZipPart::Missing };
    let mut bytes = Vec::new();
    if file.take(MAX_PART_BYTES + 1).read_to_end(&mut bytes).is_err() {
        return ZipPart::Unreadable;
    }
    if bytes.len() as u64 > MAX_PART_BYTES {
        return ZipPart::TooLarge;
    }
    match String::from_utf8(bytes) {
        Ok(text) => ZipPart::Text(text),
        Err(_) => ZipPart::Unreadable,
    }
}

pub(crate) fn parse_xml(xml: &str) -> Result<roxmltree::Document<'_>, roxmltree::Error> {
    roxmltree::Document::parse_with_options(
        xml,
        roxmltree::ParsingOptions {
            allow_dtd: false,
            nodes_limit: MAX_XML_NODES,
            ..roxmltree::ParsingOptions::default()
        },
    )
}

pub(crate) fn attr<'a>(node: &Node<'a, '_>, name: &str) -> Option<&'a str> {
    node.attributes().find(|a| a.name() == name).map(|a| a.value())
}

fn child<'a, 'b>(node: &Node<'a, 'b>, name: &str) -> Option<Node<'a, 'b>> {
    node.children().find(|c| is(c, name))
}

fn core_properties(xml: &str) -> (Option<String>, Option<String>) {
    let Ok(doc) = parse_xml(xml) else { return (None, None) };
    let find = |name: &str| {
        doc.descendants()
            .find(|n| n.is_element() && n.tag_name().name() == name)
            .and_then(|n| n.text())
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty())
    };
    (find("title"), find("creator"))
}

// ---------------------------------------------------------------------------
// Styles
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Role {
    Title,
    Heading(u8),
    Body,
}

/// Bold, italic, underline and strike-through a style switches on or off.
#[derive(Default, Clone)]
struct Toggles {
    on: Vec<InlineMark>,
    off: Vec<InlineMark>,
}

impl Toggles {
    /// Read the run properties (`w:rPr`) of a style or a run.
    fn read(properties: &Node) -> Self {
        let mut toggles = Toggles::default();
        for property in properties.children().filter(Node::is_element) {
            let enabled = attr(&property, "val")
                .map(|v| !matches!(v.to_ascii_lowercase().as_str(), "false" | "off" | "none" | "0"))
                .unwrap_or(true);
            let mark = match property.tag_name().name() {
                "b" => InlineMark::Bold,
                "i" => InlineMark::Italic,
                "u" => InlineMark::Underline,
                "strike" | "dstrike" => InlineMark::Strikethrough,
                "highlight" => InlineMark::Highlight,
                _ => continue,
            };
            if enabled {
                toggles.on.push(mark);
            } else {
                toggles.off.push(mark);
            }
        }
        toggles
    }

    fn apply(&self, marks: &mut Vec<InlineMark>) {
        for mark in &self.on {
            if !marks.contains(mark) {
                marks.push(*mark);
            }
        }
        marks.retain(|mark| !self.off.contains(mark));
    }
}

#[derive(Default)]
struct Styles {
    /// id -> (display name, parent id, outline level)
    by_id: HashMap<String, (String, Option<String>, Option<u8>)>,
    /// id -> (parent id, run formatting) for paragraph and character styles:
    /// a paragraph style that is italic makes its runs italic.
    toggles: HashMap<String, (Option<String>, Toggles)>,
    /// The document's own default run formatting.
    defaults: Toggles,
}

impl Styles {
    fn parse(xml: &str) -> Self {
        let mut styles = Styles::default();
        let Ok(doc) = parse_xml(xml) else { return styles };
        if let Some(defaults) = doc
            .descendants()
            .find(|n| is(n, "rPrDefault"))
            .and_then(|n| child(&n, "rPr"))
        {
            styles.defaults = Toggles::read(&defaults);
        }
        for style in doc.descendants().filter(|n| is(n, "style")) {
            if let Some(id) = attr(&style, "styleId") {
                let parent = child(&style, "basedOn").and_then(|n| attr(&n, "val")).map(str::to_string);
                let toggles = child(&style, "rPr").map(|p| Toggles::read(&p)).unwrap_or_default();
                styles.toggles.insert(id.to_string(), (parent, toggles));
            }
            if attr(&style, "type") != Some("paragraph") {
                continue;
            }
            let Some(id) = attr(&style, "styleId") else { continue };
            let name = child(&style, "name").and_then(|n| attr(&n, "val")).unwrap_or(id);
            let parent = child(&style, "basedOn").and_then(|n| attr(&n, "val")).map(str::to_string);
            let outline = child(&style, "pPr")
                .and_then(|p| child(&p, "outlineLvl"))
                .and_then(|o| attr(&o, "val"))
                .and_then(|v| v.parse::<u8>().ok());
            styles.by_id.insert(id.to_string(), (name.to_string(), parent, outline));
        }
        styles
    }

    /// The style's own display name, e.g. "heading 1" (always English in the
    /// file, whatever language Word shows).
    fn name(&self, id: &str) -> String {
        self.by_id.get(id).map_or_else(|| id.to_string(), |(name, _, _)| name.clone())
    }

    /// Apply the run formatting of style `id`, parents first.
    fn apply_chain(&self, id: &str, marks: &mut Vec<InlineMark>) {
        let mut chain = Vec::new();
        let mut current = Some(id.to_string());
        for _ in 0..8 {
            let Some(id) = current else { break };
            let Some((parent, toggles)) = self.toggles.get(&id) else { break };
            chain.push(toggles);
            current = parent.clone();
        }
        for toggles in chain.into_iter().rev() {
            toggles.apply(marks);
        }
    }

    /// What a paragraph in this style is, following `basedOn` parents.
    fn role(&self, id: &str) -> Role {
        let mut current = Some(id.to_string());
        for _ in 0..8 {
            let Some(id) = current else { break };
            let (name, parent, outline) = match self.by_id.get(&id) {
                Some(entry) => entry.clone(),
                None => (id.clone(), None, None),
            };
            let lower = name.to_lowercase();
            if lower == "title" {
                return Role::Title;
            }
            if let Some(level) = lower.strip_prefix("heading ").and_then(|n| n.trim().parse::<u8>().ok()) {
                return Role::Heading(level.max(1));
            }
            if let Some(level) = outline.filter(|l| *l < 9) {
                return Role::Heading(level + 1);
            }
            current = parent;
        }
        Role::Body
    }
}

// ---------------------------------------------------------------------------
// Paragraphs
// ---------------------------------------------------------------------------

enum Part {
    Heading { level: u8, text: String },
    Paragraph(RichParagraph),
}

struct Reader<'a> {
    log: StyleLog,
    styles: &'a Styles,
    medium: Medium,
    title_paragraph: Option<String>,
    footnotes: usize,
    images: usize,
    list_items: usize,
    boxed_paragraphs: usize,
    relations: &'a Relations,
    /// Footnote and endnote texts by `f:<id>` / `e:<id>`.
    note_texts: &'a HashMap<String, String>,
    /// Notes already carried into the text.
    used_notes: std::collections::HashSet<String>,
    /// Pictures found in the paragraph being read, taken by the caller.
    pending_images: Vec<portmanteau_core::ImageObject>,
    /// Names of the pictures actually used.
    used_images: Vec<String>,
}

impl Reader<'_> {
    fn paragraph(&mut self, node: &Node) -> Option<Part> {
        let properties = child(node, "pPr");
        let style_id = properties
            .and_then(|p| child(&p, "pStyle"))
            .and_then(|s| attr(&s, "val"))
            .unwrap_or_default();
        if properties.and_then(|p| child(&p, "pBdr")).is_some() {
            self.boxed_paragraphs += 1;
        }
        if properties.and_then(|p| child(&p, "numPr")).is_some() {
            self.list_items += 1;
        }

        let content = self.content(node, style_id);
        let text: String = content
            .iter()
            .map(|item| match item {
                InlineContent::Text(run) => run.text.as_str(),
                _ => " ",
            })
            .collect();
        if text.trim().is_empty() {
            return None;
        }

        // What the file's style says this paragraph is, then what the writer
        // (or the importer's default) makes of it.
        let name = if style_id.is_empty() { "Normal".to_string() } else { self.styles.name(style_id) };
        let default = match self.styles.role(style_id) {
            Role::Title => Target::Title,
            Role::Heading(level) => Target::Heading(level),
            Role::Body if self.medium.is_script() => Target::Auto,
            Role::Body => Target::Style("body".into()),
        };
        let trimmed = text.trim().to_string();
        match self.log.resolve(&name, default) {
            Target::Skip => None,
            Target::Title => {
                if self.title_paragraph.is_none() {
                    self.title_paragraph = Some(trimmed);
                    return None; // exports add their own title page
                }
                Some(Part::Heading { level: 1, text: trimmed })
            }
            Target::Heading(level) => Some(Part::Heading { level, text: trimmed }),
            Target::Style(id) => Some(Part::Paragraph(RichParagraph { parallel: false, style_id: id, content })),
            target @ Target::New(_) => {
                Some(Part::Paragraph(RichParagraph { parallel: false, style_id: target.token(), content }))
            }
            Target::Auto => {
                let style = if self.medium.is_script() {
                    let kind = element_kind(&name).unwrap_or_else(|| script::classify(&text));
                    script_style_id(kind)
                } else {
                    "body"
                };
                Some(Part::Paragraph(RichParagraph { parallel: false, style_id: style.into(), content }))
            }
        }
    }

    /// The paragraph's runs. Text boxes nest whole paragraphs inside runs, so a
    /// run belongs to the *nearest* enclosing paragraph only.
    fn content(&mut self, paragraph: &Node, style_id: &str) -> Vec<InlineContent> {
        let mut out = Vec::new();
        for run in paragraph.descendants().filter(|n| is(n, "r")) {
            if run.ancestors().find(|a| is(a, "p")).map(|a| a.id()) != Some(paragraph.id()) {
                continue;
            }
            let marks = run_marks(&run, self.styles, style_id);
            // A web link around the run (`<w:hyperlink r:id>`).
            let link = run
                .ancestors()
                .take_while(|a| !is(a, "p"))
                .find(|a| is(a, "hyperlink"))
                .and_then(|a| attr(&a, "id"))
                .and_then(|id| self.relations.links.get(id))
                .cloned();
            let text_run = |text: &str, marks: &Vec<InlineMark>| {
                let mut run = TextRun::with_marks(text, marks.clone());
                run.link = link.clone();
                InlineContent::Text(run)
            };
            for piece in run.children().filter(Node::is_element) {
                match piece.tag_name().name() {
                    "t" => {
                        let text = piece.text().unwrap_or_default();
                        if !text.is_empty() {
                            out.push(text_run(text, &marks));
                        }
                    }
                    "tab" => out.push(text_run("\t", &marks)),
                    "noBreakHyphen" => out.push(text_run("-", &marks)),
                    // A page break is layout; a line break is the writer's.
                    "br" if attr(&piece, "type") != Some("page") => out.push(InlineContent::HardBreak),
                    "cr" => out.push(InlineContent::HardBreak),
                    "footnoteReference" | "endnoteReference" => {
                        let key = format!("{}:{}", if piece.tag_name().name() == "footnoteReference" { "f" } else { "e" }, attr(&piece, "id").unwrap_or(""));
                        match self.note_texts.get(&key) {
                            // Notes belong in prose; a script has nowhere to print them.
                            // Each note is carried once: a repeated reference to the same
                            // one is not copied (a file cannot multiply a note).
                            Some(text) if !self.medium.is_script() && self.used_notes.insert(key.clone()) => {
                                out.push(InlineContent::Note(portmanteau_core::NoteObject::from_text(text)))
                            }
                            _ => self.footnotes += 1,
                        }
                    }
                    // A text box is a drawing that holds paragraphs, which are
                    // read as paragraphs of their own, so it is not a lost image.
                    "drawing" | "pict" | "object"
                        if !piece.descendants().any(|n| is(&n, "txbxContent")) =>
                    {
                        match self.picture(&piece) {
                            Some(image) => self.pending_images.push(image),
                            None => self.images += 1,
                        }
                    }
                    _ => {}
                }
            }
        }
        out
    }

    /// A `<w:drawing>`'s picture, when it is an embedded PNG or JPEG: its
    /// stored name and the size Word shows it at.
    fn picture(&mut self, drawing: &Node) -> Option<portmanteau_core::ImageObject> {
        let blip = drawing.descendants().find(|n| n.is_element() && n.tag_name().name() == "blip")?;
        let picture = self.relations.pictures.get(attr(&blip, "embed")?)?;
        let extent = drawing.descendants().find(|n| n.is_element() && n.tag_name().name() == "extent");
        // Sizes are in EMU: 12,700 to the point. Nothing wider than a page's measure.
        let points = |name: &str| {
            extent
                .as_ref()
                .and_then(|e| attr(e, name))
                .and_then(|v| v.parse::<f32>().ok())
                .map(|emu| emu / 12700.0)
                .filter(|pt| *pt > 1.0)
        };
        let (mut width, mut height) = (points("cx"), points("cy"));
        if let (Some(w), Some(h)) = (width, height) {
            let limit = 468.0;
            if w > limit {
                height = Some(h * limit / w);
                width = Some(limit);
            }
        }
        let alt = drawing
            .descendants()
            .find(|n| n.is_element() && n.tag_name().name() == "docPr")
            .and_then(|n| attr(&n, "descr"))
            .unwrap_or_default()
            .to_string();
        if !self.used_images.contains(&picture.name) {
            self.used_images.push(picture.name.clone());
        }
        Some(portmanteau_core::ImageObject {
            asset_id: format!("images/{}", picture.name),
            alt_text: alt,
            width,
            height,
            ..Default::default()
        })
    }
}

/// A run's emphasis: what the document's defaults, the paragraph's style and
/// the run's character style give it, then the run's own formatting on top.
fn run_marks(run: &Node, styles: &Styles, paragraph_style: &str) -> Vec<InlineMark> {
    let mut marks: Vec<InlineMark> = Vec::new();
    styles.defaults.apply(&mut marks);
    if !paragraph_style.is_empty() {
        styles.apply_chain(paragraph_style, &mut marks);
    }
    let Some(properties) = child(run, "rPr") else { return marks };
    if let Some(character) = child(&properties, "rStyle").and_then(|n| attr(&n, "val")) {
        if styles.toggles.contains_key(character) {
            styles.apply_chain(character, &mut marks);
        } else {
            // Word's own Strong / Emphasis, when the file does not define them.
            match character.to_lowercase().as_str() {
                "strong" => Toggles { on: vec![InlineMark::Bold], off: Vec::new() }.apply(&mut marks),
                "emphasis" => Toggles { on: vec![InlineMark::Italic], off: Vec::new() }.apply(&mut marks),
                _ => {}
            }
        }
    }
    Toggles::read(&properties).apply(&mut marks);
    marks
}

// ---------------------------------------------------------------------------
// Documents
// ---------------------------------------------------------------------------

/// Cut at the shallowest heading level present. Text before the first heading
/// becomes its own untitled document.
fn split_documents(parts: Vec<Part>, medium: Medium, split: Split) -> Vec<ImportedDocument> {
    let kind = if medium.is_script() { DocKind::Scene } else { DocKind::Chapter };
    let new_doc = |title: String| ImportedDocument {
        title,
        kind,
        medium,
        content: RichDocument::default(),
        synopsis: String::new(),
    };
    let cut_level = (split == Split::Auto)
        .then(|| {
            parts
                .iter()
                .filter_map(|p| match p {
                    Part::Heading { level, .. } => Some(*level),
                    _ => None,
                })
                .min()
        })
        .flatten();

    let mut documents: Vec<ImportedDocument> = Vec::new();
    let mut current = new_doc(String::new());
    for part in parts {
        match part {
            Part::Heading { level, text } if Some(level) == cut_level => {
                if !current.content.paragraphs.is_empty() || !current.title.is_empty() {
                    documents.push(current);
                }
                current = new_doc(text);
            }
            Part::Heading { text, .. } => current.content.paragraphs.push(RichParagraph { parallel: false,
                style_id: "chapter-heading".into(),
                content: vec![InlineContent::Text(TextRun::plain(text))],
            }),
            Part::Paragraph(paragraph) => current.content.paragraphs.push(paragraph),
        }
    }
    if !current.content.paragraphs.is_empty() || !current.title.is_empty() || documents.is_empty() {
        documents.push(current);
    }
    documents
}
