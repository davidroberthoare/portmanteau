//! Importers: Fountain, Final Draft (FDX), Word (DOCX) and plain text.
//!
//! Every importer turns bytes into the same `Imported` value: one or more
//! documents of styled rich text, the title and author when the file says so,
//! and a list of warnings for anything that could not be carried across. The
//! rule is the mirror of the exporters': never silently lose the writer's
//! work. A file with an unknown paragraph type still imports, and the
//! warnings say what was set aside.
//!
//! This crate knows nothing about projects or the filesystem; the command
//! layer decides where the documents go.

mod docx;
mod docx_comments;
mod encoding;
mod fdx;
mod fountain;
mod mapping;
mod marks;
mod markdown;
mod plain_text;

use std::collections::BTreeMap;
use std::path::Path;

pub use docx_comments::{docx_comments, WordComment, WordComments, WordReply};
pub use mapping::{SourceStyle, Target, NEW_PREFIX};

use portmanteau_core::{DocKind, Medium, RichDocument};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ImportFormat {
    Fountain,
    Fdx,
    Docx,
    PlainText,
    Markdown,
}

impl ImportFormat {
    pub fn label(self) -> &'static str {
        match self {
            ImportFormat::Fountain => "Fountain",
            ImportFormat::Fdx => "Final Draft (FDX)",
            ImportFormat::Docx => "Word (DOCX)",
            ImportFormat::PlainText => "plain text",
            ImportFormat::Markdown => "Markdown",
        }
    }

    /// Accepts a file extension or a name a client might send.
    pub fn from_name(name: &str) -> Option<Self> {
        match name.trim().trim_start_matches('.').to_ascii_lowercase().as_str() {
            "fountain" | "spmd" => Some(Self::Fountain),
            "fdx" => Some(Self::Fdx),
            "docx" => Some(Self::Docx),
            "txt" | "text" | "plain" => Some(Self::PlainText),
            "md" | "markdown" | "mdown" => Some(Self::Markdown),
            _ => None,
        }
    }

    /// Script formats default to a screenplay; the others to prose.
    pub fn default_medium(self) -> Medium {
        match self {
            ImportFormat::Fountain | ImportFormat::Fdx => Medium::Screenplay,
            ImportFormat::Docx | ImportFormat::PlainText | ImportFormat::Markdown => Medium::Prose,
        }
    }
}

/// Work out the format from the file name, falling back to the file's own
/// first bytes when the extension is missing or unhelpful.
pub fn detect(path: Option<&Path>, bytes: &[u8]) -> Option<ImportFormat> {
    if let Some(format) = path
        .and_then(Path::extension)
        .and_then(|extension| extension.to_str())
        .and_then(ImportFormat::from_name)
    {
        return Some(format);
    }
    if bytes.starts_with(b"PK") {
        return Some(ImportFormat::Docx);
    }
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(512)]);
    if head.contains("<FinalDraft") {
        return Some(ImportFormat::Fdx);
    }
    None
}

/// Whether to cut a long file into several documents.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Split {
    /// Split at the file's own structure: Word headings, Fountain sections,
    /// plain-text chapter lines.
    #[default]
    Auto,
    /// Always one document.
    Never,
}

#[derive(Clone, Debug, Default)]
pub struct ImportOptions {
    /// Force the writing medium; `None` follows the format.
    pub medium: Option<Medium>,
    pub split: Split,
    /// Overrides for what a source paragraph style becomes: source style name
    /// to a `Target` token (`heading:2`, `style:dialogue`, `skip`, …). Styles
    /// not listed follow the importer's defaults.
    pub style_map: BTreeMap<String, String>,
}

/// One document's worth of imported text.
#[derive(Clone, Debug)]
pub struct ImportedDocument {
    /// Empty when the file named nothing; the caller supplies a fallback.
    pub title: String,
    pub kind: DocKind,
    pub medium: Medium,
    pub content: RichDocument,
    /// Plain-text synopsis, when the file carried one (Fountain `=` lines).
    pub synopsis: String,
}

/// A picture carried in from a file. The documents refer to it as
/// `images/<name>`; the caller stores `bytes` under the project's
/// `assets/images/<name>`.
#[derive(Clone, Debug)]
pub struct ImportedImage {
    pub name: String,
    pub bytes: Vec<u8>,
}

#[derive(Clone, Debug)]
pub struct Imported {
    pub format: ImportFormat,
    pub medium: Medium,
    /// The work's title and author, when the file states them.
    pub title: Option<String>,
    pub author: Option<String>,
    /// Contact lines, one per line, when the title page has them.
    pub contact: Option<String>,
    /// The draft date as the file writes it.
    pub draft_date: Option<String>,
    pub documents: Vec<ImportedDocument>,
    /// Pictures the documents use, to be stored in the project's `assets/images`.
    pub images: Vec<ImportedImage>,
    /// The paragraph styles the file uses and what each became (Word and Final
    /// Draft only; the other formats have no named styles).
    pub styles: Vec<SourceStyle>,
    /// Human-readable notes on anything not carried across.
    pub warnings: Vec<String>,
}

impl Imported {
    pub fn paragraph_count(&self) -> usize {
        self.documents.iter().map(|d| d.content.paragraphs.len()).sum()
    }
}

/// Import `bytes` as `format`.
pub fn import(
    format: ImportFormat,
    bytes: &[u8],
    options: &ImportOptions,
) -> Result<Imported, String> {
    let medium = options.medium.unwrap_or_else(|| format.default_medium());
    let mut notes = Notes::default();
    let parsed = match format {
        ImportFormat::Docx => docx::import(bytes, medium, options, &mut notes)?,
        ImportFormat::Fdx => {
            let (text, how) = encoding::decode(bytes);
            notes.encoding(how);
            fdx::import(&text, medium, options, &mut notes)?
        }
        ImportFormat::Fountain => {
            let (text, how) = encoding::decode(bytes);
            notes.encoding(how);
            fountain::import(&text, medium, options.split, &mut notes)
        }
        ImportFormat::Markdown => {
            let (text, how) = encoding::decode(bytes);
            notes.encoding(how);
            markdown::import(&text, options.split, &mut notes)
        }
        ImportFormat::PlainText => {
            let (text, how) = encoding::decode(bytes);
            notes.encoding(how);
            if medium.is_script() {
                // A screenplay typed as plain text is Fountain without the
                // title page conventions; the same parser reads it.
                fountain::import(&text, medium, options.split, &mut notes)
            } else {
                plain_text::import(&text, options.split)
            }
        }
    };
    if parsed.documents.iter().all(|d| d.content.paragraphs.is_empty()) {
        return Err("The file contains no text to import".into());
    }
    // A script becomes one document per scene, so the corkboard and outline
    // have something to show (unless the writer chose one document).
    let documents = if medium.is_script() && options.split == Split::Auto {
        split_into_scenes(parsed.documents)
    } else {
        parsed.documents
    };
    Ok(Imported {
        format,
        medium,
        title: parsed.title,
        author: parsed.author,
        contact: parsed.contact,
        draft_date: parsed.draft_date,
        documents,
        images: parsed.images,
        styles: parsed.styles,
        warnings: notes.finish(),
    })
}

/// Cut each script document into scenes: a new document at every scene heading,
/// titled by it, and also after a transition ("CUT TO:") when something other
/// than a scene heading follows it. An opening transition ("FADE IN:") stays with
/// the first scene. A document's own title (a Fountain `#` act or section)
/// becomes an act line at the top of its first scene, and its synopsis stays
/// with that scene. A document with no scene heading is left whole.
fn split_into_scenes(documents: Vec<ImportedDocument>) -> Vec<ImportedDocument> {
    use portmanteau_core::rich_text::script_style_id;
    use portmanteau_core::{ElementKind, InlineContent, RichParagraph, TextRun};
    let heading = script_style_id(ElementKind::SceneHeading);
    let transition = script_style_id(ElementKind::Transition);
    let mut out: Vec<ImportedDocument> = Vec::new();
    for document in documents {
        let has_heading = document.content.paragraphs.iter().any(|p| p.style_id == heading);
        if !has_heading {
            out.push(document);
            continue;
        }
        let blank = |title: &str| ImportedDocument {
            title: title.to_string(),
            kind: document.kind,
            medium: document.medium,
            content: portmanteau_core::RichDocument::default(),
            synopsis: String::new(),
        };
        let mut scenes: Vec<ImportedDocument> = Vec::new();
        let mut current = blank("");
        // Whether anything but an opening transition is in the scene so far.
        let mut substantial = false;
        let mut after_transition = false;
        for paragraph in document.content.paragraphs {
            let is_heading = paragraph.style_id == heading;
            let starts_scene = if is_heading { substantial } else { after_transition && substantial };
            if starts_scene {
                scenes.push(std::mem::replace(&mut current, blank("")));
                substantial = false;
            }
            if is_heading && current.title.is_empty() {
                let text: String = paragraph
                    .content
                    .iter()
                    .filter_map(|c| match c {
                        InlineContent::Text(run) => Some(run.text.as_str()),
                        _ => None,
                    })
                    .collect();
                current.title = text.trim().to_string();
            }
            let is_transition = paragraph.style_id == transition;
            // A transition that opens a scene (FADE IN:) is not yet a scene's content.
            let opening_transition = is_transition && current.content.paragraphs.is_empty();
            substantial = substantial || !opening_transition;
            after_transition = is_transition && substantial;
            current.content.paragraphs.push(paragraph);
        }
        scenes.push(current);
        // The document's own title and synopsis go with its first scene.
        if let Some(first) = scenes.first_mut() {
            if !document.title.trim().is_empty() {
                first.content.paragraphs.insert(
                    0,
                    RichParagraph { parallel: false,
                        style_id: script_style_id(ElementKind::Act).into(),
                        content: vec![InlineContent::Text(TextRun::plain(document.title.trim()))],
                    },
                );
            }
            first.synopsis = document.synopsis;
        }
        out.extend(scenes);
    }
    out
}

/// What an individual format importer hands back before the shared wrap-up.
#[derive(Default)]
pub(crate) struct Parsed {
    pub title: Option<String>,
    pub author: Option<String>,
    pub contact: Option<String>,
    pub draft_date: Option<String>,
    pub documents: Vec<ImportedDocument>,
    pub images: Vec<ImportedImage>,
    pub styles: Vec<SourceStyle>,
}

/// Collects warnings, counting repeats so a 40-footnote file yields one line.
#[derive(Default)]
pub(crate) struct Notes {
    counted: Vec<(&'static str, usize)>,
    said: Vec<String>,
}

impl Notes {
    /// Something of this kind was set aside `count` times ("footnote").
    pub(crate) fn dropped(&mut self, noun: &'static str, count: usize) {
        if count == 0 {
            return;
        }
        match self.counted.iter_mut().find(|(n, _)| *n == noun) {
            Some((_, total)) => *total += count,
            None => self.counted.push((noun, count)),
        }
    }

    /// A one-off remark.
    pub(crate) fn say(&mut self, message: impl Into<String>) {
        let message = message.into();
        if !self.said.contains(&message) {
            self.said.push(message);
        }
    }

    fn encoding(&mut self, how: encoding::Decoded) {
        if how == encoding::Decoded::Windows1252 {
            self.say("The file is not valid UTF-8, so it was read as Windows-1252; check accented letters and quotes");
        }
    }

    fn finish(self) -> Vec<String> {
        let mut out: Vec<String> = self
            .counted
            .into_iter()
            .map(|(noun, count)| {
                let plural = if count == 1 { "" } else { "s" };
                format!("{count} {noun}{plural} not imported")
            })
            .collect();
        out.extend(self.said);
        out
    }
}

#[cfg(test)]
mod tests;
