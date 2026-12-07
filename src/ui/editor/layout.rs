//! Turning rich paragraphs into egui layout jobs and galleys: styles, floating pictures, inline marks.

use super::*;

pub(super) fn script_paragraph_style(
    content: &portmanteau_core::RichDocument,
    sheet: &portmanteau_core::StyleSheet,
    styles: &portmanteau_core::ElementStyles,
    index: usize,
) -> (ElementKind, portmanteau_core::ElementStyle, bool) {
    let style_id = content
        .paragraphs
        .get(index)
        .map(|paragraph| paragraph.style_id.as_str())
        .unwrap_or(sheet.default_style.as_str());
    let paragraph_style = sheet.style(style_id);
    let kind = paragraph_style
        .and_then(|style| style.semantic_kind)
        .unwrap_or(ElementKind::Action);
    let element_style = paragraph_style
        .map(|style| style.format.clone())
        .unwrap_or_else(|| styles.style_for_kind(kind).clone());
    let uppercase = element_style.uppercase;
    (kind, element_style, uppercase)
}

pub(crate) fn script_flow_layout_job(
    text: &str,
    content: &portmanteau_core::RichDocument,
    sheet: &portmanteau_core::StyleSheet,
    styles: &portmanteau_core::ElementStyles,
    zoom: f32,
    wrap_width: f32,
    misspelled: &[(usize, usize)],
) -> egui::text::LayoutJob {
    use egui::text::LayoutJob;

    remember_link_spans(text, content);
    let mut job = LayoutJob::default();
    job.wrap.max_width = wrap_width;
    let mut byte_start = 0usize;
    let dual = dual_paragraphs(content, sheet);
    let lines = if text.is_empty() {
        vec![""]
    } else {
        text.split_inclusive('\n').collect::<Vec<_>>()
    };
    for (index, line) in lines.into_iter().enumerate() {
        let (_, element_style, _) = script_paragraph_style(content, sheet, styles, index);
        let font_size = element_style.size.max(6.0) * zoom;
        let leading = paragraph_leading(
            &element_style,
            zoom,
            wrap_width,
            line.trim_end_matches('\n').chars().count(),
            font_size,
        );
        append_script_paragraph(
            &mut job, line, index, byte_start, content, sheet, styles, zoom, misspelled, leading,
            dual.contains(&index),
        );
        byte_start += line.len();
    }
    job
}

/// Lay the screenplay out paragraph by paragraph, each wrapped to its own
/// column (left and right indents), then stack the rows into one galley with
/// the styles' space before/after and alignment. One TextEdit still owns the
/// caret and selection; only the row positions differ from a plain job.
#[allow(clippy::too_many_arguments)]
pub(crate) fn script_flow_galley(
    ui: &egui::Ui,
    text: &str,
    content: &portmanteau_core::RichDocument,
    sheet: &portmanteau_core::StyleSheet,
    styles: &portmanteau_core::ElementStyles,
    zoom: f32,
    wrap_width: f32,
    misspelled: &[(usize, usize)],
) -> std::sync::Arc<egui::Galley> {
    use egui::text::LayoutJob;

    let ppp = ui.ctx().pixels_per_point();
    let snap = |v: f32| (v * ppp).round() / ppp;
    let full = std::sync::Arc::new(script_flow_layout_job(
        text, content, sheet, styles, zoom, wrap_width, misspelled,
    ));
    let paragraphs: Vec<&str> = text.split('\n').collect();
    let count = paragraphs.len();
    let mut template: Option<egui::Galley> = None;
    let mut rows: Vec<egui::epaint::text::PlacedRow> = Vec::new();
    let mut y = 0.0f32;
    let mut prev_after = 0.0f32;
    let mut byte_start = 0usize;
    let mut right_edge = wrap_width;
    let dual = dual_paragraphs(content, sheet);
    let mut float: Option<FloatBox> = None;
    for (index, line) in paragraphs.iter().enumerate() {
        let (kind, style, _) = script_paragraph_style(content, sheet, styles, index);
        // "FADE IN:" opens the script flush left rather than as a right-hand cue.
        let flush_left = kind == ElementKind::Transition
            && line.trim_start().to_uppercase().starts_with("FADE IN");
        let indent = style.indent.max(0.0) * zoom;
        let right_indent = style.right_indent.max(0.0) * zoom;
        let column = (wrap_width - indent - right_indent).max(24.0 * zoom);
        if index > 0 {
            y += prev_after + style.before.max(0.0) * zoom;
        }
        // A picture that text runs around does not take a line of its own: it
        // becomes a box the following paragraphs flow beside, like a float in
        // HTML. Its own line is almost no height.
        let wrapped = content.paragraphs.get(index).and_then(wrapped_picture);
        if let Some(image) = wrapped {
            let clear = float.as_ref().map_or(0.0, |f: &FloatBox| f.bottom);
            y = y.max(clear);
            let width = image.width.unwrap_or(240.0).max(12.0) * zoom;
            let height = image.height.unwrap_or(150.0).max(12.0) * zoom;
            let room = if image.caption.trim().is_empty() { 0.0 } else { CAPTION_ROOM * zoom };
            let padding = image.padding.max(0.0) * zoom;
            float = Some(FloatBox {
                on_left: image.align == portmanteau_core::PictureAlign::Left,
                width: width + padding,
                bottom: y + height + room + padding,
            });
        }
        // Rows that start above the bottom of a float run beside it.
        let beside = float.as_ref().filter(|f| f.bottom > y + 0.5 && wrapped.is_none()).cloned();
        let narrow = beside.as_ref().map_or(0.0, |f| f.width);
        let align = if flush_left {
            portmanteau_core::Alignment::Left
        } else {
            style.align
        };
        let mut job = LayoutJob::default();
        job.wrap.max_width = (column - narrow).max(24.0 * zoom);
        job.justify = align == portmanteau_core::Alignment::Justify;
        append_script_paragraph(
            &mut job, line, index, byte_start, content, sheet, styles, zoom, misspelled, 0.0,
            dual.contains(&index),
        );
        byte_start += line.len() + 1;
        let galley = ui.ctx().fonts_mut(|fonts| fonts.layout_job(job.clone()));
        let first_indent = style.first_line_indent.max(0.0) * zoom;
        // How many rows sit beside the float; the rest are laid out again at
        // the full width.
        let beside_rows = match &beside {
            Some(f) => galley
                .rows
                .iter()
                .take_while(|placed| y + placed.pos.y < f.bottom)
                .count()
                .max(1),
            None => galley.rows.len(),
        };
        let split = beside_rows < galley.rows.len();
        let mut place = |rows: &mut Vec<egui::epaint::text::PlacedRow>,
                         placed: &egui::epaint::text::PlacedRow,
                         row_index: usize,
                         top: f32,
                         width_available: f32,
                         shift: f32,
                         last_in_paragraph: bool| {
            let mut placed = placed.clone();
            let width = placed.row.size.x;
            let x = match align {
                portmanteau_core::Alignment::Right => {
                    indent + shift + (width_available - width).max(0.0)
                }
                portmanteau_core::Alignment::Center => {
                    indent + shift + ((width_available - width) * 0.5).max(0.0)
                }
                _ => indent + shift + if row_index == 0 { first_indent } else { 0.0 },
            };
            placed.pos = egui::pos2(snap(x), snap(top + placed.pos.y));
            // The last row of a paragraph ends in the paragraph break (unless it is
            // the final paragraph); a row that ends in a line break inside the
            // paragraph keeps the newline it was laid out with, or the characters
            // after it would all be counted one place early.
            placed.ends_with_newline = if last_in_paragraph {
                index + 1 < count
            } else {
                placed.ends_with_newline
            };
            right_edge = right_edge.max(placed.pos.x + width);
            rows.push(placed);
        };
        let shift = match &beside {
            Some(f) if f.on_left => f.width,
            _ => 0.0,
        };
        for (row_index, placed) in galley.rows.iter().take(beside_rows).enumerate() {
            place(&mut rows, placed, row_index, y, column - narrow, shift, !split && row_index + 1 == galley.rows.len());
        }
        let mut height = galley.rect.height();
        if split {
            let head_bottom = galley
                .rows
                .get(beside_rows - 1)
                .map_or(0.0, |r| r.pos.y + r.row.size.y);
            let head_chars: usize = galley
                .rows
                .iter()
                .take(beside_rows)
                .map(|r| r.row.char_count_excluding_newline().0)
                .sum();
            let tail_job = job_from_char(&job, head_chars, column);
            let tail = ui.ctx().fonts_mut(|fonts| fonts.layout_job(tail_job));
            for (row_index, placed) in tail.rows.iter().enumerate() {
                place(&mut rows, placed, row_index + 1, y + head_bottom, column, 0.0, row_index + 1 == tail.rows.len());
            }
            height = head_bottom + tail.rect.height();
        }
        y += height;
        prev_after = style.after.max(0.0) * zoom;
        if template.is_none() {
            template = Some((*galley).clone());
        }
    }
    if let Some(f) = &float {
        y = y.max(f.bottom);
    }
    let mut out = template.unwrap_or_else(|| {
        (*ui.ctx().fonts_mut(|fonts| fonts.layout_job(LayoutJob::default()))).clone()
    });
    let mut bounds = egui::Rect::NOTHING;
    let (mut vertices, mut indices) = (0usize, 0usize);
    for placed in &rows {
        let b = placed.row.visuals.mesh_bounds;
        if b.is_positive() {
            bounds |= b.translate(placed.pos.to_vec2());
        }
        vertices += placed.row.visuals.mesh.vertices.len();
        indices += placed.row.visuals.mesh.indices.len();
    }
    out.rows = rows;
    out.rect = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(right_edge, y));
    out.mesh_bounds = bounds;
    out.num_vertices = vertices;
    out.num_indices = indices;
    out.job = full;
    std::sync::Arc::new(out)
}

/// The space a wrapped picture takes at one side of the page while the text
/// that follows runs beside it.
#[derive(Clone)]
pub(super) struct FloatBox {
    on_left: bool,
    /// Picture width plus the space kept around it.
    width: f32,
    /// Where the box ends, down the page.
    bottom: f32,
}

/// The picture of a paragraph that holds one picture and nothing else, when
/// text is set to wrap around it (it sits left or right, never centred).
pub(crate) fn wrapped_picture(paragraph: &portmanteau_core::RichParagraph) -> Option<&portmanteau_core::ImageObject> {
    use portmanteau_core::InlineContent;
    let mut picture = None;
    for item in &paragraph.content {
        match item {
            InlineContent::Image(image) if picture.is_none() => picture = Some(image),
            InlineContent::Text(run) if run.text.trim().is_empty() => {}
            _ => return None,
        }
    }
    picture.filter(|image| image.wrap && image.align != portmanteau_core::PictureAlign::Center)
}

/// The same job from the given character on, at another width: the rest of a
/// paragraph that has passed the bottom of a picture.
pub(super) fn job_from_char(job: &egui::text::LayoutJob, chars: usize, width: f32) -> egui::text::LayoutJob {
    use egui::epaint::text::ByteRangeExt;
    let start = job.text.char_indices().nth(chars).map_or(job.text.len(), |(byte, _)| byte);
    let mut out = egui::text::LayoutJob { wrap: job.wrap.clone(), ..Default::default() };
    out.wrap.max_width = width;
    for section in &job.sections {
        let range = section.byte_range.as_usize();
        if range.end <= start {
            continue;
        }
        out.append(&job.text[range.start.max(start)..range.end], 0.0, section.format.clone());
    }
    out
}

/// Whether a paragraph style is a heading: the chapter heading, or any style
/// the sheet names as one. The exporters make the same call.
pub(crate) fn is_heading_style(style_id: &str, sheet: &portmanteau_core::StyleSheet) -> bool {
    style_id == "chapter-heading"
        || sheet
            .style(style_id)
            .is_some_and(|style| style.name.to_ascii_lowercase().contains("heading"))
}

#[allow(clippy::too_many_arguments)]
/// The paragraphs that make up the second speaker of each dual-dialogue pair.
pub(super) fn dual_paragraphs(
    content: &portmanteau_core::RichDocument,
    sheet: &portmanteau_core::StyleSheet,
) -> std::collections::HashSet<usize> {
    let blocks = content.to_script_blocks(sheet);
    portmanteau_core::script::dual_groups(&blocks)
        .into_iter()
        .flat_map(|pair| pair.right)
        .collect()
}

pub(super) fn append_script_paragraph(
    job: &mut egui::text::LayoutJob,
    line: &str,
    index: usize,
    byte_start: usize,
    content: &portmanteau_core::RichDocument,
    sheet: &portmanteau_core::StyleSheet,
    styles: &portmanteau_core::ElementStyles,
    zoom: f32,
    misspelled: &[(usize, usize)],
    leading: f32,
    dual: bool,
) {
    let (kind, element_style, uppercase) = script_paragraph_style(content, sheet, styles, index);
    let family = family_for_font(&element_style.font);
    let font_size = element_style.size.max(6.0) * zoom;
    let format = egui::TextFormat {
        font_id: FontId::new(font_size, family),
        color: element_ink(kind),
        // The second speaker of dual dialogue, who speaks with the one above, is tinted.
        background: if dual { ACCENT_SOFT() } else { egui::Color32::TRANSPARENT },
        line_height: Some(font_size * element_style.leading.max(0.85)),
        italics: element_style.italic,
        ..Default::default()
    };
    let display_line = transform_for_display(line, uppercase);
    let paragraph = content.paragraphs.get(index);
    let heading = paragraph.is_some_and(|p| is_heading_style(&p.style_id, sheet));
    let raw_char_bytes: Vec<usize> = line.char_indices().map(|(byte, _)| byte).collect();
    let display_char_bytes: Vec<usize> =
        display_line.char_indices().map(|(byte, _)| byte).collect();
    let mut keys = Vec::with_capacity(raw_char_bytes.len());
    for (char_index, raw_byte) in raw_char_bytes.iter().enumerate() {
        let global_byte = byte_start + raw_byte;
        let char_end = raw_char_bytes
            .get(char_index + 1)
            .copied()
            .unwrap_or(line.len());
        let marks = paragraph
            .map(|paragraph| inline_marks_at(&paragraph.content, char_index))
            .unwrap_or_default();
        let linked = paragraph.is_some_and(|paragraph| inline_linked_at(&paragraph.content, char_index));
        // An address is not prose: linked text is never flagged as misspelled.
        let misspelled_char = !uppercase
            && !linked
            && misspelled
                .iter()
                .any(|span| span.0 < byte_start + char_end && span.1 > global_byte);
        keys.push((marks, misspelled_char, linked));
    }
    if keys.is_empty() {
        job.append("", leading, format);
        return;
    }
    let mut first = true;
    let mut start_char = 0usize;
    while start_char < keys.len() {
        let key = keys[start_char].clone();
        let mut end_char = start_char + 1;
        while end_char < keys.len() && keys[end_char] == key {
            end_char += 1;
        }
        let start_byte = display_char_bytes[start_char];
        let end_byte = display_char_bytes
            .get(end_char)
            .copied()
            .unwrap_or(display_line.len());
        let mut run_format = format.clone();
        // A heading is set bold, as every export sets it.
        let mut marks = key.0.clone();
        // The style's own character formatting applies to every run in it.
        for (on, mark) in [
            (element_style.bold, portmanteau_core::InlineMark::Bold),
            (element_style.underline, portmanteau_core::InlineMark::Underline),
            (element_style.strikethrough, portmanteau_core::InlineMark::Strikethrough),
        ] {
            if on && !marks.contains(&mark) {
                marks.push(mark);
            }
        }
        if heading {
            run_format.color = HEADING();
        }
        apply_inline_marks(&mut run_format, &marks);
        if end_char == start_char + 1 {
            if let Some(image) = paragraph
                .and_then(|paragraph| inline_image_at(&paragraph.content, start_char))
            {
                let image_height = image.height.unwrap_or(20.0) * zoom;
                run_format.font_id.size = image_height.max(font_size);
                // Room under a standalone picture for its caption.
                let room = if image.caption.trim().is_empty() { 0.0 } else { CAPTION_ROOM * zoom };
                if paragraph.and_then(wrapped_picture).is_some() {
                    // Text runs beside it, so its own line takes almost no room.
                    run_format.font_id.size = 2.0 * zoom;
                    run_format.line_height = Some(2.0 * zoom);
                } else {
                    run_format.line_height = Some(image_height.max(font_size) + room);
                }
                run_format.color = Color32::TRANSPARENT;
            }
        }
        if key.2 {
            // A link reads as one: blue and underlined.
            run_format.color = INFO();
            run_format.underline = Stroke::new(1.0, INFO());
        }
        if key.1 {
            run_format.underline = Stroke::new(1.4, DANGER());
        }
        job.append(
            &display_line[start_byte..end_byte],
            if first { leading } else { 0.0 },
            run_format,
        );
        first = false;
        start_char = end_char;
    }
}

/// Left offset of a paragraph's first line: its indent, or the centring /
/// right-alignment offset for a line of `chars` characters.
pub(super) fn paragraph_leading(
    style: &portmanteau_core::ElementStyle,
    zoom: f32,
    wrap_width: f32,
    chars: usize,
    font_size: f32,
) -> f32 {
    let measured_width = chars as f32 * font_size * 0.6;
    let aligned_indent = match style.align {
        portmanteau_core::Alignment::Left | portmanteau_core::Alignment::Justify => 0.0,
        portmanteau_core::Alignment::Center => (wrap_width - measured_width) * 0.5,
        portmanteau_core::Alignment::Right => wrap_width - measured_width,
    };
    (style.indent + style.first_line_indent)
        .max(aligned_indent)
        .max(0.0)
        * zoom
}

/// The piece of paragraph content that covers character `char_index`: the text
/// run holding it, a hard break or a picture. `None` past the end.
pub(super) fn inline_at(
    content: &[portmanteau_core::InlineContent],
    char_index: usize,
) -> Option<&portmanteau_core::InlineContent> {
    let mut offset = 0usize;
    for item in content {
        let length = match item {
            portmanteau_core::InlineContent::Text(run) => run.text.chars().count(),
            portmanteau_core::InlineContent::HardBreak | portmanteau_core::InlineContent::Image(_) | portmanteau_core::InlineContent::Note(_) => 1,
        };
        if char_index < offset + length {
            return Some(item);
        }
        offset += length;
    }
    None
}

pub(super) fn inline_marks_at(
    content: &[portmanteau_core::InlineContent],
    char_index: usize,
) -> Vec<portmanteau_core::InlineMark> {
    match inline_at(content, char_index) {
        Some(portmanteau_core::InlineContent::Text(run)) => run.marks.clone(),
        _ => Vec::new(),
    }
}

/// The marks on the character at `char_index` of the whole document (a
/// paragraph break counts as one character).
pub(super) fn marks_at_document_char(content: &portmanteau_core::RichDocument, char_index: usize) -> Vec<portmanteau_core::InlineMark> {
    let mut offset = 0usize;
    for paragraph in &content.paragraphs {
        let length = paragraph.content.iter().map(|item| match item {
            portmanteau_core::InlineContent::Text(run) => run.text.chars().count(),
            _ => 1,
        }).sum::<usize>();
        if char_index <= offset + length {
            return inline_marks_at(&paragraph.content, char_index - offset);
        }
        offset += length + 1;
    }
    Vec::new()
}

/// The ink a script element is typed in: the theme's scene-heading and
/// character colours, otherwise the page text.
pub(crate) fn element_ink(kind: ElementKind) -> Color32 {
    match kind {
        ElementKind::SceneHeading => SCENE_HEADING(),
        ElementKind::Character => CHARACTER(),
        _ => PAPER_TEXT(),
    }
}


pub(super) fn inline_linked_at(content: &[portmanteau_core::InlineContent], char_index: usize) -> bool {
    matches!(inline_at(content, char_index), Some(portmanteau_core::InlineContent::Text(run)) if run.link.is_some())
}

pub(super) fn inline_image_at(
    content: &[portmanteau_core::InlineContent],
    char_index: usize,
) -> Option<&portmanteau_core::ImageObject> {
    match inline_at(content, char_index) {
        Some(portmanteau_core::InlineContent::Image(image)) => Some(image),
        _ => None,
    }
}

pub(super) fn apply_inline_marks(
    format: &mut egui::TextFormat,
    marks: &[portmanteau_core::InlineMark],
) {
    use portmanteau_core::InlineMark;
    if marks.contains(&InlineMark::Bold) {
        // The bold face of the family the text is already in (a serif stays a
        // serif); these families are registered in `theme::install`.
        let family = match &format.font_id.family {
            egui::FontFamily::Monospace => "page-mono-bold",
            egui::FontFamily::Name(name) if name.contains("sans") => "page-sans-bold",
            _ => "page-serif-bold",
        };
        format.font_id.family = egui::FontFamily::Name(family.into());
    }
    // The style's own italic (stage directions) stays; an Italic mark adds to it.
    format.italics = format.italics || marks.contains(&InlineMark::Italic);
    format.underline = if marks.contains(&InlineMark::Underline) {
        Stroke::new(1.0, format.color)
    } else {
        Stroke::NONE
    };
    format.strikethrough = if marks.contains(&InlineMark::Strikethrough) {
        Stroke::new(1.0, format.color)
    } else {
        Stroke::NONE
    };
    if marks.contains(&InlineMark::Highlight) {
        format.background = Color32::from_rgb(255, 235, 120);
    }
}

/// Apply an all-caps paragraph style for display without changing the
/// canonical text. Avoid Unicode expansions that would desynchronise egui's
/// character-index caret positions from the stored buffer.
/// A line break inside a paragraph is stored in the editor's text as
/// `LINE_BREAK` (so it differs from a paragraph's "\n"); the layout draws it as a
/// newline. One character each, so caret positions stay the same.
pub(crate) fn visible_line_breaks(text: &str) -> String {
    // A note's marker holds the place of its number badge, drawn over it: an em space.
    text.replace(portmanteau_core::LINE_BREAK, "\n").replace(portmanteau_core::NOTE_MARK, "\u{2003}")
}

pub(super) fn transform_for_display(text: &str, uppercase: bool) -> String {
    if !uppercase {
        return visible_line_breaks(text);
    }
    text.chars()
        .map(|ch| {
            if ch == portmanteau_core::LINE_BREAK {
                return '\n';
            }
            if ch == portmanteau_core::NOTE_MARK {
                return '\u{2003}';
            }
            let mut upper = ch.to_uppercase();
            match (upper.next(), upper.next()) {
                (Some(first), None) => first,
                _ => ch,
            }
        })
        .collect()
}

/// The face a title line is set in: the style's family, in its bold face when
/// the style is bold.
pub(crate) fn heading_font(style: &portmanteau_core::ElementStyle, zoom: f32) -> FontId {
    let mut format = egui::TextFormat {
        font_id: FontId::new(style.size.max(6.0) * zoom, family_for_font(&style.font)),
        ..Default::default()
    };
    if style.bold {
        apply_inline_marks(&mut format, &[portmanteau_core::InlineMark::Bold]);
    }
    format.font_id
}

/// Where a title line sits across the page, from its style.
pub(crate) fn heading_align(style: &portmanteau_core::ElementStyle) -> egui::Align2 {
    match style.align {
        portmanteau_core::Alignment::Center => egui::Align2::CENTER_TOP,
        portmanteau_core::Alignment::Right => egui::Align2::RIGHT_TOP,
        _ => egui::Align2::LEFT_TOP,
    }
}

/// Lay a document's title out in its heading style (the chapter heading of
/// the compiled book): font, size, bold, italic, underline, strike-through,
/// and capitals, exactly as the style says. The text itself is
/// never changed.
pub(crate) fn heading_title_galley(
    ui: &egui::Ui,
    text: &str,
    style: &portmanteau_core::ElementStyle,
    zoom: f32,
    color: Color32,
    wrap_width: f32,
) -> std::sync::Arc<egui::Galley> {
    let font_id = heading_font(style, zoom);
    let format = egui::TextFormat {
        font_id,
        color,
        italics: style.italic,
        underline: if style.underline { Stroke::new(1.0, color) } else { Stroke::NONE },
        strikethrough: if style.strikethrough { Stroke::new(1.0, color) } else { Stroke::NONE },
        ..Default::default()
    };
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = wrap_width;
    job.halign = match style.align {
        portmanteau_core::Alignment::Center => egui::Align::Center,
        portmanteau_core::Alignment::Right => egui::Align::RIGHT,
        _ => egui::Align::LEFT,
    };
    job.append(&transform_for_display(text, style.uppercase), 0.0, format);
    ui.ctx().fonts_mut(|fonts| fonts.layout_job(job))
}
