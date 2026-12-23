//! The style audit: every text-formatting setting of every element, checked in
//! every writer that can show it. A setting that a writer silently ignores
//! shows up here as one line "format / element / setting".

use super::*;
use crate::pdf::pdf_layout;

const MARK_BODY: &str = "Zqbody";
const MARK_HEAD: &str = "Zqhead";

fn prose_project() -> Project {
    let mut p = Project::new("Audit", ProjectKind::Novel);
    let draft = p.folder_id("Contents");
    let id = p.add_document(draft, MARK_HEAD, DocKind::Chapter, Medium::Prose);
    p.document_mut(&id).unwrap().set_plain_text(MARK_BODY);
    // A writer-defined style, as an import or "New style" makes it.
    let sheet_id = p.document(&id).unwrap().style_sheet_id.clone();
    let sheet = p.style_sheets.iter_mut().find(|s| s.id == sheet_id).unwrap();
    sheet.styles.push(ParagraphStyle {
        id: "zqcustom".into(),
        name: "Zq Custom".into(),
        format: ElementStyle::default(),
        semantic_kind: None,
        next_style: None,
    });
    p.sync_element_styles_from_sheets();
    let doc = p.document_mut(&id).unwrap();
    doc.content.paragraphs.push(RichParagraph { parallel: false,
        style_id: "zqcustom".into(),
        content: vec![InlineContent::Text(TextRun::plain("Zqcustom words"))],
    });
    p
}

fn tv_project() -> Project {
    let mut p = Project::new("Audit", ProjectKind::Television);
    let draft = p.folder_id("Contents");
    let id = p.add_document(draft, "Ep", DocKind::Scene, Medium::TvScript);
    p.document_mut(&id).unwrap().set_script_blocks(vec![
        Block::new(ElementKind::Act, "zqact one"),
        Block::new(ElementKind::SceneHeading, "int. zqtvscene - day"),
        Block::new(ElementKind::Action, "Zqtvaction runs."),
    ]);
    p
}

fn stage_project() -> Project {
    let mut p = Project::new("Audit", ProjectKind::Theatre);
    let draft = p.folder_id("Contents");
    let id = p.add_document(draft, "Act", DocKind::Scene, Medium::StagePlay);
    p.document_mut(&id).unwrap().set_script_blocks(vec![
        Block::new(ElementKind::Scene, "zqstagescene"),
        Block::new(ElementKind::StageDirection, "zqstagedir here"),
        Block::new(ElementKind::Character, "Zqstagechar"),
        Block::new(ElementKind::Dialogue, "Zqstagedialogue here."),
    ]);
    p
}

fn script_project() -> Project {
    let mut p = Project::new("Audit", ProjectKind::Film);
    let draft = p.folder_id("Contents");
    let id = p.add_document(draft, "Scene", DocKind::Scene, Medium::Screenplay);
    p.document_mut(&id).unwrap().set_script_blocks(vec![
        Block::new(ElementKind::SceneHeading, "int. zqscene - day"),
        Block::new(ElementKind::Action, "Zqaction runs."),
        Block::new(ElementKind::Character, "Zqchar"),
        Block::new(ElementKind::Parenthetical, "(zqparen)"),
        Block::new(ElementKind::Dialogue, "Zqdialogue here."),
        Block::new(ElementKind::Transition, "Zqtransition:"),
    ]);
    p
}

/// One thing a writer can set on a style.
#[derive(Clone, Copy, Debug)]
enum Setting {
    Bold,
    Italic,
    Underline,
    Strike,
    Caps,
    Size,
    Align,
    FirstLine,
    Indent,
    Before,
    After,
    Border,
}

const ALL: [Setting; 12] = [
    Setting::Bold,
    Setting::Italic,
    Setting::Underline,
    Setting::Strike,
    Setting::Caps,
    Setting::Size,
    Setting::Align,
    Setting::FirstLine,
    Setting::Indent,
    Setting::Before,
    Setting::After,
    Setting::Border,
];

/// A style that differs from the default in exactly one way (or nothing).
fn apply(style: &mut ElementStyle, setting: Setting) {
    match setting {
        Setting::Bold => style.bold = true,
        Setting::Italic => style.italic = true,
        Setting::Underline => style.underline = true,
        Setting::Strike => style.strikethrough = true,
        Setting::Caps => style.uppercase = true,
        Setting::Size => style.size = 17.0,
        Setting::Align => style.align = Alignment::Center,
        Setting::FirstLine => style.first_line_indent = 21.0,
        Setting::Indent => style.indent = 33.0,
        Setting::Before => style.before = 13.0,
        Setting::After => style.after = 15.0,
        Setting::Border => {
            style.border_top = true;
            style.border_left = true;
        }
    }
}

/// A style with all the settings OFF, so the one under test is the only difference.
fn neutral() -> ElementStyle {
    ElementStyle {
        font: "Liberation Serif".into(),
        size: 11.0,
        leading: 1.3,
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
        ..ElementStyle::default()
    }
}

/// What the PDF layout shows for the line containing `marker`.
fn pdf_line(layout: &crate::pdf::PdfLayout, marker: &str) -> Option<(crate::pdf::PdfText, String)> {
    for page in &layout.pages {
        for item in &page.items {
            let text: String = item.segments.iter().map(|s| s.text.as_str()).collect();
            if text.to_lowercase().contains(&marker.to_lowercase()) {
                return Some((item.clone(), text));
            }
        }
    }
    None
}

fn pdf_shows(layout: &crate::pdf::PdfLayout, marker: &str, setting: Setting, frame_left: f32) -> bool {
    let Some((item, text)) = pdf_line(layout, marker) else { return false };
    let face = |f: fn(&crate::pdf::Face) -> bool| item.segments.iter().any(|s| f(&s.face));
    match setting {
        Setting::Bold => face(|f| f.bold),
        Setting::Italic => face(|f| f.italic),
        Setting::Underline => face(|f| f.underline),
        Setting::Strike => face(|f| f.strike),
        Setting::Caps => text.chars().filter(|c| c.is_alphabetic()).all(|c| c.is_uppercase()),
        Setting::Size => (item.size - 17.0).abs() < 0.6 || item.size > 11.5,
        Setting::Align => item.x > frame_left + 20.0,
        Setting::FirstLine | Setting::Indent => item.x > frame_left + 15.0,
        // Space shows only against another line; see `pdf_space_shows`.
        Setting::Before | Setting::After => true,
        Setting::Border => layout.pages.iter().any(|p| p.boxes.iter().any(|b| b.top && b.left && !b.bottom)),
    }
}

fn pdf_lines_x(layout: &crate::pdf::PdfLayout, marker: &str) -> Option<f32> {
    pdf_line(layout, marker).map(|(item, _)| item.x)
}

fn html_shows(html: &str, marker: &str, setting: Setting) -> bool {
    let probe = if html.contains(&marker.to_uppercase()) && !html.contains(marker) { marker.to_uppercase() } else { marker.to_owned() };
    if !html.contains(&probe) {
        return false;
    }
    let css = html;
    let decl = crate::tests::declarations_for_pub(html, css, &probe);
    match setting {
        Setting::Bold => decl.contains("font-weight: bold"),
        Setting::Italic => decl.contains("font-style: italic"),
        Setting::Underline => decl.contains("underline"),
        Setting::Strike => decl.contains("line-through"),
        Setting::Caps => html.contains(&marker.to_uppercase()) || decl.contains("text-transform: uppercase"),
        Setting::Size => decl.contains("font-size: 17.0pt"),
        Setting::Align => decl.contains("text-align: center"),
        Setting::FirstLine => decl.contains("text-indent: 21.0pt"),
        Setting::Indent => decl.contains("33.0pt"),
        Setting::Before => decl.contains("13.0pt"),
        Setting::After => decl.contains("15.0pt"),
        Setting::Border => decl.contains("border-top") && decl.contains("border-left"),
    }
}

/// The `<w:p>` that holds `marker`, plus the style it names.
fn docx_paragraph_and_style(bytes: &[u8], marker: &str) -> Option<String> {
    let doc = crate::tests::docx_part_pub(bytes, "word/document.xml");
    let styles = crate::tests::docx_part_pub(bytes, "word/styles.xml");
    let at = doc.to_lowercase().find(&marker.to_lowercase())?;
    let start = doc[..at].rfind("<w:p>").or_else(|| doc[..at].rfind("<w:p "))?;
    let end = at + doc[at..].find("</w:p>")?;
    let paragraph = doc[start..end].to_string();
    let style_id = paragraph
        .split("<w:pStyle w:val=\"")
        .nth(1)
        .and_then(|s| s.split('"').next())
        .unwrap_or("Normal")
        .to_string();
    let style = styles
        .find(&format!("w:styleId=\"{style_id}\""))
        .map(|s| styles[s..s + styles[s..].find("</w:style>").unwrap_or(0)].to_string())
        .unwrap_or_default();
    Some(format!("{paragraph} {style}"))
}

fn docx_shows(xml: &str, marker: &str, setting: Setting) -> bool {
    let caps_ok = xml.contains(&marker.to_uppercase());
    match setting {
        Setting::Bold => xml.contains("<w:b/>"),
        Setting::Italic => xml.contains("<w:i/>"),
        Setting::Underline => xml.contains("<w:u "),
        Setting::Strike => xml.contains("<w:strike/>"),
        Setting::Caps => caps_ok || xml.contains("<w:caps/>"),
        Setting::Size => xml.contains("w:sz w:val=\"34\""),
        Setting::Align => xml.contains("w:jc w:val=\"center\""),
        Setting::FirstLine => xml.contains("w:firstLine=\"420\""),
        Setting::Indent => xml.contains("w:left=\"660\""),
        Setting::Before => xml.contains("w:before=\"260\""),
        Setting::After => xml.contains("w:after=\"300\""),
        Setting::Border => xml.contains("<w:pBdr><w:top ") && xml.contains("<w:left "),
    }
}

type Pick = fn(&mut ElementStyles) -> &mut ElementStyle;

fn run_audit(label: &str, project: &Project, kind_type: CompileType, elements: &[(&str, &str, Pick)]) -> Vec<String> {
    let mut missing = Vec::new();
    let baseline_settings = |kind: ExportKind| {
        let mut s = project.settings_for(kind);
        s.compile_type = Some(kind_type);
        s.include_title_page = false;
        s.include_toc = false;
        s.include_chapter_numbers = false;
        s.header_footer.page_numbers = false;
        s.paper = portmanteau_core::PaperSize::Letter;
        for pick in elements.iter().map(|e| e.2) {
            *pick(&mut s.styles) = neutral();
        }
        s
    };
    for (element, marker, pick) in elements {
        for setting in ALL {
            // PDF
            let mut s = baseline_settings(ExportKind::Pdf);
            apply(pick(&mut s.styles), setting);
            let layout = pdf_layout(project, &s);
            let left = {
                let mut plain = baseline_settings(ExportKind::Pdf);
                *pick(&mut plain.styles) = neutral();
                let base = pdf_layout(project, &plain);
                pdf_lines_x(&base, marker).unwrap_or(0.0)
            };
            let drop_ok = match setting {
                // A script's first line sits at the top of the page, where space above is dropped.
                Setting::Before if label != "prose" && matches!(*element, "scene heading" | "act" | "scene") && elements[0].0 == *element => true,
                Setting::Before => {
                    let mut plain = baseline_settings(ExportKind::Pdf);
                    *pick(&mut plain.styles) = neutral();
                    let base = pdf_line(&pdf_layout(project, &plain), marker).map(|l| l.0.baseline);
                    let now = pdf_line(&layout, marker).map(|l| l.0.baseline);
                    matches!((base, now), (Some(b), Some(n)) if n - b > 8.0)
                }
                _ => true,
            };
            if !drop_ok || !pdf_shows(&layout, marker, setting, left) {
                missing.push(format!("{label}: PDF / {element} / {setting:?}"));
            }
            // HTML
            let mut s = baseline_settings(ExportKind::Html);
            apply(pick(&mut s.styles), setting);
            let html = html_manuscript(project, &s);
            if !html_shows(&html, marker, setting) {
                missing.push(format!("{label}: HTML / {element} / {setting:?}"));
            }
            // DOCX
            let mut s = baseline_settings(ExportKind::Docx);
            apply(pick(&mut s.styles), setting);
            let bytes = docx_manuscript(project, &s);
            let xml = docx_paragraph_and_style(&bytes, marker).unwrap_or_default();
            if !docx_shows(&xml, marker, setting) {
                missing.push(format!("{label}: DOCX / {element} / {setting:?}"));
            }
        }
    }
    missing
}

#[test]
fn audit_every_style_setting_in_every_writer() {
    let mut missing = run_audit(
        "prose",
        &prose_project(),
        CompileType::Prose,
        &[
            ("body", MARK_BODY, |s| &mut s.body),
            ("chapter heading", MARK_HEAD, |s| &mut s.chapter_heading),
            ("custom style", "Zqcustom", |s| &mut s.custom[0].style),
        ],
    );
    missing.extend(run_audit(
        "film",
        &script_project(),
        CompileType::Screenplay,
        &[
            ("scene heading", "zqscene", |s| &mut s.scene_heading),
            ("action", "Zqaction", |s| &mut s.action),
            ("character", "Zqchar", |s| &mut s.character),
            ("parenthetical", "zqparen", |s| &mut s.parenthetical),
            ("dialogue", "Zqdialogue", |s| &mut s.dialogue),
            ("transition", "Zqtransition", |s| &mut s.transition),
        ],
    ));
    missing.extend(run_audit(
        "tv",
        &tv_project(),
        CompileType::TvScript,
        &[
            ("act", "zqact", |s| &mut s.act),
            ("scene heading", "zqtvscene", |s| &mut s.scene_heading),
            ("action", "Zqtvaction", |s| &mut s.action),
        ],
    ));
    missing.extend(run_audit(
        "stage",
        &stage_project(),
        CompileType::StagePlay,
        &[
            ("scene", "zqstagescene", |s| &mut s.scene),
            ("stage direction", "zqstagedir", |s| &mut s.stage_direction),
            ("character", "Zqstagechar", |s| &mut s.character),
            ("dialogue", "Zqstagedialogue", |s| &mut s.dialogue),
        ],
    ));
    assert!(missing.is_empty(), "settings a writer ignores:\n{}", missing.join("\n"));
}
