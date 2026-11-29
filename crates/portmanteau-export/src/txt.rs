use super::*;

pub(crate) fn txt_manuscript(project: &Project, settings: &ExportSettings) -> String {
    let mut out = String::new();
    if settings.include_title_page && project.compile_plan(settings).kind.is_script() {
        // The script cover as plain text: centred on a 60-column page, with
        // a blank line wherever the cover has a gap, then a rule.
        for line in script_cover_lines(project, settings) {
            if line.style.before > 0.0 {
                out.push('\n');
            }
            let room = 60usize.saturating_sub(line.text.chars().count());
            let pad = match line.style.align {
                Alignment::Center => room / 2,
                Alignment::Right => room,
                _ => 0,
            };
            out.push_str(&format!("{}{}\n", " ".repeat(pad), line.text));
        }
        out.push_str("\n\n");
    } else if settings.include_title_page {
        out.push_str(&format!("{}\n", project.title.to_uppercase()));
        if !project.subtitle.trim().is_empty() {
            out.push_str(&format!("{}\n", project.subtitle.trim()));
        }
        if !project.author.trim().is_empty() {
            out.push_str(&format!("\nby {}\n", project.author.trim()));
        }
        let contact = contact_lines(project);
        if !contact.is_empty() {
            out.push('\n');
            for line in contact {
                out.push_str(&format!("{line}\n"));
            }
        }
        out.push('\n');
        out.push_str(&"-".repeat(40));
        out.push_str("\n\n");
    }
    let toc = |out: &mut String| {
        if settings.include_toc {
            out.push_str(&format!("{}\n\n", settings.toc_heading().to_uppercase()));
            for (index, title) in contents_entries(project, settings).iter().enumerate() {
                out.push_str(&format!("{}. {}\n", index + 1, title));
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
            out.push_str(&format!("{}\n\n", doc.heading_title().to_uppercase()));
        }
        for para in prose_paragraphs(project, doc, settings) {
            out.push_str(&para.plain_text());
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
            out.push('\n');
            let blocks = screenplay_blocks(project, section.doc);
            let pairs = script::dual_groups(&blocks);
            let mut index = 0;
            while index < blocks.len() {
                if let Some(pair) = pairs.iter().find(|pair| pair.left.start == index) {
                    // Dual dialogue: the two speakers in two columns.
                    for line in script::dual_to_plain(&blocks[pair.left.clone()], &blocks[pair.right.clone()], 33, 4) {
                        out.push_str(line.trim_end());
                        out.push('\n');
                    }
                    out.push('\n');
                    index = pair.right.end;
                    continue;
                }
                out.push_str(&script::block_to_plain(&blocks[index]));
                out.push_str("\n\n");
                index += 1;
            }
        } else {
            let heading = title.to_uppercase();
            if heading.is_empty() {
                out.push('\n');
            } else {
                out.push_str(&format!("\n{heading}\n{}\n\n", "-".repeat(heading.chars().count())));
            }
            for para in prose_paragraphs(project, section.doc, settings) {
                out.push_str(&para.plain_text());
                out.push_str("\n\n");
            }
        }
    }
    for doc in back_matter(project, settings) {
        if doc.heading_title().is_empty() {
            out.push('\n');
        } else {
            out.push_str(&format!("\n{}\n\n", doc.heading_title().to_uppercase()));
        }
        for para in prose_paragraphs(project, doc, settings) {
            out.push_str(&para.plain_text());
            out.push_str("\n\n");
        }
    }
    out
}
