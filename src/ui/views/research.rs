//! Research: clippings, interviews, data and field notes beside the manuscript.
//!
//! A research note is an ordinary binder document inside the Research folder
//! that also carries research details (`ResearchMeta`): a kind, a source and
//! attached files. This page is a lens on those documents: find them (search,
//! kind filter, sort), read and write them, keep files with them, and see
//! which manuscript documents mention them. Everything that changes the
//! project goes through the `research.*` and `document.*` commands.

use std::sync::Arc;

use eframe::egui::{
    self, Align, Color32, CornerRadius, Frame, Layout, Margin, RichText, ScrollArea, Sense,
    Stroke, TextEdit, Vec2,
};
use portmanteau_core::{Document, StyleSheet, RESEARCH_KINDS};
use serde_json::json;

use crate::app::{PortmanteauApp, ToastKind};
use crate::theme::*;
use crate::i18n::tr;
use crate::ui::editor::{load_rich_image_textures, paint_rich_images, script_flow_layout_job};
use crate::ui::views::{content_frame, meta_line, page_head, primary_button, quiet_button};

// ---------------------------------------------------------------------------
// What a kind means
// ---------------------------------------------------------------------------

/// The colour a kind is drawn in, in the list and the editor.
pub fn kind_color(kind: &str) -> Color32 {
    match kind {
        "Interview" => SPECIAL(),
        "Data" => INFO(),
        "Archive" => ACCENT(),
        "Image" => DANGER(),
        "Place" => WARNING(),
        _ => SUCCESS(),
    }
}

/// What the "source" line asks for, by kind: an interview wants who and when,
/// a place wants where. The same field, said the way that kind needs it.
pub fn source_label(kind: &str) -> (&'static str, &'static str) {
    match kind {
        "Interview" => (tr("Who, and when"), tr("Name, role, date and where it was recorded")),
        "Data" => (tr("Dataset"), tr("Where the figures come from, and the period they cover")),
        "Archive" => (tr("Archive & reference"), tr("Collection, box, folio or catalogue number")),
        "Image" => (tr("Credit"), tr("Photographer, collection, licence")),
        "Place" => (tr("Where"), tr("Address, coordinates or a description of the spot")),
        _ => (tr("Source"), tr("Where it came from")),
    }
}

/// A kind's name as shown (the stored kind stays English).
pub fn kind_label(kind: &str) -> String {
    match kind {
        "Note" => tr("Note").to_string(),
        "Interview" => tr("Interview").to_string(),
        "Data" => tr("Data").to_string(),
        "Archive" => tr("Archive").to_string(),
        "Image" => tr("Image").to_string(),
        "Place" => tr("Place").to_string(),
        other => crate::i18n::tr_dyn(other),
    }
}

/// An attachment kind's name as shown (`attachment_kind` stays English).
fn attachment_kind_label(kind: &str) -> String {
    match kind {
        "Image" => tr("Image").to_string(),
        "Audio" => tr("Audio").to_string(),
        "Video" => tr("Video").to_string(),
        "PDF" => tr("PDF").to_string(),
        "Document" => tr("Document").to_string(),
        "Web page" => tr("Web page").to_string(),
        "File" => tr("File").to_string(),
        other => crate::i18n::tr_dyn(other),
    }
}

// ---------------------------------------------------------------------------
// The list: filter, search, sort
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Sort {
    /// The order of the binder's Research folder.
    #[default]
    Binder,
    Title,
    Kind,
    Recent,
}

impl Sort {
    fn label(self) -> &'static str {
        match self {
            Sort::Binder => "Binder order",
            Sort::Title => "Title",
            Sort::Kind => "Kind",
            Sort::Recent => "Recently edited",
        }
    }
}

/// What the list shows right now. Kept in egui's memory for the session.
#[derive(Clone, Default)]
struct ListState {
    search: String,
    kind: Option<String>,
    sort: Sort,
    /// A note the writer has asked to delete and must confirm.
    confirm_delete: Option<String>,
}

pub fn kind_of(doc: &Document) -> &str {
    doc.research.as_ref().map_or("Note", |meta| meta.kind.as_str())
}

/// The notes to list, filtered and sorted. Search looks at the title, the
/// source and the text, without regard to case.
pub fn visible_notes<'a>(
    notes: Vec<&'a Document>,
    search: &str,
    kind: Option<&str>,
    sort: Sort,
) -> Vec<&'a Document> {
    let needle = search.trim().to_lowercase();
    let mut out: Vec<&Document> = notes
        .into_iter()
        .filter(|doc| kind.is_none_or(|k| kind_of(doc) == k))
        .filter(|doc| {
            needle.is_empty()
                || doc.title.to_lowercase().contains(&needle)
                || doc.research.as_ref().is_some_and(|m| m.source.to_lowercase().contains(&needle))
                || doc.content.plain_text().to_lowercase().contains(&needle)
        })
        .collect();
    match sort {
        Sort::Binder => {}
        Sort::Title => out.sort_by_key(|doc| doc.title.to_lowercase()),
        Sort::Kind => out.sort_by(|a, b| (kind_of(a), a.title.to_lowercase()).cmp(&(kind_of(b), b.title.to_lowercase()))),
        Sort::Recent => out.sort_by(|a, b| b.updated.cmp(&a.updated)),
    }
    out
}

/// Manuscript documents whose text or notes mention this note by title: where
/// the research is already being used. Short titles are ignored (too common).
pub fn mentioned_in<'a>(project: &'a portmanteau_core::Project, note: &Document) -> Vec<&'a Document> {
    let title = note.title.trim().to_lowercase();
    if title.chars().count() < 5 {
        return Vec::new();
    }
    project
        .ordered_documents()
        .into_iter()
        .filter(|doc| !doc.kind.is_folder() && !project.in_research(doc) && doc.id != note.id)
        .filter(|doc| {
            doc.content.plain_text().to_lowercase().contains(&title)
                || doc.notes.plain_text().to_lowercase().contains(&title)
                || doc.synopsis.plain_text().to_lowercase().contains(&title)
        })
        .collect()
}

/// Research notes a manuscript document names by title: the other direction of
/// `mentioned_in`, for the inspector.
pub fn notes_mentioned_by<'a>(project: &'a portmanteau_core::Project, doc: &Document) -> Vec<&'a Document> {
    let text = format!(
        "{}\n{}\n{}",
        doc.content.plain_text(),
        doc.notes.plain_text(),
        doc.synopsis.plain_text()
    )
    .to_lowercase();
    project
        .research_docs()
        .into_iter()
        .filter(|note| note.id != doc.id)
        .filter(|note| {
            let title = note.title.trim().to_lowercase();
            title.chars().count() >= 5 && text.contains(&title)
        })
        .collect()
}

// ---------------------------------------------------------------------------
// The page
// ---------------------------------------------------------------------------

pub fn show(app: &mut PortmanteauApp, ui: &mut egui::Ui) {
    egui_extras::install_image_loaders(ui.ctx());
    let mut add = false;
    let mut clip = false;
    page_head(
        ui,
        tr("Sources"),
        tr("Research"),
        tr("Keep the world of the story close: interviews, archives, images, arguments with yourself."),
        |ui| {
            if primary_button(ui, tr("+ New note")).clicked() {
                add = true;
            }
            if quiet_button(ui, tr("Paste clipping")).on_hover_text(tr("Make a note from what is on the clipboard")).clicked() {
                clip = true;
            }
        },
    );

    let state_id = ui.make_persistent_id("research-list-state");
    let mut state: ListState = ui.data(|d| d.get_temp(state_id)).unwrap_or_default();

    let notes = app.ws.project.research_docs();
    let all_ids: Vec<String> = notes.iter().map(|d| d.id.clone()).collect();
    if !all_ids.is_empty() && !app.selected_research.as_ref().is_some_and(|id| all_ids.contains(id)) {
        app.selected_research = all_ids.first().cloned();
    }

    content_frame().show(ui, |ui| {
        if all_ids.is_empty() {
            ui.add_space(24.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new(tr("No research yet")).font(serif(20.0)).color(TEXT()));
                ui.add_space(4.0);
                ui.label(
                    RichText::new(tr("A folder of small, useful things. Start with one note, or paste a clipping."))
                        .font(ui_body())
                        .color(MUTED()),
                );
                ui.add_space(12.0);
                if primary_button(ui, tr("Add the first note")).clicked() {
                    add = true;
                }
            });
            return;
        }
        let height = (ui.available_height() - 8.0).max(320.0);
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(Vec2::new(300.0, height), Layout::top_down(Align::Min), |ui| {
                list_panel(app, ui, &mut state, height);
            });
            ui.add_space(12.0);
            ui.vertical(|ui| {
                if let Some(id) = app.selected_research.clone() {
                    editor(app, ui, &id, &mut state, height);
                }
            });
        });
    });

    ui.data_mut(|d| d.insert_temp(state_id, state));

    if add {
        run_add(app, tr("Untitled note"), "", None);
    }
    if clip {
        paste_clipping(app);
    }
    accept_dropped_files(app, ui.ctx());
}

fn run_add(app: &mut PortmanteauApp, title: &str, body: &str, source: Option<&str>) {
    let mut payload = json!({"title": title, "body": body, "kind": "Note"});
    if let Some(source) = source {
        payload["source"] = json!(source);
    }
    let res = app.ws.execute("research.add", payload);
    if res.ok {
        if let Some(id) = res.data.get("id").and_then(|v| v.as_str()) {
            app.selected_research = Some(id.to_string());
        }
    } else {
        app.toast(tr("Could not add the note"), res.message, ToastKind::Error);
    }
}

/// A note from whatever text is on the clipboard: the first line (or the web
/// address, if that is all there is) names it.
fn paste_clipping(app: &mut PortmanteauApp) {
    let text = match crate::platform::clipboard_text() {
        Ok(text) if !text.trim().is_empty() => text,
        Ok(_) => {
            app.toast(tr("Clipboard is empty"), tr("Copy some text first."), ToastKind::Info);
            return;
        }
        Err(e) => {
            app.toast(tr("No text on the clipboard"), e, ToastKind::Info);
            return;
        }
    };
    let first = text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("Clipping");
    let title: String = first.chars().take(70).collect();
    let source = (first.starts_with("http://") || first.starts_with("https://")).then_some(first);
    run_add(app, &title, text.trim(), source);
    // Web addresses in a clipping become links.
    if let Some(doc) = app.selected_research.clone().and_then(|id| app.ws.project.document_mut(&id)) {
        doc.content.autolink_urls();
    }
}

/// Files dropped on the window become attachments of the open note.
fn accept_dropped_files(app: &mut PortmanteauApp, ctx: &egui::Context) {
    let dropped: Vec<std::path::PathBuf> = ctx
        .input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).filter(|p| p.is_file()).collect());
    let Some(id) = app.selected_research.clone() else { return };
    for path in dropped {
        attach(app, &id, &path);
    }
}

/// Existing files named by pasted text: one absolute path or `file://` address
/// per line (what file managers put on the clipboard as text). Anything else
/// in the text means it is ordinary writing, and nothing is returned.
pub fn pasted_file_paths(text: &str) -> Vec<std::path::PathBuf> {
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
    if lines.is_empty() || lines.len() > 50 {
        return Vec::new();
    }
    let mut paths = Vec::new();
    for line in lines {
        let raw = match line.strip_prefix("file://") {
            // file:///home/me/a.png or file://localhost/home/me/a.png
            Some(rest) => {
                let rest = rest.strip_prefix("localhost").unwrap_or(rest);
                let decoded = percent_decode(rest);
                // A Windows address reads file:///C:/Users/me/a.png
                match decoded.as_bytes() {
                    [b'/', letter, b':', ..] if letter.is_ascii_alphabetic() => decoded[1..].to_string(),
                    _ => decoded,
                }
            }
            None => line.trim_matches(|c| c == '"' || c == '\'').to_string(),
        };
        let path = std::path::PathBuf::from(raw);
        if !path.is_absolute() || !path.is_file() {
            return Vec::new();
        }
        paths.push(path);
    }
    paths
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            // Work on bytes: slicing the str here could split a multi-byte character.
            let hex = |b: u8| (b as char).to_digit(16);
            if let (Some(high), Some(low)) = (hex(bytes[i + 1]), hex(bytes[i + 2])) {
                out.push((high * 16 + low) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Ctrl/Cmd+V on the Research page: files copied in a file manager, or a
/// picture on the clipboard, become attachments of the open note (the text of
/// an ordinary paste goes to the note as usual). Runs before the page is
/// drawn so a pasted file list never lands in the text as a path.
pub fn paste_attachments(app: &mut PortmanteauApp, ctx: &egui::Context) {
    let Some(id) = app.selected_research.clone() else { return };
    // 1. Pasted text that names files. Only where it cannot be typing into a
    //    one-line field (the title, the source): nothing focused, or the body.
    let body_id_unique = egui::Id::unique(("research_body", id.as_str()));
    let focused = ctx.memory(|m| m.focused());
    let text_ok = focused.is_none() || focused == Some(body_id_unique);
    let mut files: Vec<std::path::PathBuf> = Vec::new();
    if text_ok {
        ctx.input_mut(|input| {
            input.events.retain(|event| match event {
                egui::Event::Paste(text) => {
                    let found = pasted_file_paths(text);
                    if found.is_empty() {
                        true
                    } else {
                        files.extend(found);
                        false
                    }
                }
                _ => true,
            });
        });
    }
    // 2. Ctrl/Cmd+V with a file list or a picture on the clipboard. When the
    //    clipboard holds no text, the windowing layer does not send the V key at
    //    all: it sends `PasteImage` (and nothing if it is not a picture either).
    let pasted_image = ctx.input_mut(|input| {
        let before = input.events.len();
        input.events.retain(|e| !matches!(e, egui::Event::PasteImage(_)));
        input.events.len() != before
    });
    let pressed = pasted_image
        || ctx.input(|i| i.modifiers.command && !i.modifiers.shift && i.key_pressed(egui::Key::V));
    if files.is_empty() && pressed {
        files = crate::platform::clipboard_files().into_iter().filter(|p| p.is_file()).collect();
        if files.is_empty() {
            if let Some(image) = crate::platform::clipboard_image() {
                match write_pasted_picture(image) {
                    Ok(path) => {
                        attach(app, &id, &path);
                        if let Some(folder) = path.parent() {
                            let _ = std::fs::remove_dir_all(folder);
                        }
                    }
                    Err(error) => app.toast(tr("Could not attach the file"), error, ToastKind::Error),
                }
            }
        }
    }
    for path in files {
        attach(app, &id, &path);
    }
}

/// A clipboard picture as a PNG file in a scratch folder, named for the moment
/// it was pasted. The caller attaches it (which copies it) and removes the folder.
fn write_pasted_picture(image: crate::platform::ClipImage) -> Result<std::path::PathBuf, String> {
    let buffer = image::RgbaImage::from_raw(image.width as u32, image.height as u32, image.bytes)
        .ok_or_else(|| tr("The clipboard image did not have the expected size.").to_string())?;
    let folder = std::env::temp_dir().join(portmanteau_core::new_id("pasted"));
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let stamp = chrono_stamp();
    let path = folder.join(format!("Pasted picture {stamp}.png"));
    buffer.save(&path).map_err(|e| e.to_string())?;
    Ok(path)
}

/// `2026-11-28 14.03.22` from the system clock (UTC); a file name, so no colons.
fn chrono_stamp() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let (days, rem) = (secs / 86_400, secs % 86_400);
    // Civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02} {:02}.{:02}.{:02}", rem / 3600, rem % 3600 / 60, rem % 60)
}

fn attach(app: &mut PortmanteauApp, id: &str, path: &std::path::Path) {
    let res = app.ws.execute("research.attach", json!({"id": id, "path": path.display().to_string()}));
    if res.ok {
        app.toast(tr("File attached"), res.message, ToastKind::Ok);
    } else {
        app.toast(tr("Could not attach the file"), res.message, ToastKind::Error);
    }
}

// ---------------------------------------------------------------------------
// Left: the sourcebook
// ---------------------------------------------------------------------------

fn list_panel(app: &mut PortmanteauApp, ui: &mut egui::Ui, state: &mut ListState, height: f32) {
    let notes = app.ws.project.research_docs();
    let total = notes.len();
    let counts: Vec<(&str, usize)> = RESEARCH_KINDS
        .iter()
        .map(|kind| (*kind, notes.iter().filter(|d| kind_of(d) == *kind).count()))
        .collect();
    let shown = visible_notes(notes, &state.search, state.kind.as_deref(), state.sort);
    let shown: Vec<(String, String, String, String, usize, usize, bool)> = shown
        .iter()
        .map(|d| {
            let meta = d.research.clone().unwrap_or_default();
            (d.id.clone(), d.title.clone(), meta.kind, meta.source, meta.attachments.len(), d.words() as usize, false)
        })
        .collect();

    Frame::new()
        .fill(PANEL())
        .stroke(Stroke::new(1.0, BORDER()))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                section_label(ui, tr("Sourcebook"));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let label = if shown.len() == total {
                        if total == 1 { tr("1 note").to_string() } else { crate::i18n::trf("{total} notes", &[("total", total.to_string())]) }
                    } else {
                        crate::i18n::trf("{shown} of {total}", &[("shown", shown.len().to_string()), ("total", total.to_string())])
                    };
                    meta_line(ui, &[&label]);
                });
            });
            ui.add_space(4.0);
            ui.add(
                TextEdit::singleline(&mut state.search)
                    .hint_text(tr("Search titles, sources and text"))
                    .font(ui_small())
                    .desired_width(f32::INFINITY),
            );
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                if chip(ui, &crate::i18n::trf("All {total}", &[("total", total.to_string())]), state.kind.is_none(), TEXT()) {
                    state.kind = None;
                }
                for (kind, count) in counts.iter().filter(|(_, n)| *n > 0) {
                    let active = state.kind.as_deref() == Some(*kind);
                    if chip(ui, &crate::i18n::trf("{kind} {count}", &[("kind", kind_label(kind)), ("count", count.to_string())]), active, kind_color(kind)) {
                        state.kind = if active { None } else { Some(kind.to_string()) };
                    }
                }
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(tr("Sort")).font(ui_small()).color(MUTED()));
                egui::ComboBox::from_id_salt("research_sort")
                    .selected_text(RichText::new(crate::i18n::tr_dyn(state.sort.label())).font(ui_small()).color(MUTED()))
                    .width(140.0)
                    .show_ui(ui, |ui| {
                        for sort in [Sort::Binder, Sort::Title, Sort::Kind, Sort::Recent] {
                            ui.selectable_value(&mut state.sort, sort, crate::i18n::tr_dyn(sort.label()));
                        }
                    });
            });
            ui.add_space(6.0);
            if shown.is_empty() {
                ui.add_space(10.0);
                ui.label(RichText::new(tr("Nothing matches. Clear the search or the kind filter.")).font(ui_small()).color(MUTED()));
            }
            ScrollArea::vertical()
                .id_salt("research_list")
                .auto_shrink([false, false])
                .max_height((height - 170.0).max(120.0))
                .show(ui, |ui| {
                    for (id, title, kind, source, files, words, _) in &shown {
                        let selected = app.selected_research.as_deref() == Some(id.as_str());
                        let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 50.0), Sense::click());
                        // The row is painted by hand, so say what it is for screen readers and tests.
                        resp.widget_info(|| {
                            egui::WidgetInfo::selected(
                                egui::Role::Button,
                                true,
                                selected,
                                format!("{title} · {}", kind_label(kind)),
                            )
                        });
                        if selected {
                            ui.painter().rect_filled(rect, CornerRadius::same(5), ACCENT_SOFT());
                        } else if resp.hovered() {
                            ui.painter().rect_filled(rect, CornerRadius::same(5), RAISED());
                        }
                        let color = kind_color(kind);
                        ui.painter().rect_filled(
                            egui::Rect::from_min_size(rect.min + Vec2::new(3.0, 8.0), Vec2::new(3.0, rect.height() - 16.0)),
                            CornerRadius::same(2),
                            color,
                        );
                        let text_rect = egui::Rect::from_min_max(
                            egui::pos2(rect.left() + 14.0, rect.top()),
                            egui::pos2(rect.right() - 6.0, rect.bottom()),
                        );
                        let clip = ui.painter().with_clip_rect(text_rect);
                        clip.text(
                            text_rect.left_top() + Vec2::new(0.0, 7.0),
                            egui::Align2::LEFT_TOP,
                            title,
                            ui_body(),
                            if selected { TEXT() } else { MUTED() },
                        );
                        let mut detail = kind_label(kind);
                        if !source.is_empty() {
                            detail.push_str(&format!(" · {source}"));
                        }
                        clip.text(text_rect.left_top() + Vec2::new(0.0, 25.0), egui::Align2::LEFT_TOP, detail, ui_small(), MUTED());
                        let mut badges = crate::i18n::trf("{words} w", &[("words", words.to_string())]);
                        if *files > 0 {
                            badges = format!("{files} {}  {badges}", tr("files"));
                        }
                        ui.painter().text(
                            egui::pos2(rect.right() - 8.0, rect.top() + 9.0),
                            egui::Align2::RIGHT_TOP,
                            badges,
                            mono(8.5),
                            MUTED(),
                        );
                        if resp.clicked() {
                            app.selected_research = Some(id.clone());
                            state.confirm_delete = None;
                        }
                    }
                });
        });
}

fn chip(ui: &mut egui::Ui, text: &str, active: bool, color: Color32) -> bool {
    let button = egui::Button::new(RichText::new(text).font(ui_small()).color(if active { TEXT() } else { MUTED() }))
        .fill(if active { color.gamma_multiply(0.22) } else { RAISED() })
        .stroke(Stroke::new(1.0, if active { color } else { BORDER() }))
        .corner_radius(CornerRadius::same(10))
        .min_size(Vec2::new(0.0, 22.0));
    ui.add(button).clicked()
}

// ---------------------------------------------------------------------------
// Right: the note
// ---------------------------------------------------------------------------

#[derive(Debug)]
enum Action {
    AddFiles,
    Open(std::path::PathBuf),
    Reveal(std::path::PathBuf),
    Remove(String),
    OpenDoc(String),
    Delete,
}

fn editor(app: &mut PortmanteauApp, ui: &mut egui::Ui, id: &str, state: &mut ListState, height: f32) {
    let Some(doc) = app.ws.project.document(id) else { return };
    let old_title = doc.title.clone();
    let mut rich_body = doc.content.clone();
    let old_body = rich_body.editor_text();
    let meta = doc.research.clone().unwrap_or_default();
    let used_in: Vec<(String, String)> = mentioned_in(&app.ws.project, doc)
        .into_iter()
        .take(8)
        .map(|d| (d.id.clone(), d.title.clone()))
        .collect();
    let body_images = load_rich_image_textures(app, ui.ctx(), &rich_body);
    let mut title = old_title.clone();
    let mut body = old_body.clone();
    let mut kind = meta.kind.clone();
    let mut source = meta.source.clone();
    let mut changed = false;
    let mut actions: Vec<Action> = Vec::new();
    let mut styles = app.ws.project.styles.clone();
    styles.body.size = 13.5;
    let sheet = StyleSheet::novel_prose(&styles);
    // Each file's real path, checked to be inside the project (see
    // `Workspace::research_file_path`); `None` for a missing or unsafe one.
    let files: Vec<(String, Option<std::path::PathBuf>)> = meta
        .attachments
        .iter()
        .map(|name| (name.clone(), app.ws.research_file_path(id, name)))
        .collect();
    let saved = app.ws.path.is_some();
    let hovering_files = ui.ctx().input(|i| !i.raw.hovered_files.is_empty());

    Frame::new()
        .fill(BG())
        .stroke(Stroke::new(if hovering_files { 2.0 } else { 1.0 }, if hovering_files { ACCENT() } else { BORDER() }))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(18))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ScrollArea::vertical()
                .id_salt(("research_note", id))
                .auto_shrink([false, false])
                .max_height((height - 40.0).max(260.0))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    // ---- Header ----------------------------------------
                    ui.horizontal(|ui| {
                        let color = kind_color(&kind);
                        let (dot, _) = ui.allocate_exact_size(Vec2::splat(9.0), Sense::hover());
                        ui.painter().circle_filled(dot.center(), 4.0, color);
                        section_label(ui, tr("Research note"));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            meta_line(ui, &[&crate::i18n::trf("{words} words", &[("words", portmanteau_core::count_words(&body).to_string())])]);
                        });
                    });
                    ui.add_space(5.0);
                    if ui
                        .add(
                            TextEdit::singleline(&mut title)
                                .font(serif(22.0))
                                .frame(Frame::NONE)
                                .desired_width(f32::INFINITY),
                        )
                        .changed()
                    {
                        changed = true;
                    }
                    ui.add_space(6.0);
                    let (source_name, source_hint) = source_label(&kind);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(tr("Kind")).font(ui_small()).color(MUTED()));
                        egui::ComboBox::from_id_salt("research_kind")
                            .selected_text(RichText::new(kind_label(&kind)).font(ui_small()).color(kind_color(&kind)))
                            .width(118.0)
                            .show_ui(ui, |ui| {
                                for option in RESEARCH_KINDS {
                                    if ui
                                        .selectable_value(&mut kind, option.to_string(), RichText::new(kind_label(option)).color(kind_color(option)))
                                        .clicked()
                                    {
                                        changed = true;
                                    }
                                }
                            });
                        ui.add_space(8.0);
                        ui.label(RichText::new(source_name).font(ui_small()).color(MUTED()));
                        if ui
                            .add(
                                TextEdit::singleline(&mut source)
                                    .hint_text(source_hint)
                                    .font(ui_small())
                                    .desired_width(ui.available_width().max(160.0)),
                            )
                            .changed()
                        {
                            changed = true;
                        }
                    });
                    ui.add_space(8.0);
                    hairline(ui);
                    ui.add_space(10.0);

                    // ---- Text ------------------------------------------
                    let rows = ((body.chars().count() as f32) / 75.0).ceil().max(12.0) as usize;
                    let checker = &app.spell;
                    let spell_on = app.settings.spellcheck;
                    let body_id = egui::Id::unique(("research_body", id));
                    let body_spans = crate::ui::editor::without_word_being_typed(ui.ctx(), body_id, &body, crate::ui::editor::field_spans(checker, spell_on, &body));
                    // The fixed formatting bar (bold, italic, link, paragraph style) above the text.
                    // It is used here only; to put it on another field see the steps at the top
                    // of `ui/rich_toolbar.rs`.
                    let bar = crate::ui::rich_toolbar::show(
                        ui,
                        body_id,
                        &mut rich_body,
                        &crate::ui::rich_toolbar::Options { styles: Some(&sheet) },
                    );
                    changed |= bar.changed;
                    ui.add_space(6.0);
                    let (rich_layout, styles_layout, sheet_layout) = (rich_body.clone(), styles.clone(), sheet.clone());
                    let mut layouter = |ui: &egui::Ui, text: &dyn egui::TextBuffer, wrap_width: f32| {
                        let job = script_flow_layout_job(
                            text.as_str(),
                            &rich_layout,
                            &sheet_layout,
                            &styles_layout,
                            field_text_zoom(),
                            wrap_width,
                            &body_spans,
                        );
                        ui.ctx().fonts_mut(|fonts| fonts.layout_job(job))
                    };
                    // `@` mentions: the list's keys are taken before the field sees them.
                    let mention_pick = crate::ui::mention::pre_edit(ui.ctx(), body_id);
                    // A search result or appearance asks for the caret at a place in this note.
                    let reveal = crate::ui::editor::take_caret_request(&mut app.caret_request, ui, id, &rich_body, body_id);
                    let tabbed = crate::ui::editor::tab_keys(ui, body_id, &mut body);
                    let body_output = TextEdit::multiline(&mut body)
                        .id(body_id)
                        .event_filter(crate::ui::editor::tab_event_filter())
                        .layouter(&mut layouter)
                        .font(serif(13.5))
                        .desired_rows(rows.min(40))
                        .desired_width(f32::INFINITY)
                        .frame(Frame::NONE)
                        .hint_text(tr("What did you find, and why does it matter to the story?"))
                        .show(ui);
                    crate::ui::editor::reveal_caret(ui, &body_output, reveal);
                    if body_output.response.changed() || tabbed {
                        rich_body.sync_editor_text(&body, &sheet);
                        let caret = body_output.cursor_range.map(|r| r.primary.index.0);
                        crate::ui::editor::autolink_pasted(ui.ctx(), &mut rich_body, caret);
                        crate::ui::rich_toolbar::after_edit(ui.ctx(), body_id, &mut rich_body, caret);
                        changed = true;
                    }
                    if crate::ui::mention::post_edit(ui.ctx(), body_id, &body_output, &mut rich_body, mention_pick) {
                        body = rich_body.editor_text();
                        changed = true;
                    }
                    crate::ui::editor::remember_selection_anchor(ui.ctx(), body_output.response.id, &body_output.galley, body_output.galley_pos);
                    let fixed = crate::ui::editor::field_spell_menu(
                        ui,
                        checker,
                        spell_on,
                        egui::Id::unique(("spell_menu_research", id)),
                        &body_output,
                        &body,
                        &mut rich_body,
                        &sheet,
                    );
                    if fixed.replaced {
                        // The menu fixed `rich_body`; the buffer must follow, or the
                        // write-back below would put the old word back.
                        body = rich_body.editor_text();
                        changed = true;
                    }
                    crate::ui::editor::apply_field_spell(app, vec![fixed]);
                    paint_rich_images(
                        ui,
                        &body_output.galley,
                        body_output.galley_pos,
                        body_output.response.rect,
                        &rich_body,
                        &body_images,
                        field_text_zoom(),
                    );

                    // ---- Files -----------------------------------------
                    ui.add_space(14.0);
                    hairline(ui);
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        section_label(ui, tr("Files"));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if quiet_button(ui, tr("Add files…")).clicked() {
                                actions.push(Action::AddFiles);
                            }
                            meta_line(
                                ui,
                                &[&if meta.attachments.len() == 1 { tr("1 file").to_string() } else { crate::i18n::trf("{n} files", &[("n", meta.attachments.len().to_string())]) }],
                            );
                        });
                    });
                    ui.add_space(6.0);
                    if !saved {
                        ui.label(
                            RichText::new(tr("Save the project to attach files: they are copied into its folder."))
                                .font(ui_small())
                                .color(MUTED()),
                        );
                    } else if meta.attachments.is_empty() {
                        ui.label(
                            RichText::new(tr("Add files with the button, or drop them on this window. They are copied into the project; nothing leaves this machine."))
                                .font(ui_small())
                                .color(MUTED()),
                        );
                    }
                    if !meta.attachments.is_empty() {
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::splat(8.0);
                            for (name, path) in &files {
                                file_card(ui, id, name, path.as_deref(), &mut actions);
                            }
                        });
                    }

                    // ---- Where it is used -------------------------------
                    if !used_in.is_empty() {
                        ui.add_space(14.0);
                        hairline(ui);
                        ui.add_space(10.0);
                        section_label(ui, tr("Mentioned in"));
                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            for (doc_id, doc_title) in &used_in {
                                if ui
                                    .add(egui::Button::new(RichText::new(doc_title).font(ui_small()).color(INFO())).frame(false))
                                    .on_hover_text(tr("Open this document"))
                                    .clicked()
                                {
                                    actions.push(Action::OpenDoc(doc_id.clone()));
                                }
                            }
                        });
                    }

                    // ---- Delete ----------------------------------------
                    ui.add_space(14.0);
                    hairline(ui);
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if state.confirm_delete.as_deref() == Some(id) {
                            ui.label(RichText::new(tr("Delete this note and its files?")).font(ui_small()).color(DANGER()));
                            if ui.button(tr("Delete")).clicked() {
                                actions.push(Action::Delete);
                            }
                            if ui.button(tr("Keep")).clicked() {
                                state.confirm_delete = None;
                            }
                        } else if quiet_button(ui, tr("Delete note")).clicked() {
                            state.confirm_delete = Some(id.to_string());
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            meta_line(ui, &[tr("It is also in the binder, under Research")]);
                        });
                    });
                });
        });

    if changed {
        rich_body.sync_editor_text(&body, &sheet);
        if let Some(doc) = app.ws.project.document_mut(id) {
            doc.rename(title);
            doc.content = rich_body;
            let meta = doc.research_meta();
            meta.kind = kind;
            meta.source = source;
            doc.touch();
        }
        app.ws.dirty = true;
    }

    for action in actions {
        match action {
            Action::AddFiles => {
                if let Some(paths) = crate::platform::FileDialog::new().set_title(tr("Add files to this note")).pick_files() {
                    for path in paths {
                        attach(app, id, &path);
                    }
                }
            }
            Action::Open(path) => crate::app::open_path(&path),
            Action::Reveal(path) => {
                // The folder the file is in, opened as a folder.
                if let Some(parent) = path.parent() {
                    crate::app::open_folder(parent);
                }
            }
            Action::Remove(name) => {
                let res = app.ws.execute("research.detach", json!({"id": id, "name": name}));
                if !res.ok {
                    app.toast(tr("Could not remove the file"), res.message, ToastKind::Error);
                }
            }
            Action::OpenDoc(doc) => app.open_doc(doc),
            Action::Delete => {
                let res = app.ws.execute("research.delete", json!({"id": id}));
                if !res.ok {
                    app.toast(tr("Could not delete the note"), res.message, ToastKind::Error);
                }
                state.confirm_delete = None;
                app.selected_research = app.ws.project.research_docs().first().map(|d| d.id.clone());
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Files
// ---------------------------------------------------------------------------

const CARD_W: f32 = 168.0;

/// One attached file: a preview (the picture itself, or a frame of a video or
/// the first page of a PDF when the tools to make one are installed, else the
/// file type), its name, size and what you can do with it.
fn file_card(ui: &mut egui::Ui, id: &str, name: &str, path: Option<&std::path::Path>, actions: &mut Vec<Action>) {
    let kind = attachment_kind(name);
    let path = path.map(std::path::Path::to_path_buf);
    let size = path.as_ref().and_then(|p| std::fs::metadata(p).ok()).map(|m| m.len());
    Frame::new()
        .fill(RAISED())
        .stroke(Stroke::new(1.0, BORDER()))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::same(6))
        // The cards sit in a wrapping row, so each one lays itself out top-down.
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.set_width(CARD_W);
                let (area, _) = ui.allocate_exact_size(Vec2::new(CARD_W, 96.0), Sense::hover());
                let preview = path.as_ref().and_then(|p| match kind {
                    "Image" => cached_bytes(ui.ctx(), p),
                    "Video" | "PDF" => thumbnail(ui.ctx(), p, kind),
                    _ => None,
                });
                match (&path, preview) {
                    (Some(path), Some(bytes)) => {
                        let uri = format!("bytes://research/{id}/{name}?v={}", stamp(path));
                        egui::Image::from_bytes(uri, egui::load::Bytes::from(bytes.to_vec()))
                            .fit_to_exact_size(area.size())
                            .maintain_aspect_ratio(true)
                            .corner_radius(4)
                            .paint_at(ui, area);
                    }
                    _ => {
                        ui.painter().rect_filled(area, CornerRadius::same(4), BG());
                        let ext = std::path::Path::new(name)
                            .extension()
                            .and_then(|e| e.to_str())
                            .unwrap_or("file")
                            .to_uppercase();
                        ui.painter().text(area.center(), egui::Align2::CENTER_CENTER, ext, serif(22.0), MUTED());
                    }
                }
                ui.add_space(3.0);
                ui.add(egui::Label::new(RichText::new(name).font(ui_small()).color(TEXT())).truncate());
                let detail = match size {
                    Some(bytes) => crate::i18n::trf("{kind} · {size}", &[("kind", attachment_kind_label(kind)), ("size", human_size(bytes))]),
                    None => crate::i18n::trf("{kind} · missing from the project folder", &[("kind", attachment_kind_label(kind))]),
                };
                ui.add(egui::Label::new(RichText::new(detail).font(mono(8.5)).color(MUTED())).truncate());
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    let link = |text: &str, color: Color32| {
                        egui::Button::new(RichText::new(text).font(ui_small()).color(color)).frame(false)
                    };
                    if let (Some(path), Some(_)) = (&path, size) {
                        if ui.add(link(tr("Open"), INFO())).clicked() {
                            actions.push(Action::Open(path.clone()));
                        }
                        if ui.add(link(tr("Show"), INFO())).on_hover_text(tr("Show in the file manager")).clicked() {
                            actions.push(Action::Reveal(path.clone()));
                        }
                    }
                    if ui.add(link(tr("Remove"), MUTED())).clicked() {
                        actions.push(Action::Remove(name.to_string()));
                    }
                });
            });
        });
}

/// A preview picture for a video or a PDF, made once by a small command-line
/// tool (`ffmpeg`, `pdftoppm`) when one is installed, in the background so the
/// page never waits. `None` while it is being made, and for good when the tool
/// is missing or fails: the card then shows the file type instead.
///
/// The files are the project's own and have already been checked to lie inside
/// it (`Workspace::research_file_path`), the tools run for at most a few
/// seconds, and their output goes to a private temporary folder that is
/// removed afterwards.
fn thumbnail(ctx: &egui::Context, path: &std::path::Path, kind: &str) -> Option<Arc<Vec<u8>>> {
    use std::sync::Mutex;
    type Slot = Arc<Mutex<Option<Option<Arc<Vec<u8>>>>>>;
    let key = egui::Id::unique(("research-thumb", path.display().to_string(), stamp(path)));
    let slot: Slot = ctx.data_mut(|d| d.get_temp_mut_or_insert_with(key, Slot::default).clone());
    let state = slot.lock().ok()?.clone();
    match state {
        Some(done) => done,
        None => {
            let started = ctx.data_mut(|d| {
                let flag = egui::Id::unique(("research-thumb-started", key));
                let first = d.get_temp::<bool>(flag).is_none();
                d.insert_temp(flag, true);
                first
            });
            if started {
                let (path, kind, ctx, slot) = (path.to_path_buf(), kind.to_string(), ctx.clone(), slot.clone());
                std::thread::spawn(move || {
                    let made = make_thumbnail(&path, &kind).map(Arc::new);
                    if let Ok(mut guard) = slot.lock() {
                        *guard = Some(made);
                    }
                    ctx.request_repaint();
                });
            }
            None
        }
    }
}

fn make_thumbnail(path: &std::path::Path, kind: &str) -> Option<Vec<u8>> {
    use std::process::{Command, Stdio};
    let dir = std::env::temp_dir().join(portmanteau_core::new_id("thumb"));
    std::fs::create_dir_all(&dir).ok()?;
    let out = dir.join("t.jpg");
    let mut command = if kind == "Video" {
        let mut c = Command::new("ffmpeg");
        c.args(["-nostdin", "-v", "error", "-y", "-i"])
            .arg(path)
            .args(["-vf", "thumbnail,scale=320:-2", "-frames:v", "1"])
            .arg(&out);
        c
    } else {
        let mut c = Command::new("pdftoppm");
        c.args(["-jpeg", "-singlefile", "-scale-to", "320", "-f", "1", "-l", "1"])
            .arg(path)
            .arg(dir.join("t"));
        c
    };
    let child = command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
    let result = child.ok().and_then(|mut child| {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(8);
        loop {
            match child.try_wait() {
                Ok(Some(status)) => return status.success().then_some(()),
                Ok(None) if std::time::Instant::now() < deadline => std::thread::sleep(std::time::Duration::from_millis(40)),
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return None;
                }
            }
        }
    });
    let bytes = result.and_then(|_| std::fs::read(&out).ok()).filter(|b| !b.is_empty() && b.len() < 4_000_000);
    let _ = std::fs::remove_dir_all(&dir);
    bytes
}

fn stamp(path: &std::path::Path) -> u128 {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_nanos())
}

/// A file's bytes, read once and kept until the file changes.
fn cached_bytes(ctx: &egui::Context, path: &std::path::Path) -> Option<Arc<Vec<u8>>> {
    let key = egui::Id::unique(("research-bytes", path.display().to_string()));
    let version = stamp(path);
    if let Some((cached, bytes)) = ctx.data(|d| d.get_temp::<(u128, Arc<Vec<u8>>)>(key)) {
        if cached == version {
            return Some(bytes);
        }
    }
    let bytes = Arc::new(std::fs::read(path).ok()?);
    ctx.data_mut(|d| d.insert_temp(key, (version, bytes.clone())));
    Some(bytes)
}

pub fn human_size(bytes: u64) -> String {
    match bytes {
        0..=1023 => format!("{bytes} B"),
        1024..=1_048_575 => format!("{:.0} KB", bytes as f64 / 1024.0),
        _ => format!("{:.1} MB", bytes as f64 / 1_048_576.0),
    }
}

pub fn attachment_kind(name: &str) -> &'static str {
    let ext = std::path::Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "png" | "jpg" | "jpeg" | "gif" | "webp" => "Image",
        "mp3" | "wav" | "ogg" | "flac" | "m4a" | "aac" => "Audio",
        "mp4" | "mov" | "mkv" | "webm" | "avi" => "Video",
        "pdf" => "PDF",
        "doc" | "docx" | "rtf" | "txt" | "md" => "Document",
        "html" | "htm" => "Web page",
        _ => "File",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use portmanteau_core::sample;

    #[test]
    fn search_and_kind_filter_narrow_the_list_and_sorts_reorder_it() {
        let project = sample::demo();
        let all = project.research_docs();
        assert!(all.len() >= 4);
        let titles = |notes: &[&Document]| notes.iter().map(|d| d.title.clone()).collect::<Vec<_>>();

        let interviews = visible_notes(all.clone(), "", Some("Interview"), Sort::Binder);
        assert!(!interviews.is_empty() && interviews.iter().all(|d| kind_of(d) == "Interview"));

        // Search reaches the text and the source, not only the title.
        let by_text = visible_notes(all.clone(), "ballast", None, Sort::Binder);
        assert_eq!(titles(&by_text), ["Tide tables, 1987–present"]);
        let by_source = visible_notes(all.clone(), "county records", None, Sort::Binder);
        assert_eq!(titles(&by_source), ["Wreck of the Anna Rose"]);
        assert!(visible_notes(all.clone(), "zzzz-no-such", None, Sort::Binder).is_empty());

        let sorted = titles(&visible_notes(all.clone(), "", None, Sort::Title));
        let mut expected = sorted.clone();
        expected.sort_by_key(|t| t.to_lowercase());
        assert_eq!(sorted, expected);
    }

    #[test]
    fn each_kind_asks_for_its_source_in_its_own_words() {
        let labels: Vec<_> = RESEARCH_KINDS.iter().map(|k| source_label(k).0).collect();
        let mut unique = labels.clone();
        unique.sort();
        unique.dedup();
        assert!(unique.len() >= 5, "kinds read differently: {labels:?}");
        assert_eq!(source_label("Interview").0, "Who, and when");
        assert_eq!(source_label("nonsense").0, "Source");
    }

    #[test]
    fn a_note_is_mentioned_where_the_manuscript_names_it() {
        let mut project = sample::demo();
        let note = project.research_docs().into_iter().find(|d| d.title.starts_with("Wreck")).unwrap().clone();
        assert!(mentioned_in(&project, &note).is_empty());
        let chapter = project.documents.iter().find(|d| d.kind == portmanteau_core::DocKind::Chapter).unwrap().id.clone();
        project.document_mut(&chapter).unwrap().notes =
            portmanteau_core::RichDocument::from_plain_text("Check the wreck of the anna rose before drafting.", "body");
        let found = mentioned_in(&project, &note);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].id, chapter);
        // Research notes never count as mentions, and tiny titles are ignored.
        let mut tiny = note.clone();
        tiny.title = "Tide".into();
        assert!(mentioned_in(&project, &tiny).is_empty());
    }

    #[test]
    fn sizes_read_naturally() {
        assert_eq!(human_size(512), "512 B");
        assert_eq!(human_size(2048), "2 KB");
        assert_eq!(human_size(5 * 1_048_576), "5.0 MB");
    }

    fn research_harness(app: PortmanteauApp) -> (egui_kittest::Harness<'static>, std::rc::Rc<std::cell::RefCell<PortmanteauApp>>) {
        let app = std::rc::Rc::new(std::cell::RefCell::new(app));
        let ui_app = std::rc::Rc::clone(&app);
        let mut themed = false;
        let harness = egui_kittest::Harness::builder()
            .with_size(Vec2::new(1440.0, 930.0))
            .with_accessibility_check(false)
            .allow_missing_glyphs()
            .build_ui(move |ui| {
                if !themed {
                    crate::theme::install(ui.ctx());
                    themed = true;
                    return;
                }
                // The full app publishes the mentionable things every frame.
                crate::ui::mention::publish_targets(ui.ctx(), &ui_app.borrow().ws.project);
                // As in the full app, paste handling runs before the page is drawn.
                paste_attachments(&mut ui_app.borrow_mut(), ui.ctx());
                show(&mut ui_app.borrow_mut(), ui);
            });
        (harness, app)
    }

    #[test]
    fn percent_decoding_never_splits_a_character() {
        assert_eq!(percent_decode("a%20b"), "a b");
        assert_eq!(percent_decode("%e2%82%ac"), "€");
        // A stray % before a multi-byte character used to panic on a string slice.
        assert_eq!(percent_decode("%aé"), "%aé");
        assert_eq!(percent_decode("100%"), "100%");
        assert_eq!(percent_decode("%zz"), "%zz");
    }

    #[test]
    fn pasted_text_naming_files_is_recognised_and_ordinary_text_is_not() {
        let dir = std::env::temp_dir().join(portmanteau_core::new_id("paste-paths"));
        std::fs::create_dir_all(&dir).unwrap();
        let a = dir.join("map one.png");
        let b = dir.join("notes.txt");
        std::fs::write(&a, b"x").unwrap();
        std::fs::write(&b, b"y").unwrap();
        let (a_text, b_text) = (a.display().to_string(), b.display().to_string());
        assert_eq!(pasted_file_paths(&a_text), std::slice::from_ref(&a));
        assert_eq!(pasted_file_paths(&format!("{a_text}\n{b_text}\n")), [a.clone(), b.clone()]);
        assert_eq!(pasted_file_paths(&format!("\"{a_text}\"")), std::slice::from_ref(&a), "quoted, as Windows copies a path");
        assert_eq!(pasted_file_paths(&format!("file://{}", a_text.replace(' ', "%20"))), std::slice::from_ref(&a));
        assert_eq!(pasted_file_paths(&format!("# copy\nfile://localhost{}\n", b_text)), std::slice::from_ref(&b));
        assert!(pasted_file_paths("Meet me at the lighthouse.").is_empty());
        assert!(pasted_file_paths(&format!("{a_text}\nand some words")).is_empty(), "a mixed paste is writing");
        assert!(pasted_file_paths(&dir.join("missing.png").display().to_string()).is_empty());
        assert!(pasted_file_paths("relative/path.png").is_empty());
        assert!(pasted_file_paths(&dir.display().to_string()).is_empty(), "a folder is not a file");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn pasting_a_file_path_in_research_attaches_the_file_instead_of_typing_it() {
        let mut app = PortmanteauApp::new(None);
        let dir = std::env::temp_dir().join(portmanteau_core::new_id("paste-attach"));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("tide table.pdf");
        std::fs::write(&file, b"%PDF-1.4").unwrap();
        app.ws.save(Some(dir.join("book.portmanteau"))).unwrap();
        let (mut harness, app) = research_harness(app);
        harness.run_steps(3);
        let id = app.borrow().selected_research.clone().unwrap();
        let before = app.borrow().ws.project.document(&id).unwrap().content.plain_text();
        harness.input_mut().events.push(egui::Event::Paste(file.display().to_string()));
        harness.run_steps(3);
        let app = app.borrow();
        let doc = app.ws.project.document(&id).unwrap();
        assert!(doc.research.as_ref().unwrap().attachments.iter().any(|a| a == "tide table.pdf"));
        assert_eq!(doc.content.plain_text(), before, "the path was not typed into the note");
        assert!(dir.join("book.portmanteau/assets/research").join(&id).join("tide table.pdf").is_file());
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn pasting_a_file_path_in_an_unsaved_project_asks_to_save_first() {
        let mut app = PortmanteauApp::new(None);
        let dir = std::env::temp_dir().join(portmanteau_core::new_id("paste-unsaved"));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("x.png");
        std::fs::write(&file, b"x").unwrap();
        app.ws.path = None;
        let (mut harness, app) = research_harness(app);
        harness.run_steps(3);
        let id = app.borrow().selected_research.clone().unwrap();
        harness.input_mut().events.push(egui::Event::Paste(file.display().to_string()));
        harness.run_steps(3);
        let app = app.borrow();
        let attachments = app.ws.project.document(&id).unwrap().research.as_ref().map_or(0, |r| r.attachments.len());
        assert_eq!(attachments, 0);
        assert!(
            app.toast.as_ref().is_some_and(|t| t.detail.contains("Save the project")),
            "the save-first message is shown"
        );
        drop(app);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_research_page_lists_the_notes_and_a_filter_chip_narrows_them() {
        use egui_kittest::kittest::Queryable;
        let (mut harness, app) = research_harness(PortmanteauApp::new(None));
        harness.run_steps(4);
        assert!(harness.query_by_label("SOURCEBOOK").is_some());
        assert!(harness.query_by_label_contains("Wreck of the Anna Rose").is_some());
        harness.get_by_label_contains("Interview 1").click();
        harness.run_steps(3);
        assert!(harness.query_by_label_contains("Wreck of the Anna Rose").is_none(), "filtered out");
        assert!(harness.query_by_label_contains("Interview · harbour master").is_some());
        assert!(app.borrow().selected_research.is_some());
    }

    #[test]
    fn an_empty_research_folder_invites_the_first_note() {
        use egui_kittest::kittest::Queryable;
        let mut app = PortmanteauApp::new(None);
        let ids: Vec<String> = app.ws.project.research_docs().iter().map(|d| d.id.clone()).collect();
        for id in ids {
            app.ws.project.delete_document(&id);
        }
        let (mut harness, app) = research_harness(app);
        harness.run_steps(3);
        assert!(harness.query_by_label("No research yet").is_some());
        harness.get_by_label("Add the first note").click();
        harness.run_steps(3);
        assert_eq!(app.borrow().ws.project.research_docs().len(), 1);
    }

    /// Select some text in a note, press Ctrl/Cmd+K, give an address, and the
    /// selection becomes a link in the note itself.
    #[test]
    fn ctrl_k_links_the_selected_text_of_a_research_note() {
        use egui_kittest::kittest::Queryable;
        let (mut harness, app) = research_harness(PortmanteauApp::new(None));
        harness.run_steps(4);
        let id = app.borrow().selected_research.clone().unwrap();
        let body_id = egui::Id::unique(("research_body", id.as_str()));
        // Focus the body, select "Mean low water" (the first 14 characters), then Ctrl/Cmd+K.
        harness.ctx.memory_mut(|m| m.request_focus(body_id));
        let mut state = egui::text_edit::TextEditState::load(&harness.ctx, body_id).unwrap_or_default();
        state.cursor.set_char_range(Some(egui::text::CCursorRange::two(
            egui::text::CCursor::new(0),
            egui::text::CCursor::new(14),
        )));
        state.store(&harness.ctx, body_id);
        harness.run_steps(2);
        harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::K);
        harness.run_steps(3);
        assert!(harness.query_by_label("Address").is_some(), "the link dialog opened");
        // The dialog's address field is the last text box on screen.
        harness.get_all_by_role(egui::accesskit::Role::TextInput).last().expect("address field").type_text("example.org/tides");
        harness.run_steps(2);
        harness.get_by_label("Apply link").click();
        harness.run_steps(3);
        let app = app.borrow();
        let links = app.ws.project.document(&id).unwrap().content.links();
        assert_eq!(links, [(0..14, "https://example.org/tides".to_string())]);
        assert!(app.ws.dirty);
    }

    fn have(tool: &str) -> bool {
        std::process::Command::new(tool)
            .arg("-version")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok()
    }

    #[test]
    fn previews_are_made_when_the_tools_exist_and_never_fail_loudly_when_they_do_not() {
        let dir = std::env::temp_dir().join(portmanteau_core::new_id("thumbs"));
        std::fs::create_dir_all(&dir).unwrap();
        // Garbage that merely has a media name: no preview, no panic, nothing left behind.
        let junk = dir.join("junk.mp4");
        std::fs::write(&junk, b"not a video").unwrap();
        assert!(make_thumbnail(&junk, "Video").is_none());
        let junk_pdf = dir.join("junk.pdf");
        std::fs::write(&junk_pdf, b"not a pdf").unwrap();
        assert!(make_thumbnail(&junk_pdf, "PDF").is_none());

        if have("ffmpeg") {
            let video = dir.join("clip.mp4");
            let made = std::process::Command::new("ffmpeg")
                .args(["-nostdin", "-v", "error", "-y", "-f", "lavfi", "-i", "testsrc=size=160x90:rate=5:duration=1", "-pix_fmt", "yuv420p"])
                .arg(&video)
                .status();
            if made.is_ok_and(|s| s.success()) {
                let jpeg = make_thumbnail(&video, "Video").expect("a frame of the video");
                assert!(jpeg.starts_with(&[0xFF, 0xD8]), "a JPEG");
            }
        }
        if have("pdftoppm") {
            let project = portmanteau_core::sample::demo();
            let settings = project.settings_for(portmanteau_core::ExportKind::Pdf);
            let pdf = dir.join("note.pdf");
            std::fs::write(&pdf, portmanteau_export::pdf_manuscript(&project, &settings)).unwrap();
            let jpeg = make_thumbnail(&pdf, "PDF").expect("the first page");
            assert!(jpeg.starts_with(&[0xFF, 0xD8]), "a JPEG");
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The fixed bar formats the selection in the note itself, and a Bold press
    /// with only a caret formats the text typed next.
    #[test]
    fn the_fixed_toolbar_formats_the_selection_of_a_research_note() {
        use egui_kittest::kittest::Queryable;
        let (mut harness, app) = research_harness(PortmanteauApp::new(None));
        harness.run_steps(4);
        let id = app.borrow().selected_research.clone().unwrap();
        let body_id = egui::Id::unique(("research_body", id.as_str()));
        harness.ctx.memory_mut(|m| m.request_focus(body_id));
        let mut state = egui::text_edit::TextEditState::load(&harness.ctx, body_id).unwrap_or_default();
        state.cursor.set_char_range(Some(egui::text::CCursorRange::two(
            egui::text::CCursor::new(0),
            egui::text::CCursor::new(4),
        )));
        state.store(&harness.ctx, body_id);
        harness.run_steps(2);
        harness.get_by_label("I").click();
        harness.run_steps(3);
        let marks = app.borrow().ws.project.document(&id).unwrap().content.marks_in(0..4);
        assert_eq!(marks, [portmanteau_core::InlineMark::Italic]);
        assert!(app.borrow().ws.dirty);
    }

    /// Choosing a correction in the right-click spelling menu of a research note
    /// changes the note (the write-back used to put the old word back).
    #[test]
    fn a_spelling_correction_in_a_research_note_is_applied() {
        use egui_kittest::kittest::{NodeT, Queryable};
        let mut app = PortmanteauApp::new(None);
        app.settings.spellcheck = true;
        let id = app.ws.project.research_docs()[0].id.clone();
        app.ws.project.document_mut(&id).unwrap().content = portmanteau_core::RichDocument::from_plain_text("wrekk", "style:body");
        app.selected_research = Some(id.clone());
        let (mut harness, app) = research_harness(app);
        harness.run_steps(4);
        let field = harness.get_all_by_value("wrekk").into_iter().find(|n| n.accesskit_node().role() != egui::accesskit::Role::TextRun).expect("the note field");
        let rect = field.rect();
        harness.ctx.input_mut(|_| {});
        let pos = rect.min + Vec2::new(12.0, 8.0);
        harness.event(egui::Event::PointerMoved(pos));
        harness.event(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Secondary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        });
        harness.event(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Secondary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        });
        harness.run_steps(4);
        let suggestion = harness.get_by_label_contains("wreck");
        suggestion.click();
        harness.run_steps(4);
        let text = app.borrow().ws.project.document(&id).unwrap().content.plain_text();
        assert_eq!(text, "wreck");
    }

    /// Type @, pick a name from the list that appears, and the text becomes a
    /// link to that database item.
    #[test]
    fn an_at_mention_in_a_research_note_becomes_a_link_to_the_item() {
        use egui_kittest::kittest::Queryable;
        let (mut harness, app) = research_harness(PortmanteauApp::new(None));
        harness.run_steps(4);
        let id = app.borrow().selected_research.clone().unwrap();
        let mara = app.borrow().ws.project.items.iter().find(|i| i.title == "Mara Venn").unwrap().id.clone();
        let body_id = egui::Id::unique(("research_body", id.as_str()));
        // Put the caret at the very end of the note and type "@Ma".
        let end = app.borrow().ws.project.document(&id).unwrap().content.char_count();
        let newlines_before = app.borrow().ws.project.document(&id).unwrap().content.plain_text().matches('\n').count();
        harness.ctx.memory_mut(|m| m.request_focus(body_id));
        let mut state = egui::text_edit::TextEditState::load(&harness.ctx, body_id).unwrap_or_default();
        state.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(end))));
        state.store(&harness.ctx, body_id);
        harness.run_steps(2);
        harness.event(egui::Event::Text(" @Ma".into()));
        harness.run_steps(4);
        assert!(harness.query_by_label_contains("Mara Venn · Character").is_some(), "the list is showing");
        harness.key_press(egui::Key::Enter);
        harness.run_steps(4);
        let app_ref = app.borrow();
        let content = &app_ref.ws.project.document(&id).unwrap().content;
        assert!(content.plain_text().ends_with(" Mara Venn"), "{:?}", content.plain_text());
        let links = content.links();
        assert_eq!(links.last().map(|(_, l)| l.as_str()), Some(format!("item:{mara}").as_str()));
        assert_eq!(content.plain_text().matches('\n').count(), newlines_before, "Enter chose the name; it did not start a new line");
        assert!(harness.query_by_label_contains("Mara Venn · Character").is_none(), "the list closed");
    }
}
