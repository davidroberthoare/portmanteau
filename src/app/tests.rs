//! Headless tests of the app shell (menus, modals, shortcuts, recovery, pinning).

use super::*;
use eframe::egui::accesskit::Role;
use eframe::egui::{Event, Rect};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use std::cell::RefCell;
use std::rc::Rc;

/// The real app window: 1440x930.
const SHELL: Vec2 = Vec2::new(1440.0, 930.0);

/// The editor column sits between the 62 px rail + 272 px binder on the
/// left and the 304 px inspector on the right. Anything inside this band is
/// the writing surface, so the inspector's own text fields are excluded.
fn in_editor_column(rect: Rect) -> bool {
    let x = rect.center().x;
    (340.0..1130.0).contains(&x)
}

/// A demo project open on its first script document, with view = Write and
/// the first Character cue blanked so the probe types into a known empty
/// box. Returns the document id and the cue's block index.
fn shell_fixture() -> (PortmanteauApp, String, usize) {
    let mut app = PortmanteauApp::new(None);
    app.settings.spellcheck = false;
    // The neighbour strips shift the page, and these tests click at fixed places.
    app.settings.show_neighbours = false;
    app.show_spelling = false;
    app.view = View::Write;
    app.write_mode = WriteMode::Continuous;
    app.focus_mode = false;
    let doc_id = app
        .ws
        .project
        .documents
        .iter()
        .find(|d| d.medium.is_script())
        .map(|d| d.id.clone())
        .expect("the demonstration project has a script document");
    app.selected = Some(doc_id.clone());
    app.selected_block = 0;
    let cue = app
        .ws
        .project
        .document_mut(&doc_id)
        .and_then(|doc| {
            doc.content
                .paragraphs
                .iter()
                .position(|paragraph| paragraph.style_id == "character")
                .inspect(|&index| {
                    doc.content.paragraphs[index].set_plain_text("");
                })
        })
        .expect("the script fixture should keep its Character cue");
    (app, doc_id, cue)
}

/// The script block's widget id, matching the expression `editor::show`
/// uses (`Id::unique(("script_block", doc_id, index))`).
fn block_id(doc_id: &str, index: usize) -> Id {
    let _ = index;
    Id::unique(("script_flow", doc_id))
}

fn paragraph_start(document: &portmanteau_core::Document, index: usize) -> usize {
    document
        .content
        .paragraphs
        .iter()
        .take(index)
        .map(|paragraph| paragraph.editor_text().chars().count() + 1)
        .sum()
}

/// Draw the shell exactly as `eframe::App::ui` does, without the modal and
/// screenshot calls (the fixture opens no modal and has no screenshot).
/// Font installation happens on the first, discarded frame.
fn shell_harness(app: PortmanteauApp) -> (Harness<'static>, Rc<RefCell<PortmanteauApp>>) {
    let app = Rc::new(RefCell::new(app));
    let ui_app = Rc::clone(&app);
    let mut themed = false;
    let mut ready = false;
    let mut harness = Harness::builder()
        .with_size(SHELL)
        .with_max_steps(96)
        .with_accessibility_check(false)
        // Keep the harness lenient about glyphs: the bundled families
        // cover the current symbol set, but a mark outside Liberation and
        // DejaVu would otherwise panic here and hide every shell-level
        // finding behind it (see AGENTS.md, "missing glyphs").
        .allow_missing_glyphs()
        .build_ui(move |ui| {
            if !themed {
                crate::theme::install(ui.ctx());
                themed = true;
                return;
            }
            if !ready {
                ready = true;
                return;
            }
            let ctx = ui.ctx().clone();
            crate::ui::editor::shift_return_breaks_line(&ctx);
            let mut app = ui_app.borrow_mut();
            app.top_bar(ui);
            app.status_bar(ui);
            app.rail(ui);
            app.toast_ui(&ctx);
            {
                let app = &mut *app;
                let unsaved = app.ws.path.is_none() && app.ws.dirty;
                app.updater.panel(&ctx, &mut app.settings.updates, unsaved);
            }
            if app.view == View::Write {
                if !app.focus_mode {
                    app.binder(ui);
                }
                if !app.focus_mode {
                    app.inspector(ui);
                }
                egui::CentralPanel::default()
                    .frame(Frame::new().fill(BG()))
                    .show(ui, |ui| {
                        crate::ui::editor::show(&mut app, ui);
                    });
            }
        });
    harness.run_steps(6);
    (harness, app)
}

#[test]
fn appearance_tab_offers_theme_actions_colour_rows_and_a_preview() {
    let app = Rc::new(RefCell::new(PortmanteauApp::new(None)));
    let ui_app = Rc::clone(&app);
    let mut harness = Harness::builder()
        .with_size(SHELL)
        .with_accessibility_check(false)
        .allow_missing_glyphs()
        .build_ui(move |ui| {
            crate::ui::views::appearance::show(&mut ui_app.borrow_mut(), ui);
        });
    harness.run_steps(4);
    for label in ["Duplicate", "Import…", "Export…", "Delete", "PREVIEW", "Window"] {
        assert!(harness.query_by_label(label).is_some(), "missing {label:?}");
    }
    // Built-in themes are listed; the dropdown shows the active one.
    assert!(app.borrow().themes.iter().any(|t| t.id == app.borrow().settings.theme));
}

#[test]
fn editing_a_custom_theme_shows_the_global_hsl_sliders() {
    let mut app = PortmanteauApp::new(None);
    app.themes.push(crate::theme::Theme {
        id: "mine".into(),
        name: "Mine".into(),
        palette: crate::theme::Palette::LIGHT,
        builtin: false,
    });
    app.settings.theme = "mine".into();
    let app = Rc::new(RefCell::new(app));
    let ui_app = Rc::clone(&app);
    let mut harness = Harness::builder()
        .with_size(SHELL)
        .with_accessibility_check(false)
        .allow_missing_glyphs()
        .build_ui(move |ui| {
            crate::ui::views::appearance::show(&mut ui_app.borrow_mut(), ui);
        });
    harness.run_steps(4);
    for label in ["GLOBAL", "Hue", "Saturation", "Lightness", "Reset sliders"] {
        assert!(harness.query_by_label(label).is_some(), "missing {label:?}");
    }
    // Looking at the sliders changes nothing.
    assert_eq!(app.borrow().themes.last().unwrap().palette, crate::theme::Palette::LIGHT);
}

#[test]
fn shell_character_popup_fills_the_block_from_a_pointer_click() {
    let (app, doc_id, cue) = shell_fixture();
    let (mut harness, app) = shell_harness(app);

    harness
        .get_all_by_role(Role::MultilineTextInput)
        .find(|node| in_editor_column(node.rect()) && node.value().is_some())
        .expect("the script flow should be a multiline input in the editor column")
        .click();
    harness.run_steps(2);

    let id = block_id(&doc_id, cue);
    assert!(
        harness.ctx.memory(|memory| memory.has_focus(id)),
        "a real pointer click in the full shell should focus the script block"
    );
    let caret = paragraph_start(
        app.borrow().ws.project.document(&doc_id).unwrap(),
        cue,
    );
    let mut state =
        egui::text_edit::TextEditState::load(&harness.ctx, id).unwrap_or_default();
    state.cursor.set_char_range(Some(egui::text::CCursorRange::one(
        egui::text::CCursor::new(caret),
    )));
    state.store(&harness.ctx, id);
    harness.run_steps(1);

    harness.input_mut().events.push(Event::Text("ma".into()));
    harness.run_steps(2);
    let body_after_type = app
        .borrow()
        .ws
        .project
        .document(&doc_id)
        .unwrap()
        .content
        .editor_text();
    let selected_after_type = app.borrow().selected_block;
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Mara Venn")
            .is_some(),
        "typing into the clicked cue should open the completion popup in the full shell; \
         selected={selected_after_type}, body={body_after_type:?}"
    );

    harness
        .get_by_role_and_label(Role::Button, "Mara Venn")
        .click();
    harness.run_steps(2);
    let doc = app.borrow();
    let document = doc.ws.project.document(&doc_id).unwrap();
    let sheet = doc
        .ws
        .project
        .style_sheets
        .iter()
        .find(|sheet| sheet.id == document.style_sheet_id)
        .unwrap();
    let text = document.content.to_script_blocks(sheet)[cue].text.clone();
    assert_eq!(
        text, "Mara Venn",
        "clicking a name in the full shell should fill the Character block"
    );
    assert!(
        app.borrow().new_character.is_none(),
        "choosing a name must not open the new-character modal"
    );
}

#[test]
fn shell_arrows_stay_inside_the_clicked_block() {
    let (mut app, doc_id, _cue) = shell_fixture();
    app.ws
        .project
        .document_mut(&doc_id)
        .unwrap()
        .set_script_blocks(vec![
            portmanteau_core::Block::new(ElementKind::Action, "one\ntwo"),
            portmanteau_core::Block::new(ElementKind::Dialogue, "three"),
        ]);
    let (mut harness, app) = shell_harness(app);

    harness
        .get_all_by_role(Role::MultilineTextInput)
        .find(|node| in_editor_column(node.rect()) && node.value().as_deref().is_some())
        .expect("the script should expose a multiline block in the editor column")
        .click();
    harness.run_steps(2);

    let id = block_id(&doc_id, 0);
    assert!(
        harness.ctx.memory(|memory| memory.has_focus(id)),
        "the click should focus the script flow in the full shell"
    );
    let mut state =
        egui::text_edit::TextEditState::load(&harness.ctx, id).unwrap_or_default();
    state.cursor.set_char_range(Some(egui::text::CCursorRange::one(
        egui::text::CCursor::new(0),
    )));
    state.store(&harness.ctx, id);
    harness.run_steps(1);

    harness.key_press(Key::ArrowDown);
    harness.run_steps(2);
    assert!(
        harness.ctx.memory(|memory| memory.has_focus(id)),
        "ArrowDown in the full shell must not move focus out of the flow"
    );
    let down = egui::text_edit::TextEditState::load(&harness.ctx, id)
        .and_then(|state| state.cursor.char_range())
        .map(|range| range.primary.index.0)
        .expect("the flow editor should expose its caret");
    assert_eq!(down, 4, "ArrowDown should enter the second visual line");

    harness.key_press(Key::ArrowUp);
    harness.run_steps(2);
    assert!(
        harness.ctx.memory(|memory| memory.has_focus(id)),
        "ArrowUp in the full shell must not move focus out of the flow"
    );
    let up = egui::text_edit::TextEditState::load(&harness.ctx, id)
        .and_then(|state| state.cursor.char_range())
        .map(|range| range.primary.index.0)
        .expect("the flow editor should expose its caret");
    assert_eq!(up, 0, "ArrowUp should return to the first visual line");
    assert!(app.borrow().selected_block < 2);
}

/// The shell-level version of the first-focus-frame bug: the app asks for
/// paragraph 0's focus (as `+ Add element`, a click into a cue or a menu action
/// does) in the same frame an unmodified arrow arrives. egui reads the
/// focused widget's event filter at the start of the pass, so the freshly
/// requested focus has none yet; without the editor's cancellation the
/// arrow would hand focus to the next widget in the shell's focus order.
#[test]
fn shell_arrow_in_the_first_focus_frame_stays_in_the_block() {
    let (app, doc_id, _cue) = shell_fixture();
    let (mut harness, app) = shell_harness(app);
    let id = block_id(&doc_id, 0);
    assert!(
        !harness.ctx.memory(|memory| memory.has_focus(id)),
        "the fixture should start with no block focused"
    );

    app.borrow_mut().block_focus = Some(0);
    harness.key_press(Key::ArrowDown);
    harness.run_steps(1);

    assert!(
        harness.ctx.memory(|memory| memory.has_focus(id)),
        "an arrow in the frame that first focuses the flow must stay in it \
         even with the full shell's focus order"
    );
    assert!(
        app.borrow().selected_block < app.borrow().current_doc().unwrap().content.paragraphs.len(),
        "the caret should remain on a paragraph in the flow"
    );
}

#[test]
fn inserting_an_image_copies_asset_and_preserves_rich_document_on_save() {
    let source_dir = std::env::temp_dir().join(portmanteau_core::new_id("image-source"));
    let project_dir = std::env::temp_dir().join(portmanteau_core::new_id("image-project"));
    std::fs::create_dir_all(&source_dir).expect("create source dir");
    let source = source_dir.join("harbor.png");
    image::RgbaImage::new(4, 3)
        .save(&source)
        .expect("write a tiny test image");

    let mut app = PortmanteauApp::new(None);
    let doc_id = app.ws.project.add_document(
        None,
        "Image test",
        DocKind::Chapter,
        portmanteau_core::Medium::Prose,
    );
    app.ws
        .project
        .document_mut(&doc_id)
        .unwrap()
        .set_plain_text("before after");
    app.ws.path = Some(project_dir.clone());
    app.insert_image_from_state(&ImageInsertState {
        target: RichTextTarget::DocumentBody(doc_id.clone()),
        range: 7..7,
        path: source.display().to_string(),
        alt_text: "Harbor map".into(),
        caption: "Low tide".into(),
        standalone: true,
        width: DEFAULT_PICTURE_WIDTH,
        error: String::new(),
    })
    .expect("insert image");

    let document = app.ws.project.document(&doc_id).unwrap();
    let image = document
        .content
        .paragraphs
        .iter()
        .flat_map(|paragraph| paragraph.content.iter())
        .find_map(|item| match item {
            portmanteau_core::InlineContent::Image(image) => Some(image),
            _ => None,
        })
        .expect("rich content references the image object");
    let asset_id = image.asset_id.clone();
    assert_eq!(image.alt_text, "Harbor map");
    assert_eq!(image.caption, "Low tide");
    assert!(project_dir.join("assets").join(&asset_id).is_file());

    portmanteau_api::storage::save_folder(&app.ws.project, &project_dir)
        .expect("save image project");
    let reopened = portmanteau_api::storage::load_folder(&project_dir)
        .expect("reopen image project");
    let reopened_doc = reopened.document(&doc_id).unwrap();
    assert!(reopened_doc.content.paragraphs.iter().any(|paragraph| {
        paragraph.content.iter().any(
            |item| matches!(item, portmanteau_core::InlineContent::Image(image) if image.asset_id == asset_id),
        )
    }));
    assert!(project_dir.join("assets").join(asset_id).is_file());

    let _ = std::fs::remove_dir_all(&source_dir);
    let _ = std::fs::remove_dir_all(&project_dir);
}

/// The chrome used to carry controls that did nothing or repeated another:
/// a rail logo, an "AM" avatar, a top-bar Compile button and snapshot
/// controls in two inspector tabs. They are gone, and this keeps them gone.
#[test]
fn the_shell_has_no_dead_or_repeated_controls() {
    let (mut harness, app) = shell_harness(PortmanteauApp::new(None));
    assert!(
        harness.query_by_label("Compile  ▸").is_none(),
        "navigation to Compile is the rail and the View menu, not a top-bar button"
    );
    assert!(harness.query_by_label("AM").is_none(), "no placeholder avatar");
    assert!(
        harness.query_by_label("Session target").is_none(),
        "the daily target is shown once, in the top bar"
    );
    assert!(
        harness.query_by_label("Take snapshot").is_none(),
        "snapshots are made on the Versions tab, not the Document tab"
    );

    app.borrow_mut().inspector_tab = InspectorTab::History;
    harness.run_steps(3);
    assert!(
        harness.query_by_label("Take snapshot").is_some(),
        "the Versions tab is where a snapshot is taken"
    );
}

#[test]
fn startup_opens_the_last_project_else_the_welcome_project() {
    // First launch: nothing remembered.
    assert_eq!(startup_workspace(None, false, &crate::i18n::Language::english()).0.project.title, "Welcome to Portmanteau");
    // Screenshots and tests stay on the repeatable demonstration project.
    assert_eq!(startup_workspace(None, true, &crate::i18n::Language::english()).0.project.title, "The Salt Road");
    // The remembered project is gone: say so and fall back to the welcome project.
    let missing = std::env::temp_dir().join(portmanteau_core::new_id("no-such-project"));
    let (ws, error) = startup_workspace(Some(&missing.display().to_string()), false, &crate::i18n::Language::english());
    assert!(error.is_some(), "the reason is handed back to be shown");
    assert_eq!(ws.project.title, "Welcome to Portmanteau");
    assert!(ws.last_message.contains("Could not reopen"), "{}", ws.last_message);
    // A project that is there is reopened, not replaced.
    let dir = std::env::temp_dir().join(portmanteau_core::new_id("startup-project"));
    let mut saved = Workspace::new_project("My Novel", ProjectKind::Novel);
    saved.save(Some(dir.clone())).expect("save");
    assert_eq!(startup_workspace(Some(&dir.display().to_string()), false, &crate::i18n::Language::english()).0.project.title, "My Novel");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn update_icon_shows_only_for_a_newer_unskipped_version_and_opens_the_panel() {
    let (mut harness, app) = shell_harness(PortmanteauApp::new(None));
    assert!(harness.query_by_label("Update available").is_none(), "nothing announced at first");

    app.borrow_mut().updater.state = crate::update::UpdateState::Available(portmanteau_update_release("0.9.0"));
    harness.run_steps(3);
    harness.get_by_label("Update available").click();
    harness.run_steps(3);
    assert!(app.borrow().updater.panel_open);

    // Skipping hides the icon.
    {
        let mut app = app.borrow_mut();
        app.settings.updates.skipped_version = Some("0.9.0".into());
        app.updater.panel_open = false;
    }
    harness.run_steps(3);
    assert!(harness.query_by_label("Update available").is_none());
}

#[test]
fn help_menu_check_for_updates_opens_the_panel() {
    let (mut harness, app) = shell_harness(PortmanteauApp::new(None));
    harness.get_by_label("Help").click();
    harness.run_steps(3);
    harness.get_by_label("Check for Updates…").click();
    harness.run_steps(3);
    assert!(app.borrow().updater.panel_open);
    assert_eq!(app.borrow().updater.state, crate::update::UpdateState::Checking);
}

/// A release carrying everything an install needs for this system.
fn installable_release(version: &str) -> portmanteau_update::Release {
    let mut release = portmanteau_update_release(version);
    let base = portmanteau_update::install::DOWNLOAD_PREFIX;
    for name in [portmanteau_update::install::platform_archive_name().unwrap_or("none.zip"), "SHA256SUMS", "SHA256SUMS.minisig"] {
        release.assets.push(portmanteau_update::Asset { name: name.into(), url: format!("{base}v{version}/{name}"), size: 1 });
    }
    release
}

#[test]
fn the_panel_offers_install_only_for_a_signed_build_and_blocks_unsaved_work() {
    if portmanteau_update::install::platform_archive_name().is_none() {
        return; // no packaged build for this kind of computer
    }
    // A release without the signed files can only be downloaded by hand.
    let (mut harness, app) = shell_harness(PortmanteauApp::new(None));
    {
        let mut app = app.borrow_mut();
        app.updater.state = crate::update::UpdateState::Available(portmanteau_update_release("0.9.0"));
        app.updater.panel_open = true;
    }
    harness.run_steps(3);
    assert!(harness.query_by_label("Download").is_some());
    assert!(harness.query_by_label("Install and restart").is_none());

    // A signed release offers the install; unsaved work blocks it.
    app.borrow_mut().updater.state = crate::update::UpdateState::Available(installable_release("0.9.0"));
    {
        let mut app = app.borrow_mut();
        app.ws.dirty = true; // in-memory project with changes
    }
    harness.run_steps(3);
    assert!(harness.query_by_label("Download").is_none());
    harness.get_by_label("Install and restart").click();
    harness.run_steps(3);
    assert_eq!(app.borrow().updater.install, crate::update::InstallState::Idle, "blocked while unsaved");
    assert!(harness.query_by_label("Save your project first (File › Save project as…), then install.").is_some());

    // Saved (or nothing changed): the install starts.
    app.borrow_mut().ws.dirty = false;
    harness.run_steps(3);
    harness.get_by_label("Install and restart").click();
    harness.run_steps(3);
    assert_eq!(app.borrow().updater.install, crate::update::InstallState::Running);
}

fn portmanteau_update_release(version: &str) -> portmanteau_update::Release {
    portmanteau_update::Release {
        version: portmanteau_update::parse_version(version).unwrap(),
        tag: format!("v{version}"),
        page_url: "https://github.com/davidroberthoare/portmanteau/releases".into(),
        notes: "- Something new".into(),
        assets: Vec::new(),
    }
}

/// Help is the last menu, and About opens from it.
#[test]
fn help_menu_opens_about_with_the_real_version() {
    let (mut harness, app) = shell_harness(PortmanteauApp::new(None));
    harness.get_by_label("File").click();
    harness.run_steps(3);
    assert!(harness.query_by_label("Export project as zip…").is_some());
    assert!(harness.query_by_label("Open project zip…").is_some());
    harness.get_by_label("File").click();
    harness.run_steps(3);
    harness.get_by_label("Help").click();
    harness.run_steps(3);
    assert!(harness.query_by_label("Releases and source code").is_none());
    harness.get_by_label("About Portmanteau").click();
    harness.run_steps(3);
    assert!(app.borrow().show_about);
}

/// A harness that draws the app through `draw`, exactly as a frame of the
/// running program does (keys, history tracking and all).
fn app_harness(app: PortmanteauApp) -> (Harness<'static>, Rc<RefCell<PortmanteauApp>>) {
    let app = Rc::new(RefCell::new(app));
    let ui_app = Rc::clone(&app);
    let mut themed = false;
    let mut harness = Harness::builder()
        .with_size(SHELL)
        .with_max_steps(96)
        .with_accessibility_check(false)
        .allow_missing_glyphs()
        .build_ui(move |ui| {
            if !themed {
                crate::theme::install(ui.ctx());
                themed = true;
                return;
            }
            ui_app.borrow_mut().draw(ui);
        });
    harness.run_steps(6);
    (harness, app)
}

fn press(harness: &mut Harness<'static>, modifiers: egui::Modifiers, key: Key) {
    harness.input_mut().events.push(Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    });
    harness.run_steps(3);
}

fn body_of(app: &Rc<RefCell<PortmanteauApp>>, doc_id: &str) -> String {
    app.borrow()
        .ws
        .project
        .document(doc_id)
        .unwrap()
        .content
        .editor_text()
}

/// "Show Editor" keeps the editor beside another page: the open document's
/// text is on screen next to the Corkboard, and the button takes it away again.
#[test]
fn pinned_writing_shows_the_editor_beside_another_page() {
    use egui_kittest::kittest::Queryable;
    let mut app = PortmanteauApp::new(None);
    app.view = View::Corkboard;
    let doc_id = app.selected.clone().expect("the demo opens on a chapter");
    let (mut harness, app) = app_harness(app);
    let editor_inputs = |harness: &Harness<'static>| {
        harness
            .get_all_by_role(egui::accesskit::Role::MultilineTextInput)
            .filter(|node| node.value().is_some_and(|v| !v.is_empty()))
            .count()
    };
    let before = editor_inputs(&harness);
    assert!(!app.borrow().writing_is_pinned());
    harness.get_by_label("Show Editor").click();
    harness.run_steps(4);
    assert!(app.borrow().writing_is_pinned());
    assert!(harness.query_by_label("Hide Editor").is_some());
    assert!(editor_inputs(&harness) > before, "the document's text is shown beside the corkboard");
    // The page beside it keeps working: the open document did not change.
    assert_eq!(app.borrow().selected.as_deref(), Some(doc_id.as_str()));
    harness.get_by_label("Hide Editor").click();
    harness.run_steps(4);
    assert!(!app.borrow().writing_is_pinned());
    assert_eq!(editor_inputs(&harness), before);

    // Never two editors for one text: Research on the very note being written in.
    let mut a = app.borrow_mut();
    a.pin_writing = true;
    a.view = View::Research;
    a.selected_research = a.selected.clone();
    assert!(!a.writing_is_pinned());
}

/// Ctrl+F opens the find bar over the open document; typing finds matches,
/// Enter steps through them and Replace all goes through the command layer.
#[test]
fn ctrl_f_finds_in_the_open_document_and_replace_all_changes_it() {
    let app = PortmanteauApp::new(None);
    let doc_id = app.selected.clone().expect("the demo opens on a chapter");
    let (mut harness, app) = app_harness(app);
    press(&mut harness, egui::Modifiers::COMMAND, Key::F);
    assert!(app.borrow().find_bar.open, "Ctrl+F opens the bar");

    harness.input_mut().events.push(Event::Text("harbour".into()));
    harness.run_steps(4);
    let total = app.borrow().find_bar.matches.len();
    assert!(total >= 2, "the first chapter mentions the harbour more than once");
    assert!(harness.query_by_label_contains(&format!("1 of {total}")).is_some());

    press(&mut harness, egui::Modifiers::NONE, Key::Enter);
    assert_eq!(app.borrow().find_bar.current, 1, "Enter goes to the next match");

    {
        let mut app = app.borrow_mut();
        app.find_bar.show_replace = true;
        app.find_bar.replacement = "port".into();
    }
    harness.run_steps(3);
    let before = body_of(&app, &doc_id);
    harness.get_by_label("Replace all").click();
    harness.run_steps(4);
    let after = body_of(&app, &doc_id);
    assert_ne!(before, after);
    assert!(!after.to_lowercase().contains("harbour"));
    assert!(app.borrow().find_bar.matches.is_empty());

    press(&mut harness, egui::Modifiers::NONE, Key::Escape);
    assert!(!app.borrow().find_bar.open, "Esc closes the bar");
}

/// The find bar's "Search whole project" link hands the text and options to
/// the Search page, which opens and runs it.
#[test]
fn the_find_bar_can_pass_its_search_to_the_whole_project_page() {
    let app = PortmanteauApp::new(None);
    let (mut harness, app) = app_harness(app);
    press(&mut harness, egui::Modifiers::COMMAND, Key::F);
    harness.input_mut().events.push(Event::Text("harbour".into()));
    harness.run_steps(4);
    harness.get_by_label("Search whole project").click();
    harness.run_steps(4);
    let app = app.borrow();
    assert_eq!(app.view, View::Search);
    assert_eq!(app.search_page.query, "harbour");
    assert!(!app.find_bar.open, "the bar closes");
}

/// Clicking the file named in a notice is how the writer opens it; the
/// notice also stays while the pointer is on it.
#[test]
fn a_notice_that_names_a_file_keeps_the_path_to_open() {
    let mut app = PortmanteauApp::new(None);
    app.toast_with_file("PDF compiled", std::path::PathBuf::from("/tmp/x/book.pdf"), ToastKind::Ok);
    let toast = app.toast.as_ref().unwrap();
    assert_eq!(toast.link.as_deref(), Some(std::path::Path::new("/tmp/x/book.pdf")));
    assert!(toast.detail.contains("book.pdf"));
}

/// The whole feature through the real window: typing in the prose editor,
/// Cmd+Z, then Cmd+Shift+Z. egui's own text undo must not interfere.
#[test]
fn cmd_z_undoes_typing_in_the_real_window_and_cmd_shift_z_redoes_it() {
    let app = PortmanteauApp::new(None);
    let doc_id = app.selected.clone().expect("the demo opens on a chapter");
    let (mut harness, app) = app_harness(app);
    let original = body_of(&app, &doc_id);

    harness
        .get_all_by_role(Role::MultilineTextInput)
        .find(|node| in_editor_column(node.rect()) && node.value().is_some())
        .expect("the prose editor")
        .click();
    harness.run_steps(2);
    let edit_id = Id::unique(("prose_body", doc_id.as_str()));
    let mut state = egui::text_edit::TextEditState::load(&harness.ctx, edit_id).unwrap_or_default();
    state.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(0))));
    state.store(&harness.ctx, edit_id);
    harness.run_steps(1);

    harness.input_mut().events.push(Event::Text("ZZZ ".into()));
    harness.run_steps(3);
    let typed = body_of(&app, &doc_id);
    assert!(typed.starts_with("ZZZ "), "typing reached the document: {:?}", &typed[..20]);
    assert!(app.borrow().can_undo(), "the typing is undoable");

    press(&mut harness, egui::Modifiers::COMMAND, Key::Z);
    assert_eq!(body_of(&app, &doc_id), original, "Cmd+Z removes the typing");
    assert!(app.borrow().can_redo());

    press(&mut harness, egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, Key::Z);
    assert_eq!(body_of(&app, &doc_id), typed, "Cmd+Shift+Z puts it back");

    // And once more down and up, to be sure nothing was left half-applied.
    press(&mut harness, egui::Modifiers::COMMAND, Key::Z);
    assert_eq!(body_of(&app, &doc_id), original);
    press(&mut harness, egui::Modifiers::COMMAND, Key::Y);
    assert_eq!(body_of(&app, &doc_id), typed, "Ctrl+Y also redoes");
}

/// Closing the window with work that has no home asks first; a project
/// with nothing unsaved closes straight away.
#[test]
fn closing_with_unsaved_work_asks_first_and_quit_without_saving_closes() {
    let app = PortmanteauApp::new(None);
    let (mut harness, app) = app_harness(app);
    let close = |harness: &mut Harness<'static>| {
        harness
            .input_mut()
            .viewports
            .entry(egui::ViewportId::ROOT)
            .or_default()
            .events
            .push(egui::ViewportEvent::Close);
        harness.run_steps(2);
    };
    // The sample project, untouched: nothing to ask about.
    assert!(!app.borrow().ws.dirty);
    close(&mut harness);
    assert!(!app.borrow().quit_prompt, "nothing unsaved, so no question");

    app.borrow_mut().ws.dirty = true;
    close(&mut harness);
    assert!(app.borrow().quit_prompt, "unsaved work with no home asks");
    harness.run_steps(2);
    assert!(harness.query_by_label("Save…").is_some());
    assert!(harness.query_by_label("Don't save").is_some());
    harness.get_by_label("Cancel").click();
    harness.run_steps(2);
    assert!(!app.borrow().quit_prompt, "Cancel keeps the writer in the app");

    close(&mut harness);
    harness.run_steps(2);
    harness.get_by_label("Save…").click();
    harness.run_steps(3);
    assert!(app.borrow().quit_after_save && app.borrow().path_dialog.is_some(), "Save… opens Save As, and quits after");
}

/// A project that already has a folder asks too, and Save writes the folder.
#[test]
fn closing_a_saved_project_with_changes_asks_and_save_writes_it() {
    let mut app = PortmanteauApp::new(None);
    let home = std::env::temp_dir().join(portmanteau_core::new_id("quit-saved"));
    app.ws.save(Some(home.clone())).expect("save");
    let before = std::fs::read_to_string(home.join("project.json")).unwrap();
    let (mut harness, app) = app_harness(app);
    app.borrow_mut().ws.project.title = "Quit test title".into();
    app.borrow_mut().ws.dirty = true;
    harness.run_steps(3);
    assert_eq!(
        std::fs::read_to_string(home.join("project.json")).unwrap(),
        before,
        "nothing writes the folder behind the writer's back"
    );
    harness
        .input_mut()
        .viewports
        .entry(egui::ViewportId::ROOT)
        .or_default()
        .events
        .push(egui::ViewportEvent::Close);
    harness.run_steps(3);
    assert!(app.borrow().quit_prompt);
    harness.get_by_label("Save").click();
    harness.run_steps(3);
    assert!(!app.borrow().ws.dirty);
    assert!(std::fs::read_to_string(home.join("project.json")).unwrap().contains("Quit test title"));
    let _ = std::fs::remove_dir_all(home);
}

/// Changes are never written over a project's folder by themselves: a safety
/// copy is kept elsewhere, and only Save writes the folder (and removes it).
#[test]
fn unsaved_changes_go_to_a_safety_copy_and_only_save_writes_the_folder() {
    let mut app = PortmanteauApp::new(None);
    let ctx = egui::Context::default();
    ctx.run_ui(egui::RawInput::default(), |_ui| {}).drop_without_applying_deltas();
    let recovery = std::env::temp_dir().join(portmanteau_core::new_id("rec"));
    let home = std::env::temp_dir().join(portmanteau_core::new_id("rec-home"));

    // Never saved: the copy appears while it has changes.
    app.ws.dirty = true;
    app.keep_recovery_copy(&ctx, &recovery);
    assert!(crate::recovery::find(&recovery).is_some(), "a copy is written while it is unsaved");

    // Saved once; then changed: the folder keeps what was saved.
    app.ws.save(Some(home.clone())).expect("save");
    app.keep_recovery_copy(&ctx, &recovery);
    assert!(crate::recovery::find(&recovery).is_none(), "saving removes the copy");
    let saved = std::fs::read_to_string(home.join("project.json")).unwrap();
    app.ws.project.title = "Edited, not saved".into();
    app.ws.dirty = true;
    app.keep_recovery_copy(&ctx, &recovery);
    assert_eq!(std::fs::read_to_string(home.join("project.json")).unwrap(), saved, "the folder is not touched");
    let found = crate::recovery::find(&recovery).expect("the changes are in the copy");
    assert_eq!(found.workspace.project.title, "Edited, not saved");
    assert_eq!(found.workspace.path.as_deref(), Some(home.as_path()));

    app.ws.save(None).expect("save");
    app.keep_recovery_copy(&ctx, &recovery);
    assert!(crate::recovery::find(&recovery).is_none());
    assert!(std::fs::read_to_string(home.join("project.json")).unwrap().contains("Edited, not saved"));
    let _ = std::fs::remove_dir_all(recovery);
    let _ = std::fs::remove_dir_all(home);
}

/// What the writer chose (zoom, view mode, Compile format, open project) is
/// carried into the config so the next session starts there.
#[test]
fn the_session_is_mirrored_into_the_config_and_survives_a_restart() {
    let mut app = PortmanteauApp::new(None);
    app.editor_zoom = 1.3;
    app.corkboard_zoom = 0.8;
    app.write_mode = WriteMode::Paged;
    app.compile_format = ExportKind::Epub;
    let dir = std::env::temp_dir().join(portmanteau_core::new_id("session"));
    app.ws.save(Some(dir.clone())).expect("save");
    let ctx = egui::Context::default();
    ctx.run_ui(egui::RawInput::default(), |_ui| {}).drop_without_applying_deltas();
    app.persist_session(&ctx);
    let settings = app.settings.clone();
    assert_eq!(settings.editor_zoom, 1.3);
    assert_eq!(settings.corkboard_zoom, 0.8);
    assert!(settings.paged_view);
    assert_eq!(settings.compile_format, "EPUB");
    assert_eq!(settings.last_project.as_deref(), Some(dir.display().to_string().as_str()));
    // The config is plain JSON: it round-trips, and an older file without
    // the new keys still loads.
    let json = serde_json::to_string(&settings).unwrap();
    assert_eq!(serde_json::from_str::<portmanteau_core::AppSettings>(&json).unwrap(), settings);
    let older: portmanteau_core::AppSettings = serde_json::from_str("{\"spellcheck\":false}").unwrap();
    assert!(older.last_project.is_none() && older.editor_zoom == 1.0);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn recent_projects_keep_the_newest_first_without_repeats_and_cap_at_eight() {
    let mut settings = portmanteau_core::AppSettings::default();
    for n in 0..10 {
        settings.remember_project(&format!("/p/{n}"));
    }
    settings.remember_project("/p/4");
    assert_eq!(settings.recent_projects.len(), 8);
    assert_eq!(settings.recent_projects[0], "/p/4");
    assert_eq!(settings.recent_projects.iter().filter(|p| *p == "/p/4").count(), 1);
    assert_eq!(settings.last_project.as_deref(), Some("/p/4"));
}

/// A saved project is saved again once the writer pauses; a project that
/// has never been saved is left alone.
#[test]
fn undo_redo_cover_research_and_database_text() {
    let ctx = egui::Context::default();
    ctx.run_ui(egui::RawInput::default(), |_ui| {}).drop_without_applying_deltas();
    let mut app = PortmanteauApp::new(None);

    app.view = View::Research;
    let id = app.selected_research.clone().expect("the demo has research");
    let original = app.ws.project.document(&id).unwrap().content.clone();
    app.observe_history(&ctx);
    app.ws.project.document_mut(&id).unwrap().content =
        portmanteau_core::RichDocument::from_plain_text("Rewritten research note.", "body");
    app.observe_history(&ctx);
    assert!(app.can_undo());
    app.step_history(&ctx, true);
    assert_eq!(app.ws.project.document(&id).unwrap().content, original);
    assert!(app.can_redo());
    app.step_history(&ctx, false);
    assert_eq!(
        app.ws.project.document(&id).unwrap().content.plain_text(),
        "Rewritten research note."
    );

    app.view = View::Database;
    let item = app.selected_item.clone().expect("the demo has database items");
    let before = app.ws.project.items.iter().find(|i| i.id == item).unwrap().notes.clone();
    app.observe_history(&ctx);
    app.ws.project.items.iter_mut().find(|i| i.id == item).unwrap().notes =
        portmanteau_core::RichDocument::from_plain_text("New notes about the character.", "body");
    app.observe_history(&ctx);
    app.step_history(&ctx, true);
    assert_eq!(app.ws.project.items.iter().find(|i| i.id == item).unwrap().notes, before);
    // The research item's history is separate and untouched.
    app.view = View::Research;
    assert!(app.can_undo() && !app.can_redo(), "research keeps its own, separate history");
}

/// Plain fields (a title) keep egui's own undo; rich fields are ours.
#[test]
fn only_rich_fields_hand_undo_to_the_app() {
    let ctx = egui::Context::default();
    let rich = Id::unique("a-rich-field");
    let plain = Id::unique("a-plain-field");
    crate::ui::editor::mark_rich(&ctx, rich);
    assert!(crate::ui::editor::is_rich_field(&ctx, rich));
    assert!(!crate::ui::editor::is_rich_field(&ctx, plain));
}

/// Following a link: a research note opens in Research, a manuscript
/// document in Write, and only web addresses ever reach the
/// system's opener.
#[test]
fn links_open_the_right_place_and_only_safe_addresses_leave_the_app() {
    let mut app = PortmanteauApp::new(None);
    let note = app.ws.project.research_docs()[0].id.clone();
    app.open_link(&format!("note:{note}"));
    assert_eq!((app.view, app.selected_research.as_deref()), (View::Research, Some(note.as_str())));
    let chapter = app
        .ws
        .project
        .documents
        .iter()
        .find(|d| d.kind == DocKind::Chapter)
        .unwrap()
        .id
        .clone();
    app.open_link(&format!("note:{chapter}"));
    assert_eq!((app.view, app.selected.as_deref()), (View::Write, Some(chapter.as_str())));
    app.open_link("note:no-such-document");
    assert!(app.toast.as_ref().is_some_and(|t| t.message.contains("no longer exists")));

    assert_eq!(safe_external_url("https://example.org/a?b=1"), Some("https://example.org/a?b=1"));
    assert_eq!(safe_external_url("https://user@host.test:8080/p?q=1,2#f"), Some("https://user@host.test:8080/p?q=1,2#f"));
    for hostile in [
        "file:///etc/passwd",
        "javascript:alert(1)",
        "ssh://host",
        "https://x.test/a b",
        "https://x.test/\nrm -rf",
        "-oProxyCommand=evil",
        "https://",
        "https:///path-without-host",
        "https://-evil.test",
        "https://x.test\\evil",
        "https://x.test/\"q",
        "mailto:a@b.test",
        "MAILTO:a@b.test?subject=Hello",
        "mailto:a@b.test?attach=/etc/passwd",
        "",
    ] {
        assert_eq!(safe_external_url(hostile), None, "{hostile:?}");
    }
}

/// A picture from the clipboard (or a dropped file) is stored in the project's
/// assets and put into the text where the caret is, on its own paragraph.
#[test]
fn pasted_pixels_are_stored_in_the_project_and_inserted_at_the_caret() {
    let mut app = PortmanteauApp::new(None);
    let doc_id = app.selected.clone().unwrap();
    let target = RichTextTarget::DocumentBody(doc_id.clone());
    let rgba = vec![200u8; 4 * 6 * 4];

    // An unsaved project has nowhere to keep it: say so, change nothing.
    let before = app.ws.project.document(&doc_id).unwrap().content.clone();
    let err = app.store_image_pixels(6, 4, rgba.clone(), true).unwrap_err();
    assert!(err.contains("Save the project"), "{err}");
    assert_eq!(app.ws.project.document(&doc_id).unwrap().content, before);

    let dir = std::env::temp_dir().join(portmanteau_core::new_id("paste"));
    app.ws.save(Some(dir.clone())).unwrap();
    let caret = 12;
    let object = app.store_image_pixels(6, 4, rgba, true).unwrap();
    assert!(dir.join("assets").join(&object.asset_id).is_file(), "the PNG is in the project");
    assert_eq!(object.width.map(|w| w.round()), Some(324.0), "a pasted figure starts 4.5 inches wide");
    app.insert_image_object(&target, caret..caret, object.clone(), true).unwrap();
    let content = &app.ws.project.document(&doc_id).unwrap().content;
    let images: Vec<_> = content
        .paragraphs
        .iter()
        .flat_map(|p| p.content.iter())
        .filter(|item| matches!(item, portmanteau_core::InlineContent::Image(_)))
        .collect();
    assert_eq!(images.len(), 1);
    assert!(content.paragraphs.iter().any(|p| p.style_id == "image"), "on its own paragraph");
    assert!(app.ws.dirty);
    // The text either side of the caret is untouched.
    assert!(content.plain_text().starts_with(&before.plain_text()[..caret]));
    let _ = std::fs::remove_dir_all(dir);
}

/// Where a paste lands: the focused note body or document body, never a script.
#[test]
fn pictures_target_the_document_or_note_being_written_in_but_not_scripts() {
    let ctx = egui::Context::default();
    let mut app = PortmanteauApp::new(None);
    app.view = View::Research;
    let note = app.selected_research.clone().unwrap();
    let target = app.image_target(&ctx).expect("a research note takes pictures");
    assert!(matches!(&target.0, RichTextTarget::DocumentBody(id) if *id == note));
    app.view = View::Write;
    assert!(app.image_target(&ctx).is_some());
    app.selected = app.ws.project.documents.iter().find(|d| d.medium.is_script()).map(|d| d.id.clone());
    assert!(app.image_target(&ctx).is_none(), "scripts take no pictures");
    app.view = View::Compile;
    assert!(app.image_target(&ctx).is_none());
}

/// A demo project open on its first prose chapter in the Write view.
fn prose_fixture() -> (PortmanteauApp, String) {
    let mut app = PortmanteauApp::new(None);
    app.settings.spellcheck = false;
    app.show_spelling = false;
    app.view = View::Write;
    app.write_mode = WriteMode::Continuous;
    app.focus_mode = false;
    let doc_id = app
        .ws
        .project
        .documents
        .iter()
        .find(|d| !d.medium.is_script() && d.title.starts_with("Chapter One"))
        .map(|d| d.id.clone())
        .expect("the demonstration project has Chapter One");
    app.selected = Some(doc_id.clone());
    (app, doc_id)
}

fn click_the_body(harness: &mut Harness<'static>) {
    harness
        .get_all_by_role(Role::MultilineTextInput)
        .find(|node| in_editor_column(node.rect()) && node.value().is_some())
        .expect("the prose body is a multiline input in the editor column")
        .click();
    harness.run_steps(2);
}

/// Shift+Return types a line break inside the paragraph; Return starts a new one.
#[test]
fn shift_return_in_the_prose_body_is_a_line_break_and_return_a_new_paragraph() {
    let (app, doc_id) = prose_fixture();
    let (mut harness, app) = shell_harness(app);
    click_the_body(&mut harness);
    let body_id = egui::Id::unique(("prose_body", doc_id.as_str()));
    let at_start = |harness: &Harness<'static>| {
        let mut state = egui::text_edit::TextEditState::load(&harness.ctx, body_id).unwrap_or_default();
        state.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(0))));
        state.store(&harness.ctx, body_id);
    };
    let (paragraphs, breaks) = {
        let app = app.borrow();
        let content = &app.ws.project.document(&doc_id).unwrap().content;
        let breaks = content
            .paragraphs
            .iter()
            .flat_map(|p| &p.content)
            .filter(|i| matches!(i, portmanteau_core::InlineContent::HardBreak))
            .count();
        (content.paragraphs.len(), breaks)
    };
    at_start(&harness);
    harness.run_steps(1);
    harness.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::Enter);
    harness.run_steps(3);
    {
        let app = app.borrow();
        let content = &app.ws.project.document(&doc_id).unwrap().content;
        let now = content
            .paragraphs
            .iter()
            .flat_map(|p| &p.content)
            .filter(|i| matches!(i, portmanteau_core::InlineContent::HardBreak))
            .count();
        assert_eq!(content.paragraphs.len(), paragraphs, "Shift+Return must not add a paragraph");
        assert_eq!(now, breaks + 1, "Shift+Return adds a line break");
        assert!(matches!(
            content.paragraphs[0].content.first(),
            Some(portmanteau_core::InlineContent::HardBreak)
        ));
    }
    at_start(&harness);
    harness.run_steps(1);
    harness.key_press(egui::Key::Enter);
    harness.run_steps(3);
    assert_eq!(
        app.borrow().ws.project.document(&doc_id).unwrap().content.paragraphs.len(),
        paragraphs + 1,
        "plain Return still starts a paragraph"
    );
}

/// The prose editor has the paragraph-style dropdown and it restyles the caret's paragraph.
#[test]
fn the_prose_editor_has_a_paragraph_style_dropdown() {
    let (app, doc_id) = prose_fixture();
    let (mut harness, app) = shell_harness(app);
    click_the_body(&mut harness);
    let before = app.borrow().ws.project.document(&doc_id).unwrap().content.paragraphs[0].style_id.clone();
    assert_ne!(before, "chapter-heading");
    let body_id = egui::Id::unique(("prose_body", doc_id.as_str()));
    let mut state = egui::text_edit::TextEditState::load(&harness.ctx, body_id).unwrap_or_default();
    state.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(0))));
    state.store(&harness.ctx, body_id);
    harness.run_steps(2);
    harness.get_by_value("Body").click();
    harness.run_steps(3);
    harness.get_by_label("Chapter Heading").click();
    harness.run_steps(3);
    let after = app.borrow().ws.project.document(&doc_id).unwrap().content.paragraphs[0].style_id.clone();
    assert_eq!(after, "chapter-heading");
    assert!(app.borrow().ws.dirty);
}

/// A new chapter has no title text to select: the field is empty (it shows a
/// hint) and takes the keyboard; the binder meanwhile shows "Untitled chapter".
#[test]
fn a_new_chapter_starts_with_an_empty_focused_title_and_a_fallback_name() {
    let (mut app, _) = prose_fixture();
    app.new_document(None);
    let id = app.selected.clone().unwrap();
    let doc = app.ws.project.document(&id).unwrap();
    assert_eq!(doc.title, "");
    assert_eq!(crate::ui::display_title(doc), "Untitled chapter");
    assert_eq!(app.title_focus.as_deref(), Some(id.as_str()));
    let (mut harness, app) = shell_harness(app);
    harness.run_steps(3);
    let title_id = egui::Id::unique(("prose_title", id.as_str()));
    assert!(harness.ctx.memory(|m| m.has_focus(title_id)), "the title field has the keyboard");
    assert!(app.borrow().title_focus.is_none());
}

/// Reopening a saved project puts the writer back: screen, document, zoom,
/// Paged or Continuous, inspector tab and the caret.
#[test]
fn a_saved_project_remembers_where_the_writer_left_it() {
    let mut app = PortmanteauApp::new(None);
    let dir = std::env::temp_dir().join(portmanteau_core::new_id("leftoff"));
    app.ws.save(Some(dir.clone())).expect("save");
    let path = dir.display().to_string();
    let chapters: Vec<String> = app.ws.project.documents.iter().filter(|d| d.kind == DocKind::Chapter).map(|d| d.id.clone()).collect();
    let chosen = chapters.last().unwrap().clone();
    app.selected = Some(chosen.clone());
    app.editor_zoom = 1.25;
    app.write_mode = WriteMode::Paged;
    app.inspector_tab = InspectorTab::Notes;
    app.view = View::Outline;
    app.editing_spot = Some((chosen.clone(), 1, 4));
    let ctx = egui::Context::default();
    ctx.run_ui(egui::RawInput::default(), |_ui| {}).drop_without_applying_deltas();
    // A caret in another document than the open one is not kept.
    app.persist_session(&ctx);
    let saved = app.settings.view_for(&path).cloned().expect("remembered");
    assert_eq!(saved.caret, Some((chosen.clone(), 1, 4)));

    let mut other = PortmanteauApp::new(None);
    other.settings = app.settings.clone();
    other.ws = portmanteau_api::Workspace::open(&dir).expect("open");
    other.restore_view(&path);
    assert_eq!(other.selected.as_deref(), Some(chosen.as_str()));
    assert_eq!(other.view, View::Outline);
    assert_eq!(other.editor_zoom, 1.25);
    assert_eq!(other.write_mode, WriteMode::Paged);
    assert!(other.inspector_tab == InspectorTab::Notes);
    // Paged is read-only: no caret is placed there, but the spot is kept.
    assert!(other.caret_request.is_none());
    assert_eq!(other.editing_spot, Some((chosen.clone(), 1, 4)));

    other.view = View::Write;
    other.write_mode = WriteMode::Continuous;
    other.settings.view_for(&path).unwrap();
    let mut saved = other.settings.view_for(&path).cloned().unwrap();
    saved.view = "Write".into();
    saved.paged = false;
    other.settings.remember_view(saved);
    other.restore_view(&path);
    let request = other.caret_request.as_ref().expect("a caret request");
    assert_eq!((request.paragraph, request.offset), (1, 4));
    let _ = std::fs::remove_dir_all(dir);
}

/// New and Open ask first when the open project has unsaved changes, and go
/// straight ahead when it has none.
#[test]
fn replacing_an_unsaved_project_waits_for_the_writers_answer() {
    let mut app = PortmanteauApp::new(None);
    app.ws.dirty = true;
    let before = app.ws.project.id.clone();
    app.replace_project(Replace::New { title: "Second".into(), kind: ProjectKind::Novel });
    assert!(app.pending_replace.is_some());
    assert_eq!(app.ws.project.id, before, "nothing replaced yet");
    // Don't save: the changes are dropped and the new project opens.
    let what = app.pending_replace.take().unwrap();
    app.ws.dirty = false;
    app.perform_replace(what);
    assert_eq!(app.ws.project.title, "Second");
    // A project with no unsaved changes: no question.
    app.ws.dirty = false;
    app.replace_project(Replace::New { title: "Third".into(), kind: ProjectKind::Novel });
    assert!(app.pending_replace.is_none());
    assert_eq!(app.ws.project.title, "Third");
}

/// A new novel starts with skeleton front and back matter; a screenplay does not.
#[test]
fn a_new_novel_starts_with_matter_pages_to_fill_in() {
    let mut app = PortmanteauApp::new(None);
    app.perform_replace(Replace::New { title: "Fresh".into(), kind: ProjectKind::Novel });
    let titles = |app: &PortmanteauApp, folder: &str| -> Vec<(String, bool)> {
        let id = app.ws.project.folder_id(folder).unwrap();
        app.ws.project.children(Some(&id)).iter().map(|d| (d.title.clone(), d.include_in_export)).collect()
    };
    let front = titles(&app, "Front Matter");
    assert_eq!(front, vec![("Copyright".to_string(), true), ("Dedication".to_string(), false)]);
    assert_eq!(titles(&app, "Back Matter").len(), 2);
    let copyright = app.ws.project.documents.iter().find(|d| d.title == "Copyright").unwrap();
    assert!(copyright.body_text().contains("[Publisher name]"));
    app.perform_replace(Replace::New { title: "Script".into(), kind: ProjectKind::Film });
    assert!(titles(&app, "Front Matter").is_empty());
}

/// Deleting a document from the binder can be undone with Edit > Undo / Ctrl+Z.
#[test]
fn undo_brings_back_the_document_that_was_deleted() {
    let mut app = PortmanteauApp::new(None);
    let chapter = app.ws.project.documents.iter().find(|d| d.kind == DocKind::Chapter).unwrap().id.clone();
    let before = app.ws.project.documents.len();
    crate::ui::binder::delete_document_for_test(&mut app, &chapter);
    assert_eq!(app.ws.project.documents.len(), before - 1);
    assert_eq!(app.deleted_docs.len(), 1);
    app.undo_delete();
    assert_eq!(app.ws.project.documents.len(), before);
    assert!(app.deleted_docs.is_empty());
    assert_eq!(app.selected.as_deref(), Some(chapter.as_str()));
}

/// A new film, TV or stage project starts with a scene showing the script form.
#[test]
fn a_new_script_starts_with_a_scene_that_shows_the_form() {
    for kind in [ProjectKind::Film, ProjectKind::Television, ProjectKind::Theatre] {
        let mut app = PortmanteauApp::new(None);
        app.perform_replace(Replace::New { title: "S".into(), kind });
        let scene = app.ws.project.documents.iter().find(|d| !d.kind.is_folder()).unwrap();
        assert_eq!(scene.title, "Scene One");
        assert_eq!(scene.kind, DocKind::Scene);
        assert!(scene.medium.is_script());
        assert_eq!(scene.body_text(), "FADE IN:\nINT. ROOM - DAY\nWE OPEN ON...");
        let blocks = scene.content.to_script_blocks(&app.ws.project.style_sheet_for(scene));
        let kinds: Vec<_> = blocks.iter().map(|b| b.kind).collect();
        assert_eq!(kinds, vec![portmanteau_core::ElementKind::Transition, portmanteau_core::ElementKind::SceneHeading, portmanteau_core::ElementKind::Action]);
    }
}

/// The four fixed folders cannot be renamed from any screen.
#[test]
fn fixed_folders_keep_their_names_everywhere() {
    let mut app = PortmanteauApp::new(None);
    let draft = app.ws.project.folder_id("Contents").unwrap();
    let doc = app.ws.project.document_mut(&draft).unwrap();
    assert!(!doc.rename("Draft something else"));
    assert_eq!(doc.title, "Contents");
    let response = app.ws.execute("document.update", serde_json::json!({"id": draft, "title": "Nope"}));
    assert!(!response.ok);
    // An ordinary folder renames freely.
    let part = app.ws.project.documents.iter().find(|d| d.title.starts_with("Part One")).unwrap().id.clone();
    assert!(app.ws.project.document_mut(&part).unwrap().rename("Part 1"));
}

/// Insert > Footnote puts a marker at the caret and opens its window; typing
/// there changes the note and "Remove note" takes it away.
#[test]
fn a_footnote_is_inserted_at_the_caret_edited_and_removed() {
    let mut app = PortmanteauApp::new(None);
    let ctx = egui::Context::default();
    let id = app.ws.project.documents.iter().find(|d| d.kind == DocKind::Chapter).unwrap().id.clone();
    app.select_doc(Some(id.clone()));
    app.view = View::Write;
    app.write_mode = WriteMode::Continuous;
    let before = app.ws.project.document(&id).unwrap().content.notes().len();
    app.insert_footnote(&ctx);
    let notes = app.ws.project.document(&id).unwrap().content.notes();
    assert_eq!(notes.len(), before + 1);
    let edit = app.note_edit.as_ref().expect("the note window opens");
    assert_eq!(edit.doc_id, id);
    let number = edit.number;
    assert!(app.ws.execute("note.update", serde_json::json!({"id": id, "number": number, "text": "Source: the harbour log."})).ok);
    assert_eq!(app.ws.project.document(&id).unwrap().content.note(number).unwrap().text(), "Source: the harbour log.");
    assert!(app.ws.execute("note.remove", serde_json::json!({"id": id, "number": number})).ok);
    assert_eq!(app.ws.project.document(&id).unwrap().content.notes().len(), before);
    // Not in a script.
    let script = app.ws.project.documents.iter().find(|d| d.medium.is_script() && !d.kind.is_folder()).unwrap().id.clone();
    app.select_doc(Some(script.clone()));
    app.note_edit = None;
    app.insert_footnote(&ctx);
    assert!(app.note_edit.is_none());
    assert!(!app.ws.execute("note.add", serde_json::json!({"id": script, "text": "x"})).ok);
}
