//! The binder: a live tree of the project with word counts and quick actions.

use eframe::egui::{
    self, Align, CornerRadius, Frame, Layout, Margin, RichText, ScrollArea, Sense, Stroke, Vec2,
};
use portmanteau_core::{DocKind, Medium};

use crate::app::{PortmanteauApp, View};
use crate::theme::*;
use crate::i18n::{tr, trf};

struct Row {
    id: String,
    title: String,
    kind: DocKind,
    medium: Medium,
    depth: usize,
    words: u32,
    has_children: bool,
    include: bool,
    special: bool,
}

/// Where a dragged row lands, relative to the row it is dropped on.
#[derive(Clone, Debug, PartialEq)]
enum Place {
    /// Just above this row, in its folder.
    Before(String),
    /// Just below this row, in its folder.
    After(String),
    /// Inside this folder: at its start (`true`) or its end (`false`).
    Into(String, bool),
}

/// Which part of a row the pointer is over: the top and bottom quarters (half
/// for a plain document, which cannot hold others) mean "between rows", the
/// middle of a folder means "inside it". An open folder that has children has
/// no "after" of its own: below it is the first child, so that edge means
/// "inside, at the start".
fn place_for(row: &Row, open: bool, fraction: f32) -> Place {
    let folder = row.kind.is_folder();
    let (top, bottom) = if folder { (0.25, 0.75) } else { (0.5, 0.5) };
    if fraction < top {
        Place::Before(row.id.clone())
    } else if fraction >= bottom {
        if folder && row.has_children && open {
            Place::Into(row.id.clone(), true)
        } else {
            Place::After(row.id.clone())
        }
    } else {
        Place::Into(row.id.clone(), false)
    }
}

/// Turn a drop place into the folder and index `document.move` needs. `None`
/// when the drop is not allowed (onto itself or into its own subtree, or the
/// target is gone).
fn drop_position(
    project: &portmanteau_core::Project,
    dragged: &str,
    place: &Place,
) -> Option<(Option<String>, usize)> {
    let barred = |target: &str| {
        target == dragged || project.descendant_ids(dragged).iter().any(|d| d == target)
    };
    match place {
        Place::Into(folder, first) => {
            if barred(folder) {
                return None;
            }
            let index = if *first { 0 } else { usize::MAX };
            Some((Some(folder.clone()), index))
        }
        Place::Before(anchor) | Place::After(anchor) => {
            // Nothing sits beside the four fixed folders at the top level.
            if barred(anchor) || project.is_special_folder(anchor) {
                return None;
            }
            let parent = project.document(anchor)?.parent.clone();
            let pos = project
                .children(parent.as_deref())
                .iter()
                .filter(|d| d.id != dragged)
                .position(|d| &d.id == anchor)?;
            let index = if matches!(place, Place::After(_)) { pos + 1 } else { pos };
            Some((parent, index))
        }
    }
}

enum Action {
    Select(String),
    Toggle(String),
    NewUnder(Option<String>),
    NewFolder(Option<String>),
    Snapshot(String),
    ToggleInclude(String),
    Move(String, i32),
    /// A dragged row was dropped.
    Drop(String, Place),
    /// A dragged row waited over a closed folder: open it.
    Expand(String),
    /// Ask before deleting (the context menu closes on a click, so the question is a dialog).
    AskDelete(String),
    View(View),
    HideBinder,
}

fn collect_rows(
    app: &PortmanteauApp,
    parent: Option<&str>,
    depth: usize,
    out: &mut Vec<Row>,
) {
    for doc in app.ws.project.children(parent) {
        // Research lives on its own page (the Research notes entry under
        // Collections), so its folder is not listed in the binder.
        if parent.is_none() && doc.kind.is_folder() && doc.title == "Research" {
            continue;
        }
        let children = !app.ws.project.children(Some(&doc.id)).is_empty();
        out.push(Row {
            id: doc.id.clone(),
            title: crate::ui::display_title(doc),
            kind: doc.kind,
            medium: doc.medium,
            depth,
            words: doc.words(),
            has_children: children,
            include: doc.include_in_export,
            special: doc.is_special_folder(),
        });
        if children && !app.collapsed.contains(&doc.id) {
            collect_rows(app, Some(&doc.id), depth + 1, out);
        }
    }
}

pub fn show(app: &mut PortmanteauApp, ui: &mut egui::Ui) {
    let mut action: Option<Action> = None;

    ui.horizontal(|ui| {
        section_label(ui, tr("Binder"));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let hide = egui::Button::new(
                RichText::new("‹").font(ui_strong()).color(MUTED()),
            )
            .frame(false);
            if ui
                .add(hide)
                .on_hover_text(tr("Hide the binder"))
                .clicked()
            {
                action = Some(Action::HideBinder);
            }
            ui.add_space(2.0);
            let add = egui::Button::new(RichText::new("+").font(ui_strong()).color(TEXT()))
                .fill(RAISED())
                .corner_radius(CornerRadius::same(5))
                .min_size(Vec2::new(24.0, 22.0));
            let add = ui.add(add).on_hover_text(tr("Add to the binder"));
            egui::Popup::menu(&add).show(|ui| {
                if ui.button(tr("New chapter or scene")).clicked() {
                    action = Some(Action::NewUnder(None));
                    ui.close();
                }
                if ui.button(tr("New folder")).clicked() {
                    action = Some(Action::NewFolder(None));
                    ui.close();
                }
                ui.separator();
                let has_selection = app.selected.is_some();
                let up = ui.add_enabled(has_selection, egui::Button::new(tr("Move selected up")));
                if up.clicked() {
                    if let Some(id) = app.selected.clone() {
                        action = Some(Action::Move(id, -1));
                    }
                    ui.close();
                }
                let down = ui.add_enabled(has_selection, egui::Button::new(tr("Move selected down")));
                if down.clicked() {
                    if let Some(id) = app.selected.clone() {
                        action = Some(Action::Move(id, 1));
                    }
                    ui.close();
                }
            });
        });
    });
    ui.add_space(4.0);

    Frame::new()
        .fill(RAISED())
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let (cover, _) = ui.allocate_exact_size(Vec2::new(30.0, 38.0), Sense::hover());
                ui.painter().rect_filled(cover, CornerRadius::same(3), BORDER());
                ui.painter().rect_filled(
                    egui::Rect::from_min_size(cover.min + Vec2::new(4.0, 4.0), Vec2::new(3.0, 30.0)),
                    CornerRadius::same(1),
                    ACCENT().gamma_multiply(0.6),
                );
                match project_cover_texture(app, ui.ctx()) {
                    Some(texture) => {
                        // The real cover, fitted inside the little book icon.
                        let size = texture.size_vec2();
                        let scale = (cover.width() / size.x).min(cover.height() / size.y);
                        let shown = egui::Rect::from_center_size(cover.center(), size * scale);
                        ui.painter().image(
                            texture.id(),
                            shown,
                            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                            egui::Color32::WHITE,
                        );
                    }
                    None => {
                        // No cover picture: the first letter of the title.
                        let initial = app
                            .ws
                            .project
                            .title
                            .trim()
                            .chars()
                            .next()
                            .map(|c| c.to_uppercase().to_string())
                            .unwrap_or_else(|| "P".to_string());
                        ui.painter().text(
                            cover.center() + Vec2::new(5.0, 0.0),
                            egui::Align2::CENTER_CENTER,
                            initial,
                            serif(13.0),
                            ACCENT(),
                        );
                    }
                }
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(&app.ws.project.title)
                            .font(serif(15.0))
                            .color(TEXT()),
                    );
                    ui.label(
                        RichText::new(crate::i18n::trf(
                            "{kind} · {count} words",
                            &[
                                (
                                    "kind",
                                    match app.ws.project.kind {
                                        portmanteau_core::ProjectKind::Novel => tr("Novel"),
                                        portmanteau_core::ProjectKind::Film => tr("Film"),
                                        portmanteau_core::ProjectKind::Television => tr("Television"),
                                        portmanteau_core::ProjectKind::Theatre => tr("Theatre"),
                                        portmanteau_core::ProjectKind::Mixed => tr("Mixed media"),
                                    }
                                    .to_string(),
                                ),
                                ("count", app.ws.project.words().to_string()),
                            ],
                        ))
                        .font(ui_small())
                        .color(MUTED()),
                    );
                });
            });
        });
    ui.add_space(10.0);

    let target_h = 138.0;
    let scroll_h = (ui.available_height() - target_h).max(100.0);
    ScrollArea::vertical()
        .id_salt("binder_scroll")
        .auto_shrink([false, false])
        .max_height(scroll_h)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let mut rows = Vec::new();
            collect_rows(app, None, 0, &mut rows);
            // The row being dragged (if any) and where it would land now.
            let dragging = egui::DragAndDrop::payload::<String>(ui.ctx()).map(|p| p.as_str().to_string());
            for row in rows {
                let selected = app.selected.as_deref() == Some(row.id.as_str());
                let indent = 4.0 + row.depth as f32 * 13.0;
                let (rect, resp) = ui.allocate_exact_size(
                    Vec2::new(ui.available_width(), 25.0),
                    Sense::click_and_drag(),
                );
                // The four fixed folders stay where they are.
                if !row.special {
                    resp.dnd_set_drag_payload(row.id.clone());
                }
                #[cfg(test)]
                ui.data_mut(|d| d.insert_temp(egui::Id::unique(("binder_row_rect", &row.id)), rect));
                let is_dragged = dragging.as_deref() == Some(row.id.as_str());
                if dragging.is_some() && resp.contains_pointer() {
                    let open = !app.collapsed.contains(&row.id);
                    let fraction = ui
                        .input(|i| i.pointer.interact_pos())
                        .map_or(0.5, |p| ((p.y - rect.top()) / rect.height()).clamp(0.0, 1.0));
                    let place = place_for(&row, open, fraction);
                    let allowed = dragging
                        .as_deref()
                        .is_some_and(|d| drop_position(&app.ws.project, d, &place).is_some());
                    if allowed {
                        paint_drop_cue(ui, rect, &row, open, &place);
                        // Wait ~0.6 s over a closed folder and it opens.
                        let wait_id = egui::Id::unique("binder_expand_wait");
                        if matches!(place, Place::Into(..)) && row.has_children && !open {
                            let now = ui.input(|i| i.time);
                            let (who, since) = ui
                                .data(|d| d.get_temp::<(String, f64)>(wait_id))
                                .unwrap_or((String::new(), now));
                            if who != row.id {
                                ui.data_mut(|d| d.insert_temp(wait_id, (row.id.clone(), now)));
                            } else if now - since > 0.6 {
                                action = Some(Action::Expand(row.id.clone()));
                            }
                            ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
                        } else {
                            ui.data_mut(|d| d.remove::<(String, f64)>(wait_id));
                        }
                        if resp.dnd_release_payload::<String>().is_some() {
                            if let Some(d) = dragging.clone() {
                                action = Some(Action::Drop(d, place));
                            }
                        }
                    }
                }
                if is_dragged {
                    ui.painter().rect_filled(rect, CornerRadius::same(5), RAISED().gamma_multiply(0.6));
                } else if selected {
                    ui.painter().rect_filled(rect, CornerRadius::same(5), ACCENT_SOFT());
                    let bar = egui::Rect::from_min_size(
                        egui::pos2(rect.left(), rect.top() + 4.0),
                        Vec2::new(2.0, 17.0),
                    );
                    ui.painter().rect_filled(bar, CornerRadius::same(1), ACCENT());
                } else if resp.hovered() && dragging.is_none() {
                    ui.painter().rect_filled(rect, CornerRadius::same(5), RAISED());
                }

                let chevron = row.has_children;
                let mut x = rect.left() + indent;
                if chevron {
                    let open = !app.collapsed.contains(&row.id);
                    let c = egui::pos2(x + 5.0, rect.center().y);
                    let pts = if open {
                        vec![
                            egui::pos2(c.x - 4.0, c.y - 2.0),
                            egui::pos2(c.x + 4.0, c.y - 2.0),
                            egui::pos2(c.x, c.y + 3.0),
                        ]
                    } else {
                        vec![
                            egui::pos2(c.x - 2.0, c.y - 4.0),
                            egui::pos2(c.x + 3.0, c.y),
                            egui::pos2(c.x - 2.0, c.y + 4.0),
                        ]
                    };
                    let chev_rect = egui::Rect::from_center_size(c, Vec2::splat(14.0));
                    let chev_resp = ui.interact(chev_rect, egui::Id::unique(("chev", &row.id)), Sense::click());
                    let color = if chev_resp.hovered() { TEXT() } else { MUTED() };
                    ui.painter().add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
                    if chev_resp.clicked() {
                        action = Some(Action::Toggle(row.id.clone()));
                    }
                    x += 15.0;
                } else {
                    x += 15.0;
                }

                paint_doc_icon(
                    ui.painter(),
                    egui::pos2(x + 6.0, rect.center().y),
                    row.kind,
                    row.medium.is_script(),
                );
                x += 17.0;

                let right_space = 54.0;
                let title_rect = egui::Rect::from_min_max(
                    egui::pos2(x, rect.top()),
                    egui::pos2(rect.right() - right_space, rect.bottom()),
                );
                let painter = ui.painter().with_clip_rect(title_rect);
                let title_color = if row.include { TEXT() } else { MUTED() };
                let mut title = if row.kind.is_folder() { crate::i18n::folder_name(&row.title) } else { row.title.clone() };
                if !row.include {
                    title.push_str(tr("  (excluded)"));
                }
                // The painter clips without an ellipsis, which hid the end of a
                // long chapter name. Truncate to the available width so a writer
                // can see that the row continues.
                let max_chars = ((title_rect.width() / 5.9).floor() as usize).max(4);
                if title.chars().count() > max_chars {
                    let mut cut: String = title.chars().take(max_chars.saturating_sub(1)).collect();
                    cut.push('…');
                    title = cut;
                }
                painter.text(
                    title_rect.left_center(),
                    egui::Align2::LEFT_CENTER,
                    title,
                    ui_body(),
                    title_color,
                );

                if row.words > 0 && !row.kind.is_folder() {
                    ui.painter().text(
                        egui::pos2(rect.right() - 6.0, rect.center().y),
                        egui::Align2::RIGHT_CENTER,
                        row.words.to_string(),
                        ui_small(),
                        MUTED(),
                    );
                }

                if resp.clicked() {
                    action = Some(Action::Select(row.id.clone()));
                }
                resp.context_menu(|ui| {
                    if ui.button(tr("Open")).clicked() {
                        action = Some(Action::Select(row.id.clone()));
                        ui.close();
                    }
                    if ui.button(tr("New document")).clicked() {
                        action = Some(Action::NewUnder(Some(row.id.clone())));
                        ui.close();
                    }
                    if ui.button(tr("New folder")).clicked() {
                        action = Some(Action::NewFolder(Some(row.id.clone())));
                        ui.close();
                    }
                    if !row.special && ui.button(tr("Move up")).clicked() {
                        action = Some(Action::Move(row.id.clone(), -1));
                        ui.close();
                    }
                    if !row.special && ui.button(tr("Move down")).clicked() {
                        action = Some(Action::Move(row.id.clone(), 1));
                        ui.close();
                    }
                    if !row.kind.is_folder() && ui.button(tr("Take snapshot")).clicked() {
                        action = Some(Action::Snapshot(row.id.clone()));
                        ui.close();
                    }
                    if ui
                        .button(if row.include {
                            tr("Exclude from compile")
                        } else {
                            tr("Include in compile")
                        })
                        .clicked()
                    {
                        action = Some(Action::ToggleInclude(row.id.clone()));
                        ui.close();
                    }
                    ui.separator();
                    // Deleting asks first (a small dialog after the menu closes).
                    if !row.special && ui.button(tr("Delete")).clicked() {
                        action = Some(Action::AskDelete(row.id.clone()));
                        ui.close();
                    }
                });
            }

            if let Some(id) = &dragging {
                paint_drag_label(ui, app, id);
            }

            confirm_delete_dialog(app, ui.ctx());

            // A project with nothing written yet: say what to do, kindly.
            if app.ws.project.documents.iter().all(|d| d.kind.is_folder()) {
                ui.add_space(14.0);
                ui.label(
                    RichText::new(tr("Nothing here yet."))
                        .font(serif(15.0))
                        .color(MUTED()),
                );
                ui.label(
                    RichText::new(tr("A chapter or scene is a page in your book. Start with one; you can rearrange them later."))
                        .font(ui_small())
                        .color(MUTED()),
                );
                ui.add_space(8.0);
                if crate::ui::views::primary_button(ui, tr("Create the first chapter")).clicked() {
                    action = Some(Action::NewUnder(None));
                }
            }

            ui.add_space(10.0);
            section_label(ui, tr("Collections"));
            ui.add_space(3.0);
            let scenes = app
                .ws
                .project
                .documents
                .iter()
                .filter(|d| d.kind == DocKind::Scene)
                .count();
            let research = app.ws.project.research_docs().len();
            for (label, count, target_view) in [
                (tr("Corkboard"), scenes, View::Corkboard),
                (tr("Research notes"), research, View::Research),
            ] {
                let (rect, resp) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 24.0), Sense::click());
                if resp.hovered() {
                    ui.painter().rect_filled(rect, CornerRadius::same(5), RAISED());
                }
                ui.painter().text(
                    rect.left_center() + Vec2::new(2.0, 0.0),
                    egui::Align2::LEFT_CENTER,
                    label,
                    ui_body(),
                    MUTED(),
                );
                ui.painter().text(
                    rect.right_center() - Vec2::new(4.0, 0.0),
                    egui::Align2::RIGHT_CENTER,
                    count.to_string(),
                    ui_small(),
                    MUTED(),
                );
                if resp.clicked() {
                    action = Some(Action::View(target_view));
                }
            }
        });

    ui.add_space(6.0);

    if let Some(action) = action {
        match action {
            Action::Select(id) => app.select_doc(Some(id)),
            Action::Toggle(id) => {
                if !app.collapsed.remove(&id) {
                    app.collapsed.insert(id);
                }
            }
            Action::NewUnder(parent) => app.new_document(parent),
            Action::NewFolder(parent) => {
                let parent = parent.or_else(|| app.ws.project.new_document_home(app.selected.as_deref()));
                let id = app
                    .ws
                    .project
                    .add_document(parent, tr("New folder"), DocKind::Folder, Medium::Prose);
                app.ws.dirty = true;
                app.select_doc(Some(id));
            }
            Action::Snapshot(id) => {
                let is_folder = app
                    .ws
                    .project
                    .document(&id)
                    .map(|d| d.kind.is_folder())
                    .unwrap_or(false);
                if is_folder {
                    return;
                }
                let label = crate::i18n::trf("Snapshot · {date}", &[("date", chrono::Local::now().format("%d %b %H:%M").to_string())]);
                let payload = serde_json::json!({"id": id, "name": label, "note": "Snapshot from the binder"});
                if app.ws.execute("document.snapshot", payload).ok {
                    app.toast(tr("Version saved"), label, crate::app::ToastKind::Ok);
                }
            }
            Action::ToggleInclude(id) => {
                if let Some(doc) = app.ws.project.document_mut(&id) {
                    doc.include_in_export = !doc.include_in_export;
                    app.ws.dirty = true;
                }
            }
            Action::Move(id, direction) => {
                if app.ws.project.move_document(&id, direction) {
                    app.ws.dirty = true;
                }
            }
            Action::Drop(id, place) => {
                if let Some((parent, index)) = drop_position(&app.ws.project, &id, &place) {
                    let payload = serde_json::json!({
                        "id": id,
                        "parent": parent,
                        "index": index.min(u32::MAX as usize),
                    });
                    app.ws.execute("document.move", payload);
                    // Show where it went: open the folder it was dropped into.
                    if let Place::Into(folder, _) = &place {
                        app.collapsed.remove(folder);
                    }
                }
            }
            Action::Expand(id) => {
                app.collapsed.remove(&id);
            }
            Action::AskDelete(id) => app.pending_delete = Some(id),
            Action::View(v) => app.view = v,
            Action::HideBinder => app.set_binder_visible(false),
        }
    }
}

/// The cue while dragging: a line between rows (indented to the level the row
/// would have), or a highlighted outline around the folder it would go into.
fn paint_drop_cue(ui: &egui::Ui, rect: egui::Rect, row: &Row, open: bool, place: &Place) {
    let painter = ui.painter();
    match place {
        Place::Into(_, true) if open && row.has_children => {
            // Below an open folder: a line at the child level.
            let x = rect.left() + 4.0 + (row.depth + 1) as f32 * 13.0;
            let y = rect.bottom();
            painter.line_segment([egui::pos2(x, y), egui::pos2(rect.right() - 4.0, y)], Stroke::new(2.0, ACCENT()));
            painter.circle_filled(egui::pos2(x, y), 3.0, ACCENT());
        }
        Place::Into(..) => {
            painter.rect_filled(rect, CornerRadius::same(5), ACCENT_SOFT());
            painter.rect_stroke(rect, CornerRadius::same(5), Stroke::new(1.5, ACCENT()), egui::StrokeKind::Inside);
        }
        Place::Before(_) | Place::After(_) => {
            let x = rect.left() + 4.0 + row.depth as f32 * 13.0;
            let y = if matches!(place, Place::Before(_)) { rect.top() } else { rect.bottom() };
            painter.line_segment([egui::pos2(x, y), egui::pos2(rect.right() - 4.0, y)], Stroke::new(2.0, ACCENT()));
            painter.circle_filled(egui::pos2(x, y), 3.0, ACCENT());
        }
    }
}

/// A small label that follows the pointer while a row is dragged.
fn paint_drag_label(ui: &egui::Ui, app: &PortmanteauApp, id: &str) {
    let (Some(pos), Some(doc)) = (ui.input(|i| i.pointer.interact_pos()), app.ws.project.document(id)) else {
        return;
    };
    let title = crate::ui::display_title(doc);
    let painter = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("binder_drag_label")));
    let galley = painter.layout_no_wrap(title, ui_body(), TEXT());
    let rect = egui::Rect::from_min_size(pos + Vec2::new(12.0, 6.0), galley.size() + Vec2::new(14.0, 8.0));
    painter.rect_filled(rect, CornerRadius::same(5), RAISED());
    painter.rect_stroke(rect, CornerRadius::same(5), Stroke::new(1.0, ACCENT()), egui::StrokeKind::Inside);
    painter.galley(rect.min + Vec2::new(7.0, 4.0), galley, TEXT());
}

/// Delete a document and everything under it, through the `document.delete`
/// command. When the open document was in the deleted subtree, another one is
/// opened instead.
/// The "Delete this document?" question. Nothing is removed until the writer
/// confirms; Escape or Cancel leaves everything as it was.
fn confirm_delete_dialog(app: &mut PortmanteauApp, ctx: &egui::Context) {
    let Some(id) = app.pending_delete.clone() else {
        return;
    };
    let Some(title) = app.ws.project.document(&id).map(crate::ui::display_title) else {
        app.pending_delete = None;
        return;
    };
    let mut choice: Option<bool> = None;
    egui::Window::new(tr("Delete document"))
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .show(ctx, |ui| {
            ui.set_max_width(340.0);
            ui.label(RichText::new(trf("Delete “{title}”?", &[("title", title)])).font(serif(16.0)));
            ui.add_space(4.0);
            ui.label(
                RichText::new(tr("It and everything inside it will be removed from the project. Edit > Undo brings it back."))
                    .font(ui_small())
                    .color(MUTED()),
            );
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let delete = egui::Button::new(RichText::new(tr("Delete")).color(ON_ACCENT())).fill(DANGER());
                if ui.add(delete).clicked() {
                    choice = Some(true);
                }
                if ui.button(tr("Cancel")).clicked() {
                    choice = Some(false);
                }
            });
        });
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        choice = Some(false);
    }
    match choice {
        Some(true) => {
            app.pending_delete = None;
            delete_document(app, &id);
        }
        Some(false) => app.pending_delete = None,
        None => {}
    }
}

#[cfg(test)]
pub(crate) fn delete_document_for_test(app: &mut PortmanteauApp, id: &str) {
    delete_document(app, id);
}

fn delete_document(app: &mut PortmanteauApp, id: &str) {
    let title = app.ws.project.document(id).map(crate::ui::display_title).unwrap_or_default();
    let response = app.ws.execute("document.delete", serde_json::json!({"id": id}));
    if !response.ok {
        return;
    }
    if let Some(removed) = response.data.get("removed").cloned() {
        app.deleted_docs.push(crate::app::DeletedDocs { title: title.clone(), documents: removed });
        let excess = app.deleted_docs.len().saturating_sub(10);
        app.deleted_docs.drain(..excess);
        app.toast(trf("Deleted “{title}”", &[("title", title)]), tr("Edit > Undo, or Ctrl+Z, brings it back."), crate::app::ToastKind::Info);
    }
    let still_there = app.selected.as_deref().is_some_and(|s| app.ws.project.document(s).is_some());
    if !still_there {
        let next = app
            .ws
            .project
            .documents
            .iter()
            .find(|d| d.kind == DocKind::Chapter)
            .or_else(|| app.ws.project.documents.iter().find(|d| !d.kind.is_folder()))
            .map(|d| d.id.clone());
        app.select_doc(next);
    }
}

/// Binder icons: a folder for containers and a small page for everything
/// else. Pages differ in tint and in the marks on them, so chapters, scripts,
/// research and matter pages read as different kinds at a glance.
fn paint_doc_icon(painter: &egui::Painter, center: egui::Pos2, kind: DocKind, script: bool) {
    use egui::{pos2, Rect, Shape};
    if kind == DocKind::Folder {
        let color = FOLDER();
        let body = Rect::from_center_size(center + Vec2::new(0.0, 1.0), Vec2::new(14.0, 10.0));
        let tab = Rect::from_min_size(
            pos2(body.left(), body.top() - 2.5),
            Vec2::new(6.0, 3.5),
        );
        painter.rect_filled(tab, CornerRadius::same(1), color);
        painter.rect_filled(body, CornerRadius::same(2), color);
        painter.rect_filled(
            Rect::from_min_max(
                pos2(body.left(), body.top() + 2.0),
                pos2(body.right(), body.bottom()),
            ),
            CornerRadius::same(2),
            FOLDER().lerp_to_gamma(PANEL(), 0.3),
        );
        return;
    }
    let tint = match kind {
        DocKind::Chapter => ACCENT(),
        DocKind::Scene if script => SPECIAL(),
        DocKind::Scene => SUCCESS(),
        DocKind::Research => INFO(),
        DocKind::Character => SPECIAL(),
        DocKind::FrontMatter | DocKind::BackMatter => MUTED(),
        _ => MUTED(),
    };
    let page = Rect::from_center_size(center, Vec2::new(11.0, 14.0));
    let fold = 3.5;
    let outline = Stroke::new(1.2, tint);
    let points = vec![
        page.left_top(),
        pos2(page.right() - fold, page.top()),
        pos2(page.right(), page.top() + fold),
        page.right_bottom(),
        page.left_bottom(),
    ];
    painter.add(Shape::convex_polygon(
        points,
        tint.gamma_multiply(0.14),
        outline,
    ));
    painter.line_segment(
        [pos2(page.right() - fold, page.top()), pos2(page.right() - fold, page.top() + fold)],
        Stroke::new(1.0, tint),
    );
    painter.line_segment(
        [pos2(page.right() - fold, page.top() + fold), pos2(page.right(), page.top() + fold)],
        Stroke::new(1.0, tint),
    );
    let line = Stroke::new(1.0, tint);
    let l = page.left() + 2.5;
    let r = page.right() - 2.5;
    match (kind, script) {
        (DocKind::Scene, true) => {
            // Script: short centred cue line above a longer line.
            painter.line_segment([pos2(center.x - 1.5, page.top() + 6.0), pos2(center.x + 1.5, page.top() + 6.0)], line);
            painter.line_segment([pos2(l, page.top() + 9.0), pos2(r, page.top() + 9.0)], line);
        }
        (DocKind::Research, _) => {
            painter.circle_filled(pos2(l + 0.8, page.top() + 7.0), 1.0, tint);
            painter.line_segment([pos2(l + 3.0, page.top() + 7.0), pos2(r, page.top() + 7.0)], line);
            painter.line_segment([pos2(l, page.top() + 10.0), pos2(r, page.top() + 10.0)], line);
        }
        (DocKind::Character, _) => {
            painter.circle_stroke(pos2(center.x, page.top() + 6.5), 1.7, line);
            painter.line_segment([pos2(l + 1.0, page.bottom() - 2.5), pos2(r - 1.0, page.bottom() - 2.5)], line);
        }
        _ => {
            painter.line_segment([pos2(l, page.top() + 7.0), pos2(r, page.top() + 7.0)], line);
            painter.line_segment([pos2(l, page.top() + 10.0), pos2(r, page.top() + 10.0)], line);
        }
    }
}

/// The project's cover picture as a small texture for the binder card, or None
/// when there is no cover (or it cannot be read). Decoded once and kept on the
/// app; a failure is remembered so the file is not retried every frame.
fn project_cover_texture(app: &mut PortmanteauApp, ctx: &egui::Context) -> Option<egui::TextureHandle> {
    let cover = app.ws.project.cover_image.trim().to_string();
    if cover.is_empty() {
        return None;
    }
    let key = format!("cover:{}:{}", app.ws.project.id, cover);
    if let Some(texture) = app.image_textures.get(&key) {
        return Some(texture.clone());
    }
    if app.image_failed.contains(&key) {
        return None;
    }
    // A project file is untrusted: only a copy inside the project's own folder
    // is read (never an absolute, drive or network path), and only a regular
    // file of sane size. An unsaved project shows the letter until it is saved.
    let relative = std::path::Path::new(&cover);
    let plain = relative
        .components()
        .all(|c| matches!(c, std::path::Component::Normal(_)));
    let path = match app.ws.path.clone() {
        Some(root) if plain => {
            let joined = root.join(relative);
            match (joined.canonicalize(), root.canonicalize()) {
                (Ok(file), Ok(root)) if file.starts_with(&root) => Some(file),
                _ => None,
            }
        }
        _ => None,
    };
    const MAX_COVER_BYTES: u64 = 25 * 1024 * 1024;
    let readable = path
        .as_ref()
        .and_then(|p| std::fs::metadata(p).ok())
        .is_some_and(|m| m.is_file() && m.len() <= MAX_COVER_BYTES);
    let decoded = match (readable, path) {
        (true, Some(path)) => image::open(path).ok(),
        _ => None,
    };
    let Some(decoded) = decoded else {
        app.image_failed.insert(key);
        return None;
    };
    // A small copy is plenty for a 30-pixel icon.
    let small = decoded.thumbnail(128, 128).to_rgba8();
    let size = [small.width() as usize, small.height() as usize];
    let color = egui::ColorImage::from_rgba_unmultiplied(size, small.as_raw());
    let texture = ctx.load_texture(key.clone(), color, egui::TextureOptions::LINEAR);
    app.image_textures.insert(key, texture.clone());
    Some(texture)
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_binder_card_shows_the_cover_only_when_there_is_one() {
        let ctx = egui::Context::default();
        let mut app = PortmanteauApp::new(None);
        app.ws.project.cover_image.clear();
        assert!(project_cover_texture(&mut app, &ctx).is_none());

        let dir = std::env::temp_dir().join(portmanteau_core::new_id("cover-icon"));
        std::fs::create_dir_all(dir.join("assets/images")).unwrap();
        let png = dir.join("assets/images/cover.png");
        image::RgbaImage::from_pixel(40, 60, image::Rgba([200, 30, 90, 255]))
            .save(&png)
            .unwrap();
        app.ws.path = Some(dir.clone());

        // The project's own copy is shown.
        app.ws.project.cover_image = "assets/images/cover.png".into();
        assert!(project_cover_texture(&mut app, &ctx).is_some());

        // Anything outside the project folder is refused, even if it exists.
        app.ws.project.cover_image = png.display().to_string();
        assert!(project_cover_texture(&mut app, &ctx).is_none(), "absolute path");
        app.ws.project.cover_image = "../escape.png".into();
        assert!(project_cover_texture(&mut app, &ctx).is_none(), "parent folder");
        app.ws.project.cover_image = "assets/images/missing.png".into();
        assert!(project_cover_texture(&mut app, &ctx).is_none(), "missing file");
        app.ws.project.cover_image = "\\\\server\\share\\cover.png".into();
        assert!(project_cover_texture(&mut app, &ctx).is_none(), "network path");

        // An unsaved project reads nothing from disk.
        std::fs::copy(&png, dir.join("assets/images/cover2.png")).unwrap();
        app.ws.path = None;
        app.ws.project.cover_image = "assets/images/cover2.png".into();
        assert!(project_cover_texture(&mut app, &ctx).is_none(), "unsaved");
    }

    use super::*;

    fn tree() -> (portmanteau_core::Project, String, String, String, String) {
        let mut app = PortmanteauApp::new(None);
        let p = &mut app.ws.project;
        let f = p.add_document(None, "F", DocKind::Folder, Medium::Prose);
        let a = p.add_document(Some(f.clone()), "A", DocKind::Chapter, Medium::Prose);
        let b = p.add_document(Some(f.clone()), "B", DocKind::Chapter, Medium::Prose);
        let c = p.add_document(Some(f.clone()), "C", DocKind::Chapter, Medium::Prose);
        (p.clone(), f, a, b, c)
    }

    #[test]
    fn drop_places_resolve_to_a_folder_and_index() {
        let (p, f, a, b, c) = tree();
        // Dragging C above A, below A, below B (its neighbour, so no move).
        assert_eq!(drop_position(&p, &c, &Place::Before(a.clone())), Some((Some(f.clone()), 0)));
        assert_eq!(drop_position(&p, &c, &Place::After(a.clone())), Some((Some(f.clone()), 1)));
        // Dragging A below B: A is not counted, so B is at 0 and the slot is 1.
        assert_eq!(drop_position(&p, &a, &Place::After(b.clone())), Some((Some(f.clone()), 1)));
        assert_eq!(drop_position(&p, &a, &Place::Into(f.clone(), false)), Some((Some(f.clone()), usize::MAX)));
        assert_eq!(drop_position(&p, &a, &Place::Into(f.clone(), true)), Some((Some(f), 0)));
    }

    #[test]
    fn a_row_cannot_be_dropped_on_itself_or_inside_itself() {
        let (mut p, f, a, _b, _c) = tree();
        let sub = p.add_document(Some(f.clone()), "Sub", DocKind::Folder, Medium::Prose);
        let deep = p.add_document(Some(sub.clone()), "Deep", DocKind::Chapter, Medium::Prose);
        assert!(drop_position(&p, &f, &Place::Into(f.clone(), false)).is_none());
        assert!(drop_position(&p, &f, &Place::Before(a.clone())).is_none(), "A is inside F");
        assert!(drop_position(&p, &f, &Place::Into(sub.clone(), false)).is_none());
        assert!(drop_position(&p, &f, &Place::After(deep)).is_none());
        assert!(drop_position(&p, &sub, &Place::Before(a.clone())).is_some(), "a sibling of its own folder is fine");
        assert!(drop_position(&p, &a, &Place::After("doc-gone".into())).is_none());
    }

    #[test]
    fn rows_split_into_between_and_inside_zones() {
        let row = |kind, has_children| Row {
            id: "r".into(), title: String::new(), kind, medium: Medium::Prose,
            depth: 0, words: 0, has_children, include: true, special: false,
        };
        let doc = row(DocKind::Chapter, false);
        assert_eq!(place_for(&doc, true, 0.2), Place::Before("r".into()));
        assert_eq!(place_for(&doc, true, 0.8), Place::After("r".into()));
        let folder = row(DocKind::Folder, true);
        assert_eq!(place_for(&folder, true, 0.1), Place::Before("r".into()));
        assert_eq!(place_for(&folder, true, 0.5), Place::Into("r".into(), false));
        assert_eq!(place_for(&folder, true, 0.9), Place::Into("r".into(), true), "below an open folder is its first slot");
        assert_eq!(place_for(&folder, false, 0.9), Place::After("r".into()));
    }

    #[test]
    fn deleting_from_the_binder_asks_first_and_only_removes_on_confirm() {
        use egui_kittest::kittest::Queryable;
        use egui_kittest::Harness;
        let mut app = PortmanteauApp::new(None);
        let doomed = app.ws.project.add_document(None, "Doomed chapter", DocKind::Chapter, Medium::Prose);
        let app = std::rc::Rc::new(std::cell::RefCell::new(app));
        let ui_app = std::rc::Rc::clone(&app);
        let mut themed = false;
        let mut harness = Harness::builder()
            .with_size(Vec2::new(500.0, 900.0))
            .with_accessibility_check(false)
            .allow_missing_glyphs()
            .build_ui(move |ui| {
                if !themed {
                    crate::theme::install(ui.ctx());
                    themed = true;
                    return;
                }
                show(&mut ui_app.borrow_mut(), ui);
            });
        harness.run();

        // Asking opens the dialog and deletes nothing.
        app.borrow_mut().pending_delete = Some(doomed.clone());
        harness.run();
        assert!(app.borrow().ws.project.document(&doomed).is_some());

        // Cancel keeps the document and closes the dialog.
        harness.get_by_label("Cancel").click();
        harness.run();
        assert!(app.borrow().pending_delete.is_none());
        assert!(app.borrow().ws.project.document(&doomed).is_some());

        // Confirm removes it.
        app.borrow_mut().pending_delete = Some(doomed.clone());
        harness.run();
        harness.get_by_label("Delete").click();
        harness.run();
        assert!(app.borrow().pending_delete.is_none());
        assert!(app.borrow().ws.project.document(&doomed).is_none());
    }

    #[test]
    fn dragging_a_row_with_the_pointer_reorders_and_reparents() {
        use egui_kittest::Harness;
        let mut app = PortmanteauApp::new(None);
        let (f, a, b, c);
        {
            let p = &mut app.ws.project;
            f = p.add_document(None, "Dragtest folder", DocKind::Folder, Medium::Prose);
            a = p.add_document(Some(f.clone()), "A", DocKind::Chapter, Medium::Prose);
            b = p.add_document(Some(f.clone()), "B", DocKind::Chapter, Medium::Prose);
            c = p.add_document(Some(f.clone()), "C", DocKind::Chapter, Medium::Prose);
        }
        let app = std::rc::Rc::new(std::cell::RefCell::new(app));
        let ui_app = std::rc::Rc::clone(&app);
        let mut themed = false;
        let mut harness = Harness::builder()
            .with_size(Vec2::new(300.0, 900.0))
            .with_accessibility_check(false)
            .allow_missing_glyphs()
            .build_ui(move |ui| {
                if !themed {
                    crate::theme::install(ui.ctx());
                    themed = true;
                    return;
                }
                show(&mut ui_app.borrow_mut(), ui);
            });
        harness.run();
        let rect_of = |harness: &Harness<'_>, id: &str| -> egui::Rect {
            harness
                .ctx
                .data(|d| d.get_temp::<egui::Rect>(egui::Id::unique(("binder_row_rect", id))))
                .expect("row was drawn")
        };
        let drag = |harness: &mut Harness<'_>, from: egui::Pos2, to: egui::Pos2| {
            harness.input_mut().events.push(egui::Event::PointerMoved(from));
            harness.run();
            harness.input_mut().events.push(egui::Event::PointerButton {
                pos: from,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: Default::default(),
            });
            harness.run();
            for step in 1..=4 {
                let t = step as f32 / 4.0;
                harness.input_mut().events.push(egui::Event::PointerMoved(from.lerp(to, t)));
                harness.run();
            }
            harness.input_mut().events.push(egui::Event::PointerButton {
                pos: to,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: Default::default(),
            });
            harness.run();
        };
        let order = |app: &std::rc::Rc<std::cell::RefCell<PortmanteauApp>>, folder: &str| -> Vec<String> {
            app.borrow().ws.project.children(Some(folder)).iter().map(|d| d.id.clone()).collect()
        };
        assert_eq!(order(&app, &f), [a.clone(), b.clone(), c.clone()]);

        // C onto the upper half of A: C moves to the top of the folder.
        let (ra, rc) = (rect_of(&harness, &a), rect_of(&harness, &c));
        drag(&mut harness, rc.center(), egui::pos2(ra.center().x, ra.top() + 3.0));
        assert_eq!(order(&app, &f), [c.clone(), a.clone(), b.clone()]);

        // B onto the middle of the folder row: B joins the folder's end (no change in order
        // of the others), and a folder cannot be dropped on its own child.
        let (rf, rb) = (rect_of(&harness, &f), rect_of(&harness, &b));
        drag(&mut harness, rf.center(), rb.center());
        assert!(app.borrow().ws.project.document(&f).unwrap().parent.is_none(), "folder stays at the top");
    }

    #[test]
    fn deleting_the_folder_that_holds_the_open_document_opens_another() {
        let mut app = PortmanteauApp::new(None);
        let folder = app.ws.project.add_document(None, "Doomed", DocKind::Folder, Medium::Prose);
        let inside = app.ws.project.add_document(Some(folder.clone()), "Inside", DocKind::Chapter, Medium::Prose);
        app.select_doc(Some(inside.clone()));
        delete_document(&mut app, &folder);
        assert!(app.ws.project.document(&inside).is_none(), "the child goes with its folder");
        let selected = app.selected.clone().expect("something else is opened");
        assert!(app.ws.project.document(&selected).is_some());
    }
}
