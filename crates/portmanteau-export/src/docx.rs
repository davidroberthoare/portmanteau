use crate::docx_comments::{self, end_mark, start_mark};
use crate::{prose_groups, Prose};
use super::*;

pub(crate) fn docx_align(align: Alignment) -> Option<&'static str> {
    match align {
        Alignment::Left => None,
        Alignment::Center => Some("center"),
        Alignment::Right => Some("right"),
        Alignment::Justify => Some("both"),
    }
}

pub(crate) fn docx_text_run(text: &str, properties: &str) -> String {
    // A tab is a Word tab, not a character in the text.
    let content = text
        .split('\t')
        .map(|part| format!("<w:t xml:space=\"preserve\">{}</w:t>", xml_escape(part)))
        .collect::<Vec<_>>()
        .join("<w:tab/>");
    format!("<w:r><w:rPr>{properties}</w:rPr>{content}</w:r>")
}

pub(crate) fn docx_run_properties(
    paragraph: &ProseParagraph,
    marks: &[InlineMark],
    fallback_font: &str,
) -> String {
    let mut properties = String::new();
    let font = if paragraph.format.font.trim().is_empty() {
        fallback_font
    } else {
        &paragraph.format.font
    };
    if !font.trim().is_empty() {
        let font = xml_escape(font);
        properties.push_str(&format!(
            "<w:rFonts w:ascii=\"{font}\" w:hAnsi=\"{font}\"/>"
        ));
    }
    let half_points = (paragraph.format.size.max(8.0) * 2.0).round() as i32;
    properties.push_str(&format!("<w:sz w:val=\"{half_points}\"/>"));
    if marks.contains(&InlineMark::Highlight) {
        properties.push_str("<w:highlight w:val=\"yellow\"/>");
    }
    let format = &paragraph.format;
    if format.bold || marks.contains(&InlineMark::Bold) {
        properties.push_str("<w:b/>");
    }
    if format.italic || marks.contains(&InlineMark::Italic) {
        properties.push_str("<w:i/>");
    }
    if format.underline || marks.contains(&InlineMark::Underline) {
        properties.push_str("<w:u w:val=\"single\"/>");
    }
    if format.strikethrough || marks.contains(&InlineMark::Strikethrough) {
        properties.push_str("<w:strike/>");
    }
    properties
}

pub(crate) fn docx_prose_runs(paragraph: &ProseParagraph, fallback_font: &str) -> String {
    let mut out = String::new();
    for item in &paragraph.content {
        match item {
            InlineContent::Text(run) => {
                let mut properties = docx_run_properties(paragraph, &run.marks, fallback_font);
                let href = run.link.as_deref().and_then(export_href);
                if href.is_some() {
                    // Hyperlink blue, underlined (unless the text already is).
                    properties.push_str("<w:color w:val=\"0563C1\"/>");
                    if !run.marks.contains(&InlineMark::Underline) {
                        properties.push_str("<w:u w:val=\"single\"/>");
                    }
                }
                // Where comments start and end; `docx_comments::place` turns these into ranges.
                let mut text_run = docx_text_run(&paragraph.transform(&run.text), &properties);
                for id in &run.comments {
                    text_run = format!("{}{text_run}{}", start_mark(id), end_mark(id));
                }
                match href {
                    // A field, not a relationship: no extra package part to keep in step.
                    Some(href) => out.push_str(&format!(
                        "<w:fldSimple w:instr=\" HYPERLINK &quot;{}&quot; \">{text_run}</w:fldSimple>",
                        xml_escape(&href)
                    )),
                    None => out.push_str(&text_run),
                }
            }
            InlineContent::Note(_) => {}
            InlineContent::HardBreak => out.push_str("<w:r><w:br/></w:r>"),
            InlineContent::Image(image) => {
                let label = if image.alt_text.is_empty() {
                    "[Image]".to_owned()
                } else {
                    format!("[Image: {}]", paragraph.transform(&image.alt_text))
                };
                let properties = docx_run_properties(paragraph, &[], fallback_font);
                out.push_str(&docx_text_run(&label, &properties));
            }
        }
    }
    out
}

/// Word's paragraph borders for the sides a style rules; nothing when none.
fn docx_borders(style: &ElementStyle) -> String {
    if !style.has_border() {
        return String::new();
    }
    // Word counts the rule in eighths of a point and the room round it in points.
    let size = (style.border_width * 8.0).round().clamp(2.0, 96.0) as i32;
    let space = style.border_padding.round().clamp(0.0, 31.0) as i32;
    let sides: String = [
        ("top", style.border_top),
        ("left", style.border_left),
        ("bottom", style.border_bottom),
        ("right", style.border_right),
    ]
    .into_iter()
    .filter(|(_, on)| *on)
    .map(|(side, _)| format!("<w:{side} w:val=\"single\" w:sz=\"{size}\" w:space=\"{space}\" w:color=\"auto\"/>"))
    .collect();
    format!("<w:pBdr>{sides}</w:pBdr>")
}

pub(crate) fn docx_prose_paragraph(paragraph: &ProseParagraph, fallback_font: &str) -> String {
    if paragraph.format.drop_cap {
        if let Some(InlineContent::Text(first)) = paragraph.content.first() {
            if let Some(letter) = first.text.chars().next() {
                // Word keeps a drop cap in its own framed paragraph just before the text.
                let split = |content: Vec<InlineContent>| ProseParagraph {
                    format: ElementStyle { drop_cap: false, ..paragraph.format.clone() },
                    content,
                    heading: paragraph.heading,
                    uppercase: paragraph.uppercase,
                    index: paragraph.index,
                    captioned: false,
                    float_caption: false,
                    note: None,
                    parallel: false,
                };
                let mut rest_run = first.clone();
                rest_run.text = first.text[letter.len_utf8()..].to_string();
                let mut rest_content = vec![InlineContent::Text(rest_run)];
                rest_content.extend(paragraph.content[1..].iter().cloned());
                let rest = split(rest_content);
                let size = ((paragraph.format.size * 3.0 * 2.0).round() as i32).max(2);
                return format!(
                    "<w:p><w:pPr><w:pStyle w:val=\"Normal\"/><w:keepNext/><w:framePr w:dropCap=\"drop\" w:lines=\"3\" w:wrap=\"around\" w:vAnchor=\"text\" w:hAnchor=\"text\"/><w:spacing w:before=\"0\" w:after=\"0\" w:line=\"{}\" w:lineRule=\"exact\"/></w:pPr><w:r><w:rPr><w:position w:val=\"-4\"/><w:sz w:val=\"{size}\"/></w:rPr><w:t>{}</w:t></w:r></w:p>{}",
                    (paragraph.format.size * 3.0 * 1.2 * 20.0).round() as i32,
                    xml_escape(&paragraph.transform(&letter.to_string())),
                    docx_prose_paragraph(&rest, fallback_font)
                );
            }
        }
    }
    let style = &paragraph.format;
    let mut properties = String::new();
    properties.push_str(if paragraph.heading {
        "<w:pStyle w:val=\"Heading2\"/>"
    } else {
        "<w:pStyle w:val=\"Normal\"/>"
    });
    // After the style and before the spacing, where the schema wants it.
    properties.push_str(&docx_borders(style));
    let before = (style.before.max(0.0) * 20.0).round() as i32;
    let after = (style.after.max(0.0) * 20.0).round() as i32;
    let line = (style.leading.max(1.0) * 240.0).round() as i32;
    properties.push_str(&format!(
        "<w:spacing w:before=\"{before}\" w:after=\"{after}\" w:line=\"{line}\" w:lineRule=\"auto\"/>"
    ));
    let left = (style.indent.max(0.0) * 20.0).round() as i32;
    let right = (style.right_indent.max(0.0) * 20.0).round() as i32;
    let first = (style.first_line_indent * 20.0).round() as i32;
    if first >= 0 {
        properties.push_str(&format!(
            "<w:ind w:left=\"{left}\" w:right=\"{right}\" w:firstLine=\"{first}\"/>"
        ));
    } else {
        properties.push_str(&format!(
            "<w:ind w:left=\"{left}\" w:right=\"{right}\" w:hanging=\"{}\"/>",
            -first
        ));
    }
    if let Some(align) = docx_align(style.align) {
        properties.push_str(&format!("<w:jc w:val=\"{align}\"/>"));
    }
    format!(
        "<w:p><w:pPr>{properties}</w:pPr>{}</w:p>",
        docx_prose_runs(paragraph, fallback_font)
    )
}

/// A paragraph that only names its style. Appearance lives in `styles.xml`,
/// so a writer's style change reaches every paragraph that uses it.
pub(crate) fn docx_styled_paragraph(body: &mut String, text: &str, style_id: &str) {
    docx_paragraph(body, text, style_id, false);
}

/// End the page (nothing before the first content: that would leave page one blank).
pub(crate) fn docx_page_break(body: &mut String) {
    if !body.is_empty() {
        body.push_str("<w:p><w:r><w:br w:type=\"page\"/></w:r></w:p>");
    }
}

/// A styled paragraph, optionally forced to the top of a new page.
pub(crate) fn docx_paragraph(body: &mut String, text: &str, style_id: &str, new_page: bool) {
    let break_before = if new_page { "<w:pageBreakBefore/>" } else { "" };
    body.push_str(&format!(
        "<w:p><w:pPr><w:pStyle w:val=\"{style_id}\"/>{break_before}</w:pPr><w:r><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>",
        xml_escape(text)
    ));
}

/// Style id for a screenplay element, e.g. `ScriptSceneHeading`.
pub(crate) fn docx_script_style_id(kind: ElementKind) -> String {
    format!("Script{kind:?}")
}

/// One `<w:style>` generated from an `ElementStyle`. Child order follows the
/// schema Word enforces: pPr = pageBreakBefore, spacing, ind, jc, outlineLvl;
/// rPr = rFonts, b, i, u, strike, sz.
pub(crate) fn docx_style(
    id: &str,
    name: &str,
    style: &ElementStyle,
    fallback_font: &str,
    bold: bool,
    page_break_before: bool,
    outline_level: Option<u8>,
) -> String {
    let font = xml_escape(if style.font.trim().is_empty() {
        fallback_font
    } else {
        &style.font
    });
    let first_line = if style.first_line_indent >= 0.0 {
        format!("w:firstLine=\"{}\"", pt_to_twips(style.first_line_indent))
    } else {
        format!("w:hanging=\"{}\"", pt_to_twips(-style.first_line_indent))
    };
    format!(
        "<w:style w:type=\"paragraph\" w:styleId=\"{id}\"><w:name w:val=\"{name}\"/>{based}<w:qFormat/><w:pPr>{page_break}{borders}\
         <w:spacing w:before=\"{before}\" w:after=\"{after}\" w:line=\"{line}\" w:lineRule=\"auto\"/>\
         <w:ind w:left=\"{left}\" w:right=\"{right}\" {first_line}/>{jc}{outline}</w:pPr>\
         <w:rPr><w:rFonts w:ascii=\"{font}\" w:hAnsi=\"{font}\"/>{b}{i}{u}{strike}{caps}<w:sz w:val=\"{size}\"/></w:rPr></w:style>\n",
        based = if id == "Normal" { "" } else { "<w:basedOn w:val=\"Normal\"/>" },
        page_break = if page_break_before { "<w:pageBreakBefore/>" } else { "" },
        borders = docx_borders(style),
        before = pt_to_twips(style.before.max(0.0)),
        after = pt_to_twips(style.after.max(0.0)),
        line = (style.leading.max(1.0) * 240.0).round() as i64,
        left = pt_to_twips(style.indent.max(0.0)),
        right = pt_to_twips(style.right_indent.max(0.0)),
        jc = docx_align(style.align)
            .map(|value| format!("<w:jc w:val=\"{value}\"/>"))
            .unwrap_or_default(),
        outline = outline_level
            .map(|level| format!("<w:outlineLvl w:val=\"{level}\"/>"))
            .unwrap_or_default(),
        b = if bold || style.bold { "<w:b/>" } else { "" },
        i = if style.italic { "<w:i/>" } else { "" },
        u = if style.underline { "<w:u w:val=\"single\"/>" } else { "" },
        strike = if style.strikethrough { "<w:strike/>" } else { "" },
        caps = if style.uppercase { "<w:caps/>" } else { "" },
        size = (style.size.max(8.0) * 2.0).round() as i64,
    )
}

/// The whole of `word/styles.xml`, generated from the compile's element styles.
pub(crate) fn docx_styles(project: &Project, settings: &ExportSettings) -> String {
    let st = &settings.styles;
    let serif = settings.font.as_str();
    let mono = "Courier New";
    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
         <w:styles xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">\n",
    );
    let body_font = xml_escape(if st.body.font.trim().is_empty() { serif } else { &st.body.font });
    out.push_str(&format!(
        "<w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii=\"{body_font}\" w:hAnsi=\"{body_font}\"/><w:sz w:val=\"{}\"/></w:rPr></w:rPrDefault></w:docDefaults>\n",
        (st.body.size.max(8.0) * 2.0).round() as i64
    ));
    out.push_str("<w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/></w:style>\n");
    out.push_str(&docx_style("Body", "Body", &st.body, serif, false, false, None));
    // The title sits where the PDF puts it: dropped from the top margin.
    let title = ElementStyle {
        before: st.title_page_title.before + title_drop_pt(project, settings),
        ..st.title_page_title.clone()
    };
    out.push_str(&docx_style("Title", "Title", &title, serif, true, false, None));
    out.push_str(&docx_style("Subtitle", "Subtitle", &st.title_page_subtitle, serif, false, false, None));
    out.push_str(&docx_style("Byline", "Byline", &st.title_page_author, serif, false, false, None));
    let contact_style = ElementStyle {
        size: (st.title_page_author.size * 0.75).max(8.0),
        align: Alignment::Center,
        before: 0.0,
        after: 0.0,
        ..st.title_page_author.clone()
    };
    out.push_str(&docx_style("ContactLine", "Contact Line", &contact_style, serif, false, false, None));
    out.push_str(&docx_style("Heading1", "heading 1", &st.chapter_heading, serif, false, true, Some(0)));
    out.push_str(&docx_style("Heading2", "heading 2", &st.chapter_heading, serif, false, false, Some(1)));
    // The Contents list: a heading that starts a page but stays out of the
    // outline, and plain entries without the body's first-line indent.
    out.push_str(&docx_style("ContentsHeading", "Contents Heading", &st.chapter_heading, serif, false, true, None));
    let entry = ElementStyle {
        first_line_indent: 0.0,
        ..st.body.clone()
    };
    out.push_str(&docx_style("ContentsEntry", "Contents Entry", &entry, serif, false, false, None));
    for kind in ALL_KINDS {
        out.push_str(&docx_style(
            &docx_script_style_id(kind),
            &format!("Script {}", kind.label()),
            st.style_for_kind(kind),
            mono,
            false,
            false,
            None,
        ));
    }
    // The opening FADE IN: is the transition set flush left.
    out.push_str(&docx_style(
        DOCX_OPENING_STYLE,
        "Script Opening Transition",
        &opening_transition_style(st.style_for_kind(ElementKind::Transition)),
        mono,
        false,
        false,
        None,
    ));
    if project.compile_plan(settings).kind.is_script() {
        // The cover's three roles; each line's own space above is applied on
        // the paragraph, so the style itself carries none.
        for line in script_cover_lines(project, settings) {
            let id = docx_cover_style_id(line.role);
            if out.contains(&format!("w:styleId=\"{id}\"")) {
                continue;
            }
            let style = ElementStyle { before: 0.0, ..line.style.clone() };
            out.push_str(&docx_style(&id, &id, &style, mono, false, false, None));
        }
    }
    out.push_str("</w:styles>");
    out
}

const DOCX_OPENING_STYLE: &str = "ScriptOpeningTransition";

/// The style id for a script block: its kind's, or the opening transition's.
pub(crate) fn docx_block_style_id(kind: ElementKind, text: &str) -> String {
    if opens_script(kind, text) {
        DOCX_OPENING_STYLE.to_string()
    } else {
        docx_script_style_id(kind)
    }
}

/// Style id for a line of a script's cover page.
pub(crate) fn docx_cover_style_id(role: TitleRole) -> String {
    format!("ScriptCover{role:?}")
}

/// One header or footer part for Word: three slots (left, centre, right) set on
/// tab stops, with `{fields}` written as Word fields so Word keeps them live.
fn docx_furniture_part(tag: &str, slots: &[String; 3], text_width: i64, size_pt: f32, font: &str) -> String {
    // The part's root element is `hdr` or `ftr`.
    let tag = if tag == "header" { "hdr" } else { "ftr" };
    let mut runs = String::new();
    for (i, slot) in slots.iter().enumerate() {
        if i > 0 {
            runs.push_str("<w:r><w:tab/></w:r>");
        }
        runs.push_str(&docx_field_runs(slot, size_pt, font));
    }
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:{tag} xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><w:p><w:pPr><w:tabs><w:tab w:val=\"center\" w:pos=\"{}\"/><w:tab w:val=\"right\" w:pos=\"{}\"/></w:tabs><w:spacing w:before=\"0\" w:after=\"0\"/></w:pPr>{runs}</w:p></w:{tag}>",
        text_width / 2,
        text_width
    )
}

fn docx_field_runs(text: &str, size_pt: f32, font: &str) -> String {
    let inner = format!(
        "<w:rFonts w:ascii=\"{f}\" w:hAnsi=\"{f}\"/><w:sz w:val=\"{}\"/>",
        (size_pt * 2.0).round() as i32,
        f = xml_escape(font)
    );
    let props = format!("<w:rPr>{inner}</w:rPr>");
    let field = |instr: &str, shown: &str| {
        format!(
            "<w:r>{props}<w:fldChar w:fldCharType=\"begin\"/></w:r><w:r>{props}<w:instrText xml:space=\"preserve\"> {instr} </w:instrText></w:r><w:r>{props}<w:fldChar w:fldCharType=\"separate\"/></w:r><w:r>{props}<w:t>{shown}</w:t></w:r><w:r>{props}<w:fldChar w:fldCharType=\"end\"/></w:r>"
        )
    };
    let mut out = String::new();
    let mut rest = text;
    while !rest.is_empty() {
        let Some(open) = rest.find('{') else { break };
        let Some(close) = rest[open..].find('}') else { break };
        let name = &rest[open..open + close + 1];
        let known = ["{page}", "{pages}", "{title}", "{author}", "{chapter}", "{chapter_number}"];
        if !known.contains(&name) {
            // Not a field: keep the brace as text and carry on after it.
            out.push_str(&docx_text_run(&rest[..open + 1], &inner));
            rest = &rest[open + 1..];
            continue;
        }
        if open > 0 {
            out.push_str(&docx_text_run(&rest[..open], &inner));
        }
        match name {
            "{page}" => out.push_str(&field("PAGE", "1")),
            "{pages}" => out.push_str(&field("NUMPAGES", "1")),
            "{chapter}" => out.push_str(&field("STYLEREF \"heading 1\"", "")),
            "{chapter_number}" => out.push_str(&field("STYLEREF \"heading 1\" \\n", "")),
            // Title and author are known now; they go in as plain text below.
            other => out.push_str(&docx_text_run(other, &inner)),
        }
        rest = &rest[open + close + 1..];
    }
    if !rest.is_empty() {
        out.push_str(&docx_text_run(rest, &inner));
    }
    out
}

/// The pictures a Word file carries, in the order they were placed.
struct DocxMedia {
    files: Vec<std::sync::Arc<LoadedPicture>>,
    /// Largest a picture may be, in points.
    max: (f32, f32),
    asset_root: Option<PathBuf>,
    /// Pictures placed so far; each gets its own drawing id, even when two
    /// share one media file.
    placed: u32,
}

/// A paragraph, or the drawing for one that holds only a picture.
/// A paragraph, or a pair as a two-cell table with no lines.
fn docx_prose_group(group: &Prose, settings: &ExportSettings, media: &mut DocxMedia) -> String {
    match group {
        Prose::One(paragraph) => docx_prose_or_picture(paragraph, settings, media),
        Prose::Pair(a, b) => {
            let cell = |paragraph: &ProseParagraph, media: &mut DocxMedia| {
                format!(
                    "<w:tc><w:tcPr><w:tcW w:w=\"2500\" w:type=\"pct\"/></w:tcPr>{}</w:tc>",
                    docx_prose_or_picture(paragraph, settings, media)
                )
            };
            let left = cell(a, media);
            let right = cell(b, media);
            format!(
                "<w:tbl><w:tblPr><w:tblW w:w=\"5000\" w:type=\"pct\"/><w:tblBorders><w:top w:val=\"nil\"/><w:left w:val=\"nil\"/><w:bottom w:val=\"nil\"/><w:right w:val=\"nil\"/><w:insideH w:val=\"nil\"/><w:insideV w:val=\"nil\"/></w:tblBorders><w:tblLayout w:type=\"fixed\"/></w:tblPr><w:tblGrid><w:gridCol w:w=\"4500\"/><w:gridCol w:w=\"4500\"/></w:tblGrid><w:tr>{left}{right}</w:tr></w:tbl><w:p/>"
            )
        }
    }
}

fn docx_prose_or_picture(paragraph: &ProseParagraph, settings: &ExportSettings, media: &mut DocxMedia) -> String {
    if let Some(image) = paragraph.standalone_image() {
        if let Some(picture) = load_picture(media.asset_root.as_deref(), &image.asset_id) {
            let (w, h) = picture_size_pt(image, &picture, media.max.0, media.max.1);
            let n = match media.files.iter().position(|known| known.bytes == picture.bytes) {
                Some(i) => i + 1,
                None => {
                    media.files.push(picture);
                    media.files.len()
                }
            };
            media.placed += 1;
            let id = media.placed;
            let (cx, cy) = ((w * 12700.0).round() as i64, (h * 12700.0).round() as i64);
            let descr = xml_escape(&image.alt_text);
            let graphic = format!(
                "<wp:docPr id=\"{id}\" name=\"Picture {id}\" descr=\"{descr}\"/><a:graphic xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\"><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><pic:pic xmlns:pic=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><pic:nvPicPr><pic:cNvPr id=\"{id}\" name=\"img{n}\" descr=\"{descr}\"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed=\"rIdImg{n}\"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"{cx}\" cy=\"{cy}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic>"
            );
            if image.wrap && image.align != PictureAlign::Center {
                // Text runs beside it: an anchored picture with square wrapping,
                // held by an empty one-point paragraph so the text that follows
                // flows around it.
                let pad = (image.padding.max(0.0) * 12700.0).round() as i64;
                let (side, dist_l, dist_r) = if image.align == PictureAlign::Left {
                    ("left", 0, pad)
                } else {
                    ("right", pad, 0)
                };
                return format!(
                    "<w:p><w:pPr><w:spacing w:before=\"0\" w:after=\"0\" w:line=\"20\" w:lineRule=\"exact\"/></w:pPr><w:r><w:drawing><wp:anchor distT=\"0\" distB=\"{pad}\" distL=\"{dist_l}\" distR=\"{dist_r}\" simplePos=\"0\" relativeHeight=\"251658240\" behindDoc=\"0\" locked=\"0\" layoutInCell=\"1\" allowOverlap=\"0\"><wp:simplePos x=\"0\" y=\"0\"/><wp:positionH relativeFrom=\"margin\"><wp:align>{side}</wp:align></wp:positionH><wp:positionV relativeFrom=\"paragraph\"><wp:posOffset>0</wp:posOffset></wp:positionV><wp:extent cx=\"{cx}\" cy=\"{cy}\"/><wp:effectExtent l=\"0\" t=\"0\" r=\"0\" b=\"0\"/><wp:wrapSquare wrapText=\"bothSides\"/>{graphic}</wp:anchor></w:drawing></w:r></w:p>"
                );
            }
            let align = match image.align {
                PictureAlign::Left => "left",
                PictureAlign::Center => "center",
                PictureAlign::Right => "right",
            };
            return format!(
                "<w:p><w:pPr><w:keepNext/><w:spacing w:before=\"{}\" w:after=\"{}\"/><w:jc w:val=\"{align}\"/></w:pPr><w:r><w:drawing><wp:inline distT=\"0\" distB=\"0\" distL=\"0\" distR=\"0\"><wp:extent cx=\"{cx}\" cy=\"{cy}\"/>{graphic}</wp:inline></w:drawing></w:r></w:p>",
                pt_to_twips(paragraph.format.before.max(6.0)),
                pt_to_twips(paragraph.format.after.max(6.0)),
            );
        }
    }
    docx_prose_paragraph(paragraph, &settings.font)
}

#[cfg(test)]
pub(crate) fn docx_manuscript(project: &Project, settings: &ExportSettings) -> Vec<u8> {
    try_docx_manuscript(project, settings).expect("docx")
}

pub(crate) fn try_docx_manuscript(project: &Project, settings: &ExportSettings) -> Result<Vec<u8>, String> {
    let mut body = String::new();
    let mut media = {
        let (pw, ph) = paper_pt(settings);
        let m = page_margins(project, settings);
        DocxMedia {
            files: Vec::new(),
            max: ((pw - m.left - m.right).max(36.0), (ph - m.top - m.bottom).max(36.0)),
            asset_root: settings.asset_root.clone(),
            placed: 0,
        }
    };
    let mut scenes = SceneNumbers::default();

    let is_script = project.compile_plan(settings).kind.is_script();
    if settings.include_title_page && is_script {
        for line in script_cover_lines(project, settings) {
            body.push_str(&format!(
                "<w:p><w:pPr><w:pStyle w:val=\"{}\"/><w:spacing w:before=\"{}\"/></w:pPr><w:r><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>",
                docx_cover_style_id(line.role),
                pt_to_twips(line.style.before),
                xml_escape(&line.text)
            ));
        }
    } else if settings.include_title_page {
        docx_styled_paragraph(&mut body, &project.title, "Title");
        if !project.subtitle.trim().is_empty() {
            docx_styled_paragraph(&mut body, &project.subtitle, "Subtitle");
        }
        if !project.author.trim().is_empty() {
            docx_styled_paragraph(&mut body, &format!("by {}", project.author), "Byline");
        }
        for line in contact_lines(project) {
            docx_styled_paragraph(&mut body, line, "ContactLine");
        }
    }
    let slot = toc_slot(project, settings);
    let write_toc = |body: &mut String| {
        if settings.include_toc {
            docx_styled_paragraph(body, settings.toc_heading(), "ContentsHeading");
            for title in contents_entries(project, settings) {
                docx_styled_paragraph(body, &title, "ContentsEntry");
            }
        }
    };
    if slot == 0 {
        write_toc(&mut body);
    }
    for (n, doc) in front_matter(project, settings).into_iter().enumerate() {
        // Every page of matter starts on its own page; a heading does that
        // itself, an untitled page needs the break.
        if !doc.heading_title().is_empty() {
            docx_styled_paragraph(&mut body, doc.heading_title(), "Heading1");
        } else {
            docx_page_break(&mut body);
        }
        for group in prose_groups(project, doc, settings) {
            body.push_str(&docx_prose_group(&group, settings, &mut media));
        }
        if slot == n + 1 {
            write_toc(&mut body);
        }
    }
    let sections = manuscript_sections(project, settings);
    for (i, section) in sections.iter().enumerate() {
        if section.doc.medium.is_script() {
            // A script prints only what the writer typed, as in the PDF.
            let mut first_block = true;
            let blocks = screenplay_blocks(project, section.doc);
            let pairs = portmanteau_core::script::dual_groups(&blocks);
            // Text of every block as printed (upper-cased, scene-numbered), in order.
            let texts: Vec<String> = blocks
                .iter()
                .map(|block| {
                    let text = if script_format(project, section.doc, settings, block.kind).uppercase {
                        block.text.to_uppercase()
                    } else {
                        block.text.clone()
                    };
                    scenes.apply(block.kind, text, settings.include_scene_numbers)
                })
                .collect();
            let mut index = 0;
            while index < blocks.len() {
                let new_page = first_block
                    && if i == 0 { settings.include_title_page } else { starts_new_page(section.doc) };
                first_block = false;
                if let Some(pair) = pairs.iter().find(|pair| pair.left.start == index) {
                    // Dual dialogue: a borderless two-cell table, one speaker in each.
                    if new_page {
                        docx_page_break(&mut body);
                    }
                    body.push_str("<w:tbl><w:tblPr><w:tblW w:w=\"5000\" w:type=\"pct\"/><w:tblLayout w:type=\"fixed\"/></w:tblPr><w:tblGrid><w:gridCol w:w=\"4600\"/><w:gridCol w:w=\"4600\"/></w:tblGrid><w:tr>");
                    for range in [pair.left.clone(), pair.right.clone()] {
                        body.push_str("<w:tc><w:tcPr><w:tcW w:w=\"2500\" w:type=\"pct\"/></w:tcPr>");
                        for n in range {
                            // Inside a column the style's own wide indents are replaced.
                            let left = match blocks[n].kind {
                                ElementKind::Character => 720,
                                ElementKind::Parenthetical => 360,
                                _ => 0,
                            };
                            body.push_str(&format!(
                                "<w:p><w:pPr><w:pStyle w:val=\"{}\"/><w:ind w:left=\"{left}\" w:right=\"0\" w:firstLine=\"0\"/></w:pPr><w:r><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>",
                                docx_block_style_id(blocks[n].kind, &texts[n]),
                                xml_escape(&texts[n])
                            ));
                        }
                        body.push_str("</w:tc>");
                    }
                    // Word needs a paragraph after a table.
                    body.push_str("</w:tr></w:tbl><w:p/>");
                    index = pair.right.end;
                    continue;
                }
                docx_paragraph(&mut body, &texts[index], &docx_block_style_id(blocks[index].kind, &texts[index]), new_page);
                index += 1;
            }
        } else {
            let title = section_title(&sections, i, settings);
            if !title.is_empty() {
                docx_styled_paragraph(&mut body, &title, "Heading1");
            } else {
                docx_page_break(&mut body);
            }
            for group in prose_groups(project, section.doc, settings) {
                body.push_str(&docx_prose_group(&group, settings, &mut media));
            }
        }
    }
    for doc in back_matter(project, settings) {
        if !doc.heading_title().is_empty() {
            docx_styled_paragraph(&mut body, doc.heading_title(), "Heading1");
        } else {
            docx_page_break(&mut body);
        }
        for group in prose_groups(project, doc, settings) {
            body.push_str(&docx_prose_group(&group, settings, &mut media));
        }
    }

    let comments = docx_comments::place(project, &mut body, settings.include_comments);
    let (page_w, page_h) = paper_twips(settings);
    let margins = page_margins(project, settings);
    let (mt, mr, mb, ml) = (
        pt_to_twips(margins.top),
        pt_to_twips(margins.right),
        pt_to_twips(margins.bottom),
        pt_to_twips(margins.left),
    );
    // Headers and footers (prose only; scripts print their own page number).
    // Word has one section here, so the body's templates apply to the whole file;
    // front and back matter regions, a bare title page and "no header on chapter
    // openers" are PDF features.
    let hf = &settings.header_footer;
    let mut furniture_parts: Vec<(String, String)> = Vec::new();
    let mut furniture_refs = String::new();
    let mut furniture_rels = String::new();
    let mut furniture_types = String::new();
    let mut section_extra = String::new();
    if !is_script {
        let text_width = (page_w - ml - mr).max(1);
        let mut variants: Vec<(&str, &PageSlots)> = vec![("default", &hf.body.odd)];
        if hf.different_odd_even {
            variants.push(("even", &hf.body.even));
        }
        if hf.different_first_page {
            variants.push(("first", &hf.body.first));
        }
        if variants.iter().any(|(_, slots)| !slots.is_empty()) {
            let clean = |text: &String| {
                text.replace("{title}", project.title.trim())
                    .replace("{author}", project.author.trim())
                    .replace("{page}", if hf.page_numbers { "{page}" } else { "" })
            };
            let size = hf.size;
            for (n, (kind, slots)) in variants.iter().enumerate() {
                for (tag, texts) in [("hdr", &slots.header), ("ftr", &slots.footer)] {
                    let word_tag = if tag == "hdr" { "header" } else { "footer" };
                    let name = format!("{word_tag}{}.xml", n + 1);
                    let id = format!("rIdHf{}{}", tag, n + 1);
                    let cleaned = [clean(&texts[0]), clean(&texts[1]), clean(&texts[2])];
                    furniture_parts.push((
                        format!("word/{name}"),
                        docx_furniture_part(word_tag, &cleaned, text_width, size, &settings.font),
                    ));
                    furniture_refs.push_str(&format!(
                        "<w:{word_tag}Reference w:type=\"{kind}\" r:id=\"{id}\"/>"
                    ));
                    furniture_rels.push_str(&format!(
                        "<Relationship Id=\"{id}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/{word_tag}\" Target=\"{name}\"/>"
                    ));
                    furniture_types.push_str(&format!(
                        "<Override PartName=\"/word/{name}\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.{word_tag}+xml\"/>"
                    ));
                }
            }
            if hf.different_first_page {
                section_extra.push_str("<w:titlePg/>");
            }
        }
        let fmt = match hf.number_format {
            NumberFormat::Arabic => None,
            NumberFormat::RomanLower => Some("lowerRoman"),
            NumberFormat::RomanUpper => Some("upperRoman"),
        };
        if fmt.is_some() || hf.start_number != 1 {
            let fmt_attr = fmt.map(|f| format!(" w:fmt=\"{f}\"")).unwrap_or_default();
            section_extra = format!("<w:pgNumType{fmt_attr} w:start=\"{}\"/>{section_extra}", hf.start_number);
        }
    }
    let document = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" xmlns:wp=\"http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing\"><w:body>{}\n<w:sectPr>{furniture_refs}<w:pgSz w:w=\"{page_w}\" w:h=\"{page_h}\"/><w:pgMar w:top=\"{mt}\" w:right=\"{mr}\" w:bottom=\"{mb}\" w:left=\"{ml}\"/>{section_extra}</w:sectPr></w:body></w:document>",
        body
    );
    let styles = docx_styles(project, settings);
    let mut media_types = String::new();
    for (ext, media_type) in [("png", "image/png"), ("jpg", "image/jpeg")] {
        if media.files.iter().any(|f| f.ext == ext) {
            media_types.push_str(&format!("<Default Extension=\"{ext}\" ContentType=\"{media_type}\"/>\n"));
        }
    }
    for (index, picture) in media.files.iter().enumerate() {
        furniture_rels.push_str(&format!(
            "<Relationship Id=\"rIdImg{}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/image\" Target=\"media/img{}.{}\"/>",
            index + 1,
            index + 1,
            picture.ext
        ));
    }
    if comments.is_some() {
        for (name, kind, rel) in [
            ("comments.xml", "application/vnd.openxmlformats-officedocument.wordprocessingml.comments+xml", "http://schemas.openxmlformats.org/officeDocument/2006/relationships/comments"),
            ("commentsExtended.xml", "application/vnd.openxmlformats-officedocument.wordprocessingml.commentsExtended+xml", "http://schemas.microsoft.com/office/2011/relationships/commentsExtended"),
        ] {
            furniture_types.push_str(&format!("<Override PartName=\"/word/{name}\" ContentType=\"{kind}\"/>"));
            furniture_rels.push_str(&format!("<Relationship Id=\"rId{name}\" Type=\"{rel}\" Target=\"{name}\"/>"));
        }
    }
    let content_types = format!(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
{media_types}
<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
<Default Extension="xml" ContentType="application/xml"/>
<Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>
<Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/>
<Override PartName="/word/settings.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.settings+xml"/>
<Override PartName="/docProps/core.xml" ContentType="application/vnd.openxmlformats-package.core-properties+xml"/>
{furniture_types}</Types>"#);
    let rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>
<Relationship Id="rId2" Type="http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties" Target="docProps/core.xml"/>
</Relationships>"#;
    let doc_rels = format!(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/>
<Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/settings" Target="settings.xml"/>
{furniture_rels}</Relationships>"#);
    // Word's "Mirror margins": the left margin becomes the inside one.
    let mirror = settings.mirror_margins && !project.compile_plan(settings).kind.is_script();
    let word_settings = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:settings xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">{}{}</w:settings>",
        if mirror { "<w:mirrorMargins/>" } else { "" },
        if !is_script && hf.different_odd_even && !furniture_parts.is_empty() { "<w:evenAndOddHeaders/>" } else { "" }
    );
    let core = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<cp:coreProperties xmlns:cp=\"http://schemas.openxmlformats.org/package/2006/metadata/core-properties\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\"><dc:title>{}</dc:title><dc:creator>{}</dc:creator></cp:coreProperties>",
        xml_escape(&project.title),
        xml_escape(&project.author)
    );

    let mut buf = Vec::new();
    {
        let cursor = std::io::Cursor::new(&mut buf);
        let mut zip = ZipWriter::new(cursor);
        let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        for (name, data) in [
            ("[Content_Types].xml", content_types.as_str()),
            ("_rels/.rels", rels),
            ("word/document.xml", &document),
            ("word/styles.xml", styles.as_str()),
            ("word/settings.xml", word_settings.as_str()),
            ("word/_rels/document.xml.rels", doc_rels.as_str()),
            ("docProps/core.xml", &core),
        ] {
            zip_add(&mut zip, name, opts, data.as_bytes())?;
        }
        if let Some(parts) = &comments {
            zip_add(&mut zip, "word/comments.xml", opts, parts.comments.as_bytes())?;
            zip_add(&mut zip, "word/commentsExtended.xml", opts, parts.extended.as_bytes())?;
        }
        for (index, picture) in media.files.iter().enumerate() {
            let name = format!("word/media/img{}.{}", index + 1, picture.ext);
            zip_add(&mut zip, &name, opts, &picture.bytes)?;
        }
        for (name, data) in &furniture_parts {
            zip_add(&mut zip, name, opts, data.as_bytes())?;
        }
        zip.finish().map_err(|e| format!("Could not finish the DOCX: {e}"))?;
    }
    Ok(buf)
}
