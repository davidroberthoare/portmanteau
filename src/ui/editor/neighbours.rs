//! The neighbouring documents beside the editor: the end of the previous
//! document above the page and the start of the next one below it. Clicking a
//! strip, or Page Down / Page Up at the very end / start of the text, reads on.

use super::*;

/// How many paragraphs of the neighbour a strip shows, and a cap on their size.
const PEEK_PARAGRAPHS: usize = 3;
const PEEK_CHARS: usize = 260;

/// Which way a strip leads.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Way {
    Previous,
    Next,
}

/// What a strip shows, copied out of the project so drawing can borrow freely.
struct Peek {
    id: String,
    title: String,
    text: String,
    script: bool,
}

fn peek(app: &PortmanteauApp, doc_id: &str, way: Way) -> Option<Peek> {
    let project = &app.ws.project;
    let other = project.neighbour_document(doc_id, way == Way::Next)?;
    let mut paragraphs: Vec<String> = other
        .content
        .paragraphs
        .iter()
        .map(|paragraph| paragraph.editor_text().replace('\u{FFFC}', ""))
        .filter(|text| !text.trim().is_empty())
        .collect();
    if way == Way::Previous {
        let from = paragraphs.len().saturating_sub(PEEK_PARAGRAPHS);
        paragraphs.drain(..from);
    } else {
        paragraphs.truncate(PEEK_PARAGRAPHS);
    }
    let paragraphs: Vec<String> = paragraphs
        .into_iter()
        .map(|text| clip(&text, way))
        .collect();
    let title = if other.title.trim().is_empty() {
        crate::ui::title_hint(other).to_string()
    } else {
        other.title.clone()
    };
    Some(Peek { id: other.id.clone(), title, text: paragraphs.join("\n"), script: other.medium.is_script() })
}

/// A paragraph cut to a few lines: its start going forward, its end going back.
fn clip(text: &str, way: Way) -> String {
    let count = text.chars().count();
    if count <= PEEK_CHARS {
        return text.to_string();
    }
    match way {
        Way::Next => format!("{}…", text.chars().take(PEEK_CHARS).collect::<String>()),
        Way::Previous => format!("…{}", text.chars().skip(count - PEEK_CHARS).collect::<String>()),
    }
}

/// Draw one strip; returns the document to open when it was clicked.
pub(super) fn strip(app: &PortmanteauApp, ui: &mut egui::Ui, doc_id: &str, way: Way) -> Option<(String, Way)> {
    if !app.settings.show_neighbours || app.focus_mode || PANE.get() != 0 {
        return None;
    }
    let peek = peek(app, doc_id, way)?;
    let caption = match way {
        Way::Previous => crate::i18n::trf("Previous · {title}", &[("title", peek.title.clone())]),
        Way::Next => crate::i18n::trf("Next · {title}", &[("title", peek.title.clone())]),
    };
    let family = if peek.script { egui::FontFamily::Monospace } else { egui::FontFamily::Proportional };
    let width = ui.available_width();
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = (width - 36.0).max(100.0);
    job.wrap.max_rows = 7;
    job.append(
        &peek.text,
        0.0,
        egui::TextFormat::simple(FontId::new(13.0, family), MUTED().gamma_multiply(0.85)),
    );
    let id = pane_id(("neighbour", doc_id, way == Way::Next));
    let response = ui
        .scope_builder(egui::UiBuilder::new().id_salt(id).sense(Sense::click()), |ui| {
            let hovered = ui.rect_contains_pointer(ui.max_rect());
            Frame::new()
                .fill(PANEL().gamma_multiply(if hovered { 1.0 } else { 0.7 }))
                .stroke(Stroke::new(1.0, if hovered { ACCENT() } else { BORDER() }))
                .corner_radius(CornerRadius::same(3))
                .inner_margin(Margin::symmetric(18, 10))
                .show(ui, |ui| {
                  ui.with_layout(Layout::top_down(Align::Min), |ui| {
                    ui.set_width(width - 36.0 - 2.0);
                    ui.label(
                        RichText::new(caption.to_uppercase())
                            .font(ui_small())
                            .color(MUTED())
                            .extra_letter_spacing(1.0),
                    );
                    if !peek.text.is_empty() {
                        ui.add_space(4.0);
                        ui.add(egui::Label::new(job).selectable(false));
                    }
                  });
                });
        })
        .response;
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    response.clicked().then(|| (peek.id, way))
}

/// Page Down at the end of the text and Page Up at its start (and Ctrl/Cmd+Alt
/// with Down / Up anywhere) read on. Checked before the text box draws, so the
/// key is taken before the box moves its own caret.
pub(super) fn keys(app: &PortmanteauApp, ui: &mut egui::Ui, doc_id: &str) -> Option<(String, Way)> {
    if !app.settings.show_neighbours || app.focus_mode || PANE.get() != 0 {
        return None;
    }
    let document = app.ws.project.document(doc_id)?;
    let ids = [pane_id(("prose_body", doc_id)), pane_id(("script_flow", doc_id))];
    let focused = ids.into_iter().find(|id| ui.memory(|memory| memory.has_focus(*id)))?;
    let length = document.content.char_count();
    let caret = egui::text_edit::TextEditState::load(ui.ctx(), focused)
        .and_then(|state| state.cursor.char_range())
        .map(|range| (range.primary.index.0, range.secondary.index.0));
    let (at_start, at_end) = match caret {
        Some((primary, secondary)) => (primary == 0 && secondary == 0, primary == length && secondary == length),
        None => (false, false),
    };
    let jump = Modifiers::COMMAND | Modifiers::ALT;
    let next = (at_end && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::PageDown)))
        || ui.input_mut(|i| i.consume_key(jump, Key::ArrowDown));
    let previous = (at_start && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::PageUp)))
        || ui.input_mut(|i| i.consume_key(jump, Key::ArrowUp));
    let way = if next {
        Way::Next
    } else if previous {
        Way::Previous
    } else {
        return None;
    };
    let other = app.ws.project.neighbour_document(doc_id, way == Way::Next)?;
    Some((other.id.clone(), way))
}

/// Open the neighbour with the caret where reading on begins: at its start
/// going forward, at its end going back.
pub(super) fn go(app: &mut PortmanteauApp, (id, way): (String, Way)) {
    let target = app.ws.project.document(&id).map(|doc| {
        let last = doc.content.paragraphs.len().saturating_sub(1);
        let end = doc.content.paragraphs.get(last).map(|p| p.editor_text().chars().count()).unwrap_or(0);
        (last, end)
    });
    app.open_doc(id.clone());
    let (paragraph, offset) = match (way, target) {
        (Way::Previous, Some(end)) => end,
        _ => (0, 0),
    };
    app.caret_request = Some(crate::app::CaretRequest { doc_id: id, paragraph, offset, select: 0, focus: true });
}
