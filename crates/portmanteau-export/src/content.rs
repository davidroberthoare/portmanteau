use super::*;

/// One exportable section of the manuscript.
pub(crate) struct Section<'a> {
    pub(crate) doc: &'a Document,
    pub(crate) heading: String,
}

/// Whether a compiled document starts on a fresh page.
///
/// Prose chapters always do. Script documents follow the trade convention:
/// scenes run straight on from each other, and a new page starts only at a
/// chapter-level document (an episode or an act). Every writer asks this one
/// question, so the formats cannot disagree.
/// The writer's contact details, one non-empty line each (the Project page's
/// Contact box). A prose title page prints them small at the foot.
pub(crate) fn contact_lines(project: &Project) -> Vec<&str> {
    project.contact.lines().map(str::trim).filter(|line| !line.is_empty()).collect()
}

pub(crate) fn starts_new_page(doc: &Document) -> bool {
    !doc.medium.is_script() || doc.kind == DocKind::Chapter
}

/// A link as a writer's format may carry it, made safe to place in an HTML
/// attribute or a Markdown destination: `http` and `https` addresses only, with every
/// character that could end the attribute or start markup (quotes, angle
/// brackets, spaces, control characters, backslashes, anything non-ASCII)
/// percent-encoded. A `note:` link points inside the project and means nothing
/// outside it, so its text prints plain; anything else (a `javascript:`
/// address in a file from elsewhere, say) is never written out as a link.
pub(crate) fn export_href(link: &str) -> Option<String> {
    let link = link.trim();
    let lower = link.to_ascii_lowercase();
    if !["http://", "https://"].iter().any(|scheme| lower.starts_with(scheme)) {
        return None;
    }
    let mut out = String::with_capacity(link.len());
    for byte in link.bytes() {
        let keep = byte.is_ascii_alphanumeric()
            || b"-._~:/?#[]@!$&*+,;=%".contains(&byte);
        if keep {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    Some(out)
}

/// `FADE IN:` opens a script flush left; every other transition is a
/// right-hand cue. The text is the writer's own; only its alignment is
/// chosen, and every writer asks here so none of them right-aligns the opening.
pub(crate) fn opens_script(kind: ElementKind, text: &str) -> bool {
    kind == ElementKind::Transition && text.trim_start().to_uppercase().starts_with("FADE IN")
}

/// The transition style, left-aligned, for an opening `FADE IN:`.
pub(crate) fn opening_transition_style(transition: &ElementStyle) -> ElementStyle {
    ElementStyle {
        align: Alignment::Left,
        ..transition.clone()
    }
}

pub(crate) fn rich_document_has_images(document: &RichDocument) -> bool {
    document.paragraphs.iter().any(|paragraph| paragraph.has_image())
}

pub(crate) fn manuscript_sections<'a>(project: &'a Project, settings: &ExportSettings) -> Vec<Section<'a>> {
    project
        .compile_plan(settings)
        .included
        .into_iter()
        .filter(|d| !matches!(d.kind, DocKind::FrontMatter | DocKind::BackMatter))
        .map(|doc| Section {
            heading: doc.display_title(),
            doc,
        })
        .collect()
}

/// The look of one script element in `doc`: the project's style, unless this
/// format's own settings deliberately differ from it. Every writer asks here.
pub(crate) fn script_format(
    project: &Project,
    doc: &Document,
    settings: &ExportSettings,
    kind: ElementKind,
) -> ElementStyle {
    let sheet = project.style_sheet_for(doc);
    sheet
        .style(portmanteau_core::rich_text::script_style_id(kind))
        .map(|style| project.paragraph_format_for(style, &settings.styles))
        .unwrap_or_else(|| settings.styles.style_for_kind(kind).clone())
}

pub(crate) fn screenplay_blocks(project: &Project, doc: &Document) -> Vec<Block> {
    let sheet = project.style_sheet_for(doc);
    doc.content.to_script_blocks(&sheet)
}

/// One prose paragraph after its stylesheet has been resolved for output.
/// Paragraphs stay separate here rather than being flattened into one string:
/// the rich model's styles, inline marks and hard breaks all need to survive.
pub(crate) struct ProseParagraph {
    pub(crate) format: ElementStyle,
    pub(crate) content: Vec<InlineContent>,
    pub(crate) heading: bool,
    pub(crate) uppercase: bool,
    /// Which paragraph of the source document this is, so a laid-out line can
    /// point back at the text it came from. `None` for generated text
    /// (synopsis and note blocks).
    pub(crate) index: Option<usize>,
    /// True on a picture whose caption follows as the next paragraph, so a
    /// writer can keep the two on one page.
    pub(crate) captioned: bool,
    /// True on the generated caption of a picture that text wraps around: the
    /// PDF and web writers set that caption inside the picture's own box, so
    /// they skip this paragraph; the others print it as an ordinary line.
    pub(crate) float_caption: bool,
    /// On the text of a footnote in an HTML or EPUB chapter: the element id it
    /// carries and its number, so the marker in the text can link to it.
    pub(crate) note: Option<(String, usize)>,
    /// A box drawn round the whole paragraph.
    pub(crate) boxed: bool,
    /// The first letter is set large, sunk into the first lines.
    pub(crate) drop_cap: bool,
    /// Sits beside the paragraph before it, in a second column.
    pub(crate) parallel: bool,
}

/// A paragraph on its own, or two set side by side.
pub(crate) enum Prose {
    One(ProseParagraph),
    Pair(ProseParagraph, ProseParagraph),
}

/// `prose_paragraphs` with each "beside the previous" paragraph joined to the
/// one before it. A paragraph with a picture, or one that already has a partner,
/// stands alone.
pub(crate) fn prose_groups(project: &Project, doc: &Document, settings: &ExportSettings) -> Vec<Prose> {
    let mut out: Vec<Prose> = Vec::new();
    for paragraph in prose_paragraphs(project, doc, settings) {
        let joins = paragraph.parallel
            && paragraph.standalone_image().is_none()
            && matches!(out.last(), Some(Prose::One(a)) if !a.parallel && a.standalone_image().is_none() && !a.float_caption);
        if joins {
            if let Some(Prose::One(a)) = out.pop() {
                out.push(Prose::Pair(a, paragraph));
            }
        } else {
            out.push(Prose::One(paragraph));
        }
    }
    out
}

impl ProseParagraph {
    /// Text for plain formats: a hard break remains a newline.
    pub(crate) fn plain_text(&self) -> String {
        self.content
            .iter()
            .map(|item| match item {
                InlineContent::Text(run) => self.transform(&run.text),
                InlineContent::HardBreak => "\n".to_owned(),
                InlineContent::Note(_) => String::new(),
                InlineContent::Image(image) if image.alt_text.is_empty() => {
                    "[Image]".to_owned()
                }
                InlineContent::Image(image) => {
                    format!("[Image: {}]", self.transform(&image.alt_text))
                }
            })
            .collect()
    }

    pub(crate) fn transform(&self, text: &str) -> String {
        if self.uppercase {
            text.to_uppercase()
        } else {
            text.to_owned()
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        !self
            .content
            .iter()
            .any(|item| match item {
                InlineContent::Text(run) => !run.text.trim().is_empty(),
                InlineContent::Image(_) => true,
                InlineContent::HardBreak | InlineContent::Note(_) => false,
            })
    }
}

/// Resolve a paragraph style for output. A format's saved element style wins
/// only when it deliberately differs from the project style; otherwise the
/// project stylesheet is authoritative, so an appearance edit reaches every
/// writer even before the Compile screen has saved a per-format copy.
pub(crate) fn prose_style(
    project: &Project,
    settings: &ExportSettings,
    style: Option<&ParagraphStyle>,
) -> ElementStyle {
    let Some(style) = style else {
        return settings.styles.body.clone();
    };
    let mut format = project.paragraph_format_for(style, &settings.styles);
    if format.font.trim().is_empty() {
        format.font = settings.styles.body.font.clone();
    }
    if format.font.trim().is_empty() {
        format.font = settings.font.clone();
    }
    format
}

/// Every visible paragraph of a prose document, in order, with its effective
/// output style. This is the single reading path the prose writers share.
pub(crate) fn prose_paragraphs(
    project: &Project,
    doc: &Document,
    settings: &ExportSettings,
) -> Vec<ProseParagraph> {
    let paragraphs = prose_paragraphs_without_notes(project, doc, settings);
    // The PDF sets footnotes itself, at the foot of the page, and so receives the
    // notes as they are; every other format (and the PDF's endnote option) gets
    // them as endnotes.
    if settings.kind == ExportKind::Pdf && settings.notes_at == NotesAt::FootOfPage {
        return paragraphs;
    }
    endnotes(project, doc, settings, paragraphs)
}

/// Superscript digits for a note number (the fonts the writers use carry them,
/// so a note mark is plain text in every format).
pub(crate) fn superscript(number: usize) -> String {
    const DIGITS: [char; 10] = ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'];
    number.to_string().chars().filter_map(|c| c.to_digit(10)).map(|d| DIGITS[d as usize]).collect()
}

/// Notes print as endnotes at the end of their chapter, numbered from 1 in
/// each. Each marker in the text becomes its superscript number, and a
/// "Notes" heading with one line per note follows the chapter's last paragraph.
/// (Every prose writer reads paragraphs through here, so every format agrees.)
fn endnotes(
    project: &Project,
    doc: &Document,
    settings: &ExportSettings,
    mut paragraphs: Vec<ProseParagraph>,
) -> Vec<ProseParagraph> {
    let web = matches!(settings.kind, ExportKind::Html | ExportKind::Epub);
    let mut entries: Vec<(usize, String)> = Vec::new();
    for paragraph in &mut paragraphs {
        for item in &mut paragraph.content {
            if let InlineContent::Note(note) = item {
                let number = entries.len() + 1;
                entries.push((number, note.text()));
                *item = if web {
                    // A numbered link to the note's <aside> (see `html_runs`).
                    let mut marker = TextRun::plain(number.to_string());
                    marker.link = Some(format!("#fn-{}-{number}", doc.id));
                    InlineContent::Text(marker)
                } else {
                    InlineContent::Text(TextRun::plain(superscript(number)))
                };
            }
        }
    }
    if entries.is_empty() {
        return paragraphs;
    }
    let sheet = project.style_sheet_for(doc);
    let body = prose_style(project, settings, sheet.style("body"));
    let heading = ElementStyle {
        bold: true,
        before: 18.0,
        after: 6.0,
        first_line_indent: 0.0,
        ..body.clone()
    };
    let line = ElementStyle {
        size: (body.size * 0.9).max(7.0),
        first_line_indent: 0.0,
        before: 0.0,
        after: 3.0,
        ..body.clone()
    };
    let make = |format: ElementStyle, text: String, heading: bool| ProseParagraph {
        format,
        content: vec![InlineContent::Text(TextRun::plain(text))],
        heading,
        uppercase: false,
        index: None,
        captioned: false,
        float_caption: false,
        note: None,
        boxed: false,
        drop_cap: false,
        parallel: false,
    };
    paragraphs.push(make(heading, "Notes".into(), false));
    for (number, text) in entries {
        let text = text.replace('\n', " ");
        if web {
            // HTML and EPUB: the note is an <aside> the marker links to (readers
            // show it as a popup); the number is its link back.
            let mut note = make(line.clone(), text, false);
            note.note = Some((format!("fn-{}-{number}", doc.id), number));
            paragraphs.push(note);
        } else {
            paragraphs.push(make(line.clone(), format!("{} {text}", superscript(number)), false));
        }
    }
    paragraphs
}

fn prose_paragraphs_without_notes(
    project: &Project,
    doc: &Document,
    settings: &ExportSettings,
) -> Vec<ProseParagraph> {
    let sheet = project.style_sheet_for(doc);
    doc.content
        .paragraphs
        .iter()
        .enumerate()
        .flat_map(|(index, paragraph)| {
            let style = sheet.style(&paragraph.style_id);
            let format = prose_style(project, settings, style);
            let name = style
                .map(|style| style.name.to_ascii_lowercase())
                .unwrap_or_default();
            let heading = paragraph.style_id == "chapter-heading" || name.contains("heading");
            let uppercase = format.uppercase;
            let mut content = paragraph.content.clone();
            if !settings.include_hyperlinks {
                // The writer chose not to carry links: every writer then sees plain text.
                for item in &mut content {
                    if let InlineContent::Text(run) = item {
                        run.link = None;
                    }
                }
            }
            let caption = paragraph
                .content
                .iter()
                .find_map(|item| match item {
                    InlineContent::Image(image) if !image.caption.trim().is_empty() => {
                        Some(image.caption.trim().to_owned())
                    }
                    _ => None,
                });
            let mut resolved = ProseParagraph {
                format,
                content,
                heading,
                uppercase,
                index: Some(index),
                captioned: false,
                float_caption: false,
                note: None,
                boxed: paragraph.border,
                drop_cap: paragraph.drop_cap,
                parallel: paragraph.parallel,
            };
            if resolved.is_empty() {
                return Vec::new();
            }
            let mut out = Vec::new();
            if let (Some(caption), true) = (caption, resolved.standalone_image().is_some()) {
                resolved.captioned = !resolved.standalone_image().is_some_and(|i| i.wrap && i.align != PictureAlign::Center);
                let style = ElementStyle {
                    size: (resolved.format.size * 0.9).max(7.0),
                    italic: true,
                    align: Alignment::Center,
                    indent: resolved.format.indent,
                    right_indent: resolved.format.right_indent,
                    first_line_indent: 0.0,
                    before: 2.0,
                    ..resolved.format.clone()
                };
                let caption = ProseParagraph {
                    format: style,
                    content: vec![InlineContent::Text(TextRun::plain(caption))],
                    heading: false,
                    uppercase: resolved.uppercase,
                    index: resolved.index,
                    captioned: false,
                    float_caption: resolved
                        .standalone_image()
                        .is_some_and(|image| image.wrap && image.align != PictureAlign::Center),
                    note: None,
                    boxed: false,
                    drop_cap: false,
                    parallel: false,
                };
                out.push(resolved);
                out.push(caption);
            } else {
                out.push(resolved);
            }
            out
        })
        .collect()
}

pub(crate) fn front_matter<'a>(project: &'a Project, settings: &ExportSettings) -> Vec<&'a Document> {
    project
        .compile_plan(settings)
        .included
        .into_iter()
        .filter(|d| d.kind == DocKind::FrontMatter)
        .collect()
}

/// How many front-matter documents come before the Contents: 0 puts it right
/// after the title page, otherwise it follows the document `toc_after` names.
pub(crate) fn toc_slot(project: &Project, settings: &ExportSettings) -> usize {
    let Some(after) = settings.toc_after.as_deref() else { return 0 };
    front_matter(project, settings)
        .iter()
        .position(|doc| doc.id == after)
        .map_or(0, |index| index + 1)
}

pub(crate) fn back_matter<'a>(project: &'a Project, settings: &ExportSettings) -> Vec<&'a Document> {
    project
        .compile_plan(settings)
        .included
        .into_iter()
        .filter(|d| d.kind == DocKind::BackMatter)
        .collect()
}

/// The number a chapter carries: how many chapter-level sections come up to
/// and including `index`. Scenes and other sections do not count.
pub(crate) fn chapter_ordinal(sections: &[Section], index: usize) -> usize {
    sections
        .iter()
        .take(index + 1)
        .filter(|section| section.doc.kind == DocKind::Chapter)
        .count()
}

/// The heading a section prints: "Chapter N" for a chapter when numbering is
/// on, otherwise the document's own title. Empty for an untitled document with
/// no numbering: the writers then print no heading at all rather than a blank one.
pub(crate) fn section_title(sections: &[Section], index: usize, settings: &ExportSettings) -> String {
    let doc = sections[index].doc;
    if !doc.show_title {
        return String::new();
    }
    if settings.include_chapter_numbers && doc.kind == DocKind::Chapter {
        format!("Chapter {}", chapter_ordinal(sections, index))
    } else {
        doc.title.trim().to_owned()
    }
}

/// Where a title is needed (a Contents entry, a reader's menu, a PDF outline):
/// the heading, or "Untitled chapter" and the like when there is none.
pub(crate) fn section_label(sections: &[Section], index: usize, settings: &ExportSettings) -> String {
    let title = section_title(sections, index, settings);
    if title.is_empty() {
        sections[index].doc.display_title()
    } else {
        title
    }
}

/// The entries of a Contents list: one title per compiled section, numbered
/// the way the chapter headings are. Writers that cannot know page numbers
/// (DOCX, plain text) print this as a simple list.
pub(crate) fn contents_entries(project: &Project, settings: &ExportSettings) -> Vec<String> {
    let sections = manuscript_sections(project, settings);
    contents_items(&sections, settings).into_iter().map(|(_, label)| label).collect()
}

/// The sections the Contents lists, as (section index, entry text): documents
/// the writer left out of the Contents are skipped, and the wording follows
/// the Contents settings. Every writer's Contents comes from here.
pub(crate) fn contents_items(sections: &[Section], settings: &ExportSettings) -> Vec<(usize, String)> {
    let mut number = 0;
    let mut out = Vec::new();
    for (index, section) in sections.iter().enumerate() {
        if !section.doc.list_in_contents {
            continue;
        }
        number += 1;
        let label = match settings.toc_entries {
            TocEntries::Headings => section_label(sections, index, settings),
            TocEntries::Titles => section.doc.display_title(),
            TocEntries::Numbered => format!("{number}. {}", section.doc.display_title()),
        };
        out.push((index, label));
    }
    out
}

/// Running scene numbers across one script compile. One implementation so
/// every writer numbers the same scenes the same way ("1   EXT. HARBOUR").
#[derive(Default)]
pub(crate) struct SceneNumbers {
    seen: u32,
}

impl SceneNumbers {
    /// `text` for a script element, prefixed with the next scene number when
    /// it is a scene heading and numbering is on. The gap is non-breaking so
    /// HTML keeps it.
    pub(crate) fn apply(&mut self, kind: ElementKind, text: String, enabled: bool) -> String {
        if enabled && kind == ElementKind::SceneHeading {
            self.seen += 1;
            format!("{}\u{a0}\u{a0}\u{a0}{}", self.seen, text)
        } else {
            text
        }
    }
}
