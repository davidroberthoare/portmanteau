//! The prose writing page.

use super::*;

pub(super) fn prose_page(app: &mut PortmanteauApp, ui: &mut egui::Ui, doc_id: &str) {
    // The page count the exporter will produce; recomputed a moment after typing
    // pauses, never on every keystroke.
    let pages = crate::ui::preview::page_counts(ui, &app.ws.project).label(doc_id);
    let mut dirty = false;
    let zoom = app.editor_zoom.clamp(0.7, 1.6) * PROSE_ZOOM_BASE;
    // The prose surface takes its type from the project's body element style,
    // the same style the compiled page and preview use.
    let styles = app.ws.project.styles.clone();
    let body = styles.body.clone();
    let family = family_for_font(&body.font);
    let text_size = body.size.max(6.0) * zoom;
    let project_title = app.ws.project.title.clone();
    let sheet = app
        .ws
        .project
        .document(doc_id)
        .map(|doc| app.ws.project.style_sheet_for(doc))
        .unwrap_or_else(|| portmanteau_core::StyleSheet::novel_prose(&styles));
    let content_snapshot = app
        .ws
        .project
        .document(doc_id)
        .map(|doc| doc.content.clone())
        .unwrap_or_default();
    let image_textures = load_rich_image_textures(app, ui.ctx(), &content_snapshot);
    let spell_on = app.settings.spellcheck;
    // Disjoint borrow of the checker, taken before the project's document is
    // borrowed mutably, so the layouter and menu can read live suggestions.
    let checker = &app.spell;
    let mut spell_actions: Vec<SpellAction> = Vec::new();
    {
        let Some(doc) = app.ws.project.document_mut(doc_id) else { return };
        paper_header(ui, &project_title, doc.medium, &doc.status, doc.words(), &pages);

        ui.add_space(16.0);
        // A new chapter starts with an empty title: type its name straight away.
        let title_id = Id::unique(("prose_title", doc_id));
        let title_hint = crate::ui::title_hint(doc);
        if app.title_focus.as_deref() == Some(doc_id) {
            app.title_focus = None;
            ui.memory_mut(|memory| memory.request_focus(title_id));
        }
        // The title is the chapter heading of the compiled book, so it is set
        // in the project's heading style, not a look of its own.
        let heading = sheet
            .style("chapter-heading")
            .map(|style| style.format.clone())
            .unwrap_or_else(|| styles.chapter_heading.clone());
        let heading_font_id = heading_font(&heading, zoom);
        let fixed_folder = doc.is_special_folder();
        let mut title_layouter = |ui: &egui::Ui, text: &dyn egui::TextBuffer, wrap_width: f32| {
            heading_title_galley(ui, text.as_str(), &heading, zoom, HEADING(), wrap_width)
        };
        if ui
            .add(
                TextEdit::singleline(&mut doc.title)
                    .id(title_id)
                    .font(heading_font_id.clone())
                    .layouter(&mut title_layouter)
                    .align(heading_align(&heading))
                    .text_color(HEADING())
                    .hint_text(RichText::new(title_hint).font(heading_font_id).color(MUTED()))
                    .frame(Frame::NONE)
                    // The four fixed folders keep their names.
                    .interactive(!fixed_folder)
                    .desired_width(f32::INFINITY),
            )
            .changed()
        {
            doc.touch();
            dirty = true;
        }
        ui.add_space(6.0);
        paper_rule(ui);
        ui.add_space(14.0);
        let prose_id = Id::unique(("prose_body", doc_id));
        let ctx = ui.ctx().clone();
        let toolbar = inline_format_toolbar(&ctx, prose_id, &mut doc.content);
        if toolbar.changed {
            doc.touch();
            dirty = true;
        }

        let mut edit_text = doc.content.editor_text();
        let rows = ((edit_text.chars().count() as f32) / 72.0).ceil().max(18.0) as usize;
        // One dictionary pass per frame, reused by every layouter call.
        let spans = if spell_on {
            without_word_being_typed(ui.ctx(), prose_id, &edit_text, checker.misspelled_spans(&edit_text))
        } else {
            Vec::new()
        };
        let content_for_layout = doc.content.clone();
        let sheet_for_layout = sheet.clone();
        let styles_for_layout = styles.clone();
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
        let reveal = take_caret_request(&mut app.caret_request, ui, doc_id, &doc.content, prose_id);
        let tabbed = tab_keys(ui, prose_id, &mut edit_text);
        let edit = TextEdit::multiline(&mut edit_text)
            .id(prose_id)
            .event_filter(tab_event_filter())
            .font(FontId::new(text_size, family.clone()))
            .layouter(&mut layouter)
            .text_color(PAPER_TEXT())
            .frame(Frame::NONE)
            .desired_width(f32::INFINITY)
            .desired_rows(rows.min(120))
            .margin(Margin::same(0))
            .hint_text(
                RichText::new(tr("Begin at the beginning…"))
                    .font(FontId::new(text_size, family.clone()))
                    .color(MUTED()),
            );
        let output = edit.show(ui);
        reveal_caret(ui, &output, reveal);
        if output.response.changed() || tabbed {
            let caret = output.cursor_range.map(|range| range.primary.index.0);
            doc.content
                .sync_editor_text_with_caret(&edit_text, &sheet, caret);
            autolink_pasted(ui.ctx(), &mut doc.content, caret);
            doc.touch();
            dirty = true;
            if let Some(caret) = caret {
                keep_caret_clear_of_bottom(ui, &output, caret);
            }
        }
        if output.response.has_focus() {
            if let Some(range) = output.cursor_range {
                let at = doc.content.position_at(range.primary.index.0);
                app.editing_spot = Some((doc_id.to_owned(), at.paragraph, at.offset));
            }
        }
        crate::ui::editor::remember_selection_anchor(ui.ctx(), output.response.id, &output.galley, output.galley_pos);
        let picture_rects = paint_rich_images(
            ui,
            &output.galley,
            output.galley_pos,
            output.response.rect,
            &doc.content,
            &image_textures,
            zoom,
        );
        // A numbered badge marks each footnote; clicking one opens it for editing.
        let note_rects = crate::ui::editor::images::paint_note_markers(ui, &output.galley, output.galley_pos, &doc.content, zoom);
        if ui.input(|i| i.pointer.primary_clicked()) {
            if let Some(pos) = ui.input(|i| i.pointer.interact_pos()) {
                if let Some((number, _)) = note_rects.iter().find(|(_, rect)| rect.expand(2.0).contains(pos)) {
                    let text = doc.content.note(*number).map(|n| n.text()).unwrap_or_default();
                    app.note_edit = Some(crate::app::NoteEdit { doc_id: doc_id.to_owned(), number: *number, text, focus: true });
                }
            }
        }
        if ui.input(|i| i.pointer.secondary_clicked()) {
            if let Some(pos) = ui.input(|i| i.pointer.interact_pos()) {
                if let Some((paragraph, _)) = picture_rects.iter().find(|(_, rect)| rect.contains(pos)) {
                    app.picture_menu = Some(crate::app::PictureMenu {
                        doc_id: doc_id.to_owned(),
                        paragraph: *paragraph,
                        pos,
                        serial: ui.input(|i| i.time).to_bits(),
                    });
                }
            }
        }
        crate::ui::find_bar::paint_matches(ui, &app.find_bar, &output.galley, output.galley_pos);
        if spell_on {
            let key = Id::unique(("spell_menu", doc_id));
            let byte = spell_menu_byte(
                ui.ctx(),
                key,
                &output.response,
                &output.galley,
                output.galley_pos,
                &edit_text,
            );
            let mut choice = None;
            output.response.context_menu(|ui| {
                choice = spell_menu_ui(ui, checker, &edit_text, byte);
            });
            if let Some(choice) = choice {
                spell_actions.push(match choice {
                    SpellChoice::Replace(range, replacement) => SpellAction::Replace {
                        doc_id: doc_id.to_string(),
                        range,
                        replacement,
                    },
                    SpellChoice::Ignore(word) => SpellAction::Ignore(word),
                    SpellChoice::Add(word) => SpellAction::Add(word),
                });
            }
        }
        ui.add_space(26.0);
        let words = doc.words();
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(crate::i18n::trf("{words} words  ·  {minutes} min read", &[("words", words.to_string()), ("minutes", portmanteau_core::reading_minutes(words).to_string())]))
                    .font(ui_small())
                    .color(MUTED()),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new(pages.as_str()).font(serif(9.0)).color(MUTED()));
            });
        });
    }
    apply_spell_actions(app, spell_actions);
    if dirty {
        app.ws.dirty = true;
    }
}
