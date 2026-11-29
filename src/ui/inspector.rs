//! The inspector: metadata, notes and versions for the open document.

use eframe::egui::{
    self, Align, ComboBox, CornerRadius, Frame, Layout, Margin, RichText, ScrollArea,
    Stroke, TextEdit, Vec2,
};
use portmanteau_core::Medium;

use crate::app::{InspectorTab, PortmanteauApp, ToastKind};
use crate::theme::*;
use crate::i18n::tr;
use crate::ui::editor::{
    inline_format_toolbar, load_rich_image_textures, paint_rich_images, script_flow_layout_job,
};

pub fn show(app: &mut PortmanteauApp, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        for (tab, label) in [
            (InspectorTab::Document, tr("Document")),
            (InspectorTab::Notes, tr("Notes")),
            (InspectorTab::History, tr("Versions")),
        ] {
            let active = app.inspector_tab == tab;
            let resp = ui.add(
                egui::Button::new(
                    RichText::new(label)
                        .font(ui_body())
                        .color(if active { TEXT() } else { MUTED() }),
                )
                .frame(false)
                .min_size(Vec2::new(55.0, 24.0)),
            );
            if resp.clicked() {
                app.inspector_tab = tab;
            }
            if active {
                let r = resp.rect;
                ui.painter().line_segment(
                    [
                        egui::pos2(r.left() + 8.0, r.bottom() + 1.0),
                        egui::pos2(r.right() - 8.0, r.bottom() + 1.0),
                    ],
                    Stroke::new(1.5, ACCENT()),
                );
            }
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let hide = egui::Button::new(
                RichText::new("›").font(ui_body()).color(MUTED()),
            )
            .frame(false);
            if ui
                .add(hide)
                .on_hover_text(tr("Hide the inspector"))
                .clicked()
            {
                app.set_inspector_visible(false);
            }
        });
    });
    hairline(ui);
    ui.add_space(8.0);

    let Some(doc_id) = app.selected.clone() else {
        ui.label(RichText::new(tr("Select a document in the binder.")).font(ui_body()).color(MUTED()));
        return;
    };
    if app.ws.project.document(&doc_id).is_none() {
        ui.label(RichText::new(tr("This document no longer exists.")).font(ui_body()).color(MUTED()));
        return;
    }

    ScrollArea::vertical()
        .id_salt("inspector_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            match app.inspector_tab {
                InspectorTab::Document => document_tab(app, ui, &doc_id),
                InspectorTab::Notes => notes_tab(app, ui, &doc_id),
                InspectorTab::History => history_tab(app, ui, &doc_id),
            }
        });
}

fn document_tab(app: &mut PortmanteauApp, ui: &mut egui::Ui, doc_id: &str) {
    let pages = crate::ui::preview::page_counts(ui, &app.ws.project).label(doc_id);
    let styles = app.ws.project.styles.clone();
    let prose_sheet =
        portmanteau_core::StyleSheet::novel_prose(&app.ws.project.styles);
    let synopsis_snapshot = app
        .ws
        .project
        .document(doc_id)
        .map(|doc| doc.synopsis.clone())
        .unwrap_or_default();
    let synopsis_images = load_rich_image_textures(app, ui.ctx(), &synopsis_snapshot);
    // The checker and the setting are borrowed before the document is, so the
    // layouter and the right-click menu can read them (disjoint app fields).
    let checker = &app.spell;
    let spell_on = app.settings.spellcheck;
    let mut spelling: Vec<crate::ui::editor::FieldSpell> = Vec::new();
    {
        let Some(doc) = app.ws.project.document_mut(doc_id) else { return };
        section_label(ui, tr("Document"));
        ui.add_space(3.0);
        let title_hint = crate::ui::title_hint(doc);
        let fixed_folder = doc.is_special_folder();
        if ui
            .add(
                TextEdit::singleline(&mut doc.title)
                    .desired_width(f32::INFINITY)
                    .hint_text(title_hint)
                    .font(serif(16.0))
                    // The four fixed folders keep their names.
                    .interactive(!fixed_folder)
                    .frame(Frame::NONE),
            )
            .changed()
        {
            doc.touch();
            app.ws.dirty = true;
        }
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new(crate::i18n::tr_dyn(doc.kind.label())).font(ui_small()).color(MUTED()));
            ui.label(RichText::new("·").font(ui_small()).color(MUTED()));
            ui.label(RichText::new(crate::i18n::tr_dyn(doc.medium.label())).font(ui_small()).color(MUTED()));
        });
        ui.add_space(10.0);

        section_label(ui, tr("Status"));
        ui.add_space(2.0);
        ComboBox::from_id_salt("status_pick")
            .selected_text(RichText::new(crate::i18n::tr_dyn(&doc.status)).font(ui_body()).color(status_color(&doc.status)))
            .width(ui.available_width() - 8.0)
            .show_ui(ui, |ui| {
                for (status, shown) in [
                    ("To do", tr("To do")),
                    ("Outline", tr("Outline")),
                    ("Draft", tr("Draft")),
                    ("In progress", tr("In progress")),
                    ("Revised", tr("Revised")),
                    ("Final", tr("Final")),
                ] {
                    if ui.selectable_value(&mut doc.status, status.to_string(), shown).clicked() {
                        app.ws.dirty = true;
                    }
                }
            });
        ui.add_space(7.0);
        section_label(ui, tr("Label"));
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            let color = label_color(&doc.label);
            let (r, _) = ui.allocate_exact_size(Vec2::new(8.0, 8.0), egui::Sense::hover());
            ui.painter().circle_filled(r.center(), 4.0, color);
            ComboBox::from_id_salt("label_pick")
                .selected_text(RichText::new(if doc.label.is_empty() { tr("None").to_string() } else { crate::i18n::tr_dyn(&doc.label) }).font(ui_body()))
                .width(ui.available_width() - 20.0)
                .show_ui(ui, |ui| {
                    for (label, text) in [
                        ("", tr("None")),
                        ("Opening", tr("Opening")),
                        ("Development", tr("Development")),
                        ("Reveal", tr("Reveal")),
                        ("Script", tr("Script")),
                        ("Stage", tr("Stage")),
                    ] {
                        if ui.selectable_value(&mut doc.label, label.to_string(), text).clicked() {
                            app.ws.dirty = true;
                        }
                    }
                });
        });
        ui.add_space(7.0);
        section_label(ui, tr("Format"));
        ui.add_space(2.0);
        let mut medium = doc.medium;
        ComboBox::from_id_salt("medium_pick")
            .selected_text(crate::i18n::tr_dyn(medium.label()))
            .width(ui.available_width() - 8.0)
            .show_ui(ui, |ui| {
                for m in [Medium::Prose, Medium::Screenplay, Medium::StagePlay, Medium::TvScript, Medium::Note] {
                    ui.selectable_value(&mut medium, m, crate::i18n::tr_dyn(m.label()));
                }
            });
        if medium != doc.medium {
            doc.convert_medium(medium);
            app.ws.dirty = true;
        }

        ui.add_space(12.0);
        hairline(ui);
        ui.add_space(10.0);
        section_label(ui, tr("Synopsis"));
        ui.add_space(3.0);
        let synopsis_id = egui::Id::unique(("inspector_synopsis", doc_id));
        let ctx = ui.ctx().clone();
        let toolbar = inline_format_toolbar(&ctx, synopsis_id, &mut doc.synopsis);
        if toolbar.changed {
            doc.touch();
            app.ws.dirty = true;
        }
        let mut synopsis = doc.synopsis.editor_text();
        let synopsis_content = doc.synopsis.clone();
        let synopsis_spans = crate::ui::editor::without_word_being_typed(ui.ctx(), synopsis_id, &synopsis, crate::ui::editor::field_spans(checker, spell_on, &synopsis));
        let mut synopsis_layouter =
            |ui: &egui::Ui, text: &dyn egui::TextBuffer, wrap_width: f32| {
                let job = script_flow_layout_job(
                    text.as_str(),
                    &synopsis_content,
                    &prose_sheet,
                    &styles,
                    field_text_zoom(),
                    wrap_width,
                    &synopsis_spans,
                );
                ui.ctx().fonts_mut(|fonts| fonts.layout_job(job))
            };
        let synopsis_output = TextEdit::multiline(&mut synopsis)
            .id(synopsis_id)
            .layouter(&mut synopsis_layouter)
            .hint_text(tr("One or two sentences about this piece…"))
            .desired_rows(4)
            .desired_width(f32::INFINITY)
            .font(ui_body())
            .show(ui);
        if synopsis_output.response.changed() {
            doc.synopsis.sync_editor_text(&synopsis, &prose_sheet);
            crate::ui::editor::autolink_pasted(ui.ctx(), &mut doc.synopsis, synopsis_output.cursor_range.map(|r| r.primary.index.0));
            doc.touch();
            app.ws.dirty = true;
        }
        crate::ui::editor::remember_selection_anchor(ui.ctx(), synopsis_output.response.id, &synopsis_output.galley, synopsis_output.galley_pos);
        let fixed = crate::ui::editor::field_spell_menu(
            ui,
            checker,
            spell_on,
            egui::Id::unique(("spell_menu_synopsis", doc_id)),
            &synopsis_output,
            &synopsis,
            &mut doc.synopsis,
            &prose_sheet,
        );
        if fixed.replaced {
            doc.touch();
            app.ws.dirty = true;
        }
        spelling.push(fixed);
        paint_rich_images(
            ui,
            &synopsis_output.galley,
            synopsis_output.galley_pos,
            synopsis_output.response.rect,
            &doc.synopsis,
            &synopsis_images,
            field_text_zoom(),
        );

        ui.add_space(12.0);
        hairline(ui);
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            let mut include = doc.include_in_export;
            if ui.checkbox(&mut include, tr("Include in compile")).changed() {
                doc.include_in_export = include;
                app.ws.dirty = true;
            }
        });
        ui.horizontal(|ui| {
            let mut listed = doc.list_in_contents;
            if ui.checkbox(&mut listed, tr("List in Contents")).changed() {
                doc.list_in_contents = listed;
                app.ws.dirty = true;
            }
        });
        ui.horizontal(|ui| {
            let mut show = doc.show_title;
            if ui.checkbox(&mut show, tr("Show title in compile")).changed() {
                doc.show_title = show;
                app.ws.dirty = true;
            }
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new(tr("Word target")).font(ui_body()).color(MUTED()));
            let mut target = doc.word_target;
            // "words so far / target", so progress is visible at a glance.
            ui.label(RichText::new(format!("{} /", doc.words())).font(ui_body()).color(TEXT()));
            if ui
                .add(egui::DragValue::new(&mut target).speed(50.0).range(0..=500_000))
                .changed()
            {
                doc.word_target = target;
                app.ws.dirty = true;
            }
        });
        if doc.word_target > 0 {
            let share = doc.words() as f32 / doc.word_target as f32;
            let (bar, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 5.0), egui::Sense::hover());
            ui.painter().rect_filled(bar, CornerRadius::same(2), HOVER());
            ui.painter().rect_filled(
                egui::Rect::from_min_size(bar.min, Vec2::new(bar.width() * share.clamp(0.0, 1.0), 5.0)),
                CornerRadius::same(2),
                if share >= 1.0 { ACCENT() } else { SUCCESS() },
            );
        }

        ui.add_space(12.0);
        hairline(ui);
        ui.add_space(10.0);
        section_label(ui, tr("Statistics"));
        ui.add_space(5.0);
        let words = doc.words();
        ui.horizontal(|ui| {
            stat_cell(ui, &words.to_string(), tr("words"));
            stat_cell(ui, &pages, tr("pages"));
            stat_cell(ui, &crate::i18n::trf("{n}m", &[("n", portmanteau_core::reading_minutes(words).to_string())]), tr("read"));
        });
        ui.add_space(8.0);
        ui.label(
            RichText::new(crate::i18n::trf("Created {date}", &[("date", doc.created.to_string())]))
                .font(ui_small())
                .color(MUTED()),
        );
        ui.label(
            RichText::new(crate::i18n::trf("Edited {date}", &[("date", doc.updated.to_string())]))
                .font(ui_small())
                .color(MUTED()),
        );

        ui.add_space(6.0);
        if crate::ui::views::quiet_button(ui, tr("Detailed statistics…")).clicked() {
            app.stats.tab = crate::ui::stats_window::StatsTab::Overview;
            app.stats.open = true;
        }

        // Taking, comparing and restoring versions lives on the Versions tab
        // (and in Edit > Take snapshot).
    }
    crate::ui::editor::apply_field_spell(app, spelling);
    pictures_section(app, ui, doc_id);
}

/// The controls for one picture: size, position, wrapping, padding, caption
/// and description. Returns the `document.picture` payloads the writer's edits
/// produced; the caller runs them. Used by the inspector list and by the
/// right-click menu on the picture itself.
pub(crate) fn picture_controls(
    ui: &mut egui::Ui,
    doc_id: &str,
    paragraph: usize,
    image: &portmanteau_core::ImageObject,
) -> Vec<serde_json::Value> {
    use portmanteau_core::PictureAlign;
    let mut edits: Vec<serde_json::Value> = Vec::new();
    let paragraph = &paragraph;
        let edit = |extra: serde_json::Value| {
            let mut value = extra;
            value["id"] = doc_id.into();
            value["paragraph"] = (*paragraph).into();
            value
        };
        ui.horizontal(|ui| {
            ui.label(RichText::new(tr("Width")).font(ui_small()).color(MUTED()));
            let mut width = image.width.unwrap_or(240.0);
            if ui
                .add(egui::DragValue::new(&mut width).speed(2.0).range(24.0..=468.0).suffix(" pt"))
                .changed()
            {
                edits.push(edit(serde_json::json!({"width": width})));
            }
            if crate::ui::views::quiet_button(ui, tr("Fit width")).clicked() {
                edits.push(edit(serde_json::json!({"width": 468.0})));
            }
        });
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new(tr("Position")).font(ui_small()).color(MUTED()));
            for (label, value, key) in [
                (tr("Left"), PictureAlign::Left, "left"),
                (tr("Center"), PictureAlign::Center, "center"),
                (tr("Right"), PictureAlign::Right, "right"),
            ] {
                if ui.selectable_label(image.align == value, label).clicked() {
                    edits.push(edit(serde_json::json!({"align": key})));
                }
            }
        });
        let can_wrap = image.align != PictureAlign::Center;
        let mut wrap = image.wrap && can_wrap;
        if ui
            .add_enabled(can_wrap, egui::Checkbox::new(&mut wrap, tr("Text wraps around it")))
            .on_disabled_hover_text(tr("Put the picture on the left or the right first"))
            .changed()
        {
            edits.push(edit(serde_json::json!({"wrap": wrap})));
        }
        ui.add_enabled_ui(wrap, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(tr("Space around")).font(ui_small()).color(MUTED()));
                let mut padding = image.padding;
                if ui
                    .add(egui::DragValue::new(&mut padding).speed(0.5).range(0.0..=72.0).suffix(" pt"))
                    .changed()
                {
                    edits.push(edit(serde_json::json!({"padding": padding})));
                }
            });
        });
        ui.add_space(4.0);
        ui.label(RichText::new(tr("Caption")).font(ui_small()).color(MUTED()));
        let mut caption = image.caption.clone();
        if ui
            .add(TextEdit::singleline(&mut caption).desired_width(f32::INFINITY))
            .changed()
        {
            edits.push(edit(serde_json::json!({"caption": caption})));
        }
        ui.label(RichText::new(tr("Description (for screen readers)")).font(ui_small()).color(MUTED()));
        let mut alt = image.alt_text.clone();
        if ui
            .add(TextEdit::singleline(&mut alt).desired_width(f32::INFINITY))
            .changed()
        {
            edits.push(edit(serde_json::json!({"alt_text": alt})));
        }
        ui.label(
            RichText::new(tr("Text wraps in exports and the Compile preview; the editor shows the picture on its own line."))
                .font(ui_small())
                .color(MUTED()),
        );
    ui.add_space(6.0);
    // Pictures are not in undo, so removing asks twice.
    let confirm_id = egui::Id::unique(("picture_remove", doc_id, paragraph));
    let armed = ui.data(|d| d.get_temp::<bool>(confirm_id)).unwrap_or(false);
    ui.horizontal(|ui| {
        if armed {
            if ui
                .add(egui::Button::new(RichText::new(tr("Click again to remove")).color(ON_ACCENT())).fill(DANGER()))
                .clicked()
            {
                edits.push(serde_json::json!({"id": doc_id, "paragraph": paragraph, "remove": true}));
                ui.data_mut(|d| d.insert_temp(confirm_id, false));
            }
            if crate::ui::views::quiet_button(ui, tr("Keep it")).clicked() {
                ui.data_mut(|d| d.insert_temp(confirm_id, false));
            }
        } else if crate::ui::views::quiet_button(ui, tr("Remove picture")).clicked() {
            ui.data_mut(|d| d.insert_temp(confirm_id, true));
        }
    });
    edits
}

/// One row per picture sitting on its own paragraph in this document: size,
/// position, wrapping, padding, caption and description. Every change goes
/// through the `document.picture` command.
fn pictures_section(app: &mut PortmanteauApp, ui: &mut egui::Ui, doc_id: &str) {
    use portmanteau_core::InlineContent;
    let pictures: Vec<(usize, portmanteau_core::ImageObject)> = app
        .ws
        .project
        .document(doc_id)
        .map(|doc| {
            doc.content
                .paragraphs
                .iter()
                .enumerate()
                .filter_map(|(index, paragraph)| {
                    let mut images = paragraph.content.iter().filter_map(|item| match item {
                        InlineContent::Image(image) => Some(image.clone()),
                        _ => None,
                    });
                    let only_picture = paragraph.content.iter().all(|item| match item {
                        InlineContent::Image(_) => true,
                        InlineContent::Text(run) => run.text.trim().is_empty(),
                        InlineContent::HardBreak => true,
                        InlineContent::Note(_) => false,
                    });
                    images.next().filter(|_| only_picture).map(|image| (index, image))
                })
                .collect()
        })
        .unwrap_or_default();
    if pictures.is_empty() {
        return;
    }
    ui.add_space(12.0);
    hairline(ui);
    ui.add_space(10.0);
    section_label(ui, tr("Pictures in this document"));
    ui.label(RichText::new(tr("Tip: right-click a picture in the text for these controls.")).font(ui_small()).color(MUTED()));
    ui.add_space(4.0);
    let mut edits: Vec<serde_json::Value> = Vec::new();
    for (number, (paragraph, image)) in pictures.iter().enumerate() {
        // Name it by its caption or description, else by the words that follow
        // it, so a long list can be told apart.
        let name = if !image.caption.trim().is_empty() {
            image.caption.trim().to_owned()
        } else if !image.alt_text.trim().is_empty() {
            image.alt_text.trim().to_owned()
        } else {
            let after = app
                .ws
                .project
                .document(doc_id)
                .and_then(|doc| doc.content.paragraphs.get(paragraph + 1))
                .map(|p| p.plain_text())
                .unwrap_or_default();
            let words: Vec<&str> = after.split_whitespace().take(5).collect();
            if words.is_empty() {
                crate::i18n::trf("Picture ({name})", &[("name", image.asset_id.rsplit('/').next().unwrap_or("picture").to_string())])
            } else {
                crate::i18n::trf("Picture before “{words}…”", &[("words", words.join(" "))])
            }
        };
        egui::CollapsingHeader::new(RichText::new(format!("{}. {name}", number + 1)).font(ui_body()))
            .id_salt(("picture", doc_id, *paragraph))
            .show(ui, |ui| {
                edits.extend(picture_controls(ui, doc_id, *paragraph, image));
            });
    }
    for edit in edits {
        let result = app.ws.execute("document.picture", edit);
        if !result.ok {
            app.toast(tr("Picture not changed"), result.message, ToastKind::Error);
        }
    }
}

fn notes_tab(app: &mut PortmanteauApp, ui: &mut egui::Ui, doc_id: &str) {
    // Research notes this document actually names, not just the first few.
    let research: Vec<(String, String, String)> = app
        .ws
        .project
        .document(doc_id)
        .map(|doc| crate::ui::views::research::notes_mentioned_by(&app.ws.project, doc))
        .unwrap_or_default()
        .into_iter()
        .map(|note| {
            (note.id.clone(), note.title.clone(), crate::ui::views::research::kind_of(note).to_string())
        })
        .collect();
    let mut open_note: Option<String> = None;
    let project_notes = app.ws.project.logline.clone();
    let styles = app.ws.project.styles.clone();
    let prose_sheet =
        portmanteau_core::StyleSheet::novel_prose(&app.ws.project.styles);
    let notes_snapshot = app
        .ws
        .project
        .document(doc_id)
        .map(|doc| doc.notes.clone())
        .unwrap_or_default();
    let notes_images = load_rich_image_textures(app, ui.ctx(), &notes_snapshot);
    let checker = &app.spell;
    let spell_on = app.settings.spellcheck;
    let mut spelling: Vec<crate::ui::editor::FieldSpell> = Vec::new();
    {
        let Some(doc) = app.ws.project.document_mut(doc_id) else { return };
        section_label(ui, tr("Author's notes"));
        ui.add_space(3.0);
        let notes_id = egui::Id::unique(("inspector_notes", doc_id));
        let ctx = ui.ctx().clone();
        let toolbar = inline_format_toolbar(&ctx, notes_id, &mut doc.notes);
        if toolbar.changed {
            doc.touch();
            app.ws.dirty = true;
        }
        let mut notes = doc.notes.editor_text();
        let notes_content = doc.notes.clone();
        let notes_spans = crate::ui::editor::without_word_being_typed(ui.ctx(), notes_id, &notes, crate::ui::editor::field_spans(checker, spell_on, &notes));
        let mut notes_layouter = |ui: &egui::Ui,
                                  text: &dyn egui::TextBuffer,
                                  wrap_width: f32| {
            let job = script_flow_layout_job(
                text.as_str(),
                &notes_content,
                &prose_sheet,
                &styles,
                field_text_zoom(),
                wrap_width,
                &notes_spans,
            );
            ui.ctx().fonts_mut(|fonts| fonts.layout_job(job))
        };
        let notes_output = TextEdit::multiline(&mut notes)
            .id(notes_id)
            .layouter(&mut notes_layouter)
            .hint_text(tr("Intentions, questions, things to fix…"))
            .desired_rows(12)
            .desired_width(f32::INFINITY)
            .font(ui_body())
            .show(ui);
        if notes_output.response.changed() {
            doc.notes.sync_editor_text(&notes, &prose_sheet);
            crate::ui::editor::autolink_pasted(ui.ctx(), &mut doc.notes, notes_output.cursor_range.map(|r| r.primary.index.0));
            doc.touch();
            app.ws.dirty = true;
        }
        crate::ui::editor::remember_selection_anchor(ui.ctx(), notes_output.response.id, &notes_output.galley, notes_output.galley_pos);
        let fixed = crate::ui::editor::field_spell_menu(
            ui,
            checker,
            spell_on,
            egui::Id::unique(("spell_menu_notes", doc_id)),
            &notes_output,
            &notes,
            &mut doc.notes,
            &prose_sheet,
        );
        if fixed.replaced {
            doc.touch();
            app.ws.dirty = true;
        }
        spelling.push(fixed);
        paint_rich_images(
            ui,
            &notes_output.galley,
            notes_output.galley_pos,
            notes_output.response.rect,
            &doc.notes,
            &notes_images,
            field_text_zoom(),
        );
    }
    crate::ui::editor::apply_field_spell(app, spelling);
    ui.add_space(14.0);
    hairline(ui);
    ui.add_space(10.0);
    section_label(ui, tr("Project compass"));
    ui.add_space(4.0);
    ui.label(RichText::new(&project_notes).font(serif(12.0)).color(MUTED()));
    ui.add_space(12.0);
    section_label(ui, tr("Research mentioned here"));
    ui.add_space(3.0);
    if research.is_empty() {
        ui.label(
            RichText::new(tr("No research note is named in this document."))
                .font(ui_small())
                .color(MUTED()),
        );
    }
    for (id, title, kind) in research.iter().take(6) {
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(Vec2::new(5.0, 5.0), egui::Sense::hover());
            ui.painter()
                .circle_filled(r.center(), 2.5, crate::ui::views::research::kind_color(kind));
            if ui
                .add(egui::Button::new(RichText::new(title).font(ui_body()).color(INFO())).frame(false))
                .on_hover_text(tr("Open in Research"))
                .clicked()
            {
                open_note = Some(id.clone());
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new(kind).font(ui_small()).color(MUTED()));
            });
        });
    }
    ui.add_space(12.0);
    if let Some(id) = open_note {
        app.selected_research = Some(id);
        app.view = crate::app::View::Research;
    }
}

fn history_tab(app: &mut PortmanteauApp, ui: &mut egui::Ui, doc_id: &str) {
    let mut take_snapshot = false;
    section_label(ui, tr("Save a version"));
    ui.add_space(3.0);
    ui.add(
        TextEdit::singleline(&mut app.snapshot_name)
            .hint_text(tr("Name this version…"))
            .desired_width(f32::INFINITY)
            .font(ui_body()),
    );
    ui.add_space(4.0);
    let button = egui::Button::new(RichText::new(tr("Take snapshot")).font(ui_body()).color(TEXT()))
        .fill(HOVER())
        .corner_radius(CornerRadius::same(5))
        .min_size(Vec2::new(ui.available_width(), 27.0));
    if ui.add(button).clicked() {
        take_snapshot = true;
    }
    ui.add_space(10.0);
    hairline(ui);
    ui.add_space(8.0);
    if take_snapshot {
        app.take_snapshot();
    }
    let Some(doc) = app.ws.project.document(doc_id) else { return };
    section_label(ui, tr("Document versions"));
    ui.add_space(3.0);
    ui.label(
        RichText::new(crate::i18n::trf(
            "{count} snapshots · project checkpoint {state}",
            &[
                ("count", doc.snapshots.len().to_string()),
                ("state", if app.ws.project.checkpoints.is_empty() { tr("none") } else { tr("available") }.to_string()),
            ],
        ))
        .font(ui_small())
        .color(MUTED()),
    );
    ui.add_space(8.0);
    if doc.snapshots.is_empty() {
        ui.label(
            RichText::new(tr("No snapshots yet. Take one before a big revision."))
                .font(ui_body())
                .color(MUTED()),
        );
    }
    let snapshots: Vec<_> = doc.snapshots.iter().take(6).cloned().collect();
    let mut restore: Option<String> = None;
    let mut compare: Option<String> = None;
    for (i, snap) in snapshots.iter().enumerate() {
        Frame::new()
            .fill(RAISED())
            .corner_radius(CornerRadius::same(6))
            .inner_margin(Margin::same(8))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(RichText::new(&snap.name).font(ui_body()).color(TEXT()));
                        ui.label(
                            RichText::new(crate::i18n::trf("{date} · {words} words", &[("date", snap.created.to_string()), ("words", snap.words.to_string())]))
                                .font(ui_small())
                                .color(MUTED()),
                        );
                        if !snap.note.is_empty() {
                            ui.label(RichText::new(&snap.note).font(ui_small()).color(MUTED()));
                        }
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.small_button(tr("Restore")).clicked() {
                            restore = Some(snap.id.clone());
                        }
                        if ui.small_button(tr("Compare")).clicked() {
                            compare = Some(snap.id.clone());
                        }
                        if i == 0 {
                            pill(ui, tr("latest"), SUCCESS(), ACCENT_SOFT());
                        }
                    });
                });
            });
        ui.add_space(4.0);
    }
    ui.add_space(8.0);
    if let Some(snap_id) = compare {
        app.open_diff(doc_id, &snap_id);
    }
    if let Some(snap_id) = restore {
        app.restore_snapshot(doc_id, &snap_id);
    }
}

fn stat_cell(ui: &mut egui::Ui, value: &str, label: &str) {
    Frame::new()
        .fill(RAISED())
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(8, 5))
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new(value).font(serif(15.0)).color(TEXT()));
                ui.label(RichText::new(label).font(ui_small()).color(MUTED()));
            });
        });
}
