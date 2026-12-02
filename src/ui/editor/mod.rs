//! The writing surface: a paper-like editor where prose and screenplays are one
//! flowing styled text (a screenplay differs only in its paragraph styles).

use std::collections::HashMap;

use eframe::egui::{
    self, Align, Color32, ComboBox, CornerRadius, FontId, Frame, Id, Key, Layout, Margin,
    Modifiers, RichText, ScrollArea, Sense, Stroke, TextEdit, Vec2,
};
use portmanteau_core::spell::{byte_offset, word_at, SpellChecker};
use portmanteau_core::{DocKind, ElementKind, ItemKind, Medium};

use crate::app::{
    NewCharacterState, PortmanteauApp, WriteMode,
};
use crate::theme::*;
use crate::i18n::tr;
use crate::ui::views::{content_frame, page_head};

pub(crate) mod images;
mod grammar;
mod layout;
mod links;
mod neighbours;
mod prose;
mod script;
mod spelling;
mod tabs;
#[cfg(test)]
mod tests;

pub(crate) use grammar::*;
pub(crate) use images::*;
pub(crate) use layout::*;
pub(crate) use links::*;
use prose::*;
use script::*;
pub(crate) use spelling::*;
pub(crate) use tabs::*;

thread_local! {
    /// Which editor pane is being drawn: 0 is the main one, 1 the split view.
    /// Part of every document-keyed widget id, so the same document can be
    /// open in both panes without the two sharing a text field.
    static PANE: std::cell::Cell<u8> = const { std::cell::Cell::new(0) };
}

pub(crate) fn set_pane(pane: u8) {
    PANE.set(pane);
}

pub(crate) fn pane_id(source: impl std::hash::Hash + std::fmt::Debug) -> Id {
    // The main pane keeps the plain id, which the rest of the app reads.
    match PANE.get() {
        0 => Id::unique(source),
        pane => Id::unique((pane, source)),
    }
}

pub fn show(app: &mut PortmanteauApp, ui: &mut egui::Ui) {
    let doc_id = app
        .selected
        .clone()
        .filter(|id| app.ws.project.document(id).is_some());

    let Some(doc_id) = doc_id else {
        if !app.focus_mode {
            toolbar(app, ui, None, 0);
        }
        empty_state(app, ui);
        return;
    };

    // Folders are containers, not text documents. They get their own panel
    // instead of the paper/script surface and the writing toolbar.
    let is_folder = app
        .ws
        .project
        .document(&doc_id)
        .map(|doc| doc.kind == DocKind::Folder)
        .unwrap_or(false);
    if is_folder {
        folder_panel(app, ui, &doc_id);
        return;
    }

    let miss = if app.settings.spellcheck {
        spelling_words(app, &doc_id)
    } else {
        Vec::new()
    };
    // The Paged view shows this document's pages from the real export layout.
    let paged = (app.write_mode == WriteMode::Paged)
        .then(|| crate::ui::preview::paged_document(ui, &app.ws.project, &doc_id));
    if !app.focus_mode {
        let paging = paged.as_ref().and_then(|paged| paged.as_ref().ok()).map(|paged| {
            // (number of the document's first page, pages it touches, pages in the manuscript)
            (paged.first + 1, paged.count, paged.layout.page_count())
        });
        toolbar(app, ui, paging, miss.len());

        if PANE.get() == 0 && app.settings.spellcheck && app.show_spelling {
            spelling_panel(app, ui, &doc_id, &miss);
        }
        if PANE.get() == 0 && app.show_grammar {
            let issues = grammar_issues(app, ui, &doc_id);
            grammar_panel(app, ui, &doc_id, &issues);
        }
    }

    if let Some(paged) = &paged {
        crate::ui::preview::paged_view(app, ui, paged, &doc_id);
        return;
    }
    crate::ui::find_bar::show(app, ui, &doc_id);
    let mut read_on = neighbours::keys(app, ui, &doc_id);

    let wide = if app.focus_mode { 860.0 } else { 780.0 };
    let is_script_view = app
        .ws
        .project
        .document(&doc_id)
        .is_some_and(|document| document.medium.is_script());
    // Screenplays are drawn as a true US Letter sheet (612 x 792 pt) with a
    // 1.5" left and 1" right margin, so 12 pt Courier gives 60 characters.
    let margins = script_margins(app, &doc_id);
    let text_pt = (612.0 - margins.left - margins.right).max(144.0);
    let script_scale = (app.editor_zoom.clamp(0.7, 1.6) * SCRIPT_ZOOM_BASE)
        .min((ui.available_width() - 72.0) / 612.0)
        .max(0.3);
    let page_w = if is_script_view {
        612.0 * script_scale
    } else {
        (ui.available_width() - 72.0).clamp(420.0, wide)
    };
    ScrollArea::vertical()
        .id_salt("editor_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add_space(22.0);
            ui.vertical_centered(|ui| {
                ui.set_max_width(page_w);
                if let Some(hit) = neighbours::strip(app, ui, &doc_id, neighbours::Way::Previous) {
                    read_on = Some(hit);
                }
                ui.add_space(10.0);
                Frame::new()
                    .fill(PAPER())
                    .stroke(Stroke::new(1.0, BORDER()))
                    .corner_radius(CornerRadius::same(3))
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 10],
                        blur: 34,
                        spread: 0,
                        color: Color32::from_black_alpha(24),
                    })
                    .inner_margin(if is_script_view {
                        Margin::ZERO
                    } else {
                        let side = if app.focus_mode { 64 } else { 54 };
                        Margin {
                            left: side,
                            right: side,
                            top: 44,
                            bottom: 34,
                        }
                    })
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        if is_script_view {
                            ui.add_space(margins.top * script_scale);
                            ui.horizontal_top(|ui| {
                                let spacing = ui.spacing().item_spacing.x;
                                ui.spacing_mut().item_spacing.x = 0.0;
                                ui.add_space(margins.left * script_scale);
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.x = spacing;
                                    ui.set_width(text_pt * script_scale);
                                    script_flow_page(app, ui, &doc_id);
                                });
                            });
                            ui.add_space(margins.bottom * script_scale);
                        } else {
                            prose_page(app, ui, &doc_id);
                        }
                    });
                ui.add_space(10.0);
                if let Some(hit) = neighbours::strip(app, ui, &doc_id, neighbours::Way::Next) {
                    read_on = Some(hit);
                }
            });
            // Room to scroll the caret line up off the window edge, so the
            // cue popup and the clearance below the line fit at the end of
            // the script too.
            ui.add_space(CARET_BOTTOM_CLEARANCE + 80.0);
        });
    if let Some(hit) = read_on {
        neighbours::go(app, hit);
    }
}

/// Folders are pure containers, so the Write view shows this panel rather than
/// a paper page: an editable name and synopsis, then the documents inside.
fn folder_panel(app: &mut PortmanteauApp, ui: &mut egui::Ui, doc_id: &str) {
    let synopsis_sheet =
        portmanteau_core::StyleSheet::novel_prose(&app.ws.project.styles);
    let Some(doc) = app.ws.project.document(doc_id) else {
        return;
    };
    let original_title = doc.title.clone();
    let original_synopsis = doc.synopsis.editor_text();
    let children: Vec<(String, String, DocKind, Medium, u32)> = app
        .ws
        .project
        .children(Some(doc_id))
        .into_iter()
        .map(|child| {
            (
                child.id.clone(),
                crate::ui::display_title(child),
                child.kind,
                child.medium,
                child.words(),
            )
        })
        .collect();

    let mut title = original_title.clone();
    let mut synopsis = original_synopsis.clone();
    let mut open_child: Option<String> = None;
    let checker = &app.spell;
    let spell_on = app.settings.spellcheck;
    let mut spelling: Vec<FieldSpell> = Vec::new();

    let subtitle = match children.len() {
        1 => tr("1 document in this folder.").to_string(),
        n => crate::i18n::trf("{n} documents in this folder.", &[("n", n.to_string())]),
    };
    let fixed_folder = app.ws.project.is_special_folder(doc_id);
    page_head(ui, tr("Folder"), &title, &subtitle, |_ui| {});

    ScrollArea::vertical()
        .id_salt("folder_panel_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            content_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                section_label(ui, tr("Folder name"));
                ui.add_space(4.0);
                ui.add(
                    TextEdit::singleline(&mut title)
                        .font(serif(22.0))
                        .text_color(TEXT())
                        // The four fixed folders keep their names.
                        .interactive(!fixed_folder)
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(16.0);
                section_label(ui, tr("Synopsis"));
                ui.add_space(4.0);
                let (_, fixed) = spelled_text_edit(
                    ui,
                    &mut synopsis,
                    checker,
                    spell_on,
                    pane_id(("folder_synopsis", doc_id)),
                    serif(13.0),
                    TEXT(),
                    |edit| {
                        edit.desired_width(f32::INFINITY).desired_rows(3).hint_text(
                            RichText::new(tr("What belongs in this folder?"))
                                .font(serif(13.0))
                                .color(MUTED()),
                        )
                    },
                );
                spelling.push(fixed);
                ui.add_space(20.0);
                section_label(ui, tr("Contents"));
                ui.add_space(6.0);
                if children.is_empty() {
                    ui.label(
                        RichText::new(tr("This folder is empty."))
                            .font(ui_body())
                            .color(MUTED()),
                    );
                } else {
                    for (child_id, child_title, kind, medium, words) in &children {
                        if folder_child_row(ui, child_title, *kind, *medium, *words) {
                            open_child = Some(child_id.clone());
                        }
                    }
                }
                ui.add_space(18.0);
                ui.label(
                    RichText::new(
                        tr("Folders group documents. Add content with the + button in the binder."),
                    )
                    .font(ui_small())
                    .color(MUTED()),
                );
            });
        });

    if title != original_title || synopsis != original_synopsis {
        if let Some(doc) = app.ws.project.document_mut(doc_id) {
            if title != original_title && doc.rename(title) {
                doc.touch();
            }
            if synopsis != original_synopsis {
                doc.synopsis.sync_editor_text(&synopsis, &synopsis_sheet);
                doc.touch();
            }
        }
        app.ws.dirty = true;
    }

    apply_field_spell(app, spelling);
    if let Some(id) = open_child {
        app.open_doc(id);
    }
}

fn folder_child_row(
    ui: &mut egui::Ui,
    title: &str,
    kind: DocKind,
    medium: Medium,
    words: u32,
) -> bool {
    let (rect, resp) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 30.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(5), RAISED());
    }
    let (glyph, color) = match kind {
        DocKind::Folder => ("▣", MUTED()),
        DocKind::Chapter => ("¶", ACCENT()),
        DocKind::Scene if medium.is_script() => ("▶", SPECIAL()),
        DocKind::Scene => ("◆", SUCCESS()),
        DocKind::Research => ("✎", INFO()),
        DocKind::Character => ("☺", SPECIAL()),
        DocKind::FrontMatter | DocKind::BackMatter => ("▤", MUTED()),
        DocKind::Text => ("◆", MUTED()),
    };
    ui.painter().text(
        egui::pos2(rect.left() + 10.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        glyph,
        ui_body(),
        color,
    );
    let right = if kind.is_folder() { 10.0 } else { 66.0 };
    let title_rect = egui::Rect::from_min_max(
        egui::pos2(rect.left() + 28.0, rect.top()),
        egui::pos2(rect.right() - right, rect.bottom()),
    );
    ui.painter().with_clip_rect(title_rect).text(
        title_rect.left_center(),
        egui::Align2::LEFT_CENTER,
        title,
        ui_body(),
        TEXT(),
    );
    if !kind.is_folder() {
        ui.painter().text(
            egui::pos2(rect.right() - 10.0, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            crate::i18n::trf("{words} w", &[("words", words.to_string())]),
            mono(9.0),
            MUTED(),
        );
    }
    resp.clicked()
}

fn toolbar(
    app: &mut PortmanteauApp,
    ui: &mut egui::Ui,
    paging: Option<(usize, usize, usize)>,
    miss_count: usize,
) {
    // The split view's pane keeps just the breadcrumb and paragraph style:
    // zoom, Paged/Continuous, Focus and Spelling are shared by both panes, so
    // the main pane's copies already control them.
    let main_pane = PANE.get() == 0;
    Frame::new()
        .fill(PANEL())
        .stroke(Stroke::new(1.0, BORDER()))
        .inner_margin(Margin::symmetric(16, 7))
        .show(ui, |ui| {
            let row_width = ui.available_width();
            ui.set_min_width(row_width);
            ui.allocate_ui_with_layout(
                Vec2::new(row_width, TOOLBAR_ROW_H),
                Layout::left_to_right(Align::Center),
                |ui| {
                let id = app.selected.clone().unwrap_or_default();
                // Breadcrumb.
                let mut chain: Vec<String> = Vec::new();
                if let Some(doc) = app.ws.project.document(&id) {
                    chain.push(crate::ui::display_title(doc));
                    let mut parent = doc.parent.clone();
                    while let Some(pid) = parent {
                        if let Some(p) = app.ws.project.document(&pid) {
                            chain.push(crate::ui::display_title(p));
                            parent = p.parent.clone();
                        } else {
                            break;
                        }
                    }
                }
                chain.reverse();
                // One clipped breadcrumb leaves the right-hand controls a
                // fixed lane, so a long chapter title can never overlap the
                // word count or mode controls.
                let crumb = chain.join("  /  ");
                let style_slot = if app.ws.project.document(&id).is_some() && app.write_mode == WriteMode::Continuous {
                    190.0
                } else {
                    0.0
                };
                let crumb_width = (ui.available_width() - if main_pane { 520.0 } else { 0.0 } - style_slot).clamp(70.0, 420.0);
                ui.scope(|ui| {
                    ui.set_max_width(crumb_width);
                    ui.add(
                        egui::Label::new(
                            RichText::new(crumb)
                                .font(ui_body())
                                .color(MUTED()),
                        )
                        .truncate(),
                    );
                });

                if style_slot > 0.0 {
                    paragraph_style_dropdown(app, ui, &id);
                }

                let mut new_mode = app.write_mode;
                if main_pane {
                ui.with_layout(Layout::right_to_left(Align::Center).with_cross_justify(true), |ui| {
                    if app.settings.spellcheck {
                        let label = if miss_count > 0 {
                            crate::i18n::trf("Spelling · {count}", &[("count", miss_count.to_string())])
                        } else {
                            tr("Spelling").to_string()
                        };
                        let color = if app.show_spelling { ACCENT() } else { MUTED() };
                        let galley = ui.fonts_mut(|fonts| {
                            fonts.layout_no_wrap(label, ui_body(), color)
                        });
                        let size = Vec2::new(galley.size().x + 20.0, TOOLBAR_ROW_H);
                        let (rect, response) = ui.allocate_exact_size(size, Sense::click());
                        let fill = if app.show_spelling { ACCENT_SOFT() } else { RAISED() };
                        ui.painter().rect_filled(rect, CornerRadius::same(5), fill);
                        ui.painter().rect_stroke(
                            rect,
                            CornerRadius::same(5),
                            Stroke::new(1.0, BORDER()),
                            egui::StrokeKind::Inside,
                        );
                        ui.painter().galley(
                            egui::pos2(
                                rect.center().x - galley.size().x * 0.5,
                                rect.center().y - galley.size().y * 0.5,
                            ),
                            galley,
                            color,
                        );
                        if response
                            .on_hover_text(tr("Review misspellings and apply suggestions"))
                            .clicked()
                        {
                            app.show_spelling = !app.show_spelling;
                        }
                    }

                    if grammar_available(app) {
                        let label = match (&app.grammar_list, app.show_grammar) {
                            (Some(list), true) if !list.issues.is_empty() => {
                                crate::i18n::trf("Grammar · {count}", &[("count", list.issues.len().to_string())])
                            }
                            _ => tr("Grammar").to_string(),
                        };
                        let color = if app.show_grammar { ACCENT() } else { MUTED() };
                        let galley = ui.fonts_mut(|fonts| fonts.layout_no_wrap(label, ui_body(), color));
                        let size = Vec2::new(galley.size().x + 20.0, TOOLBAR_ROW_H);
                        let (rect, response) = ui.allocate_exact_size(size, Sense::click());
                        let fill = if app.show_grammar { ACCENT_SOFT() } else { RAISED() };
                        ui.painter().rect_filled(rect, CornerRadius::same(5), fill);
                        ui.painter().rect_stroke(
                            rect,
                            CornerRadius::same(5),
                            Stroke::new(1.0, BORDER()),
                            egui::StrokeKind::Inside,
                        );
                        ui.painter().galley(
                            egui::pos2(rect.center().x - galley.size().x * 0.5, rect.center().y - galley.size().y * 0.5),
                            galley,
                            color,
                        );
                        if response.on_hover_text(tr("Review grammar and apply suggestions")).clicked() {
                            app.show_grammar = !app.show_grammar;
                        }
                    }

                    // Continuous vs Paged. Paged is a read-only print preview.
                    if app.write_mode == WriteMode::Paged {
                        if let Some((first, count, total)) = paging {
                            // The numbers printed on the pages, not counted
                            // from this document: page 12 here is page 12 in
                            // the exported PDF.
                            let current = first - 1 + app.paged_page.clamp(1, count.max(1));
                            pill(ui, &crate::i18n::trf("Page {current} of {total}", &[("current", current.to_string()), ("total", total.to_string())]), MUTED(), RAISED());
                        }
                    }
                    Frame::new()
                        .fill(RAISED())
                        .corner_radius(CornerRadius::same(5))
                        .inner_margin(Margin::symmetric(2, 2))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 1.0;
                                ui.spacing_mut().button_padding = Vec2::new(4.0, 2.0);
                                for mode in [WriteMode::Continuous, WriteMode::Paged] {
                                    let active = new_mode == mode;
                                    let btn = egui::Button::new(
                                        RichText::new(mode.label())
                                            .font(ui_small())
                                            .color(if active { ACCENT() } else { MUTED() }),
                                    )
                                    .fill(if active { ACCENT_SOFT() } else { RAISED() })
                                    .corner_radius(CornerRadius::same(4))
                                    .min_size(Vec2::new(0.0, TOOLBAR_GROUP_H));
                                    if ui
                                        .add(btn)
                                        .on_hover_text(match mode {
                                            WriteMode::Continuous => tr("Edit the single paper page"),
                                            WriteMode::Paged => tr("Read-only page preview"),
                                        })
                                        .clicked()
                                    {
                                        new_mode = mode;
                                    }
                                }
                            });
                        });

                    let focus = egui::Button::new(
                        RichText::new(if app.focus_mode { tr("Exit focus") } else { tr("Focus") })
                            .font(ui_body())
                            .color(if app.focus_mode { ACCENT() } else { MUTED() }),
                    )
                    .fill(RAISED())
                    .corner_radius(CornerRadius::same(5))
                    .min_size(Vec2::new(0.0, TOOLBAR_CONTROL_H));
                    if ui
                        .add(focus)
                        .on_hover_text(tr("Hide the binder and inspector (F11)"))
                        .clicked()
                    {
                        app.focus_mode = !app.focus_mode;
                    }

                    editor_zoom_control(app, ui);

                });
                }
                if new_mode != app.write_mode {
                    if new_mode == WriteMode::Paged {
                        app.paged_page = 1;
                    }
                    app.write_mode = new_mode;
                }
                },
            );
        });
}

/// Paragraph-style dropdown for the writing surface, prose and script alike. It
/// shows the style of the paragraph that holds the caret and sets the style of
/// every paragraph the selection touches (the caret's paragraph when nothing is
/// selected), then returns focus to the writing surface.
fn paragraph_style_dropdown(app: &mut PortmanteauApp, ui: &mut egui::Ui, doc_id: &str) {
    let Some(doc) = app.ws.project.document(doc_id) else {
        return;
    };
    let is_script = doc.medium.is_script();
    let body_id = if is_script {
        pane_id(("script_flow", doc_id))
    } else {
        pane_id(("prose_body", doc_id))
    };
    let sheet = app.ws.project.style_sheet_for(doc);
    // The caret and the selection, as paragraph numbers.
    let range = egui::text_edit::TextEditState::load(ui.ctx(), body_id).and_then(|state| state.cursor.char_range());
    let (first, last, selected) = match range {
        Some(range) => {
            let a = doc.content.position_at(range.primary.index.0).paragraph;
            let b = doc.content.position_at(range.secondary.index.0).paragraph;
            (a.min(b), a.max(b), a)
        }
        None if is_script => (app.selected_block, app.selected_block, app.selected_block),
        None => (0, 0, 0),
    };
    let current = doc
        .content
        .paragraphs
        .get(selected)
        .map(|paragraph| paragraph.style_id.clone())
        .unwrap_or_else(|| sheet.default_style.clone());
    let current_name = sheet
        .style(&current)
        .map(|style| style.name.clone())
        .unwrap_or_else(|| tr("Style").to_owned());
    let mut chosen: Option<String> = None;
    ComboBox::from_id_salt("paragraph_style")
        .selected_text(RichText::new(current_name).font(ui_body()).color(TEXT()))
        .width(150.0)
        .show_ui(ui, |ui| {
            for style in &sheet.styles {
                if ui
                    .selectable_label(
                        style.id == current,
                        RichText::new(&style.name).font(ui_body()),
                    )
                    .clicked()
                {
                    chosen = Some(style.id.clone());
                }
            }
        });
    // Dual dialogue: a speaker's cue can be made to speak at the same time as
    // the speaker above (a Character cue only).
    let mut only_cues = false;
    let on_cue = is_script && matches!(current.as_str(), "character" | portmanteau_core::rich_text::DUAL_CHARACTER_STYLE);
    if on_cue {
        let dual = current == portmanteau_core::rich_text::DUAL_CHARACTER_STYLE;
        if ui
            .selectable_label(dual, RichText::new(tr("Dual")).font(ui_body()))
            .on_hover_text(tr("Dual dialogue: this speaker talks at the same time as the one above, side by side on the page"))
            .clicked()
        {
            chosen = Some(if dual { "character" } else { portmanteau_core::rich_text::DUAL_CHARACTER_STYLE }.to_string());
            only_cues = true;
        }
    }
    if let Some(style_id) = chosen {
        if let Some(doc) = app.ws.project.document_mut(doc_id) {
            let mut changed = false;
            for paragraph in doc.content.paragraphs.iter_mut().skip(first).take(last + 1 - first) {
                if only_cues && !matches!(paragraph.style_id.as_str(), "character" | portmanteau_core::rich_text::DUAL_CHARACTER_STYLE) {
                    continue;
                }
                paragraph.style_id = style_id.clone();
                changed = true;
            }
            if changed {
                doc.touch();
                app.ws.dirty = true;
                if is_script {
                    app.block_focus = Some(selected);
                } else {
                    ui.memory_mut(|memory| memory.request_focus(body_id));
                }
            }
        }
    }
}

/// Compact `−` / percentage / `+` control for the writing surface. It changes
/// only view state; the project is untouched and nothing is saved.
fn editor_zoom_control(app: &mut PortmanteauApp, ui: &mut egui::Ui) {
    let zoom = app.editor_zoom.clamp(0.7, 1.6);
    let mut next = zoom;
    // A fixed-width allocation keeps the group compact inside the
    // right-aligned toolbar row instead of stretching across it.
    ui.allocate_ui_with_layout(
        Vec2::new(96.0, TOOLBAR_CONTROL_H),
        Layout::left_to_right(Align::Center),
        |ui| {
            Frame::new()
                .fill(RAISED())
                .corner_radius(CornerRadius::same(5))
                .inner_margin(Margin::symmetric(2, 2))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.x = 1.0;
                    ui.spacing_mut().button_padding = Vec2::new(4.0, 2.0);
                    if zoom_button(ui, "−").on_hover_text(tr("Zoom out")).clicked() {
                        next = step_zoom(zoom, -1);
                    }
                    ui.add_sized(
                        Vec2::new(44.0, TOOLBAR_GROUP_H),
                        egui::Label::new(
                            RichText::new(format!("{}%", (zoom * 100.0).round() as i32))
                                .font(ui_small())
                                .color(MUTED()),
                        )
                        .selectable(false),
                    )
                    .on_hover_text(tr("Editor zoom"));
                    if zoom_button(ui, "+").on_hover_text(tr("Zoom in")).clicked() {
                        next = step_zoom(zoom, 1);
                    }
                });
        },
    );
    app.editor_zoom = next;
}

fn zoom_button(ui: &mut egui::Ui, glyph: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(glyph).font(ui_body()).color(MUTED()))
            .fill(RAISED())
            .stroke(Stroke::new(1.0, BORDER()))
            .corner_radius(CornerRadius::same(4))
            .min_size(Vec2::new(22.0, TOOLBAR_GROUP_H)),
    )
}

fn step_zoom(zoom: f32, direction: i32) -> f32 {
    let stepped = ((zoom * 10.0).round() + direction as f32) / 10.0;
    stepped.clamp(0.7, 1.6)
}

fn paper_header(
    ui: &mut egui::Ui,
    project_title: &str,
    medium: Medium,
    status: &str,
    words: u32,
    pages: &str,
) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(project_title.to_uppercase())
                .font(ui_small())
                .color(MUTED())
                .extra_letter_spacing(1.4),
        );
        ui.label(RichText::new("·").font(ui_small()).color(MUTED()));
        ui.label(
            RichText::new(crate::i18n::tr_dyn(medium.label()).to_uppercase())
                .font(ui_small())
                .color(MUTED())
                .extra_letter_spacing(1.0),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(
                RichText::new(crate::i18n::trf("{status} · {words} words · {pages} pp", &[("status", crate::i18n::tr_dyn(status)), ("words", words.to_string()), ("pages", pages.to_string())]))
                    .font(ui_small())
                    .color(MUTED()),
            );
        });
    });
}

fn paper_rule(ui: &mut egui::Ui) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 1.0), Sense::hover());
    ui.painter().line_segment(
        [rect.left_center(), rect.right_center()],
        Stroke::new(1.0, BORDER()),
    );
}

fn empty_state(app: &mut PortmanteauApp, ui: &mut egui::Ui) {
    ui.vertical_centered(|ui| {
        ui.add_space(120.0);
        ui.label(RichText::new(tr("Nothing open")).font(serif(30.0)).color(MUTED()));
        ui.add_space(8.0);
        ui.label(
            RichText::new(tr("Choose a document in the binder, or start a new chapter."))
                .font(ui_body())
                .color(MUTED()),
        );
        ui.add_space(16.0);
        let btn = egui::Button::new(
            RichText::new(tr("New chapter")).font(ui_body()).color(ON_ACCENT()),
        )
        .fill(ACCENT())
        .corner_radius(CornerRadius::same(6))
        .min_size(Vec2::new(120.0, 32.0));
        if ui.add(btn).clicked() {
            app.new_chapter();
        }
    });
}
