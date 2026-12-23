//! Markup and CSS shared by the two web-based writers, HTML and EPUB.
//!
//! The rule for this module: every visual decision comes from an
//! `ElementStyle` (font, size, leading, indents, spacing, alignment) or from
//! the resolved page margins. Nothing here owns a size, indent or margin of its
//! own, so changing a style in Compile changes the output.
//!
//! Layout of a generated stylesheet, in order:
//!   1. the page (body) and, for HTML, the centred text column;
//!   2. headings, the title page and the other fixed furniture;
//!   3. one class per script element (`.script-dialogue`, …);
//!   4. one class per distinct prose paragraph format (`.p1`, `.p2`, …).

use crate::{prose_groups, Prose};
use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum WebTarget {
    /// One scrolling page, opened in a browser or printed.
    Html,
    /// Reflowable pages inside an EPUB package.
    Epub,
}

const INK: &str = "#1b1b1b";
const HTML_PAPER: &str = "#fbf8f1";

// ---------------------------------------------------------------------------
// Styles -> CSS
// ---------------------------------------------------------------------------

/// CSS keyword for an element's paragraph alignment.
pub(crate) fn css_align(align: Alignment) -> &'static str {
    match align {
        Alignment::Left => "left",
        Alignment::Center => "center",
        Alignment::Right => "right",
        Alignment::Justify => "justify",
    }
}

/// A CSS font stack. The bundled Liberation face is the explicit fallback so
/// an EPUB looks the same whether or not the reader has the named family.
pub(crate) fn css_font_family(family: &str) -> String {
    // Font names are stored data and end up inside a CSS string inside a
    // <style> element, so keep only characters a family name really uses. This
    // closes quotes, backslashes and `</style>` breakouts at the source.
    let safe: String = family
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.'))
        .collect();
    let safe = safe.trim().to_string();
    let lower = safe.to_ascii_lowercase();
    let (generic, bundled) = if font_is_mono(&lower) {
        ("monospace", "Liberation Mono")
    } else if lower.contains("sans") || lower.contains("helvetica") || lower.contains("arial") {
        ("sans-serif", "Liberation Sans")
    } else {
        ("serif", "Liberation Serif")
    };
    if safe.is_empty() || safe.eq_ignore_ascii_case(bundled) {
        format!("\"{bundled}\", {generic}")
    } else {
        format!("\"{safe}\", \"{bundled}\", {generic}")
    }
}

pub(crate) fn font_is_mono(family: &str) -> bool {
    let family = family.to_ascii_lowercase();
    family.contains("courier") || family.contains("mono")
}

/// The typeface half of a style: family, size, leading and slant.
pub(crate) fn text_declarations(style: &ElementStyle, fallback_font: &str) -> String {
    let family = if style.font.trim().is_empty() {
        fallback_font
    } else {
        style.font.as_str()
    };
    let mut out = format!(
        "font-family: {}; font-size: {:.1}pt; line-height: {:.2};",
        css_font_family(family),
        style.size.max(8.0),
        style.leading.max(1.0),
    );
    out.push_str(if style.bold { " font-weight: bold;" } else { " font-weight: normal;" });
    if style.uppercase {
        out.push_str(" text-transform: uppercase;");
    }
    if style.italic {
        out.push_str(" font-style: italic;");
    }
    match (style.underline, style.strikethrough) {
        (true, true) => out.push_str(" text-decoration: underline line-through;"),
        (true, false) => out.push_str(" text-decoration: underline;"),
        (false, true) => out.push_str(" text-decoration: line-through;"),
        (false, false) => {}
    }
    out
}

/// The paragraph half of a style: alignment, indents and spacing.
///
/// `before`/`after` map to `margin-top`/`margin-bottom`. CSS collapses
/// adjacent vertical margins (the larger wins) where a word processor adds
/// them; that is the one place the web output can differ from DOCX/PDF.
pub(crate) fn paragraph_declarations(style: &ElementStyle) -> String {
    format!(
        "text-align: {}; margin: {:.1}pt {:.1}pt {:.1}pt {:.1}pt; text-indent: {:.1}pt;{}",
        css_align(style.align),
        style.before.max(0.0),
        style.right_indent.max(0.0) - outset(style, style.border_right),
        style.after.max(0.0),
        style.indent.max(0.0) - outset(style, style.border_left),
        // A drop cap takes the place of the first-line indent.
        if style.drop_cap { 0.0 } else { style.first_line_indent },
        border_declarations(style, |v| format!("{v:.2}pt")),
    )
}

/// How far a ruled left or right side reaches outside the indent, so the text
/// stays where the indent puts it (as in Word and the PDF).
fn outset(style: &ElementStyle, ruled: bool) -> f32 {
    if ruled {
        style.border_padding.max(0.0) + style.border_width.max(0.0)
    } else {
        0.0
    }
}

/// Side indents as shares of the text column, to follow `declarations` in a
/// rule. Fixed points would leave a few letters a line on a small screen;
/// shares keep the printed page's proportions at any width.
fn proportional_indents(style: &ElementStyle, column: f32) -> String {
    let share = |indent: f32, ruled: bool| (indent.max(0.0) - outset(style, ruled)) / column * 100.0;
    format!(
        " margin-left: {:.2}%; margin-right: {:.2}%;",
        share(style.indent, style.border_left),
        share(style.right_indent, style.border_right),
    )
}

/// The ruled sides and the room inside them; `length` writes a point value.
fn border_declarations(style: &ElementStyle, length: impl Fn(f32) -> String) -> String {
    [
        ("top", style.border_top),
        ("right", style.border_right),
        ("bottom", style.border_bottom),
        ("left", style.border_left),
    ]
    .into_iter()
    .filter(|(_, on)| *on)
    .map(|(side, _)| {
        format!(
            " border-{side}: {} solid currentColor; padding-{side}: {};",
            length(style.border_width.max(0.0)),
            length(style.border_padding.max(0.0))
        )
    })
    .collect()
}

/// The one place a whole `ElementStyle` becomes CSS declarations.
pub(crate) fn declarations(style: &ElementStyle, fallback_font: &str) -> String {
    format!(
        "{} {}",
        text_declarations(style, fallback_font),
        paragraph_declarations(style)
    )
}

/// Collects the distinct paragraph formats a document uses and gives each one
/// a class, so the markup stays clean (`<p class="p2">`) and the CSS is
/// generated in one place.
#[derive(Default)]
pub(crate) struct ParagraphClasses {
    pub(crate) pictures: PictureMode,
    rules: Vec<String>,
    /// Scene numbering runs across every script document in the compile.
    scenes: SceneNumbers,
}

/// How a picture in the text reaches the page.
#[derive(Default)]
pub(crate) enum PictureMode {
    /// Print the `[Image]` placeholder.
    #[default]
    Placeholder,
    /// Embed in the markup as a `data:` address (single-file HTML).
    Embedded(Option<PathBuf>),
    /// Refer to files the package carries (EPUB): `images/<name>`.
    Packaged {
        root: Option<PathBuf>,
        files: Vec<(String, std::sync::Arc<LoadedPicture>)>,
    },
}

impl ParagraphClasses {
    /// Whether this writer draws pictures at all (rather than placeholders).
    fn draws_pictures(&self) -> bool {
        !matches!(self.pictures, PictureMode::Placeholder)
    }

    /// `<img>` markup for a picture, or `None` when it cannot be shown.
    fn picture_markup(&mut self, image: &ImageObject) -> Option<String> {
        let (root, packaged) = match &self.pictures {
            PictureMode::Placeholder => return None,
            PictureMode::Embedded(root) => (root.clone(), false),
            PictureMode::Packaged { root, .. } => (root.clone(), true),
        };
        let picture = load_picture(root.as_deref(), &image.asset_id)?;
        let source = if packaged {
            let PictureMode::Packaged { files, .. } = &mut self.pictures else { return None };
            let name = match files.iter().position(|(_, known)| std::sync::Arc::ptr_eq(known, &picture) || known.bytes == picture.bytes) {
                Some(i) => files[i].0.clone(),
                None => {
                    let name = format!("img{}.{}", files.len() + 1, picture.ext);
                    files.push((name.clone(), picture.clone()));
                    name
                }
            };
            format!("images/{name}")
        } else {
            format!("data:{};base64,{}", picture.media, base64(&picture.bytes))
        };
        let size = match (image.width, image.height) {
            (Some(w), Some(h)) if w > 0.0 && h > 0.0 => format!("width:{w:.0}pt;height:auto;"),
            (Some(w), _) if w > 0.0 => format!("width:{w:.0}pt;height:auto;"),
            (_, Some(h)) if h > 0.0 => format!("height:{h:.0}pt;width:auto;"),
            _ => String::new(),
        };
        Some(format!(
            "<img src=\"{}\" alt=\"{}\" style=\"{size}max-width:100%\"/>",
            html_escape(&source),
            html_escape(&image.alt_text)
        ))
    }

    pub(crate) fn class_for(&mut self, style: &ElementStyle, fallback_font: &str) -> String {
        let rule = declarations(style, fallback_font);
        let index = match self.rules.iter().position(|known| *known == rule) {
            Some(index) => index,
            None => {
                self.rules.push(rule);
                self.rules.len() - 1
            }
        };
        format!("p{}", index + 1)
    }

    fn css(&self) -> String {
        self.rules
            .iter()
            .enumerate()
            .map(|(index, rule)| format!(".p{} {{ {rule} }}\n", index + 1))
            .collect()
    }
}

/// CSS class for a screenplay element. Exhaustive on purpose: adding an
/// `ElementKind` must be a compile error here, not a silently unstyled class.
pub(crate) fn script_class(kind: ElementKind) -> &'static str {
    match kind {
        ElementKind::SceneHeading => "script-scene-heading",
        ElementKind::Action => "script-action",
        ElementKind::Character => "script-character",
        ElementKind::Parenthetical => "script-parenthetical",
        ElementKind::Dialogue => "script-dialogue",
        ElementKind::Transition => "script-transition",
        ElementKind::Shot => "script-shot",
        ElementKind::Act => "script-act",
        ElementKind::Scene => "script-scene",
        ElementKind::StageDirection => "script-stage-direction",
        ElementKind::Lyric => "script-lyric",
        ElementKind::General => "script-general",
        ElementKind::Extension => "script-extension",
        ElementKind::Intercut => "script-intercut",
        ElementKind::Subheading => "script-subheading",
    }
}

pub(crate) const ALL_KINDS: [ElementKind; 15] = [
    ElementKind::SceneHeading,
    ElementKind::Action,
    ElementKind::Character,
    ElementKind::Parenthetical,
    ElementKind::Dialogue,
    ElementKind::Transition,
    ElementKind::Shot,
    ElementKind::Act,
    ElementKind::Scene,
    ElementKind::StageDirection,
    ElementKind::Lyric,
    ElementKind::General,
    ElementKind::Extension,
    ElementKind::Intercut,
    ElementKind::Subheading,
];

/// The whole stylesheet for a web target (without EPUB `@font-face` rules; the
/// EPUB writer prepends those for the faces it actually embeds).
pub(crate) fn stylesheet(
    project: &Project,
    settings: &ExportSettings,
    target: WebTarget,
    paragraphs: &ParagraphClasses,
) -> String {
    let st = &settings.styles;
    let serif = "Liberation Serif";
    let mono = "Courier New";
    let margins = page_margins(project, settings);
    let (paper_width, _) = paper_pt(settings);
    let mut css = String::new();

    // 1. The page.
    match target {
        WebTarget::Epub => {
            // A reflowable book has no fixed page, so the side margins are the
            // same fraction of the width the writer chose on the paper.
            css.push_str(&format!(
                "body {{ margin: 0 {:.2}% 0 {:.2}%; color: {INK}; {} }}\n",
                margins.right / paper_width * 100.0,
                margins.left / paper_width * 100.0,
                text_declarations(&st.body, serif),
            ));
        }
        WebTarget::Html => {
            css.push_str(&format!(
                "body {{ margin: 0; background: {HTML_PAPER}; color: {INK}; }}\n\
                 .page {{ box-sizing: content-box; max-width: {:.1}pt; margin: {:.1}pt auto {:.1}pt; padding: 0 1rem; }}\n",
                paper_width - margins.left - margins.right,
                margins.top,
                margins.bottom,
            ));
        }
    }

    // Script elements are indented in shares of the column in a reflowable book.
    let column = paper_width - margins.left - margins.right;
    let indents = |style: &ElementStyle| match target {
        WebTarget::Epub if column > 0.0 => proportional_indents(style, column),
        _ => String::new(),
    };

    // 2. Headings and the title page.
    css.push_str(&format!(".heading {{ {} clear: both; }}\n", declarations(&st.chapter_heading, serif)));
    css.push_str(".chapter { break-before: page; page-break-before: always; }\n");
    if project.compile_plan(settings).kind.is_script() {
        // The script cover: its own lines carry the space above them, and the
        // script starts on the next page even when its first document runs on.
        css.push_str(".title-page { break-after: page; page-break-after: always; }\n");
        for line in script_cover_lines(project, settings) {
            let class = cover_class(line.role);
            let style = ElementStyle { before: 0.0, ..line.style.clone() };
            let rule = format!(".title-page .{class} {{ {}{} }}\n", declarations(&style, mono), indents(&style));
            if !css.contains(&rule) {
                css.push_str(&rule);
            }
        }
    } else {
    css.push_str(&format!(
        ".title-page {{ margin-top: {:.1}pt; }}\n.title-page .title {{ {} font-weight: bold; }}\n",
        title_drop_pt(project, settings),
        declarations(&st.title_page_title, serif)
    ));
    css.push_str(&format!(".title-page .subtitle {{ {} }}\n", declarations(&st.title_page_subtitle, serif)));
    css.push_str(&format!(".title-page .byline {{ {} }}\n", declarations(&st.title_page_author, serif)));
    css.push_str(".title-page .imprint { margin-top: 4em; font-size: .85em; color: #555; text-align: center; }\n");
    css.push_str(".title-page .contact { margin: 0; font-size: .8em; color: #555; text-align: center; text-indent: 0; }\n");
    }
    css.push_str(".noteref { text-decoration: none; }\n.note p { text-indent: 0; font-size: .9em; }\n.note a { text-decoration: none; }\n");
    css.push_str("mark { background: #fff0a0; color: inherit; }\n.parallel { display: flex; gap: 1.5em; align-items: flex-start; }\n.parallel > div { flex: 1 1 0; min-width: 0; }\n.dropcap { display: flow-root; }\n.dropcap::first-letter { float: left; font-size: 3.2em; line-height: .85; padding: 0 .08em 0 0; }\n");
    css.push_str(".toc a { color: inherit; }\n.cover { text-align: center; margin: 0; padding: 0; }\n.cover img { max-width: 100%; }\n");

    // 3. Script elements, one class per kind, straight from the element styles.
    for kind in ALL_KINDS {
        css.push_str(&format!(
            ".{} {{ {}{} }}\n",
            script_class(kind),
            declarations(st.style_for_kind(kind), mono),
            indents(st.style_for_kind(kind))
        ));
    }

    let opening = opening_transition_style(st.style_for_kind(ElementKind::Transition));
    css.push_str(&format!(".script-opening {{ {}{} }}\n", declarations(&opening, mono), indents(&opening)));

    // Dual dialogue: two columns, each with its own narrower indents.
    css.push_str(".dual-dialogue { display: table; width: 100%; table-layout: fixed; }\n");
    css.push_str(".dual-side { display: table-cell; width: 50%; vertical-align: top; padding-right: 1em; }\n");
    css.push_str(".dual-side p { margin-left: 0; margin-right: 0; text-indent: 0; }\n");
    css.push_str(".dual-side .script-character { margin-left: 18%; }\n.dual-side .script-parenthetical { margin-left: 9%; }\n");

    // 4. Prose paragraph formats collected while the body was rendered.
    css.push_str(&paragraphs.css());
    css
}

// ---------------------------------------------------------------------------
// Markup
// ---------------------------------------------------------------------------

pub(crate) fn html_runs(paragraph: &ProseParagraph) -> String {
    let mut out = String::new();
    for item in &paragraph.content {
        match item {
            InlineContent::Text(run) => {
                let mut text = html_escape(&paragraph.transform(&run.text));
                if run.marks.contains(&InlineMark::Italic) {
                    text = format!("<em>{text}</em>");
                }
                if run.marks.contains(&InlineMark::Bold) {
                    text = format!("<strong>{text}</strong>");
                }
                if run.marks.contains(&InlineMark::Underline) {
                    text = format!("<u>{text}</u>");
                }
                if run.marks.contains(&InlineMark::Strikethrough) {
                    text = format!("<s>{text}</s>");
                }
                if run.marks.contains(&InlineMark::Highlight) {
                    text = format!("<mark>{text}</mark>");
                }
                // A footnote marker: a numbered link to the note's <aside> (EPUB readers
                // open it as a popup); the note links back.
                if let Some(target) = run.link.as_deref().and_then(|l| l.strip_prefix("#fn-")) {
                    out.push_str(&format!(
                        "<a class=\"noteref\" epub:type=\"noteref\" href=\"#fn-{t}\" id=\"fnref-{t}\"><sup>{}</sup></a>",
                        html_escape(&run.text),
                        t = html_escape(target)
                    ));
                    continue;
                }
                if let Some(href) = run.link.as_deref().and_then(export_href) {
                    // `href` has no quote, angle bracket or space left in it; `&` still needs escaping.
                    text = format!("<a href=\"{}\">{text}</a>", html_escape(&href));
                }
                out.push_str(&text);
            }
            InlineContent::Note(_) => {}
            InlineContent::HardBreak => out.push_str("<br/>"),
            InlineContent::Image(image) if image.alt_text.is_empty() => out.push_str("[Image]"),
            InlineContent::Image(image) => out.push_str(&html_escape(&format!(
                "[Image: {}]",
                paragraph.transform(&image.alt_text)
            ))),
        }
    }
    out
}

/// One prose paragraph as a `<p>` (or `<h2>` for a heading style).
pub(crate) fn html_prose_paragraph(
    paragraph: &ProseParagraph,
    classes: &mut ParagraphClasses,
    fallback_font: &str,
) -> String {
    let class = classes.class_for(&paragraph.format, fallback_font);
    if paragraph.float_caption && classes.draws_pictures() {
        // Printed inside the figure that holds its picture.
        return String::new();
    }
    if let Some((image, img)) = paragraph
        .standalone_image()
        .and_then(|image| classes.picture_markup(image).map(|markup| (image, markup)))
    {
        if image.wrap && image.align != PictureAlign::Center {
            let side = if image.align == PictureAlign::Left { "left" } else { "right" };
            let pad = image.padding.max(0.0);
            let margin = if image.align == PictureAlign::Left {
                format!("0 {pad:.0}pt {pad:.0}pt 0")
            } else {
                format!("0 0 {pad:.0}pt {pad:.0}pt")
            };
            let caption = if image.caption.trim().is_empty() {
                String::new()
            } else {
                format!(
                    "<figcaption style=\"font-style:italic;font-size:90%;text-align:center\">{}</figcaption>",
                    html_escape(image.caption.trim())
                )
            };
            return format!(
                "<figure style=\"float:{side};margin:{margin};max-width:60%\">{img}{caption}</figure>\n"
            );
        }
        let align = match image.align {
            PictureAlign::Left => "left",
            PictureAlign::Center => "center",
            PictureAlign::Right => "right",
        };
        return format!("<p class=\"{class}\" style=\"text-align:{align};text-indent:0\">{img}</p>\n");
    }
    let runs = html_runs(paragraph);
    if let Some((id, number)) = &paragraph.note {
        let back = id.strip_prefix("fn-").unwrap_or(id);
        return format!(
            "<aside epub:type=\"footnote\" id=\"{id}\" class=\"note\"><p class=\"{class}\"><a href=\"#fnref-{back}\">{number}</a> {runs}</p></aside>\n",
            id = html_escape(id),
            back = html_escape(back)
        );
    }
    let ornament = if paragraph.format.drop_cap { " dropcap" } else { "" };
    if paragraph.heading {
        format!("<h2 class=\"heading {class}{ornament}\">{runs}</h2>\n")
    } else {
        format!("<p class=\"{class}{ornament}\">{runs}</p>\n")
    }
}

/// A screenplay document as classed paragraphs.
pub(crate) fn html_script_blocks(
    project: &Project,
    doc: &Document,
    settings: &ExportSettings,
    scenes: &mut SceneNumbers,
) -> String {
    let blocks = screenplay_blocks(project, doc);
    let mut rendered: Vec<String> = Vec::with_capacity(blocks.len());
    for block in &blocks {
        let text = if script_format(project, doc, settings, block.kind).uppercase {
            block.text.to_uppercase()
        } else {
            block.text.clone()
        };
        let text = scenes.apply(block.kind, text, settings.include_scene_numbers);
        let class = if opens_script(block.kind, &text) {
            format!("{} script-opening", script_class(block.kind))
        } else {
            script_class(block.kind).to_string()
        };
        rendered.push(format!("<p class=\"{class}\">{}</p>\n", html_escape(&text)));
    }
    // Dual dialogue: the two speakers side by side (a two-cell table layout,
    // which every reader understands).
    let pairs = portmanteau_core::script::dual_groups(&blocks);
    let mut out = String::new();
    let mut index = 0;
    while index < rendered.len() {
        if let Some(pair) = pairs.iter().find(|pair| pair.left.start == index) {
            out.push_str("<div class=\"dual-dialogue\"><div class=\"dual-side\">\n");
            out.extend(rendered[pair.left.clone()].iter().map(String::as_str));
            out.push_str("</div><div class=\"dual-side\">\n");
            out.extend(rendered[pair.right.clone()].iter().map(String::as_str));
            out.push_str("</div></div>\n");
            index = pair.right.end;
            continue;
        }
        out.push_str(&rendered[index]);
        index += 1;
    }
    out
}

/// The body of one document's pages: prose paragraphs or script elements.
pub(crate) fn html_document_body(
    project: &Project,
    doc: &Document,
    settings: &ExportSettings,
    classes: &mut ParagraphClasses,
) -> String {
    if doc.medium.is_script() {
        html_script_blocks(project, doc, settings, &mut classes.scenes)
    } else {
        let mut out = String::new();
        for group in prose_groups(project, doc, settings) {
            match group {
                Prose::One(paragraph) => out.push_str(&html_prose_paragraph(&paragraph, classes, &settings.font)),
                Prose::Pair(a, b) => {
                    out.push_str("<div class=\"parallel\"><div>");
                    out.push_str(&html_prose_paragraph(&a, classes, &settings.font));
                    out.push_str("</div><div>");
                    out.push_str(&html_prose_paragraph(&b, classes, &settings.font));
                    out.push_str("</div></div>\n");
                }
            }
        }
        out
    }
}

fn cover_class(role: TitleRole) -> &'static str {
    match role {
        TitleRole::Title => "cover-title",
        TitleRole::Credit => "cover-credit",
        TitleRole::Contact => "cover-contact",
        TitleRole::Draft => "cover-draft",
    }
}

/// The title page block shared by both targets.
pub(crate) fn html_title_page(project: &Project, settings: &ExportSettings) -> String {
    if project.compile_plan(settings).kind.is_script() {
        let mut out = String::from("<div class=\"title-page\">\n");
        for line in script_cover_lines(project, settings) {
            let spacing = if line.style.before > 0.0 {
                format!(" style=\"margin-top: {:.1}pt\"", line.style.before)
            } else {
                String::new()
            };
            out.push_str(&format!(
                "<p class=\"{}\"{spacing}>{}</p>\n",
                cover_class(line.role),
                html_escape(&line.text)
            ));
        }
        out.push_str("</div>\n");
        return out;
    }
    let mut out = String::from("<div class=\"title-page\">\n");
    out.push_str(&format!("<p class=\"title\">{}</p>\n", html_escape(&project.title)));
    if !project.subtitle.trim().is_empty() {
        out.push_str(&format!("<p class=\"subtitle\">{}</p>\n", html_escape(&project.subtitle)));
    }
    if !project.author.trim().is_empty() {
        out.push_str(&format!("<p class=\"byline\">by {}</p>\n", html_escape(&project.author)));
    }
    if !project.genre.trim().is_empty() {
        out.push_str(&format!("<p class=\"imprint\">{}</p>\n", html_escape(&project.genre)));
    }
    for line in contact_lines(project) {
        out.push_str(&format!("<p class=\"contact\">{}</p>\n", html_escape(line)));
    }
    out.push_str("</div>\n");
    out
}

// ---------------------------------------------------------------------------
// Editor styles (the Tauri editor reads these through the `style.css` command)
// ---------------------------------------------------------------------------

/// US Letter, the default paper, in points: the editor page is this wide.
const EDITOR_PAGE_WIDTH_PT: f32 = 612.0;

/// `calc(N * var(--pt))`: every point value scales with the editor's zoom.
fn pt(value: f32) -> String {
    format!("calc({value:.1} * var(--pt))")
}

/// CSS for the editor, from the same style code the HTML writer uses: one rule
/// per paragraph style, scoped as `.pm-editor p[data-style="<id>"]`. Line
/// breaking features that would make the page differ from the PDF are off.
pub fn editor_css(sheet: &StyleSheet) -> String {
    let m = sheet.margins;
    let mut css = format!(
        ".pm-editor {{ width: {w}; box-sizing: border-box; padding: {top} {right} {bottom} {left}; font-kerning: none; font-variant-ligatures: none; }}\n",
        w = pt(EDITOR_PAGE_WIDTH_PT),
        top = pt(m.top),
        right = pt(m.right),
        bottom = pt(m.bottom),
        left = pt(m.left),
    );
    for style in &sheet.styles {
        // A style id is stored data and ends up inside a CSS attribute selector.
        if style.id.is_empty() || !style.id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_')) {
            continue;
        }
        let f = &style.format;
        let family = if f.font.trim().is_empty() { "Liberation Serif" } else { f.font.as_str() };
        let mut rule = format!(
            "font-family: {}; font-size: {}; line-height: {:.2}; font-weight: {}; text-align: {}; margin: {} {} {} {}; text-indent: {};",
            css_font_family(family),
            pt(f.size.max(8.0)),
            f.leading.max(1.0),
            if f.bold { "bold" } else { "normal" },
            css_align(f.align),
            pt(f.before.max(0.0)),
            pt(f.right_indent.max(0.0) - outset(f, f.border_right)),
            pt(f.after.max(0.0)),
            pt(f.indent.max(0.0) - outset(f, f.border_left)),
            pt(if f.drop_cap { 0.0 } else { f.first_line_indent }),
        );
        rule.push_str(&border_declarations(f, pt));
        if f.drop_cap {
            rule.push_str(" display: flow-root;");
        }
        if f.uppercase {
            rule.push_str(" text-transform: uppercase;");
        }
        if f.italic {
            rule.push_str(" font-style: italic;");
        }
        match (f.underline, f.strikethrough) {
            (true, true) => rule.push_str(" text-decoration: underline line-through;"),
            (true, false) => rule.push_str(" text-decoration: underline;"),
            (false, true) => rule.push_str(" text-decoration: line-through;"),
            (false, false) => {}
        }
        css.push_str(&format!(".pm-editor p[data-style=\"{}\"] {{ {rule} }}\n", style.id));
        if f.drop_cap {
            css.push_str(&format!(
                ".pm-editor p[data-style=\"{}\"]::first-letter {{ float: left; font-size: 3.2em; line-height: .85; padding: 0 .08em 0 0; }}\n",
                style.id
            ));
        }
    }
    css
}

#[cfg(test)]
mod editor_css_tests {
    use super::*;

    #[test]
    fn every_style_gets_a_scoped_rule_in_zoomable_points() {
        let sheet = StyleSheet::novel_prose(&ElementStyles::default());
        let css = editor_css(&sheet);
        assert!(css.contains(".pm-editor p[data-style=\"body\"]"));
        assert!(css.contains("calc(612.0 * var(--pt))"));
        assert!(css.contains("font-kerning: none"));
        assert!(!css.contains("pt;"), "no bare point values: {css}");
    }

    #[test]
    fn a_style_id_that_could_break_out_of_the_selector_is_skipped() {
        let mut sheet = StyleSheet::novel_prose(&ElementStyles::default());
        sheet.styles[0].id = "x\"] { } .evil".into();
        let css = editor_css(&sheet);
        assert!(!css.contains("evil"));
    }
}
