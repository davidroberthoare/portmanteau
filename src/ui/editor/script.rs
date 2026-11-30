//! The screenplay writing page: margins, the flow page, cue suggestions and element shortcuts.

use super::*;

/// Page margins of the stylesheet that owns a script document.
pub(super) fn script_margins(app: &PortmanteauApp, doc_id: &str) -> portmanteau_core::rich_text::PageMargins {
    app.ws
        .project
        .document(doc_id)
        .map(|doc| app.ws.project.style_sheet_for(doc).margins)
        .unwrap_or_default()
}

/// Screenplay view over the same single flowing rich-text buffer used by
/// prose. Paragraph style ids carry screenplay semantics; the one TextEdit
/// owns the caret and selection for the complete document.
pub(super) fn script_flow_page(app: &mut PortmanteauApp, ui: &mut egui::Ui, doc_id: &str) {
    // The page count the exporter will produce; recomputed a moment after typing
    // pauses, never on every keystroke.
    let pages = crate::ui::preview::page_counts(ui, &app.ws.project).label(doc_id);
    let margins = script_margins(app, doc_id);
    let zoom = (app.editor_zoom.clamp(0.7, 1.6) * SCRIPT_ZOOM_BASE)
        .min(ui.available_width() / (612.0 - margins.left - margins.right).max(144.0))
        .max(0.3);
    let project_title = app.ws.project.title.clone();
    let styles = app.ws.project.styles.clone();
    let sheet = app
        .ws
        .project
        .document(doc_id)
        .map(|doc| app.ws.project.style_sheet_for(doc))
        .unwrap_or_else(|| portmanteau_core::StyleSheet::film_screenplay(&styles));
    let mut character_names = app
        .ws
        .project
        .items
        .iter()
        .filter(|item| item.kind == ItemKind::Character)
        .map(|item| item.title.trim().to_owned())
        .filter(|name| !name.is_empty())
        .collect::<Vec<_>>();
    character_names.sort_by_key(|name| name.to_lowercase());
    character_names.dedup_by(|left, right| left.eq_ignore_ascii_case(right));
    let content_snapshot = app
        .ws
        .project
        .document(doc_id)
        .map(|doc| doc.content.clone())
        .unwrap_or_default();
    let image_textures = load_rich_image_textures(app, ui.ctx(), &content_snapshot);
    let checker = &app.spell;
    let spell_on = app.settings.spellcheck;
    let flow_id = pane_id(("script_flow", doc_id));
    let mut spell_action: Option<SpellChoice> = None;
    let mut new_character: Option<NewCharacterState> = None;
    let mut dirty = false;

    {
        let Some(doc) = app.ws.project.document_mut(doc_id) else {
            return;
        };
        paper_header(ui, &project_title, doc.medium, &doc.status, doc.words(), &pages);
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(crate::ui::display_title(doc).to_uppercase())
                    .font(mono(10.0))
                    .color(MUTED()),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new(paragraphs_text(doc.content.paragraphs.len()))
                        .font(mono(8.5))
                        .color(MUTED()),
                );
            });
        });
        ui.add_space(4.0);
        paper_rule(ui);
        ui.add_space(10.0);

        if doc.content.paragraphs.is_empty() {
            doc.content = portmanteau_core::RichDocument::empty(sheet.default_style.clone());
        }
        let caret = egui::text_edit::TextEditState::load(ui.ctx(), flow_id)
            .and_then(|state| state.cursor.char_range())
            .map(|range| range.primary.index.0)
            .unwrap_or(0);
        let selected = doc.content.position_at(caret).paragraph;
        app.selected_block = selected;
        let selected_style = doc
            .content
            .paragraphs
            .get(selected)
            .map(|paragraph| paragraph.style_id.clone())
            .unwrap_or_else(|| sheet.default_style.clone());

        if let Some(focus_paragraph) = app.block_focus {
            ui.memory_mut(|memory| memory.request_focus(flow_id));
            let focus_char = rich_paragraph_start(&doc.content, focus_paragraph)
                + doc
                    .content
                    .paragraphs
                    .get(focus_paragraph)
                    .map(|paragraph| paragraph.editor_text().chars().count())
                    .unwrap_or(0);
            let mut state =
                egui::text_edit::TextEditState::load(ui.ctx(), flow_id).unwrap_or_default();
            state.cursor.set_char_range(Some(egui::text::CCursorRange::one(
                egui::text::CCursor::new(focus_char),
            )));
            state.store(ui.ctx(), flow_id);
        }
        // A style change can be selected with the palette or by the familiar
        // screenplay shortcut. Tab remains a paragraph-style cycle; arrows
        // remain owned by this one TextEdit and move through the whole flow.
        if ui.memory(|memory| memory.has_focus(flow_id)) {
            ui.memory_mut(|memory| memory.move_focus(egui::FocusDirection::None));
            let backwards =
                ui.input_mut(|input| input.consume_key(Modifiers::SHIFT, Key::Tab));
            let forwards = ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Tab));
            let kind = ctrl_digit_element(ui, doc.medium);
            let mut chosen_style: Option<String> = None;
            if backwards || forwards {
                if let Some(position) = sheet
                    .styles
                    .iter()
                    .position(|style| style.id == selected_style)
                {
                    let count = sheet.styles.len();
                    let next = if forwards {
                        (position + 1) % count
                    } else {
                        (position + count - 1) % count
                    };
                    chosen_style = Some(sheet.styles[next].id.clone());
                }
            } else if let Some(kind) = kind {
                chosen_style =
                    Some(portmanteau_core::rich_text::script_style_id(kind).to_owned());
            }
            if let Some(style_id) = chosen_style {
                if let Some(paragraph) = doc.content.paragraphs.get_mut(selected) {
                    paragraph.style_id = style_id;
                    doc.touch();
                    dirty = true;
                }
            }
        }

        ui.add_space(8.0);
        let ctx = ui.ctx().clone();
        let toolbar = inline_format_toolbar(&ctx, flow_id, &mut doc.content);
        if toolbar.changed {
            doc.touch();
            dirty = true;
        }
        ui.add_space(4.0);
        let before = doc.content.editor_text();
        let mut edit_text = before.clone();
        let spans = if spell_on {
            without_word_being_typed(ui.ctx(), flow_id, &edit_text, checker.misspelled_spans(&edit_text))
        } else {
            Vec::new()
        };
        let content_for_layout = doc.content.clone();
        let sheet_for_layout = sheet.clone();
        let styles_for_layout = styles.clone();
        let desired_rows = edit_text.lines().count().clamp(1, 2000);
        let mut layouter = |ui: &egui::Ui, text: &dyn egui::TextBuffer, wrap_width: f32| {
            script_flow_galley(
                ui,
                text.as_str(),
                &content_for_layout,
                &sheet_for_layout,
                &styles_for_layout,
                zoom,
                wrap_width,
                &spans,
            )
        };
        let edit = TextEdit::multiline(&mut edit_text)
            .id(flow_id)
            .font(mono(12.0 * zoom))
            .layouter(&mut layouter)
            .text_color(PAPER_TEXT())
            .frame(Frame::NONE)
            .desired_width(f32::INFINITY)
            .desired_rows(desired_rows)
            .margin(Margin::ZERO)
            .event_filter(egui::EventFilter {
                horizontal_arrows: true,
                vertical_arrows: true,
                tab: true,
                ..Default::default()
            })
            .hint_text(
                RichText::new(tr("Action"))
                    .font(mono(12.0 * zoom))
                    .color(MUTED()),
            );

        // ---- Character cue popup -------------------------------------
        // Our own popup rather than a stock completion list: it opens only
        // while the writer is working on a cue (typing in it, or sitting in a
        // fresh empty one), sits under the caret, and never appears just
        // because the caret passed over an existing cue.
        let cue_key = pane_id(("cue_popup", doc_id));
        let mut cue: CueState = ui.data(|data| data.get_temp(cue_key)).unwrap_or_default();
        let mut accept_cue: Option<usize> = None;
        if cue.visible && ui.memory(|memory| memory.has_focus(flow_id)) {
            ui.input_mut(|input| {
                let count = cue.suggestions.len().max(1);
                if input.consume_key(Modifiers::NONE, Key::ArrowDown) {
                    cue.selected = (cue.selected + 1) % count;
                    cue.selection_moved = true;
                }
                if input.consume_key(Modifiers::NONE, Key::ArrowUp) {
                    cue.selected = (cue.selected + count - 1) % count;
                    cue.selection_moved = true;
                }
                if input.consume_key(Modifiers::NONE, Key::Enter) {
                    accept_cue = Some(cue.selected);
                }
                if input.consume_key(Modifiers::NONE, Key::Escape) {
                    cue.dismissed = cue.armed;
                    cue.visible = false;
                }
            });
        }

        // Clicking a suggestion must not take focus from the text.
        let pointer_on_popup = cue.visible
            && cue.popup_rect.is_some_and(|rect| {
                ui.ctx()
                    .pointer_interact_pos()
                    .is_some_and(|pos| rect.contains(pos))
            });
        let surrender = ui
            .ctx()
            .options(|options| options.input_options.surrender_focus_on);
        if pointer_on_popup {
            ui.ctx().options_mut(|options| {
                options.input_options.surrender_focus_on = egui::SurrenderFocusOn::Never;
            });
        }
        let reveal = take_caret_request(&mut app.caret_request, ui, doc_id, &doc.content, flow_id);
        let output = edit.show(ui);
        reveal_caret(ui, &output, reveal);
        ui.ctx()
            .options_mut(|options| options.input_options.surrender_focus_on = surrender);
        let caret = output
            .cursor_range
            .map(|range| range.primary.index.0);
        let text_changed = output.response.changed();
        if text_changed {
            doc.content
                .sync_editor_text_with_caret(&edit_text, &sheet, caret);
            doc.touch();
            dirty = true;
        }
        if output.response.has_focus() && (text_changed || cue.last_caret != caret) {
            if let Some(caret) = caret {
                keep_caret_clear_of_bottom(ui, &output, caret);
            }
        }
        cue.last_caret = caret;
        if output.response.has_focus() {
            if let Some(caret) = caret {
                let at = doc.content.position_at(caret);
                app.editing_spot = Some((doc_id.to_owned(), at.paragraph, at.offset));
            }
        }
        let caret_paragraph = caret
            .map(|index| doc.content.position_at(index).paragraph)
            .unwrap_or(app.selected_block);
        let paragraph_text = doc
            .content
            .paragraphs
            .get(caret_paragraph)
            .map(|paragraph| paragraph.editor_text())
            .unwrap_or_default();
        let is_cue = doc
            .content
            .paragraphs
            .get(caret_paragraph)
            .and_then(|paragraph| sheet.style(&paragraph.style_id))
            .and_then(|style| style.semantic_kind)
            == Some(ElementKind::Character);
        let focused = output.response.has_focus();
        if text_changed || cue.last_paragraph != Some(caret_paragraph) {
            cue.dismissed = None;
        }
        cue.last_paragraph = Some(caret_paragraph);
        let engaged = is_cue
            && (text_changed
                || paragraph_text.trim().is_empty()
                || cue.armed == Some(caret_paragraph));
        cue.armed = engaged.then_some(caret_paragraph);

        let word = paragraph_text.trim().to_owned();
        if cue.last_word != word {
            cue.selected = 0;
            cue.last_word = word.clone();
        }
        cue.suggestions = if cue.armed.is_some() && cue.dismissed.is_none() {
            cue_suggestions(
                &doc.content.to_script_blocks(&sheet),
                caret_paragraph,
                &word,
                &character_names,
            )
        } else {
            Vec::new()
        };
        cue.selected = cue.selected.min(cue.suggestions.len().saturating_sub(1));
        cue.visible = focused && !cue.suggestions.is_empty() && accept_cue.is_none();

        let mut clicked_cue = None;
        cue.popup_rect = None;
        if cue.visible {
            let caret_rect = output
                .galley
                .pos_from_cursor(egui::text::CCursor::new(caret.unwrap_or(0)))
                .translate(output.galley_pos.to_vec2());
            let row_height = ui_body().size + 22.0;
            let popup_height = cue.suggestions.len().min(CUE_POPUP_ROWS as usize) as f32
                * row_height
                + 14.0;
            let below = caret_rect.bottom() + 4.0;
            let screen_bottom = ui.ctx().content_rect().bottom();
            let top = if below + popup_height > screen_bottom - 8.0
                && caret_rect.top() - 4.0 - popup_height > 0.0
            {
                caret_rect.top() - 4.0 - popup_height
            } else {
                below
            };
            let anchor = egui::pos2(
                caret_rect.left().max(output.response.rect.left()),
                top,
            );
            let area = egui::Area::new(pane_id(("cue_popup_area", doc_id)))
                .order(egui::Order::Foreground)
                .fixed_pos(anchor)
                .show(ui.ctx(), |ui| {
                    Frame::popup(ui.style()).show(ui, |ui| {
                        ui.set_width(260.0);
                        ScrollArea::vertical()
                            .max_height(row_height * CUE_POPUP_ROWS)
                            .auto_shrink([false, true])
                            .show(ui, |ui| {
                                for (index, suggestion) in cue.suggestions.iter().enumerate() {
                                    let response = ui.add(
                                        egui::Button::selectable(
                                            index == cue.selected,
                                            RichText::new(&suggestion.label).font(ui_body()),
                                        )
                                        .min_size(Vec2::new(ui.available_width(), 0.0)),
                                    );
                                    if index == cue.selected && cue.selection_moved {
                                        response.scroll_to_me(None);
                                    }
                                    if response.clicked() {
                                        clicked_cue = Some(index);
                                    }
                                }
                            });
                        cue.selection_moved = false;
                    });
                });
            cue.popup_rect = Some(area.response.rect);
        }

        if let Some(index) = accept_cue.or(clicked_cue) {
            if let Some(suggestion) = cue.suggestions.get(index).cloned() {
                if suggestion.insert == NEW_CHARACTER_SENTINEL {
                    new_character = Some(NewCharacterState {
                        doc_id: doc_id.to_owned(),
                        block: caret_paragraph,
                        name: word.clone(),
                        role: String::new(),
                    });
                } else if let Some(paragraph) = doc.content.paragraphs.get_mut(caret_paragraph) {
                    paragraph.set_plain_text(suggestion.insert.clone());
                    doc.touch();
                    dirty = true;
                    let mut end = rich_paragraph_start(&doc.content, caret_paragraph)
                        + suggestion.insert.chars().count();
                    // Accepting a name also moves on to the line that follows
                    // (normally dialogue), as Enter would: reuse the next
                    // paragraph when it already has that style, else add one.
                    let cue_style = doc.content.paragraphs[caret_paragraph].style_id.clone();
                    let wanted = sheet.style(&cue_style).and_then(|style| style.next_style.clone());
                    let follows = doc.content.paragraphs.get(caret_paragraph + 1);
                    if follows.is_some_and(|next| wanted.as_deref() == Some(next.style_id.as_str())) {
                        end += 1;
                    } else {
                        doc.content.replace_range(end..end, "\n", &sheet);
                        end += 1;
                    }
                    let mut state = egui::text_edit::TextEditState::load(ui.ctx(), flow_id)
                        .unwrap_or_default();
                    state.cursor.set_char_range(Some(egui::text::CCursorRange::one(
                        egui::text::CCursor::new(end),
                    )));
                    state.store(ui.ctx(), flow_id);
                }
                ui.memory_mut(|memory| memory.request_focus(flow_id));
                cue.dismissed = Some(caret_paragraph);
                cue.visible = false;
                cue.suggestions.clear();
            }
        }
        ui.data_mut(|data| data.insert_temp(cue_key, cue));
        crate::ui::editor::remember_selection_anchor(ui.ctx(), output.response.id, &output.galley, output.galley_pos);
        paint_rich_images(
            ui,
            &output.galley,
            output.galley_pos,
            output.response.rect,
            &doc.content,
            &image_textures,
            zoom,
        );
        crate::ui::find_bar::paint_matches(ui, &app.find_bar, &output.galley, output.galley_pos);
        if output.response.has_focus() {
            ui.memory_mut(|memory| {
                memory.set_focus_lock_filter(
                    flow_id,
                    egui::EventFilter {
                        horizontal_arrows: true,
                        vertical_arrows: true,
                        tab: true,
                        escape: false,
                    },
                )
            });
        }
        app.selected_block = caret_paragraph;
        if spell_on {
            let key = pane_id(("script_spell_menu", doc_id));
            let byte = spell_menu_byte(
                ui.ctx(),
                key,
                &output.response,
                &output.galley,
                output.galley_pos,
                &edit_text,
            );
            output.response.context_menu(|ui| {
                if let Some(choice) = spell_menu_ui(ui, checker, &edit_text, byte) {
                    spell_action = Some(choice);
                }
            });
        }
        app.block_focus = None;
        ui.add_space(10.0);
        ui.label(
            RichText::new(crate::i18n::trf(
                "{paragraphs} · {words} words",
                &[("paragraphs", paragraphs_text(doc.content.paragraphs.len())), ("words", doc.words().to_string())],
            ))
            .font(ui_small())
            .color(MUTED()),
        );
    }

    if let Some(state) = new_character {
        app.new_character = Some(state);
    }
    if let Some(choice) = spell_action {
        match choice {
            SpellChoice::Replace(range, replacement) => apply_spell_actions(
                app,
                vec![SpellAction::Replace {
                    doc_id: doc_id.to_owned(),
                    range,
                    replacement,
                }],
            ),
            SpellChoice::Ignore(word) => app.spell.ignore(&word),
            SpellChoice::Add(word) => app.add_to_dictionary(&word),
        }
    }
    if dirty {
        app.ws.dirty = true;
    }
}

/// Consume Ctrl/Cmd+1…8 while an element has focus and map it onto the
/// medium's element list. Returning the kind keeps the borrow inside the block
/// loop, where `doc` is already mutably borrowed.
pub(super) fn ctrl_digit_element(ui: &mut egui::Ui, medium: Medium) -> Option<ElementKind> {
    let all = ElementKind::all(medium);
    let keys = [
        Key::Num1,
        Key::Num2,
        Key::Num3,
        Key::Num4,
        Key::Num5,
        Key::Num6,
        Key::Num7,
        Key::Num8,
    ];
    let ctrl_or_cmd = Modifiers::CTRL | Modifiers::COMMAND;
    for (index, key) in keys.into_iter().enumerate() {
        let Some(kind) = all.get(index).copied() else {
            break;
        };
        let hit = ui.input_mut(|input| {
            input.consume_key(ctrl_or_cmd, key) || input.consume_key(Modifiers::COMMAND, key)
        });
        if hit {
            return Some(kind);
        }
    }
    None
}

/// The `insert` text behind the popup's "New character" row. U+0001 cannot be
/// typed into a cue, so an accepted suggestion carrying it is never a name.
#[derive(Clone, Default)]
pub(super) struct CueSuggestion {
    pub(super) insert: String,
    pub(super) label: String,
}

/// Per-document state of the character-cue popup.
#[derive(Clone, Default)]
pub(super) struct CueState {
    /// Paragraph the popup is working on, once the writer has typed in a cue
    /// or entered an empty one.
    armed: Option<usize>,
    dismissed: Option<usize>,
    last_paragraph: Option<usize>,
    last_word: String,
    selected: usize,
    visible: bool,
    suggestions: Vec<CueSuggestion>,
    popup_rect: Option<egui::Rect>,
    last_caret: Option<usize>,
    selection_moved: bool,
}

/// Rows of the cue popup visible before it scrolls.
pub(super) const CUE_POPUP_ROWS: f32 = 4.0;
/// Space kept clear below the line being typed (about two inches).
pub(super) const CARET_BOTTOM_CLEARANCE: f32 = 200.0;

/// Scroll the writing surface so the caret line keeps a couple of inches of
/// paper below it, instead of sinking to the window's edge as text is added.
pub(super) fn keep_caret_clear_of_bottom(
    ui: &egui::Ui,
    output: &egui::text_edit::TextEditOutput,
    caret: usize,
) {
    let rect = output
        .galley
        .pos_from_cursor(egui::text::CCursor::new(caret))
        .translate(output.galley_pos.to_vec2());
    ui.scroll_to_rect(
        egui::Rect::from_min_max(
            rect.left_top(),
            egui::pos2(rect.right(), rect.bottom() + CARET_BOTTOM_CLEARANCE),
        ),
        None,
    );
}

/// Names to offer for the cue at `paragraph`. An empty cue lists the other
/// half of the current exchange first, then recent speakers, then the cast; a
/// partly typed one filters the cast, and an unknown name offers to create a
/// character. A complete, known name offers nothing, so Enter moves on.
pub(super) fn cue_suggestions(
    blocks: &[portmanteau_core::Block],
    paragraph: usize,
    word: &str,
    cast: &[String],
) -> Vec<CueSuggestion> {
    // Script cues are often short forms ("MARA", "BOY") of a database
    // character ("Mara Venn", "The Boy"). Resolve them to the database name
    // when exactly one character fits, so the list shows one entry per person.
    let canonical = |name: &str| {
        if let Some(known) = cast.iter().find(|known| known.eq_ignore_ascii_case(name)) {
            return known.clone();
        }
        let needle = name.trim().to_lowercase();
        let fits: Vec<&String> = cast
            .iter()
            .filter(|known| {
                known
                    .to_lowercase()
                    .split_whitespace()
                    .any(|part| part == needle)
            })
            .collect();
        match fits.as_slice() {
            [only] => (*only).clone(),
            _ => name.to_owned(),
        }
    };
    if word.is_empty() {
        let mut names: Vec<String> = Vec::new();
        let push = |name: String, names: &mut Vec<String>| {
            if !name.trim().is_empty()
                && !names.iter().any(|seen| seen.eq_ignore_ascii_case(&name))
            {
                names.push(name);
            }
        };
        let mut result = Vec::new();
        if let Some(speaker) = next_speaker(blocks, paragraph) {
            push(canonical(&speaker), &mut names);
        }
        for block in blocks[..paragraph.min(blocks.len())].iter().rev() {
            if block.kind == ElementKind::Character {
                push(canonical(block.text.trim()), &mut names);
            }
        }
        for name in cast {
            push(name.clone(), &mut names);
        }
        for (index, name) in names.into_iter().take(8).enumerate() {
            result.push(CueSuggestion {
                label: if index == 0 { format!("↺ {name}") } else { name.clone() },
                insert: name,
            });
        }
        return result;
    }
    let needle = word.to_lowercase();
    if cast.iter().any(|name| name.to_lowercase() == needle) {
        return Vec::new();
    }
    let matches: Vec<CueSuggestion> = cast
        .iter()
        .filter(|name| name.to_lowercase().contains(&needle))
        .map(|name| CueSuggestion {
            insert: name.clone(),
            label: name.clone(),
        })
        .collect();
    if matches.is_empty() {
        vec![CueSuggestion {
            insert: NEW_CHARACTER_SENTINEL.to_owned(),
            label: tr("+ New character…").to_owned(),
        }]
    } else {
        matches
    }
}

pub(super) const NEW_CHARACTER_SENTINEL: &str = "\u{1}new-character";

/// In a back-and-forth, the next speaker is the other half of the last two
/// distinct Character names before `index`. Repeated or one-sided names give no
/// suggestion.
pub(super) fn next_speaker(blocks: &[portmanteau_core::Block], index: usize) -> Option<String> {
    let mut recent: Vec<String> = Vec::new();
    for block in blocks[..index.min(blocks.len())].iter().rev() {
        if block.kind != ElementKind::Character {
            continue;
        }
        let name = block.text.trim();
        if name.is_empty() || recent.iter().any(|seen| seen.eq_ignore_ascii_case(name)) {
            continue;
        }
        recent.push(name.to_string());
        if recent.len() == 2 {
            break;
        }
    }
    if recent.len() < 2 {
        None
    } else {
        Some(recent[1].clone())
    }
}
