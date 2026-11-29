//! Spell-check: the spelling panel, squiggles, the suggestion menu and the shared helpers other fields use.

use super::*;

/// The misspelled words of one document, worked out once per change of the
/// text or of the dictionary rather than once per frame.
pub struct SpellList {
    doc_id: String,
    text_hash: u64,
    generation: u64,
    /// Each misspelled word (lower case) with how often it occurs, in order of
    /// first appearance.
    pub words: Vec<(String, usize)>,
}

/// The document's misspelled words, from the cache when neither the text nor
/// the dictionary changed since it was made.
pub(super) fn spelling_words(app: &mut PortmanteauApp, doc_id: &str) -> Vec<(String, usize)> {
    use std::hash::{Hash, Hasher};
    let Some(doc) = app.ws.project.document(doc_id) else { return Vec::new() };
    let text = doc.content.editor_text();
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut hasher);
    let text_hash = hasher.finish();
    let generation = app.spell.generation();
    if let Some(list) = &app.spell_list {
        if list.doc_id == doc_id && list.text_hash == text_hash && list.generation == generation {
            return list.words.clone();
        }
    }
    let mut order: Vec<String> = Vec::new();
    let mut counts: std::collections::HashMap<String, usize> = Default::default();
    for (start, end) in app.spell.misspelled_spans(&text) {
        let word = portmanteau_core::spell::normalise(&text[start..end]);
        if word.is_empty() {
            continue;
        }
        let count = counts.entry(word.clone()).or_insert(0);
        if *count == 0 {
            order.push(word);
        }
        *count += 1;
    }
    let words: Vec<(String, usize)> = order.into_iter().map(|w| { let n = counts[&w]; (w, n) }).collect();
    app.spell_list = Some(SpellList { doc_id: doc_id.to_owned(), text_hash, generation, words: words.clone() });
    words
}

/// Where the first occurrence of `word` is, as a request to put the caret
/// there with the word selected.
pub(super) fn first_instance(app: &PortmanteauApp, doc_id: &str, word: &str) -> Option<crate::app::CaretRequest> {
    let doc = app.ws.project.document(doc_id)?;
    for (paragraph, item) in doc.content.paragraphs.iter().enumerate() {
        let text = item.editor_text();
        if let Some(range) = word_ranges(&text, word).into_iter().next() {
            return Some(crate::app::CaretRequest {
                doc_id: doc_id.to_owned(),
                paragraph,
                offset: text[..range.start].chars().count(),
                select: text[range.clone()].chars().count(),
                focus: true,
            });
        }
    }
    None
}

/// The spelling strip under the toolbar, one compact line: step through the
/// misspelled words with the arrows (each step goes to the word's first place in
/// the text), pick the fix from the suggestions, or Ignore / Add to dictionary.
/// The word list is a drop-down for jumping to any word. Changes are applied
/// after the draw (AGENTS.md §8).
pub(super) fn spelling_panel(app: &mut PortmanteauApp, ui: &mut egui::Ui, doc_id: &str, miss: &[(String, usize)]) {
    enum Act {
        Go(usize),
        Replace(String, String),
        Ignore(String),
        Add(String),
        Close,
    }
    let mut action: Option<Act> = None;
    // The word under review: the one stepped to, else the first.
    let index = app
        .spelling_pick
        .as_ref()
        .and_then(|word| miss.iter().position(|(w, _)| w == word))
        .unwrap_or(0);
    let current = miss.get(index).map(|(w, n)| (w.clone(), *n));
    if let Some((word, _)) = &current {
        let generation = app.spell.generation();
        let stale = !matches!(&app.spell_suggest, Some((w, g, _)) if w == word && *g == generation);
        if stale {
            app.spell_suggest = Some((word.clone(), generation, app.spell.suggest(word, 5)));
        }
    }
    let small = |text: String, color: Color32| RichText::new(text).font(ui_small()).color(color);
    Frame::new()
        .fill(RAISED())
        .stroke(Stroke::new(1.0, BORDER()))
        .inner_margin(Margin::symmetric(16, 6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                let Some((word, count)) = &current else {
                    ui.label(small(tr("No misspellings found in this document.").to_string(), MUTED()));
                    if ui.add(egui::Button::new(small(tr("Close").to_string(), MUTED())).frame(false)).clicked() {
                        action = Some(Act::Close);
                    }
                    return;
                };
                if ui.add_enabled(index > 0, egui::Button::new("‹").frame(false)).clicked() {
                    action = Some(Act::Go(index - 1));
                }
                // The word and the whole list, as one drop-down.
                let label = if *count > 1 { format!("{word}  ×{count}") } else { word.clone() };
                egui::ComboBox::from_id_salt("spelling_words")
                    .selected_text(RichText::new(label).font(mono(10.5)).color(ACCENT()))
                    .width(190.0)
                    .height(260.0)
                    .show_ui(ui, |ui| {
                        for (n, (w, c)) in miss.iter().enumerate() {
                            let text = if *c > 1 { format!("{w}  ×{c}") } else { w.clone() };
                            if ui.selectable_label(n == index, RichText::new(text).font(mono(10.5))).clicked() {
                                action = Some(Act::Go(n));
                            }
                        }
                    });
                if ui.add_enabled(index + 1 < miss.len(), egui::Button::new("›").frame(false)).clicked() {
                    action = Some(Act::Go(index + 1));
                }
                ui.label(small(format!("{} / {}", index + 1, miss.len()), MUTED()));
                ui.separator();
                if let Some((_, _, suggestions)) = &app.spell_suggest {
                    if suggestions.is_empty() {
                        ui.label(small(tr("(no suggestions)").to_string(), MUTED()));
                    }
                    for suggestion in suggestions {
                        let button = egui::Button::new(small(suggestion.clone(), ACCENT()))
                            .fill(RAISED())
                            .corner_radius(CornerRadius::same(4))
                            .min_size(Vec2::new(0.0, 18.0));
                        if ui.add(button).clicked() {
                            action = Some(Act::Replace(word.clone(), suggestion.clone()));
                        }
                    }
                }
                ui.separator();
                if ui.add(egui::Button::new(small(tr("Ignore").to_string(), TEXT())).frame(false)).clicked() {
                    action = Some(Act::Ignore(word.clone()));
                }
                if ui.add(egui::Button::new(small(tr("Add to dictionary").to_string(), TEXT())).frame(false)).clicked() {
                    action = Some(Act::Add(word.clone()));
                }
                if ui.add(egui::Button::new(small(tr("Close").to_string(), MUTED())).frame(false)).clicked() {
                    action = Some(Act::Close);
                }
            });
        });

    // After a word is dealt with, the review moves on to the next one.
    let neighbour = |from: usize| miss.get(from + 1).or_else(|| from.checked_sub(1).and_then(|i| miss.get(i))).map(|(w, _)| w.clone());
    match action {
        Some(Act::Go(n)) => {
            if let Some((word, _)) = miss.get(n) {
                app.caret_request = first_instance(app, doc_id, word);
                app.spelling_pick = Some(word.clone());
            }
        }
        Some(Act::Ignore(word)) => {
            app.spell.ignore(&word);
            app.spelling_pick = neighbour(index);
            if let Some(next) = app.spelling_pick.clone() {
                app.caret_request = first_instance(app, doc_id, &next);
            }
        }
        Some(Act::Add(word)) => {
            app.add_to_dictionary(&word);
            app.spelling_pick = neighbour(index);
            if let Some(next) = app.spelling_pick.clone() {
                app.caret_request = first_instance(app, doc_id, &next);
            }
        }
        Some(Act::Replace(word, replacement)) => {
            app.spelling_pick = neighbour(index);
            replace_everywhere(app, doc_id, &word, &replacement);
        }
        Some(Act::Close) => app.show_spelling = false,
        None => {}
    }
}

/// Replace every whole-word match of `word` in the document.
fn replace_everywhere(app: &mut PortmanteauApp, doc_id: &str, word: &str, replacement: &str) {
    let action = Some((word.to_owned(), replacement.to_owned()));
    if let Some((word, replacement)) = action {
        // Every whole-word match, from the end of the text backwards so an
        // earlier replacement never moves a later range. Each goes through the
        // same path as the right-click menu, so marks, links and pictures stay.
        let actions: Vec<SpellAction> = app
            .ws
            .project
            .document(doc_id)
            .map(|doc| {
                let text = doc.content.editor_text();
                let mut ranges = word_ranges(&text, &word);
                ranges.sort_by_key(|range| std::cmp::Reverse(range.start));
                ranges
                    .into_iter()
                    .map(|range| SpellAction::Replace {
                        doc_id: doc_id.to_string(),
                        replacement: match_initial_case(&text[range.clone()], &replacement),
                        range,
                    })
                    .collect()
            })
            .unwrap_or_default();
        apply_spell_actions(app, actions);
    }
}

/// The byte ranges of every whole word in `text` that is `target`, ignoring
/// case. A word is letters, with `'` or `-` allowed inside it.
pub(super) fn word_ranges(text: &str, target: &str) -> Vec<std::ops::Range<usize>> {
    let target = target.to_lowercase();
    let mut found = Vec::new();
    let mut start: Option<usize> = None;
    let mut check = |start: usize, end: usize| {
        let lower = text[start..end].to_lowercase();
        let word = lower.trim_matches(|c: char| !c.is_alphabetic() && c != '\'' && c != '-');
        if word.trim_matches(|c: char| c == '\'' || c == '-') == target {
            found.push(start..end);
        }
    };
    for (index, ch) in text.char_indices() {
        let in_word = ch.is_alphabetic() || ((ch == '\'' || ch == '-') && start.is_some());
        match (in_word, start) {
            (true, None) => start = Some(index),
            (false, Some(from)) => {
                check(from, index);
                start = None;
            }
            _ => {}
        }
    }
    if let Some(from) = start {
        check(from, text.len());
    }
    found
}

pub(super) fn match_initial_case(original: &str, replacement: &str) -> String {
    let uppercase = original
        .chars()
        .find(|c| c.is_alphabetic())
        .map(|c| c.is_uppercase())
        .unwrap_or(false);
    if !uppercase {
        return replacement.to_string();
    }
    let mut chars = replacement.chars();
    match chars.next() {
        Some(first) => {
            let mut out = String::new();
            out.extend(first.to_uppercase());
            out.push_str(chars.as_str());
            out
        }
        None => String::new(),
    }
}


/// Build the text layout for an editor surface, underlining the misspelled
/// byte ranges.
///
/// `base` carries the element's font, colour and line height; only the
/// underline differs on a misspelled range. Ranges are clamped and must fall
/// on char boundaries (they come from the tokeniser, but a stale span must
/// never panic). An empty text still gets one section so the layout matches
/// the old `single_section` path exactly.
pub(super) fn spell_layout_job(
    text: &str,
    spans: &[(usize, usize)],
    base: &egui::TextFormat,
) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    if text.is_empty() {
        job.append("", 0.0, base.clone());
        return job;
    }
    let underline = egui::TextFormat {
        underline: Stroke::new(1.4, DANGER()),
        ..base.clone()
    };
    let mut cursor = 0usize;
    for &(start, end) in spans {
        let start = start.min(text.len());
        let end = end.min(text.len());
        if start < cursor
            || start >= end
            || !text.is_char_boundary(start)
            || !text.is_char_boundary(end)
        {
            continue;
        }
        if cursor < start {
            job.append(&visible_line_breaks(&text[cursor..start]), 0.0, base.clone());
        }
        job.append(&visible_line_breaks(&text[start..end]), 0.0, underline.clone());
        cursor = end;
    }
    if cursor < text.len() {
        job.append(&visible_line_breaks(&text[cursor..]), 0.0, base.clone());
    }
    job
}

/// What a right-click choice in the spelling menu asks the editor to do.
pub(super) enum SpellAction {
    Replace {
        doc_id: String,
        /// A byte range of the document's `editor_text()`.
        range: std::ops::Range<usize>,
        replacement: String,
    },
    Ignore(String),
    Add(String),
}

/// A choice made in the spelling context menu, before it is attached to a
/// document or block.
pub(super) enum SpellChoice {
    Replace(std::ops::Range<usize>, String),
    Ignore(String),
    Add(String),
}

/// Draw the spelling context menu for the word at `byte` and report the
/// choice. Labels are the visible button text, which also keeps the menu
/// drivable by `egui_kittest`'s AccessKit queries.
/// "1 paragraph" / "{n} paragraphs", each form translated whole.
pub(super) fn paragraphs_text(n: usize) -> String {
    if n == 1 {
        tr("1 paragraph").to_string()
    } else {
        crate::i18n::trf("{n} paragraphs", &[("n", n.to_string())])
    }
}

pub(super) fn spell_menu_ui(
    ui: &mut egui::Ui,
    checker: &SpellChecker,
    text: &str,
    byte: usize,
) -> Option<SpellChoice> {
    // A link is an address, not prose: offer its own actions, never spelling.
    if let Some((range, link)) = link_in_text(text, byte) {
        link_actions_ui(ui, range, &link);
        return None;
    }
    let Some((range, word)) = word_at(text, byte) else {
        ui.label(RichText::new(tr("No word here")).font(ui_small()).color(MUTED()));
        return None;
    };
    if checker.is_correct(&word) {
        ui.label(
            RichText::new(crate::i18n::trf("“{word}” is spelled correctly", &[("word", word.to_string())]))
                .font(ui_small())
                .color(MUTED()),
        );
        return None;
    }
    ui.label(
        RichText::new(crate::i18n::trf("Correct “{word}”", &[("word", word.to_string())]))
            .font(ui_small())
            .color(MUTED())
            .strong(),
    );
    let suggestions = checker.suggest(&word, 6);
    if suggestions.is_empty() {
        ui.label(RichText::new(tr("(no suggestions)")).font(ui_small()).color(MUTED()));
    } else {
        for suggestion in suggestions {
            let label = match_initial_case(&word, &suggestion);
            let button = egui::Button::new(RichText::new(&label).font(ui_small()));
            if ui.add(button).clicked() {
                ui.close();
                return Some(SpellChoice::Replace(range, label));
            }
        }
    }
    ui.separator();
    if ui
        .add(egui::Button::new(
            RichText::new(tr("Ignore for this session")).font(ui_small()),
        ))
        .clicked()
    {
        ui.close();
        return Some(SpellChoice::Ignore(word));
    }
    if ui
        .add(egui::Button::new(
            RichText::new(tr("Add to dictionary")).font(ui_small()),
        ))
        .clicked()
    {
        ui.close();
        return Some(SpellChoice::Add(word));
    }
    None
}

/// Byte offset the spelling menu should inspect for `text`.
///
/// The offset is captured on the frame of the secondary click and stashed in
/// egui's temporary data, because the popup's contents also run on later
/// frames when `interact_pointer_pos` is no longer set. Without a stored
/// offset the caret (or the widget centre) is used as a fallback.
pub(super) fn spell_menu_byte(
    ctx: &egui::Context,
    key: Id,
    response: &egui::Response,
    galley: &egui::Galley,
    galley_pos: egui::Pos2,
    text: &str,
) -> usize {
    if response.secondary_clicked() {
        if let Some(pos) = response.interact_pointer_pos() {
            let cursor = galley.cursor_from_pos(pos - galley_pos);
            let byte = byte_offset(text, cursor.index.0);
            ctx.data_mut(|data| data.insert_temp(key, byte));
        }
    }
    if let Some(byte) = ctx.data(|data| data.get_temp::<usize>(key)) {
        return byte.min(text.len());
    }
    let pos = response
        .interact_pointer_pos()
        .unwrap_or_else(|| response.rect.center());
    let cursor = galley.cursor_from_pos(pos - galley_pos);
    byte_offset(text, cursor.index.0)
}

/// Leave out the word being typed: while a field has the keyboard and its caret
/// sits at the end of a flagged word, that word is not underlined yet (it would
/// flash red on every half-typed word). It is flagged once the caret moves on.
pub(crate) fn without_word_being_typed(ctx: &egui::Context, id: Id, text: &str, mut spans: Vec<(usize, usize)>) -> Vec<(usize, usize)> {
    if spans.is_empty() || !ctx.memory(|m| m.has_focus(id)) {
        return spans;
    }
    let Some(range) = egui::text_edit::TextEditState::load(ctx, id).and_then(|state| state.cursor.char_range()) else {
        return spans;
    };
    if range.primary != range.secondary {
        return spans;
    }
    let caret = text.char_indices().nth(range.primary.index.0).map_or(text.len(), |(byte, _)| byte);
    spans.retain(|&(start, end)| !(start < caret && caret == end));
    spans
}

/// Misspelled byte ranges of a field's text, for its layouter (empty when
/// spell-checking is off). One dictionary pass per frame; the layouter reuses it.
pub(crate) fn field_spans(checker: &SpellChecker, enabled: bool, text: &str) -> Vec<(usize, usize)> {
    if enabled {
        checker.misspelled_spans(text)
    } else {
        Vec::new()
    }
}

/// What the spelling menu on a secondary field asked for, beyond the fix it
/// already applied to the field itself.
#[derive(Default)]
pub(crate) struct FieldSpell {
    /// A suggestion was applied to the field; the caller marks it edited.
    pub replaced: bool,
    ignore: Option<String>,
    add: Option<String>,
}

/// The right-click spelling menu for a synopsis, notes, research or database
/// field. A suggestion is applied to `field` at once; "Ignore" and "Add to
/// dictionary" change the checker, which the caller may be holding, so they are
/// returned for `apply_field_spell` to run after its borrows end.
#[allow(clippy::too_many_arguments)]
pub(crate) fn field_spell_menu(
    ui: &mut egui::Ui,
    checker: &SpellChecker,
    enabled: bool,
    key: Id,
    output: &egui::text_edit::TextEditOutput,
    text: &str,
    field: &mut portmanteau_core::RichDocument,
    sheet: &portmanteau_core::StyleSheet,
) -> FieldSpell {
    let mut outcome = FieldSpell::default();
    if !enabled {
        return outcome;
    }
    let byte = spell_menu_byte(
        ui.ctx(),
        key,
        &output.response,
        &output.galley,
        output.galley_pos,
        text,
    );
    let mut choice = None;
    output.response.context_menu(|ui| {
        choice = spell_menu_ui(ui, checker, text, byte);
    });
    match choice {
        Some(SpellChoice::Replace(range, replacement))
            if text.is_char_boundary(range.start) && text.is_char_boundary(range.end) =>
        {
            let start = text[..range.start].chars().count();
            let end = text[..range.end].chars().count();
            field.replace_range(start..end, &replacement, sheet);
            outcome.replaced = true;
        }
        Some(SpellChoice::Ignore(word)) => outcome.ignore = Some(word),
        Some(SpellChoice::Add(word)) => outcome.add = Some(word),
        _ => {}
    }
    outcome
}

/// A multiline plain-text field with spell-checking: misspelled words are
/// underlined and the right-click menu offers suggestions. A suggestion is
/// applied to `text` at once; "Ignore" and "Add to dictionary" are returned
/// for `apply_field_spell`, as for the rich fields. `configure` styles the
/// `TextEdit` (font, hint, rows, frame); the layouter is supplied here.
#[allow(clippy::too_many_arguments)]
pub(crate) fn spelled_text_edit(
    ui: &mut egui::Ui,
    text: &mut String,
    checker: &SpellChecker,
    enabled: bool,
    id: Id,
    font: egui::FontId,
    color: Color32,
    configure: impl for<'l> FnOnce(TextEdit<'l>) -> TextEdit<'l>,
) -> (egui::text_edit::TextEditOutput, FieldSpell) {
    let spans = without_word_being_typed(ui.ctx(), id, text, field_spans(checker, enabled, text));
    let base = egui::TextFormat {
        font_id: font,
        color,
        ..Default::default()
    };
    let mut layouter = |ui: &egui::Ui, buffer: &dyn egui::TextBuffer, wrap_width: f32| {
        let mut job = spell_layout_job(buffer.as_str(), &spans, &base);
        job.wrap.max_width = wrap_width;
        ui.ctx().fonts_mut(|fonts| fonts.layout_job(job))
    };
    let tabbed = tab_keys(ui, id, text);
    let output = configure(
        TextEdit::multiline(&mut *text)
            .id(id)
            .event_filter(tab_event_filter())
            .layouter(&mut layouter),
    )
    .show(ui);
    mark_rich(ui.ctx(), id);
    let mut outcome = FieldSpell::default();
    outcome.replaced = tabbed;
    if enabled {
        let byte = spell_menu_byte(
            ui.ctx(),
            Id::unique(("spell_menu_plain", id)),
            &output.response,
            &output.galley,
            output.galley_pos,
            text,
        );
        let mut choice = None;
        output.response.context_menu(|ui| {
            choice = spell_menu_ui(ui, checker, text, byte);
        });
        match choice {
            Some(SpellChoice::Replace(range, replacement))
                if text.is_char_boundary(range.start) && text.is_char_boundary(range.end) =>
            {
                text.replace_range(range, &replacement);
                outcome.replaced = true;
            }
            Some(SpellChoice::Ignore(word)) => outcome.ignore = Some(word),
            Some(SpellChoice::Add(word)) => outcome.add = Some(word),
            _ => {}
        }
    }
    (output, outcome)
}

/// Run the checker changes a field's spelling menu asked for.
pub(crate) fn apply_field_spell(app: &mut PortmanteauApp, outcomes: Vec<FieldSpell>) {
    for outcome in outcomes {
        if let Some(word) = outcome.ignore {
            app.spell.ignore(&word);
        }
        if let Some(word) = outcome.add {
            app.add_to_dictionary(&word);
        }
    }
}

/// Apply the menu's choices after the document borrow has ended, so the
/// document is never borrowed while a widget runs (AGENTS.md §8).
pub(super) fn apply_spell_actions(app: &mut PortmanteauApp, actions: Vec<SpellAction>) {
    for action in actions {
        match action {
            SpellAction::Replace {
                doc_id,
                range,
                replacement,
            } => {
                let Some(doc) = app.ws.project.document(&doc_id) else {
                    continue;
                };
                let sheet = app.ws.project.style_sheet_for(doc);
                let Some(doc) = app.ws.project.document_mut(&doc_id) else {
                    continue;
                };
                let text = doc.content.editor_text();
                if range.start > range.end
                    || range.end > text.len()
                    || !text.is_char_boundary(range.start)
                    || !text.is_char_boundary(range.end)
                {
                    continue;
                }
                let start = text[..range.start].chars().count();
                let end = start + text[range.clone()].chars().count();
                // The new word wears what the old one wore.
                let marks = marks_at_document_char(&doc.content, start);
                doc.content.replace_range_with_marks(start..end, &replacement, &marks, &sheet);
                doc.touch();
                app.ws.dirty = true;
            }
            SpellAction::Ignore(word) => app.spell.ignore(&word),
            SpellAction::Add(word) => app.add_to_dictionary(&word),
        }
    }
}
