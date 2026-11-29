//! Single-file HTML: one scrolling page whose text column is the compile's
//! page width, styled by the shared web stylesheet.

use super::*;

pub(crate) fn html_manuscript(project: &Project, settings: &ExportSettings) -> String {
    let mut classes = ParagraphClasses::default();
    classes.pictures = PictureMode::Embedded(settings.asset_root.clone());
    let sections = manuscript_sections(project, settings);
    let mut body = String::new();

    if settings.include_title_page {
        body.push_str("<header>\n");
        body.push_str(&html_title_page(project, settings));
        body.push_str("</header>\n");
    }
    let toc = |body: &mut String| {
        if settings.include_toc {
            body.push_str(&format!("<nav class=\"toc\"><h2 class=\"heading\">{}</h2><ol>\n", html_escape(settings.toc_heading())));
            for index in 0..sections.len() {
                let title = section_label(&sections, index, settings);
                body.push_str(&format!(
                    "<li><a href=\"#s{index}\">{}</a></li>\n",
                    html_escape(&title)
                ));
            }
            body.push_str("</ol></nav>\n");
        }
    };
    let slot = toc_slot(project, settings);
    if slot == 0 {
        toc(&mut body);
    }
    for (n, doc) in front_matter(project, settings).into_iter().enumerate() {
        body.push_str(&matter_section("frontmatter", doc, project, settings, &mut classes));
        if slot == n + 1 {
            toc(&mut body);
        }
    }
    for (index, section) in sections.iter().enumerate() {
        let title = section_title(&sections, index, settings);
        // A script prints only what the writer typed, as in the PDF.
        let heading = if section.doc.medium.is_script() || title.is_empty() {
            String::new()
        } else {
            format!("<h2 class=\"heading\">{}</h2>", html_escape(&title))
        };
        // Scenes of a script run on; only a chapter-level document starts a page.
        let class = if starts_new_page(section.doc) { "chapter" } else { "run-on" };
        body.push_str(&format!("<section id=\"s{index}\" class=\"{class}\">{heading}\n"));
        body.push_str(&html_document_body(project, section.doc, settings, &mut classes));
        body.push_str("</section>\n");
    }
    for doc in back_matter(project, settings) {
        body.push_str(&matter_section("backmatter", doc, project, settings, &mut classes));
    }

    let css = stylesheet(project, settings, WebTarget::Html, &classes);
    // Backstop: nothing in a stylesheet may end the <style> element.
    let css = css.replace("</", "<\\/");
    format!(
        "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\"/>\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"/>\n\
         <title>{}</title>\n<style>\n{css}</style>\n</head>\n<body>\n<main class=\"page\">\n{body}</main>\n</body>\n</html>\n",
        html_escape(&project.title),
    )
}

fn matter_section(
    class: &str,
    doc: &Document,
    project: &Project,
    settings: &ExportSettings,
    classes: &mut ParagraphClasses,
) -> String {
    let heading = if doc.heading_title().is_empty() {
        String::new()
    } else {
        format!("<h2 class=\"heading\">{}</h2>", html_escape(doc.heading_title()))
    };
    format!(
        "<section class=\"{class}\">{heading}\n{}</section>\n",
        html_document_body(project, doc, settings, classes)
    )
}
