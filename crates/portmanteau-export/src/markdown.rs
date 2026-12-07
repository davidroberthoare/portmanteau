use crate::{prose_groups, Prose};
use super::*;

pub(crate) fn markdown_runs(paragraph: &ProseParagraph) -> String {
    let mut out = String::new();
    for item in &paragraph.content {
        match item {
            InlineContent::Text(run) => {
                let mut text = md_escape(&paragraph.transform(&run.text));
                if text.is_empty() {
                    continue;
                }
                if run.marks.contains(&InlineMark::Italic) {
                    text = format!("*{text}*");
                }
                if run.marks.contains(&InlineMark::Bold) {
                    text = format!("**{text}**");
                }
                if run.marks.contains(&InlineMark::Underline) {
                    text = format!("<u>{text}</u>");
                }
                if run.marks.contains(&InlineMark::Strikethrough) {
                    text = format!("~~{text}~~");
                }
                if run.marks.contains(&InlineMark::Highlight) {
                    text = format!("<mark>{text}</mark>");
                }
                if run.marks.contains(&InlineMark::Border) {
                    text = format!("<span style=\"border: 1px solid\">{text}</span>");
                }
                if let Some(href) = run.link.as_deref().and_then(export_href) {
                    text = format!("[{text}]({href})");
                }
                out.push_str(&text);
            }
            InlineContent::Note(_) => {}
            InlineContent::HardBreak => out.push_str("<br>"),
            InlineContent::Image(image) if image.alt_text.is_empty() => out.push_str("[Image]"),
            InlineContent::Image(image) => out.push_str(&format!(
                "[Image: {}]",
                md_escape(&paragraph.transform(&image.alt_text))
            )),
        }
    }
    out
}

/// A paragraph, or a pair as a two-column table (the nearest Markdown has).
pub(crate) fn markdown_prose_group(group: &Prose) -> String {
    match group {
        Prose::One(paragraph) => markdown_prose_paragraph(paragraph),
        Prose::Pair(a, b) => {
            let cell = |p: &ProseParagraph| markdown_runs(p).replace('\n', "<br>").replace('|', "\\|");
            format!("| | |\n|---|---|\n| {} | {} |", cell(a), cell(b))
        }
    }
}

pub(crate) fn markdown_prose_paragraph(paragraph: &ProseParagraph) -> String {
    if paragraph.heading {
        format!("### {}", markdown_runs(paragraph))
    } else if paragraph.boxed {
        // Markdown has no box: a quote block is the nearest thing.
        markdown_runs(paragraph)
            .lines()
            .map(|line| format!("> {line}"))
            .collect::<Vec<_>>()
            .join("\n")
    } else {
        markdown_runs(paragraph)
    }
}

pub(crate) fn markdown_manuscript(project: &Project, settings: &ExportSettings) -> String {
    let mut out = String::new();
    if settings.include_title_page {
        out.push_str(&format!("# {}\n\n", md_escape(&project.title)));
        if !project.subtitle.trim().is_empty() {
            out.push_str(&format!("*{}*\n\n", md_escape(project.subtitle.trim())));
        }
        if !project.author.trim().is_empty() {
            out.push_str(&format!("by {}\n\n", md_escape(project.author.trim())));
        }
        let contact = contact_lines(project);
        if !contact.is_empty() {
            // Two trailing spaces make each line its own line in Markdown.
            let lines: Vec<String> = contact.iter().map(|line| md_escape(line)).collect();
            out.push_str(&format!("{}\n\n", lines.join("  \n")));
        }
        out.push_str("---\n\n");
    }
    let toc = |out: &mut String| {
        if settings.include_toc {
            out.push_str(&format!("## {}\n\n", md_escape(settings.toc_heading())));
            for (i, title) in contents_entries(project, settings).iter().enumerate() {
                out.push_str(&format!("{}. {}\n", i + 1, md_escape(title)));
            }
            out.push('\n');
        }
    };
    let slot = toc_slot(project, settings);
    if slot == 0 {
        toc(&mut out);
    }
    for (n, doc) in front_matter(project, settings).into_iter().enumerate() {
        if !doc.heading_title().is_empty() {
            out.push_str(&format!("## {}\n\n", md_escape(doc.heading_title())));
        }
        for group in prose_groups(project, doc, settings) {
            out.push_str(&markdown_prose_group(&group));
            out.push_str("\n\n");
        }
        if slot == n + 1 {
            toc(&mut out);
        }
    }
    let sections = manuscript_sections(project, settings);
    for (i, section) in sections.iter().enumerate() {
        let title = section_title(&sections, i, settings);
        if section.doc.medium.is_script() {
            // A script prints only what the writer typed, as in the PDF.
            out.push_str("```fountain\n");
            let blocks = screenplay_blocks(project, section.doc);
            out.push_str(&script::to_fountain(&blocks, section.doc.medium));
            out.push_str("```\n\n");
        } else {
            if !title.is_empty() {
                out.push_str(&format!("## {}\n\n", md_escape(&title)));
            }
            for group in prose_groups(project, section.doc, settings) {
                out.push_str(&markdown_prose_group(&group));
                out.push_str("\n\n");
            }
        }
    }
    for doc in back_matter(project, settings) {
        if !doc.heading_title().is_empty() {
            out.push_str(&format!("## {}\n\n", md_escape(doc.heading_title())));
        }
        for group in prose_groups(project, doc, settings) {
            out.push_str(&markdown_prose_group(&group));
            out.push_str("\n\n");
        }
    }
    out
}
