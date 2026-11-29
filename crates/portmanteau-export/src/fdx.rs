use super::*;

pub(crate) fn fdx_type(kind: ElementKind) -> &'static str {
    match kind {
        ElementKind::SceneHeading => "Scene Heading",
        ElementKind::Action => "Action",
        ElementKind::Character => "Character",
        ElementKind::Parenthetical => "Parenthetical",
        ElementKind::Dialogue => "Dialogue",
        ElementKind::Transition => "Transition",
        ElementKind::Shot => "Shot",
        ElementKind::Act => "General",
        ElementKind::Scene => "General",
        ElementKind::StageDirection => "Action",
        ElementKind::Lyric => "Lyric",
        ElementKind::General => "General",
        ElementKind::Extension => "Extension",
        ElementKind::Intercut => "Transition",
        ElementKind::Subheading => "Scene Heading",
    }
}

pub(crate) fn fdx_style_attr(marks: &[InlineMark]) -> String {
    let mut parts = Vec::new();
    for (mark, name) in [
        (InlineMark::Bold, "Bold"),
        (InlineMark::Italic, "Italic"),
        (InlineMark::Underline, "Underline"),
        (InlineMark::Strikethrough, "Strikethrough"),
    ] {
        if marks.contains(&mark) {
            parts.push(name);
        }
    }
    parts.join("+")
}

/// Write one paragraph's runs, preserving inline emphasis in Final Draft's
/// `<Text Style="...">` attribute. Rich images contribute an explicit
/// placeholder because FDX cannot embed their pixels here.
pub(crate) fn fdx_runs(paragraph: &RichParagraph, uppercase: bool) -> String {
    let mut out = String::new();
    for item in &paragraph.content {
        match item {
            InlineContent::Text(run) => {
                if run.text.is_empty() {
                    continue;
                }
                let text = if uppercase {
                    run.text.to_uppercase()
                } else {
                    run.text.clone()
                };
                let style = fdx_style_attr(&run.marks);
                if style.is_empty() {
                    out.push_str(&format!("<Text>{}</Text>", xml_escape(&text)));
                } else {
                    out.push_str(&format!(
                        "<Text Style=\"{style}\">{}</Text>",
                        xml_escape(&text)
                    ));
                }
            }
            // Final Draft keeps a line break inside a paragraph as a newline in the text.
            InlineContent::Note(_) => {}
            InlineContent::HardBreak => out.push_str("<Text>\n</Text>"),
            InlineContent::Image(image) => {
                let label = if image.alt_text.is_empty() {
                    "[Image]".to_owned()
                } else {
                    format!("[Image: {}]", image.alt_text)
                };
                out.push_str(&format!("<Text>{}</Text>", xml_escape(&label)));
            }
        }
    }
    out
}

pub(crate) fn fdx_manuscript(project: &Project, settings: &ExportSettings) -> String {
    let mut out = String::new();
    out.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?>\n");
    out.push_str("<FinalDraft DocumentType=\"Script\" Template=\"No\" Version=\"5\">\n");
    if settings.include_title_page {
        out.push_str("  <TitlePage><Content>\n");
        out.push_str(&format!(
            "    <Paragraph Type=\"Title\"><Text>{}</Text></Paragraph>\n",
            xml_escape(&project.title)
        ));
        if !project.subtitle.trim().is_empty() {
            out.push_str(&format!(
                "    <Paragraph Type=\"Subtitle\"><Text>{}</Text></Paragraph>\n",
                xml_escape(&project.subtitle)
            ));
        }
        out.push_str(&format!(
            "    <Paragraph Type=\"Author\"><Text>{}</Text></Paragraph>\n",
            xml_escape(&project.author)
        ));
        out.push_str("  </Content></TitlePage>\n");
    }
    out.push_str("  <Content>\n");
    let mut scene = 0u32;
    for section in manuscript_sections(project, settings) {
        if section.doc.medium.is_script() {
            let fallback = StyleSheet::film_screenplay(&project.styles);
            let sheet = project
                .style_sheets
                .iter()
                .find(|sheet| sheet.id == section.doc.style_sheet_id)
                .unwrap_or(&fallback);
            // Paragraphs first, so dual-dialogue pairs can be wrapped in
            // <DualDialogue> as Final Draft writes them.
            let mut lines: Vec<(Block, String)> = Vec::new();
            for paragraph in &section.doc.content.paragraphs {
                let style = sheet.style(&paragraph.style_id);
                let kind = style
                    .and_then(|style| style.semantic_kind)
                    .or_else(|| {
                        portmanteau_core::rich_text::script_kind_for_style_id(
                            &paragraph.style_id,
                        )
                    })
                    .unwrap_or(ElementKind::General);
                let uppercase = style
                    .map(|style| style.format.uppercase)
                    .unwrap_or_else(|| settings.styles.style_for_kind(kind).uppercase);
                let runs = fdx_runs(paragraph, uppercase);
                if runs.is_empty() {
                    continue;
                }
                let number = if settings.include_scene_numbers && kind == ElementKind::SceneHeading {
                    scene += 1;
                    format!(" Number=\"{scene}\"")
                } else {
                    String::new()
                };
                let mut block = Block::new(kind, paragraph.plain_text());
                block.dual = kind == ElementKind::Character
                    && paragraph.style_id == portmanteau_core::rich_text::DUAL_CHARACTER_STYLE;
                lines.push((
                    block,
                    format!("<Paragraph Type=\"{}\"{number}>{runs}</Paragraph>\n", fdx_type(kind)),
                ));
            }
            let blocks: Vec<Block> = lines.iter().map(|(b, _)| b.clone()).collect();
            let pairs = portmanteau_core::script::dual_groups(&blocks);
            for (index, (_, xml)) in lines.iter().enumerate() {
                if pairs.iter().any(|p| p.left.start == index) {
                    out.push_str("    <Paragraph><DualDialogue>\n");
                }
                out.push_str("    ");
                out.push_str(xml);
                if pairs.iter().any(|p| p.right.end == index + 1) {
                    out.push_str("    </DualDialogue></Paragraph>\n");
                }
            }
        } else {
            out.push_str(&format!(
                "    <Paragraph Type=\"General\"><Text>{}</Text></Paragraph>\n",
                xml_escape(&section.heading)
            ));
            for para in paragraphs(&section.doc.body_text()) {
                out.push_str(&format!(
                    "    <Paragraph Type=\"Action\"><Text>{}</Text></Paragraph>\n",
                    xml_escape(&para)
                ));
            }
        }
    }
    out.push_str("  </Content>\n</FinalDraft>\n");
    out
}
