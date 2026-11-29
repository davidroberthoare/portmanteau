//! The non-writing workspaces: corkboard, outline, research, database,
//! version history, compilation and the command desk.

pub mod agent;
pub mod appearance;
pub mod appearance_preview;
pub mod database;
pub mod compile;
pub mod corkboard;
pub mod history;
pub mod outline;
pub mod project;
pub mod research;
pub mod search;
pub mod settings;

use eframe::egui::{
    self, Align, CornerRadius, Frame, Layout, Margin, RichText, ScrollArea,
    Stroke, TextEdit, Vec2,
};
use portmanteau_core::{
    Alignment, CompileType, CustomStyle, ElementStyle, ElementStyles, ExportSettings, Project,
    StyleSheet,
};

use crate::app::{PortmanteauApp, View};
use crate::theme::*;
use crate::i18n::tr;
use crate::ui::preview::{manuscript_layout, paint_page};

pub fn show(app: &mut PortmanteauApp, ui: &mut egui::Ui) {
    match app.view {
        View::Corkboard => corkboard::show(app, ui),
        View::Outline => outline::show(app, ui),
        View::Research => research::show(app, ui),
        View::Search => search::show(app, ui),
        View::Database => database::show(app, ui),
        View::History => history::show(app, ui),
        View::Project => project::show(app, ui),
        View::Compile => compile::show(app, ui),
        View::Agent => agent::show(app, ui),
        View::Settings => settings::show(app, ui),
        View::Write => {}
    }
}

/// Shared page header with a kicker, a large title, supporting copy and an
/// optional right-hand action area.
pub fn page_head<R>(
    ui: &mut egui::Ui,
    kicker: &str,
    title: &str,
    subtitle: &str,
    right: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let mut result = None;
    Frame::new()
        .fill(BG())
        .inner_margin(Margin {
            left: 26,
            right: 26,
            top: 20,
            bottom: 15,
        })
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(kicker.to_uppercase())
                            .font(ui_small())
                            .color(ACCENT())
                            .extra_letter_spacing(1.5),
                    );
                    ui.add_space(2.0);
                    ui.label(RichText::new(title).font(serif(26.0)).color(TEXT()));
                    ui.add_space(2.0);
                    ui.label(RichText::new(subtitle).font(ui_body()).color(MUTED()));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    result = Some(right(ui));
                });
            });
        });
    hairline(ui);
    result.unwrap()
}

pub fn content_frame() -> Frame {
    Frame::new().inner_margin(Margin {
        left: 26,
        right: 26,
        top: 18,
        bottom: 12,
    })
}

pub fn primary_button(ui: &mut egui::Ui, text: &str) -> egui::Response {
    ui.add(
        egui::Button::new(
            RichText::new(text)
                .font(ui_body())
                .color(ON_ACCENT()),
        )
        .fill(ACCENT())
        .corner_radius(CornerRadius::same(6))
        .min_size(Vec2::new(0.0, 29.0)),
    )
}

pub fn quiet_button(ui: &mut egui::Ui, text: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(text).font(ui_body()).color(MUTED()))
            .fill(RAISED())
            .stroke(Stroke::new(1.0, BORDER()))
            .corner_radius(CornerRadius::same(5))
            .min_size(Vec2::new(0.0, 26.0)),
    )
}

/// A small metadata line used at the foot of cards and rows.
pub fn meta_line(ui: &mut egui::Ui, parts: &[&str]) {
    let text = parts
        .iter()
        .filter(|s| !s.is_empty())
        .copied()
        .collect::<Vec<_>>()
        .join("  ·  ");
    ui.label(RichText::new(text).font(ui_small()).color(MUTED()));
}

const TITLE_PAGE_ELEMENTS: [(&str, &str); 3] = [
    ("Title page title", "title_page_title"),
    ("Title page subtitle", "title_page_subtitle"),
    ("Title page author", "title_page_author"),
];

const PROSE_ELEMENTS: [(&str, &str); 3] = [
    ("Chapter heading", "chapter_heading"),
    ("Body", "body"),
    ("General", "general"),
];

/// Every built-in element in editor order, paired with its display label.
/// The Display preview picker and the count in its header read this list.
pub const BUILTIN_ELEMENTS: [(&str, &str); 18] = [
    ("title_page_title", "Title page title"),
    ("title_page_subtitle", "Title page subtitle"),
    ("title_page_author", "Title page author"),
    ("chapter_heading", "Chapter heading"),
    ("body", "Body"),
    ("scene_heading", "Scene heading"),
    ("action", "Action"),
    ("character", "Character"),
    ("parenthetical", "Parenthetical"),
    ("dialogue", "Dialogue"),
    ("transition", "Transition"),
    ("act", "Act"),
    ("scene", "Scene"),
    ("stage_direction", "Stage direction"),
    ("general", "General"),
    ("extension", "Extension"),
    ("intercut", "Intercut"),
    ("subheading", "Subheading"),
];

/// The displayed name of a built-in element (the tables above keep the
/// stored keys and English names; this is what the writer reads).
pub fn element_label(key: &str) -> String {
    match key {
        "title_page_title" => tr("Title page title").to_string(),
        "title_page_subtitle" => tr("Title page subtitle").to_string(),
        "title_page_author" => tr("Title page author").to_string(),
        "chapter_heading" => tr("Chapter heading").to_string(),
        "body" => tr("Body").to_string(),
        "scene_heading" => tr("Scene heading").to_string(),
        "action" => tr("Action").to_string(),
        "character" => tr("Character").to_string(),
        "parenthetical" => tr("Parenthetical").to_string(),
        "dialogue" => tr("Dialogue").to_string(),
        "transition" => tr("Transition").to_string(),
        "act" => tr("Act").to_string(),
        "scene" => tr("Scene").to_string(),
        "stage_direction" => tr("Stage direction").to_string(),
        "general" => tr("General").to_string(),
        "extension" => tr("Extension").to_string(),
        "intercut" => tr("Intercut").to_string(),
        "subheading" => tr("Subheading").to_string(),
        other => crate::i18n::tr_dyn(other),
    }
}

/// Families offered by the style editor. A project may still hold a custom
/// family; the dropdown shows it instead of silently resetting it.
pub const FONT_FAMILIES: [&str; 8] = [
    "Liberation Serif",
    "Liberation Sans",
    "Liberation Mono",
    "Courier New",
    "Times New Roman",
    "Helvetica",
    "Georgia",
    "DejaVu Sans",
];

/// The built-in elements that make sense for one kind of manuscript, in the
/// order a writer thinks of them.
pub fn elements_for(kind: CompileType) -> Vec<(&'static str, &'static str)> {
    const TITLE: [(&str, &str); 3] = TITLE_PAGE_ELEMENTS;
    let mut list: Vec<(&str, &str)> = TITLE.to_vec();
    let rest: &[(&str, &str)] = match kind {
        CompileType::Prose => &PROSE_ELEMENTS,
        CompileType::Screenplay => &[
            ("Scene heading", "scene_heading"),
            ("Action", "action"),
            ("Character", "character"),
            ("Parenthetical", "parenthetical"),
            ("Dialogue", "dialogue"),
            ("Transition", "transition"),
            ("Extension", "extension"),
            ("Intercut", "intercut"),
            ("Subheading", "subheading"),
        ],
        CompileType::TvScript => &[
            ("Act", "act"),
            ("Scene heading", "scene_heading"),
            ("Action", "action"),
            ("Character", "character"),
            ("Parenthetical", "parenthetical"),
            ("Dialogue", "dialogue"),
            ("Transition", "transition"),
            ("Extension", "extension"),
            ("Intercut", "intercut"),
            ("Subheading", "subheading"),
        ],
        CompileType::StagePlay => &[
            ("Act", "act"),
            ("Scene", "scene"),
            ("Character", "character"),
            ("Parenthetical", "parenthetical"),
            ("Dialogue", "dialogue"),
            ("Stage direction", "stage_direction"),
        ],
    };
    list.extend_from_slice(rest);
    list
}

/// The one style editor: pick the kind of manuscript, pick a style (title page
/// parts, headings, body, character cues, then the writer's own styles), and
/// edit it in a single form. Used by Compile (per output format) and by the
/// Settings defaults. `scope` keeps each use's picks apart. Returns true when
/// any style changed.
#[allow(deprecated)]
pub fn style_editor(
    ui: &mut egui::Ui,
    styles: &mut ElementStyles,
    scope: &str,
    default_type: CompileType,
    mut sheets: Option<&mut [StyleSheet]>,
    full_look: bool,
) -> bool {
    // Custom styles belong to a kind of manuscript through the style sheets
    // (an imported style lives in its document's sheet); one no sheet knows
    // yet (just made here) shows everywhere.
    let custom_names: Vec<(String, Option<Vec<String>>)> = match sheets.as_deref() {
        Some(sheets) => styles
            .custom
            .iter()
            .map(|custom| {
                let homes: Vec<String> = sheets
                    .iter()
                    .filter(|sheet| sheet.styles.iter().any(|style| style.name == custom.name))
                    .map(|sheet| sheet.id.clone())
                    .collect();
                (custom.name.clone(), if homes.is_empty() { None } else { Some(homes) })
            })
            .collect(),
        None => Vec::new(),
    };
    let custom_shown = |kind: CompileType, index: usize| -> bool {
        match custom_names.get(index) {
            Some((_, Some(homes))) => homes.iter().any(|home| home == sheet_id_for(kind)),
            _ => true,
        }
    };
    let id = egui::Id::new(("style_editor_pick", scope));
    let (mut kind, mut key): (CompileType, String) = ui
        .data_mut(|d| d.get_temp(id))
        .unwrap_or((default_type, "body".to_owned()));
    let mut changed = false;
    let builtin = elements_for(kind);
    let valid = builtin.iter().any(|(_, k)| *k == key)
        || key
            .strip_prefix("custom:")
            .and_then(|i| i.parse::<usize>().ok())
            .is_some_and(|i| i < styles.custom.len());
    if !valid {
        key = builtin
            .iter()
            .find(|(_, k)| *k == "body" || *k == "action")
            .or(builtin.first())
            .map(|(_, k)| (*k).to_owned())
            .unwrap_or_default();
    }

    ui.horizontal(|ui| {
        ui.label(RichText::new(tr("Type")).font(ui_small()).color(MUTED()));
        egui::ComboBox::from_id_salt(("style_type", scope))
            .selected_text(RichText::new(crate::i18n::tr_dyn(kind.label())).font(ui_small()))
            .width(150.0)
            .show_ui(ui, |ui| {
                for t in CompileType::all() {
                    ui.selectable_value(&mut kind, t, crate::i18n::tr_dyn(t.label()));
                }
            });
    });
    ui.add_space(3.0);
    let current_label = match key.strip_prefix("custom:").and_then(|i| i.parse::<usize>().ok()) {
        Some(i) => styles.custom.get(i).map(|c| c.name.clone()).unwrap_or_default(),
        None => elements_for(kind)
            .iter()
            .find(|(_, k)| *k == key)
            .map(|(_, k)| element_label(k))
            .unwrap_or_default(),
    };
    ui.horizontal(|ui| {
        ui.label(RichText::new(tr("Style")).font(ui_small()).color(MUTED()));
        egui::ComboBox::from_id_salt(("style_pick", scope))
            .selected_text(RichText::new(current_label).font(ui_small()))
            .width(200.0)
            .show_ui(ui, |ui| {
                for (_, k) in elements_for(kind) {
                    ui.selectable_value(&mut key, k.to_owned(), element_label(k));
                }
                if (0..styles.custom.len()).any(|i| custom_shown(kind, i)) {
                    ui.separator();
                }
                for (i, custom) in styles.custom.iter().enumerate() {
                    if custom_shown(kind, i) {
                        ui.selectable_value(&mut key, format!("custom:{i}"), &custom.name);
                    }
                }
            });
        // A new style belongs in the style sheets (the editors' drop-down reads
        // them), so a format, which has none of its own, cannot make one.
        if sheets.is_some() && quiet_button(ui, tr("New style")).clicked() {
            let mut name = tr("New style").to_string();
            let mut n = 2;
            while styles.custom.iter().any(|c| c.name == name) || styles.element(&name).is_some() {
                name = crate::i18n::trf("New style {n}", &[("n", n.to_string())]);
                n += 1;
            }
            // Into the sheet of this kind of manuscript too, so the editor lists it.
            if let Some(sheet) = sheets
                .as_deref_mut()
                .and_then(|sheets| sheets.iter_mut().find(|sheet| sheet.id == sheet_id_for(kind)))
            {
                let slug: String = name
                    .to_lowercase()
                    .chars()
                    .map(|c| if c.is_alphanumeric() { c } else { '-' })
                    .collect();
                let mut id = slug.clone();
                let mut n = 2;
                while sheet.styles.iter().any(|style| style.id == id) {
                    id = format!("{slug}-{n}");
                    n += 1;
                }
                sheet.styles.push(portmanteau_core::ParagraphStyle {
                    id,
                    name: name.clone(),
                    format: ElementStyle::default(),
                    semantic_kind: None,
                    next_style: None,
                });
            }
            styles.custom.push(CustomStyle {
                name,
                style: ElementStyle::default(),
            });
            key = format!("custom:{}", styles.custom.len() - 1);
            changed = true;
        }
    });
    ui.add_space(6.0);

    let custom_index = key.strip_prefix("custom:").and_then(|i| i.parse::<usize>().ok());
    match custom_index {
        Some(index) if index < styles.custom.len() => {
            let mut remove = false;
            let mut draft = styles.custom[index].clone();
            let mut row = false;
            ui.horizontal(|ui| {
                ui.label(RichText::new(tr("Name")).font(ui_small()).color(MUTED()));
                row |= ui
                    .add(TextEdit::singleline(&mut draft.name).font(ui_small()).desired_width(170.0))
                    .changed();
                // A format only borrows the project's styles; they are removed in Settings.
                if sheets.is_some()
                    && ui
                        .add(egui::Button::new(RichText::new(tr("Remove")).font(ui_small()).color(DANGER())))
                        .clicked()
                {
                    remove = true;
                }
            });
            ui.add_space(4.0);
            row |= element_row(ui, &format!("{scope}_custom_{index}"), tr("Paragraph"), &mut draft.style, full_look);
            if remove {
                let name = styles.custom[index].name.clone();
                styles.custom.remove(index);
                // Gone from the project's style sheets too (and so from the
                // drop-down of every document); paragraphs that used it fall
                // back to the sheet's default when the caller repairs them.
                if let Some(sheets) = sheets.as_deref_mut() {
                    for sheet in sheets.iter_mut() {
                        sheet.styles.retain(|style| style.name != name || style.semantic_kind.is_some());
                    }
                }
                key = "body".into();
                changed = true;
            } else if row {
                let old_name = styles.custom[index].name.clone();
                if draft.name != old_name {
                    if let Some(sheets) = sheets.as_deref_mut() {
                        for style in sheets.iter_mut().flat_map(|sheet| sheet.styles.iter_mut()) {
                            if style.name == old_name && style.semantic_kind.is_none() {
                                style.name = draft.name.clone();
                            }
                        }
                    }
                }
                styles.custom[index] = draft;
                changed = true;
            }
        }
        _ => {
            let label = elements_for(kind)
                .iter()
                .find(|(_, k)| *k == key)
                .map(|(_, k)| element_label(k))
                .unwrap_or_else(|| tr("Style").to_string());
            // TV and stage have a look of their own, kept in their style
            // sheets rather than in the shared element styles.
            let own_sheet_style = sheets.as_deref_mut().and_then(|sheets| {
                let sheet = sheets.iter_mut().find(|sheet| {
                    StyleSheet::is_independent_script_sheet(&sheet.id) && sheet.id == sheet_id_for(kind)
                })?;
                let wanted = key.replace('_', "-");
                sheet.styles.iter_mut().find(|style| style.id == wanted)
            });
            if let Some(style) = own_sheet_style {
                let mut draft = style.format.clone();
                if element_row(ui, &format!("{scope}_{key}_{}", kind.label()), &label, &mut draft, full_look) {
                    style.format = draft;
                    changed = true;
                }
            } else if let Some(mut draft) = styles.element_mut(&key).cloned() {
                if element_row(ui, &format!("{scope}_{key}"), &label, &mut draft, full_look) {
                    if let Some(target) = styles.element_mut(&key) {
                        *target = draft;
                        changed = true;
                    }
                }
            }
        }
    }
    // Writing behaviour (Settings only): Enter -> next style, display uppercase,
    // and the page margins of a script format. They live in the style sheet of
    // this kind of manuscript, next to the element's look.
    if let Some(sheets) = sheets {
        let sheet_id = sheet_id_for(kind);
        if let Some(sheet) = sheets.iter_mut().find(|sheet| sheet.id == sheet_id) {
            let wanted_name = key
                .strip_prefix("custom:")
                .and_then(|i| i.parse::<usize>().ok())
                .and_then(|i| styles.custom.get(i))
                .map(|custom| custom.name.clone());
            let wanted_id = key.replace('_', "-");
            let found = sheet.styles.iter().position(|style| match &wanted_name {
                Some(name) => style.name == *name,
                None => style.id == wanted_id,
            });
            if let Some(index) = found {
                changed |= writing_behaviour_row(ui, sheet_id, sheet, index);
            }
            if sheet.medium.is_script() {
                changed |= page_margins_row(ui, sheet);
            }
        }
    }
    ui.data_mut(|d| d.insert_temp(id, (kind, key)));
    changed
}

fn font_combo(ui: &mut egui::Ui, key: &str, element: &mut ElementStyle) -> bool {
    let mut changed = false;
    let mut font = element.font.clone();
    let selected = if font.trim().is_empty() {
        tr("(inherit)").to_string()
    } else {
        font.clone()
    };
    egui::ComboBox::from_id_salt(("style_font", key))
        .selected_text(RichText::new(selected).font(ui_small()).color(TEXT()))
        .width(150.0)
        .show_ui(ui, |ui| {
            if ui
                .selectable_value(&mut font, String::new(), tr("(inherit)"))
                .changed()
            {
                changed = true;
            }
            if !font.trim().is_empty() && !FONT_FAMILIES.contains(&font.as_str()) {
                let custom = font.clone();
                if ui
                    .selectable_value(&mut font, custom.clone(), crate::i18n::trf("{font} (custom)", &[("font", custom.clone())]))
                    .changed()
                {
                    changed = true;
                }
            }
            for family in FONT_FAMILIES {
                if ui
                    .selectable_value(&mut font, family.to_string(), family)
                    .changed()
                {
                    changed = true;
                }
            }
        });
    if font != element.font {
        element.font = font;
        changed = true;
    }
    changed
}

fn align_combo(ui: &mut egui::Ui, key: &str, element: &mut ElementStyle) -> bool {
    let mut changed = false;
    let mut align = element.align;
    egui::ComboBox::from_id_salt(("style_align", key))
        .selected_text(RichText::new(crate::i18n::tr_dyn(align.label())).font(ui_small()).color(TEXT()))
        .width(74.0)
        .show_ui(ui, |ui| {
            for option in Alignment::all() {
                if ui
                    .selectable_value(&mut align, option, crate::i18n::tr_dyn(option.label()))
                    .changed()
                {
                    changed = true;
                }
            }
        });
    if align != element.align {
        element.align = align;
        changed = true;
    }
    changed
}

fn element_row(
    ui: &mut egui::Ui,
    key: &str,
    label: &str,
    element: &mut ElementStyle,
    full_look: bool,
) -> bool {
    let mut changed = false;
    if !full_look {
        // A plain-text format has no fonts or page: only capitals carry over.
        Frame::new()
            .fill(RAISED())
            .stroke(Stroke::new(1.0, BORDER()))
            .corner_radius(CornerRadius::same(5))
            .inner_margin(Margin::symmetric(10, 7))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new(label).font(ui_small()).color(TEXT()));
                ui.label(
                    RichText::new(tr("This format is plain text: only All caps applies. Fonts, sizes and spacing are for PDF, EPUB, HTML and DOCX."))
                        .font(ui_small())
                        .color(MUTED()),
                );
                changed |= ui.checkbox(&mut element.uppercase, tr("All caps")).changed();
            });
        return changed;
    }
    Frame::new()
        .fill(RAISED())
        .stroke(Stroke::new(1.0, BORDER()))
        .corner_radius(CornerRadius::same(5))
        .inner_margin(Margin::symmetric(10, 7))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(label).font(ui_small()).color(TEXT()));
            ui.add_space(4.0);
            egui::Grid::new(("style_grid", key))
                .num_columns(4)
                .spacing([8.0, 5.0])
                .show(ui, |ui| {
                    grid_label(ui, tr("Font"));
                    changed |= font_combo(ui, key, element);
                    grid_label(ui, tr("Size"));
                    changed |= grid_drag(ui, &mut element.size, 0.1, 4.0..=72.0, " pt");
                    ui.end_row();

                    grid_label(ui, tr("Leading"));
                    changed |= grid_drag(ui, &mut element.leading, 0.02, 0.5..=3.0, "×");
                    grid_label(ui, tr("Align"));
                    changed |= align_combo(ui, key, element);
                    ui.end_row();

                    grid_label(ui, tr("Indent"));
                    changed |= grid_drag(ui, &mut element.indent, 0.5, 0.0..=800.0, " pt");
                    grid_label(ui, tr("First line"));
                    changed |=
                        grid_drag(ui, &mut element.first_line_indent, 0.5, 0.0..=800.0, " pt");
                    ui.end_row();

                    grid_label(ui, tr("Right"));
                    changed |=
                        grid_drag(ui, &mut element.right_indent, 0.5, 0.0..=800.0, " pt");
                    grid_label(ui, tr("Before"));
                    changed |= grid_drag(ui, &mut element.before, 0.5, 0.0..=800.0, " pt");
                    ui.end_row();

                    grid_label(ui, tr("After"));
                    changed |= grid_drag(ui, &mut element.after, 0.5, 0.0..=800.0, " pt");
                    grid_label(ui, tr("All caps"));
                    changed |= ui.checkbox(&mut element.uppercase, "").changed();
                    ui.end_row();

                    grid_label(ui, tr("Bold"));
                    changed |= ui.checkbox(&mut element.bold, "").changed();
                    grid_label(ui, tr("Italic"));
                    changed |= ui.checkbox(&mut element.italic, "").changed();
                    ui.end_row();

                    grid_label(ui, tr("Underline"));
                    changed |= ui.checkbox(&mut element.underline, "").changed();
                    grid_label(ui, tr("Strikethrough"));
                    changed |= ui.checkbox(&mut element.strikethrough, "").changed();
                    ui.end_row();
                });
        });
    changed
}

fn grid_label(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).font(ui_small()).color(MUTED()));
}

fn grid_drag(
    ui: &mut egui::Ui,
    value: &mut f32,
    speed: f64,
    range: std::ops::RangeInclusive<f32>,
    suffix: &str,
) -> bool {
    ui.add(
        egui::DragValue::new(value)
            .speed(speed)
            .range(range)
            .suffix(suffix),
    )
    .changed()
}

/// The style sheet that describes one kind of manuscript.
fn sheet_id_for(kind: CompileType) -> &'static str {
    match kind {
        CompileType::Prose => "prose",
        CompileType::Screenplay => "film-screenplay",
        CompileType::TvScript => "tv-script",
        CompileType::StagePlay => "stage-play",
    }
}

/// The writing behaviour of one element in a style sheet: what Enter starts
/// next, and whether the editor shows it in capitals. Belongs to the element
/// being edited in [`style_editor`]; the export formats do not read these
/// from Compile.
fn writing_behaviour_row(ui: &mut egui::Ui, sheet_id: &str, sheet: &mut StyleSheet, style_index: usize) -> bool {
    let mut changed = false;
    let options: Vec<(String, String)> =
        sheet.styles.iter().map(|style| (style.id.clone(), style.name.clone())).collect();
    let style = &mut sheet.styles[style_index];
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new(tr("Enter →")).font(ui_small()).color(MUTED()));
        egui::ComboBox::from_id_salt(("next_style", sheet_id, style.id.as_str()))
            .selected_text(
                style
                    .next_style
                    .as_deref()
                    .and_then(|id| options.iter().find(|(key, _)| key == id))
                    .map(|(_, name)| name.clone())
                    .unwrap_or_else(|| tr("Repeat current").to_string()),
            )
            .show_ui(ui, |ui| {
                changed |= ui.selectable_value(&mut style.next_style, None, tr("Repeat current")).changed();
                for (id, name) in &options {
                    changed |= ui.selectable_value(&mut style.next_style, Some(id.clone()), name).changed();
                }
            });
    });
    changed
}

/// Page margins of a script style sheet, in inches.
fn page_margins_row(ui: &mut egui::Ui, sheet: &mut StyleSheet) -> bool {
    let mut changed = false;
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new(tr("Page margins")).font(ui_small()).color(MUTED()));
        for (label, field) in [
            (tr("Left"), &mut sheet.margins.left),
            (tr("Right"), &mut sheet.margins.right),
            (tr("Top"), &mut sheet.margins.top),
            (tr("Bottom"), &mut sheet.margins.bottom),
        ] {
            ui.label(RichText::new(label).font(ui_small()).color(MUTED()));
            let mut inches = *field / 72.0;
            if ui
                .add(egui::DragValue::new(&mut inches).speed(0.05).range(0.25..=3.0).suffix("\""))
                .changed()
            {
                *field = inches * 72.0;
                changed = true;
            }
        }
    });
    changed
}

/// A live single-page "print preview" of the compiled manuscript, with
/// `‹ Prev` / page count / `Next ›` and a section picker. Shared by the Compile
/// screen and Settings → Display.
///
/// The pages are the PDF writer's own layout (see `crate::ui::preview`), so the
/// page count and every line break match the exported PDF. `page` is the
/// caller's current 0-based page cursor; it is clamped when the page count
/// shrinks and moved when the section picker changes. `slot` names the cached
/// layout so two previews on screen never share one.
pub fn manuscript_preview_navigator(
    project: &Project,
    settings: &ExportSettings,
    page: &mut usize,
    max_height: f32,
    slot: &'static str,
    ui: &mut egui::Ui,
) {
    let layout = manuscript_layout(ui, project, settings, slot);
    let total = layout.page_count().max(1);
    if *page >= total {
        *page = total - 1;
    }
    let sections: Vec<(String, usize)> = if layout.sections.is_empty() {
        vec![(tr("Manuscript").to_string(), 0)]
    } else {
        layout
            .sections
            .iter()
            .map(|section| (crate::i18n::tr_dyn(&section.label), section.start_page))
            .collect()
    };
    let starts: Vec<usize> = sections.iter().map(|(_, start)| *start).collect();

    Frame::new()
        .fill(BG())
        .stroke(Stroke::new(1.0, BORDER()))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                section_label(ui, tr("Live preview"));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let pages = if total == 1 { tr("1 page").to_string() } else { crate::i18n::trf("{n} pages", &[("n", total.to_string())]) };
                    meta_line(ui, &[&pages]);
                });
            });
            ui.label(
                RichText::new(tr("The exported PDF's own pages, from your compile settings"))
                    .font(ui_small())
                    .color(MUTED()),
            );
            ui.add_space(8.0);

            // ---- Page and section navigation ----------------------------
            ui.horizontal(|ui| {
                let can_prev = *page > 0;
                let prev = ui.add_enabled(
                    can_prev,
                    egui::Button::new(
                        RichText::new(tr("‹ Prev"))
                            .font(ui_body())
                            .color(if can_prev { TEXT() } else { MUTED() }),
                    )
                    .corner_radius(CornerRadius::same(5)),
                );
                if prev.clicked() {
                    *page -= 1;
                }

                ui.label(
                    RichText::new(crate::i18n::trf("Page {page} of {total}", &[("page", (*page + 1).to_string()), ("total", total.to_string())]))
                        .font(ui_small())
                        .color(MUTED()),
                );

                let can_next = *page + 1 < total;
                let next = ui.add_enabled(
                    can_next,
                    egui::Button::new(
                        RichText::new(tr("Next ›"))
                            .font(ui_body())
                            .color(if can_next { TEXT() } else { MUTED() }),
                    )
                    .corner_radius(CornerRadius::same(5)),
                );
                if next.clicked() {
                    *page += 1;
                }

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let current = section_for_page(&starts, *page);
                    let mut chosen = current;
                    egui::ComboBox::from_id_salt("preview_section")
                        .selected_text(
                            RichText::new(sections[current].0.as_str())
                                .font(ui_small())
                                .color(TEXT()),
                        )
                        .width(170.0)
                        .show_ui(ui, |ui| {
                            for (index, (label, start)) in sections.iter().enumerate() {
                                let label = crate::i18n::trf("{section}  ·  page {page}", &[("section", label.clone()), ("page", (start + 1).to_string())]);
                                ui.selectable_value(&mut chosen, index, label);
                            }
                        });
                    if chosen != current {
                        *page = starts.get(chosen).copied().unwrap_or(0).min(total - 1);
                    }
                    ui.label(RichText::new(tr("Section")).font(ui_small()).color(MUTED()));
                });
            });
            ui.add_space(10.0);

            // Scale the page down so a whole page fits the column, both
            // across and down; the header, navigation and footer take the rest.
            let chrome_height = 190.0;
            let page_height_budget = (max_height - chrome_height).max(240.0);
            let width_budget = (ui.available_width() - 8.0).max(160.0);
            ScrollArea::horizontal()
                .id_salt("preview_page")
                .auto_shrink([false, false])
                .max_height(page_height_budget + 12.0)
                .show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        let scale = (width_budget / layout.width.max(1.0))
                            .min(page_height_budget / layout.height.max(1.0))
                            .clamp(0.2, 2.0);
                        paint_page(ui, &layout, *page, scale);
                    });
                });
        });
}

/// Which section contains `page`, from the section start pages. The last
/// section that starts at or before the page wins.
fn section_for_page(starts: &[usize], page: usize) -> usize {
    starts
        .iter()
        .enumerate()
        .rev()
        .find(|(_, start)| **start <= page)
        .map(|(index, _)| index)
        .unwrap_or(0)
}
