use super::*;
use crate::app::{PortmanteauApp, View};
use crate::ui::editor;
use eframe::egui::accesskit::Role;
use eframe::egui::{self, Event, Key, Modifiers, Pos2, RawInput, Rect, Vec2};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use std::cell::RefCell;
use std::rc::Rc;

const SCREEN: Vec2 = Vec2::new(1400.0, 1000.0);

/// A demo project opened on its first script document, with block 0
/// selected and queued for focus. Spell-checking is switched off so the
/// fixture does not depend on the writer's saved settings or on walking a
/// dictionary for every frame.
fn script_fixture() -> (PortmanteauApp, String) {
    let mut app = PortmanteauApp::new(None);
    app.settings.spellcheck = false;
    app.show_spelling = false;
    app.view = View::Write;
    app.write_mode = WriteMode::Continuous;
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
    app.block_focus = Some(0);
    (app, doc_id)
}

fn headless_ctx() -> egui::Context {
    let ctx = egui::Context::default();
    // The editor uses the bundled families ("portmanteau-serif" and
    // friends), which have to be registered before the first frame.
    crate::theme::install(&ctx);
    ctx
}

fn frame(app: &mut PortmanteauApp, ctx: &egui::Context, events: Vec<Event>) {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SCREEN)),
        events,
        ..Default::default()
    };
    let output = ctx.run_ui(input, |ui| {
        egui::CentralPanel::default().show(ui, |ui| {
            editor::show(app, ui);
        });
    });
    // No renderer applies the font atlas here; clear the deltas so egui
    // does not panic on drop.
    output.drop_without_applying_deltas();
}

/// Run enough empty frames for `request_focus` to land and for the
/// TextEdit to install its own event filter before ours is put back on top
/// of it, so the focus lock is active when a key is injected.
fn settle(app: &mut PortmanteauApp, ctx: &egui::Context) {
    for _ in 0..4 {
        frame(app, ctx, Vec::new());
    }
}

fn key(key: Key, modifiers: Modifiers) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }
}

fn block_id(doc_id: &str, index: usize) -> Id {
    let _ = index;
    Id::unique(("script_flow", doc_id))
}

fn block_kind(app: &PortmanteauApp, doc_id: &str, index: usize) -> ElementKind {
    let doc = app.ws
        .project
        .document(doc_id)
        .expect("document still exists");
    let sheet = app
        .ws
        .project
        .style_sheets
        .iter()
        .find(|sheet| sheet.id == doc.style_sheet_id)
        .expect("document stylesheet exists");
    doc.content.to_script_blocks(sheet)[index].kind
}

fn block_text(app: &PortmanteauApp, doc_id: &str, index: usize) -> String {
    let doc = app.ws
        .project
        .document(doc_id)
        .expect("document still exists");
    let sheet = app
        .ws
        .project
        .style_sheets
        .iter()
        .find(|sheet| sheet.id == doc.style_sheet_id)
        .expect("document stylesheet exists");
    doc.content.to_script_blocks(sheet)[index].text.clone()
}

fn set_script_block(
    doc: &mut portmanteau_core::Document,
    index: usize,
    kind: ElementKind,
    text: &str,
) {
    assert_eq!(index, 0, "single-paragraph fixtures use index zero");
    doc.set_script_blocks(vec![portmanteau_core::Block::new(kind, text)]);
}

#[test]
fn tab_advances_and_shift_tab_reverses_the_element_type() {
    let (mut app, doc_id) = script_fixture();
    let ctx = headless_ctx();
    settle(&mut app, &ctx);
    assert!(
        ctx.memory(|m| m.has_focus(block_id(&doc_id, 0))),
        "block 0 should hold keyboard focus before keys are injected"
    );

    let medium = app
        .ws
        .project
        .document(&doc_id)
        .expect("document still exists")
        .medium;
    let before = block_kind(&app, &doc_id, 0);
    let forward = before.next(medium);
    assert_ne!(before, forward, "the demo medium has more than one kind");

    // Tab must cycle the type (and be kept from egui's focus navigation by
    // the focus-lock filter).
    frame(&mut app, &ctx, vec![key(Key::Tab, Modifiers::NONE)]);
    assert_eq!(
        block_kind(&app, &doc_id, 0),
        forward,
        "Tab should advance the element type"
    );
    assert!(
        ctx.memory(|m| m.has_focus(block_id(&doc_id, 0))),
        "Tab should not move focus to another widget"
    );

    // Shift+Tab must walk the same list backwards, not advance again.
    frame(&mut app, &ctx, vec![key(Key::Tab, Modifiers::SHIFT)]);
    assert_eq!(
        block_kind(&app, &doc_id, 0),
        before,
        "Shift+Tab should return to the previous element type"
    );
    assert!(
        ctx.memory(|m| m.has_focus(block_id(&doc_id, 0))),
        "Shift+Tab should keep focus on the block"
    );
}

#[test]
fn character_style_displays_uppercase_without_mutating_canonical_text() {
    let (mut app, doc_id) = script_fixture();
    let ctx = headless_ctx();
    if let Some(doc) = app.ws.project.document_mut(&doc_id) {
        set_script_block(doc, 0, ElementKind::Character, "");
    }
    settle(&mut app, &ctx);
    assert!(ctx.memory(|m| m.has_focus(block_id(&doc_id, 0))));

    frame(&mut app, &ctx, vec![Event::Text("mara".into())]);
    assert_eq!(
        block_text(&app, &doc_id, 0),
        "mara",
        "the canonical character name should preserve its proper case"
    );
    assert_eq!(transform_for_display("mara", true), "MARA");
}

#[test]
fn typing_into_a_character_cue_opens_the_character_popup() {
    let mut fixture = click_harness();
    assert_eq!(fixture.text(), "");

    fixture
        .harness
        .input_mut()
        .events
        .push(Event::Text("ma".into()));
    fixture.harness.run_steps(2);

    assert_eq!(fixture.text(), "ma", "the canonical cue preserves typed case");
    assert!(
        fixture
            .harness
            .query_by_role_and_label(Role::Button, "Mara Venn")
            .is_some(),
        "typing a character cue should open the completion popup with matching names"
    );
}

#[test]
fn popup_arrow_down_then_enter_inserts_the_second_suggestion() {
    let mut fixture = click_harness();
    // An empty cue has nothing to suggest in this fixture (no preceding
    // speaker), so filter first. "r" keeps three demo names, ordered
    // Elias Rook, Mara Venn, Ruth Alder.
    fixture.type_word("r");
    assert!(
        fixture
            .harness
            .query_by_role_and_label(Role::Button, "Elias Rook")
            .is_some(),
        "the popup should start on the first suggestion"
    );

    fixture.harness.key_press(Key::ArrowDown);
    fixture.harness.run_steps(2);
    assert_eq!(
        fixture.text(),
        "r",
        "ArrowDown while the popup is open selects a row, it does not edit the text"
    );

    fixture.harness.key_press(Key::Enter);
    fixture.harness.run_steps(2);
    assert_eq!(
        fixture.text(),
        "Mara Venn",
        "ArrowDown moved the selection to the second suggestion, so Enter inserted it"
    );
}

#[test]
fn popup_escape_closes_it_and_leaves_the_text_alone() {
    let mut fixture = click_harness();
    fixture.type_word("ma");
    assert!(
        fixture
            .harness
            .query_by_role_and_label(Role::Button, "Mara Venn")
            .is_some(),
        "the popup should be open before Escape"
    );

    fixture.harness.key_press(Key::Escape);
    fixture.harness.run_steps(2);

    assert_eq!(fixture.text(), "ma", "Escape must not change the cue");
    assert!(
        fixture
            .harness
            .query_by_role_and_label(Role::Button, "Mara Venn")
            .is_none(),
        "Escape should close the popup (no suggestion buttons in the tree)"
    );
}

#[test]
fn popup_enter_on_a_filtered_single_name_inserts_it() {
    let mut fixture = click_harness();
    fixture
        .harness
        .input_mut()
        .events
        .push(Event::Text("ma".into()));
    fixture.harness.run_steps(2);
    assert_eq!(fixture.text(), "ma");

    fixture.harness.key_press(Key::Enter);
    fixture.harness.run_steps(2);
    assert_eq!(
        fixture.text(),
        "Mara Venn",
        "Enter accepts the only matching name"
    );
}

/// A complete, existing cue is finished: the popup must close so Enter
/// keeps its script meaning (start the next element) instead of accepting
/// a suggestion and rewriting the line.
#[test]
fn typing_a_full_character_name_closes_the_popup_and_enter_adds_an_element() {
    let mut fixture = click_harness();
    let blocks_before = fixture
        .app
        .borrow()
        .ws
        .project
        .document(&fixture.doc_id)
        .expect("document still exists")
        .content
        .paragraphs
        .len();

    fixture.type_word("Mara Venn");
    assert_eq!(fixture.text(), "Mara Venn", "the cue preserves canonical case");
    assert!(
        fixture
            .harness
            .query_by_role_and_label(Role::Button, "Mara Venn")
            .is_none(),
        "a complete name means the popup has nothing left to suggest"
    );
    assert!(
        fixture
            .harness
            .query_by_role_and_label(Role::Button, "+ New character…")
            .is_none(),
        "a complete name must not fall back to the new-character row"
    );

    fixture.harness.key_press(Key::Enter);
    fixture.harness.run_steps(2);

    assert!(
        fixture.app.borrow().new_character.is_none(),
        "Enter on a finished cue must not open the new-character modal"
    );
    assert_eq!(
        fixture.text(),
        "Mara Venn",
        "Enter must not replace the typed name with another casing"
    );
    let blocks_after = fixture
        .app
        .borrow()
        .ws
        .project
        .document(&fixture.doc_id)
        .expect("document still exists")
        .content
        .paragraphs
        .len();
    assert_eq!(
        blocks_after,
        blocks_before + 1,
        "Enter should add the next element like it does on every other kind"
    );
    assert_eq!(
        fixture.app.borrow().selected_block, 1,
        "the new element becomes the selected block"
    );
}

/// An unknown name offers only the new-character row; Enter opens the
/// modal and leaves the typed cue untouched.
#[test]
fn typing_an_unknown_name_offers_only_new_character_and_enter_opens_the_modal() {
    use egui_kittest::kittest::NodeT;

    let mut fixture = click_harness();
    fixture.type_word("Zorbo");
    fixture.harness.run_steps(2);
    assert_eq!(fixture.text(), "Zorbo", "the cue preserves typed case");

    let labels: Vec<String> = fixture
        .harness
        .get_all_by_role(Role::Button)
        .filter_map(|node| node.accesskit_node().label())
        .collect();
    assert!(
        labels.iter().any(|label| label == "+ New character…"),
        "an unknown name should offer the new-character row; saw {labels:?}"
    );
    for name in ["Mara Venn", "Elias Rook", "Ruth Alder", "The Boy"] {
        assert!(
            !labels.iter().any(|label| label == name),
            "an unknown name must not list {name}; saw {labels:?}"
        );
    }

    fixture.harness.key_press(Key::Enter);
    fixture.harness.run_steps(2);

    let app = fixture.app.borrow();
    let state = app
        .new_character
        .as_ref()
        .expect("Enter on the new-character row should open the modal");
    assert_eq!(state.doc_id, fixture.doc_id);
    assert_eq!(state.block, 0);
    assert_eq!(
        fixture.text(),
        "Zorbo",
        "the sentinel must be undone before the modal opens"
    );
}

#[test]
fn next_speaker_suggests_the_other_half_of_a_seesaw() {
    use portmanteau_core::Block;

    let seesaw = vec![
        Block::new(ElementKind::Character, "MARA"),
        Block::new(
            ElementKind::Dialogue,
            "The chart says there's a channel here.",
        ),
        Block::new(ElementKind::Character, "BOY"),
        Block::new(ElementKind::Dialogue, "The chart's wrong."),
    ];
    assert_eq!(
        next_speaker(&seesaw, 1),
        None,
        "one name so far is not a pair"
    );
    assert_eq!(
        next_speaker(&seesaw, 3).as_deref(),
        Some("MARA"),
        "after BOY the next speaker is MARA"
    );
    assert_eq!(
        next_speaker(&seesaw, 4).as_deref(),
        Some("MARA"),
        "the most recent distinct name is BOY, so MARA is due"
    );

    // A repeated name is not a second voice, so there is no clear pair.
    let repeated = vec![
        Block::new(ElementKind::Character, "MARA"),
        Block::new(ElementKind::Dialogue, "One."),
        Block::new(ElementKind::Character, "mara"),
        Block::new(ElementKind::Dialogue, "Two."),
    ];
    assert_eq!(next_speaker(&repeated, 4), None);

    // One-sided dialogue (and empty cues) give no suggestion either.
    let solo = vec![
        Block::new(ElementKind::Character, "MARA"),
        Block::new(ElementKind::Dialogue, "Alone."),
        Block::new(ElementKind::Character, "   "),
    ];
    assert_eq!(next_speaker(&solo, 3), None);
}

// ---- Click tests (egui_kittest / AccessKit) -------------------------

/// Like `script_fixture`, but block 0 is an empty Character cue so typing
/// opens the autocomplete. The app lives behind `Rc<RefCell<_>>` because
/// `Harness` keeps the drawing closure and the test reads state between
/// frames.
fn click_fixture() -> (PortmanteauApp, String) {
    let (mut app, doc_id) = script_fixture();
    if let Some(doc) = app.ws.project.document_mut(&doc_id) {
        set_script_block(doc, 0, ElementKind::Character, "");
    }
    app.selected_block = 0;
    app.block_focus = Some(0);
    (app, doc_id)
}

struct ClickHarness {
    harness: Harness<'static>,
    app: Rc<RefCell<PortmanteauApp>>,
    doc_id: String,
}

fn click_harness() -> ClickHarness {
    let (app, doc_id) = click_fixture();
    click_harness_from(app, doc_id)
}

fn click_harness_from(app: PortmanteauApp, doc_id: String) -> ClickHarness {
    let app = Rc::new(RefCell::new(app));
    let ui_app = Rc::clone(&app);
    // The editor uses the bundled families ("portmanteau-serif" and
    // friends), which have to be registered before the first layout.
    // `set_fonts` only takes effect at the start of the next pass, so the
    // very first harness frame installs fonts and draws nothing.
    let mut themed = false;
    let mut ready = false;
    let mut harness = Harness::builder()
        .with_size(SCREEN)
        .with_max_steps(64)
        .with_accessibility_check(false)
        .build_ui(move |ui| {
            if !themed {
                crate::theme::install(ui.ctx());
                themed = true;
            }
            if !ready {
                ready = true;
                return;
            }
            egui::CentralPanel::default().show(ui, |ui| {
                editor::show(&mut ui_app.borrow_mut(), ui);
            });
        });
    // The first frame requests focus for block 0; a few more settle the
    // TextEdit's focus and event filter before a test types or clicks.
    harness.run_steps(4);
    ClickHarness {
        harness,
        app,
        doc_id,
    }
}

impl ClickHarness {
    fn text(&self) -> String {
        block_text(&self.app.borrow(), &self.doc_id, 0)
    }

    fn kind(&self) -> ElementKind {
        block_kind(&self.app.borrow(), &self.doc_id, 0)
    }

    /// Type `word` into the focused cue and let one frame settle so the
    /// popup has rebuilt its suggestions for the new word.
    fn type_word(&mut self, word: &str) {
        self.harness
            .input_mut()
            .events
            .push(Event::Text(word.into()));
        self.harness.run();
    }

    fn open_character_popup(&mut self) {
        self.type_word("ma");
        assert!(
            self.harness
                .query_by_role_and_label(Role::Button, "Mara Venn")
                .is_some(),
            "typing should open the character completion popup"
        );
    }
}

fn paragraph_summary(fixture: &ClickHarness) -> Vec<(String, String)> {
    let app = fixture.app.borrow();
    let doc = app.ws.project.document(&fixture.doc_id).unwrap();
    doc.content
        .paragraphs
        .iter()
        .map(|p| (p.style_id.clone(), p.editor_text()))
        .collect()
}

/// The whole writing rhythm: choose a name from the popup with Enter, press
/// Enter again for dialogue, type a line, Enter for the next element.
#[test]
fn character_cue_flow_accept_name_then_dialogue_then_next_element() {
    let mut fixture = click_harness();
    fixture.open_character_popup();

    fixture.harness.key_press(Key::Enter);
    fixture.harness.run_steps(3);
    let after_name = paragraph_summary(&fixture);
    assert_eq!(
        after_name,
        vec![
            ("character".to_owned(), "Mara Venn".to_owned()),
            ("dialogue".to_owned(), String::new()),
        ],
        "Enter on a suggestion fills the name and moves on to the dialogue line"
    );
    assert_eq!(fixture.app.borrow().selected_block, 1);

    fixture.type_word("Hello there.");
    fixture.harness.key_press(Key::Enter);
    fixture.harness.run_steps(3);
    let after_line = paragraph_summary(&fixture);
    assert_eq!(after_line.len(), 3, "{after_line:?}");
    assert_eq!(after_line[1].1, "Hello there.");
    assert_eq!(fixture.app.borrow().selected_block, 2);
}

fn harness_with_blocks(blocks: Vec<portmanteau_core::Block>, focus: usize) -> ClickHarness {
    let (mut app, doc_id) = script_fixture();
    app.ws
        .project
        .document_mut(&doc_id)
        .unwrap()
        .set_script_blocks(blocks);
    app.selected_block = focus;
    app.block_focus = Some(focus);
    click_harness_from(app, doc_id)
}

fn popup_labels(fixture: &ClickHarness) -> Vec<String> {
    ["Mara Venn", "Elias Rook", "↺ Elias Rook", "↺ Mara Venn", "The Boy"]
        .iter()
        .filter(|label| {
            fixture
                .harness
                .query_by_role_and_label(Role::Button, label)
                .is_some()
        })
        .map(|label| label.to_string())
        .collect()
}

/// Resting the caret on an existing cue must not pop the list open.
#[test]
fn caret_on_an_existing_cue_does_not_open_the_popup() {
    use portmanteau_core::Block;
    let fixture = harness_with_blocks(
        vec![
            Block::new(ElementKind::Action, "A boy sits."),
            Block::new(ElementKind::Character, "Boy"),
            Block::new(ElementKind::Dialogue, "Hi."),
        ],
        1,
    );
    assert!(popup_labels(&fixture).is_empty(), "{:?}", popup_labels(&fixture));
}

/// Enter at the end of a cue that is followed by another paragraph must
/// split the cue, not the paragraph after it.
#[test]
fn enter_in_the_middle_of_a_script_gives_dialogue_not_the_next_paragraphs_style() {
    use portmanteau_core::Block;
    let mut fixture = harness_with_blocks(
        vec![
            Block::new(ElementKind::Character, "Mara Venn"),
            Block::new(ElementKind::Dialogue, "Then we have a problem."),
            Block::new(ElementKind::Character, "Elias Rook"),
            Block::new(ElementKind::SceneHeading, ""),
            Block::new(ElementKind::Transition, "SMASH CUT TO BLACK."),
        ],
        2,
    );
    assert!(fixture.harness.ctx.memory(|m| m.focused().is_some()));
    fixture.harness.key_press(Key::Enter);
    fixture.harness.run_steps(3);
    let paragraphs = paragraph_summary(&fixture);
    let styles: Vec<&str> = paragraphs.iter().map(|(s, _)| s.as_str()).collect();
    assert_eq!(
        styles,
        vec!["character", "dialogue", "character", "dialogue", "scene-heading", "transition"],
        "{paragraphs:?}"
    );
    assert_eq!(fixture.app.borrow().selected_block, 3);
}

/// After a line of dialogue, Enter starts a cue and offers the other
/// speaker first.
#[test]
fn enter_after_dialogue_opens_a_cue_with_the_other_speaker_on_top() {
    use portmanteau_core::Block;
    let mut fixture = harness_with_blocks(
        vec![
            Block::new(ElementKind::Character, "Elias Rook"),
            Block::new(ElementKind::Dialogue, "Where is she?"),
            Block::new(ElementKind::Character, "Mara Venn"),
            Block::new(ElementKind::Dialogue, "Then we have a problem."),
        ],
        3,
    );
    let end = {
        let app = fixture.app.borrow();
        app.ws
            .project
            .document(&fixture.doc_id)
            .unwrap()
            .content
            .char_count()
    };
    {
        let id = block_id(&fixture.doc_id, 0);
        let mut state = egui::text_edit::TextEditState::load(&fixture.harness.ctx, id)
            .unwrap_or_default();
        state.cursor.set_char_range(Some(egui::text::CCursorRange::one(
            egui::text::CCursor::new(end),
        )));
        state.store(&fixture.harness.ctx, id);
    }
    fixture.harness.run_steps(2);
    fixture.harness.key_press(Key::Enter);
    fixture.harness.run_steps(4);
    let paragraphs = paragraph_summary(&fixture);
    assert_eq!(paragraphs.last().unwrap().0, "character", "{paragraphs:?}");
    assert!(
        fixture
            .harness
            .query_by_role_and_label(Role::Button, "↺ Elias Rook")
            .is_some(),
        "the other speaker should head the list: {:?}",
        popup_labels(&fixture)
    );
    fixture.harness.key_press(Key::Enter);
    fixture.harness.run_steps(3);
    let paragraphs = paragraph_summary(&fixture);
    assert_eq!(paragraphs[4].1, "Elias Rook", "{paragraphs:?}");
    assert_eq!(paragraphs.last().unwrap().0, "dialogue", "{paragraphs:?}");
    assert_eq!(paragraphs.len(), 6);
}

/// An empty paragraph still reports its style's margin, which the editor
/// uses to draw the caret there.
#[test]
fn empty_paragraph_leading_follows_the_style() {
    let sheet = portmanteau_core::StyleSheet::film_screenplay(
        &portmanteau_core::ElementStyles::default(),
    );
    let dialogue = &sheet.style("dialogue").unwrap().format;
    assert!(paragraph_leading(dialogue, 1.0, 600.0, 0, 12.0) > 40.0);
    let character = &sheet.style("character").unwrap().format;
    assert!(paragraph_leading(character, 1.0, 600.0, 0, 12.0) > 100.0);
    let action = &sheet.style("action").unwrap().format;
    assert_eq!(paragraph_leading(action, 1.0, 600.0, 0, 12.0), 0.0);
}

#[test]
fn cue_list_merges_script_short_forms_into_database_names() {
    use portmanteau_core::Block;
    let blocks = vec![
        Block::new(ElementKind::Character, "ELIAS"),
        Block::new(ElementKind::Dialogue, "Hm."),
        Block::new(ElementKind::Character, "MARA"),
        Block::new(ElementKind::Dialogue, "Yes."),
        Block::new(ElementKind::Character, "BOY"),
        Block::new(ElementKind::Dialogue, "No."),
        Block::new(ElementKind::Character, ""),
    ];
    let cast: Vec<String> = ["Mara Venn", "Elias Rook", "The Boy", "Ruth Alder"]
        .iter()
        .map(|name| name.to_string())
        .collect();
    let labels: Vec<String> = cue_suggestions(&blocks, 6, "", &cast)
        .into_iter()
        .map(|suggestion| suggestion.insert)
        .collect();
    assert_eq!(labels, vec!["Mara Venn", "The Boy", "Elias Rook", "Ruth Alder"]);
}

#[test]
fn clicking_an_autocomplete_name_fills_the_block() {
    let mut fixture = click_harness();
    fixture.open_character_popup();

    fixture
        .harness
        .get_by_role_and_label(Role::Button, "Mara Venn")
        .click();
    fixture.harness.run();

    assert_eq!(
        fixture.text(),
        "Mara Venn",
        "clicking a suggested name should store it in the Character block"
    );
    assert!(
        fixture.app.borrow().new_character.is_none(),
        "choosing a name must not open the new-character modal"
    );
}

#[test]
fn clicking_new_character_opens_the_modal() {
    let mut fixture = click_harness();
    // An unknown name leaves the sentinel as the only suggestion.
    fixture.type_word("Zorbo");
    let before = fixture.text();
    assert_eq!(before, "Zorbo", "the cue preserves typed case");
    assert!(
        fixture
            .harness
            .query_by_role_and_label(Role::Button, "Mara Venn")
            .is_none(),
        "a name that matches no sheet must not offer characters"
    );

    fixture
        .harness
        .get_by_role_and_label(Role::Button, "+ New character…")
        .click();
    fixture.harness.run();

    let app = fixture.app.borrow();
    let state = app
        .new_character
        .as_ref()
        .expect("clicking '+ New character…' should open the modal state");
    assert_eq!(state.doc_id, fixture.doc_id);
    assert_eq!(state.block, 0);
    assert_eq!(
        fixture.text(),
        before,
        "the sentinel the popup inserted must be undone before the modal opens"
    );
}

#[test]
fn clicking_a_palette_element_changes_the_block_type() {
    let mut fixture = click_harness();
    assert_eq!(fixture.kind(), ElementKind::Character);

    fixture.harness.run();
    fixture
        .harness
        .get_all_by_role(Role::ComboBox)
        .next()
        .expect("the style dropdown should show the current style")
        .click();
    fixture.harness.run();
    fixture
        .harness
        .get_by_label("Dialogue")
        .click();
    fixture.harness.run();

    assert_eq!(
        fixture.kind(),
        ElementKind::Dialogue,
        "choosing a style from the toolbar dropdown should retype the selected block"
    );
    assert_eq!(fixture.app.borrow().selected_block, 0);
}

#[test]
fn layouter_underlines_misspelled_words_and_not_correct_ones() {
    let checker = crate::spellcheck::load("en_US");
    let text = "the qik brown foxx";
    let spans = checker.misspelled_spans(text);
    assert_eq!(spans, vec![(4, 7), (14, 18)]);
    let job = spell_layout_job(text, &spans, &egui::TextFormat::default());
    assert_eq!(job.text, text, "the layouter must preserve the text");
    let underlined: Vec<&str> = job
        .sections
        .iter()
        .filter(|section| section.format.underline != Stroke::NONE)
        .map(|section| &text[section.byte_range.start.0..section.byte_range.end.0])
        .collect();
    assert_eq!(
        underlined,
        vec!["qik", "foxx"],
        "only misspelled words get the squiggle"
    );

    let clean = "the brown fox jumps";
    let spans = checker.misspelled_spans(clean);
    assert!(spans.is_empty());
    let job = spell_layout_job(clean, &spans, &egui::TextFormat::default());
    assert!(
        job.sections
            .iter()
            .all(|section| section.format.underline == Stroke::NONE),
        "correct prose must produce no underline sections"
    );

    // Empty text still yields one section, like `single_section`.
    let job = spell_layout_job("", &[], &egui::TextFormat::default());
    assert_eq!(job.sections.len(), 1);
    assert_eq!(job.text, "");
}

#[test]
fn spell_menu_draws_without_a_click() {
    let checker = crate::spellcheck::load("en_US");
    let ctx = headless_ctx();
    let mut seen = Vec::new();
    ctx.run_ui(RawInput::default(), |ui| {
        seen.push(spell_menu_ui(ui, &checker, "helo", 2).is_none());
    })
    .drop_without_applying_deltas();
    // The menu was drawn without a click; no choice is made.
    assert_eq!(seen, vec![true]);
}

#[test]
fn right_click_menu_ignores_a_word_for_the_session() {
    let mut app = PortmanteauApp::new(None);
    app.settings.spellcheck = true;
    app.show_spelling = false;
    app.view = View::Write;
    app.write_mode = WriteMode::Continuous;
    let doc_id = app
        .ws
        .project
        .documents
        .iter()
        .find(|d| d.kind == DocKind::Chapter)
        .map(|d| d.id.clone())
        .expect("the demo has a prose chapter");
    if let Some(doc) = app.ws.project.document_mut(&doc_id) {
        doc.set_plain_text("qik");
    }
    app.selected = Some(doc_id.clone());
    assert!(!app.spell.is_correct("qik"), "the fixture word is misspelled");

    let app = Rc::new(RefCell::new(app));
    let ui_app = Rc::clone(&app);
    let mut themed = false;
    let mut ready = false;
    let mut harness = Harness::builder()
        .with_size(SCREEN)
        .with_max_steps(64)
        .with_accessibility_check(false)
        .build_ui(move |ui| {
            if !themed {
                crate::theme::install(ui.ctx());
                themed = true;
            }
            if !ready {
                ready = true;
                return;
            }
            egui::CentralPanel::default().show(ui, |ui| {
                editor::show(&mut ui_app.borrow_mut(), ui);
            });
        });
    harness.run_steps(4);

    // The prose body is the only multiline text input on the page.
    harness
        .get_by_role(Role::MultilineTextInput)
        .click_secondary();
    harness.run();

    harness
        .get_by_role_and_label(Role::Button, "Ignore for this session")
        .click();
    harness.run();

    assert!(
        app.borrow().spell.is_correct("qik"),
        "the right-click menu should ignore the word for this session"
    );
}

#[test]
fn spell_actions_edit_prose_script_and_ignore_a_word() {
    let mut app = PortmanteauApp::new(None);
    let prose_id = app
        .ws
        .project
        .documents
        .iter()
        .find(|d| d.kind == DocKind::Chapter)
        .map(|d| d.id.clone())
        .expect("the demo has a prose chapter");
    let script_id = app
        .ws
        .project
        .documents
        .iter()
        .find(|d| d.medium.is_script())
        .map(|d| d.id.clone())
        .expect("the demo has a script document");

    if let Some(doc) = app.ws.project.document_mut(&prose_id) {
        doc.set_plain_text("the qik brown foxx");
    }
    if let Some(doc) = app.ws.project.document_mut(&script_id) {
        set_script_block(doc, 0, ElementKind::Action, "the qik brown foxx");
    }
    app.ws.dirty = false;

    apply_spell_actions(
        &mut app,
        vec![SpellAction::Replace {
            doc_id: prose_id.clone(),
            range: 4..7,
            replacement: "quick".into(),
        }],
    );
    assert_eq!(
        app.ws.project.document(&prose_id).unwrap().body_text(),
        "the quick brown foxx",
        "the prose body should take the suggestion"
    );
    assert!(app.ws.dirty, "a replacement marks the workspace dirty");

    apply_spell_actions(
        &mut app,
        vec![SpellAction::Replace {
            doc_id: script_id.clone(),
            range: 4..7,
            replacement: "quick".into(),
        }],
    );
    assert_eq!(
        block_text(&app, &script_id, 0),
        "the quick brown foxx",
        "the screenplay block should take the suggestion"
    );

    // An out-of-range span is ignored rather than panicking or corrupting
    // the text.
    apply_spell_actions(
        &mut app,
        vec![SpellAction::Replace {
            doc_id: prose_id.clone(),
            range: 999..1002,
            replacement: "x".into(),
        }],
    );
    assert_eq!(
        app.ws.project.document(&prose_id).unwrap().body_text(),
        "the quick brown foxx"
    );

    apply_spell_actions(
        &mut app,
        vec![SpellAction::Ignore("zzzzqqq".into())],
    );
    assert!(app.spell.is_correct("zzzzqqq"), "ignored words are accepted");
}

#[test]
fn replacing_a_misspelled_word_keeps_bold_and_every_match() {
    let mut app = PortmanteauApp::new(None);
    let id = app.ws.project.add_document(None, "Spell", DocKind::Chapter, Medium::Prose);
    {
        let doc = app.ws.project.document_mut(&id).unwrap();
        doc.set_plain_text("the Qik fox and the qik dog");
        // Bold the second one.
        assert!(doc.content.toggle_mark(20..23, portmanteau_core::InlineMark::Bold));
    }
    let text = app.ws.project.document(&id).unwrap().content.editor_text();
    let mut ranges = word_ranges(&text, "qik");
    assert_eq!(ranges.len(), 2);
    ranges.sort_by_key(|range| std::cmp::Reverse(range.start));
    let actions = ranges
        .into_iter()
        .map(|range| SpellAction::Replace {
            doc_id: id.clone(),
            replacement: match_initial_case(&text[range.clone()], "quick"),
            range,
        })
        .collect();
    apply_spell_actions(&mut app, actions);
    let content = &app.ws.project.document(&id).unwrap().content;
    assert_eq!(content.editor_text(), "the Quick fox and the quick dog");
    assert_eq!(content.marks_in(22..27), [portmanteau_core::InlineMark::Bold], "the new word keeps the bold");
    assert!(content.marks_in(4..9).is_empty());
}

/// Capability probes for the automated UI harness.
///
/// These do not guard product behaviour in their own right; they prove
/// that a headless `egui_kittest` test can simulate the mouse and keyboard
/// and read widget state back out. When one fails it is evidence that the
/// harness (or the product) cannot support the script-mode diagnostics we
/// need, not necessarily that the fixture is wrong.
#[cfg(test)]
mod interaction_probe {
    use super::*;
    use egui_kittest::kittest::NodeT;

    /// Build a harness for `draw`, installing the bundled fonts on the
    /// first (discarded) frame and letting focus and layout settle.
    fn probe_harness(
        app: PortmanteauApp,
        draw: fn(&mut PortmanteauApp, &mut egui::Ui),
    ) -> (Harness<'static>, Rc<RefCell<PortmanteauApp>>) {
        let app = Rc::new(RefCell::new(app));
        let ui_app = Rc::clone(&app);
        let mut themed = false;
        let mut ready = false;
        let mut harness = Harness::builder()
            .with_size(SCREEN)
            .with_max_steps(64)
            .with_accessibility_check(false)
            .build_ui(move |ui| {
                if !themed {
                    crate::theme::install(ui.ctx());
                    themed = true;
                }
                if !ready {
                    ready = true;
                    return;
                }
                egui::CentralPanel::default().show(ui, |ui| {
                    draw(&mut ui_app.borrow_mut(), ui);
                });
            });
        harness.run_steps(4);
        (harness, app)
    }

    /// Read the caret's character index from the text edit's stored state.
    fn caret_index(harness: &Harness<'_>, id: Id) -> usize {
        egui::text_edit::TextEditState::load(&harness.ctx, id)
            .and_then(|state| state.cursor.char_range())
            .map(|range| range.primary.index.0)
            .expect("the text edit should have stored a caret")
    }

    /// Read the full selection range (primary and secondary cursors).
    fn caret_range(harness: &Harness<'_>, id: Id) -> egui::text::CCursorRange {
        egui::text_edit::TextEditState::load(&harness.ctx, id)
            .and_then(|state| state.cursor.char_range())
            .expect("the text edit should have stored a caret range")
    }

    #[test]
    fn mouse_opens_reads_and_selects_the_spelling_language_combo() {
        let mut app = PortmanteauApp::new(None);
        app.settings.spellcheck = false;
        // `new` reads the writer's saved defaults; pin the fixture so the
        // test does not depend on the machine it runs on.
        app.settings.language = "en_US".into();
        app.view = View::Settings;
        app.settings_tab = 0;
        let (mut harness, app) = probe_harness(app, crate::ui::views::show);

        // Open the ComboBox with a simulated pointer click.
        harness.get_all_by_role(Role::ComboBox).nth(1).expect("the spelling language combo").click();
        harness.run_steps(2);

        // Read every option label out of the open popup. This is the
        // capability the script-mode diagnostics need: the menu contents
        // must be visible in the accessibility tree, not just painted.
        let labels: Vec<String> = harness
            .get_all_by_role(Role::Button)
            .filter_map(|node| node.accesskit_node().label())
            .collect();
        assert!(
            labels.iter().any(|label| label == "English (US)"),
            "the open dropdown should expose English (US); saw {labels:?}"
        );
        assert!(
            labels.iter().any(|label| label == "English (UK)"),
            "the open dropdown should expose English (UK); saw {labels:?}"
        );

        // Select an item and read the resulting application state.
        harness
            .get_by_role_and_label(Role::Button, "English (UK)")
            .click();
        harness.run_steps(2);
        assert_eq!(
            app.borrow().settings.language,
            "en_GB",
            "clicking English (UK) should update the stored language"
        );
    }

    #[test]
    fn keyboard_types_into_a_script_block_and_arrow_left_moves_the_caret() {
        let (mut app, doc_id) = script_fixture();
        if let Some(doc) = app.ws.project.document_mut(&doc_id) {
            set_script_block(doc, 0, ElementKind::Action, "seed");
        }
        app.selected_block = 0;
        app.block_focus = Some(0);
        let (mut harness, app) = probe_harness(app, editor::show);

        let id = block_id(&doc_id, 0);
        // The value query also finds the widget's TextRun child, so pick
        // the editable node by role.
        harness
            .get_all_by_value("seed")
            .find(|node| node.accesskit_node().role() == Role::MultilineTextInput)
            .expect("block 0 should be a multiline input holding the seed text")
            .focus();
        harness.run_steps(2);
        assert!(
            harness.ctx.memory(|memory| memory.has_focus(id)),
            "the script block should accept focus from the accessibility tree"
        );

        // Send text through the node API. It appends at the caret, which
        // starts at the end of the focused multiline widget.
        harness
            .get_all_by_value("seed")
            .find(|node| node.accesskit_node().role() == Role::MultilineTextInput)
            .expect("block 0 should still be a multiline input holding the seed text")
            .type_text("hello");
        harness.run_steps(2);
        assert_eq!(
            block_text(&app.borrow(), &doc_id, 0),
            "seedhello",
            "typed text should reach the script block"
        );
        assert_eq!(caret_index(&harness, id), 9, "the caret follows the text");

        // A plain arrow key must move the text caret, not the widget focus.
        harness.key_press(Key::ArrowLeft);
        harness.run_steps(2);
        assert_eq!(
            caret_index(&harness, id),
            8,
            "ArrowLeft should move the caret one character left"
        );
        assert!(
            harness.ctx.memory(|memory| memory.has_focus(id)),
            "ArrowLeft must not move focus off the block"
        );
    }

    #[test]
    fn script_character_dropdown_exposes_names_and_click_fills_the_block() {
        let mut fixture = click_harness();
        assert_eq!(fixture.text(), "", "the probe starts from an empty cue");

        // Find the empty multiline block (the fixture's block 0), focus it
        // and type a query that matches both demo characters. "e" matches
        // "Mara Venn" and "Elias Rook".
        fixture
            .harness
            .get_all_by_role(Role::MultilineTextInput)
            .find(|node| node.value().as_deref() == Some(""))
            .expect("the empty Character block should be a multiline input")
            .focus();
        fixture.harness.run_steps(2);
        fixture
            .harness
            .get_all_by_role(Role::MultilineTextInput)
            .find(|node| node.value().as_deref() == Some(""))
            .expect("the empty Character block should still be a multiline input")
            .type_text("e");
        fixture.harness.run_steps(2);

        // Read the accessible popup contents.
        let labels: Vec<String> = fixture
            .harness
            .get_all_by_role(Role::Button)
            .filter_map(|node| node.accesskit_node().label())
            .collect();
        assert!(
            labels.iter().any(|label| label == "Mara Venn"),
            "the character popup should expose Mara Venn; saw {labels:?}"
        );
        assert!(
            labels.iter().any(|label| label == "Elias Rook"),
            "the character popup should expose Elias Rook; saw {labels:?}"
        );
        assert!(
            !labels.iter().any(|label| label == "+ New character…"),
            "a filtered list must not also offer the new-character row; saw {labels:?}"
        );

        fixture
            .harness
            .get_by_role_and_label(Role::Button, "Mara Venn")
            .click();
        fixture.harness.run_steps(2);
        assert_eq!(
            fixture.text(),
            "Mara Venn",
            "clicking a name should fill the Character block"
        );
        assert!(
            fixture.app.borrow().new_character.is_none(),
            "choosing a name must not open the new-character modal"
        );
    }

    /// An empty cue in a back-and-forth offers the other half of the last
    /// two distinct speakers as the single suggestion.
    #[test]
    fn popup_offers_the_next_speaker_for_an_empty_cue() {
        let (mut app, doc_id) = script_fixture();
        if let Some(doc) = app.ws.project.document_mut(&doc_id) {
            doc.set_script_blocks(vec![
                portmanteau_core::Block::new(ElementKind::Character, "MARA"),
                portmanteau_core::Block::new(ElementKind::Dialogue, "One."),
                portmanteau_core::Block::new(ElementKind::Character, "BOY"),
                portmanteau_core::Block::new(ElementKind::Dialogue, "Two."),
                portmanteau_core::Block::new(ElementKind::Character, ""),
            ]);
        }
        app.selected_block = 4;
        app.block_focus = Some(4);
        let (mut harness, app) = real_harness(app, SCREEN, None, 4, editor::show);

        let id = block_id(&doc_id, 4);
        assert!(
            harness.ctx.memory(|memory| memory.has_focus(id)),
            "the empty cue should hold focus"
        );
        assert!(
            harness
                .query_by_role_and_label(Role::Button, "↺ Mara Venn")
                .is_some(),
            "an empty cue should offer the next speaker as its suggestion"
        );

        harness.key_press(Key::Enter);
        harness.run_steps(2);
        assert_eq!(
            block_text(&app.borrow(), &doc_id, 4),
            "Mara Venn",
            "Enter on the next-speaker suggestion fills the cue with the database name"
        );
    }

    #[test]
    fn arrow_down_stays_inside_the_focused_script_block() {
        let (mut app, doc_id) = script_fixture();
        if let Some(doc) = app.ws.project.document_mut(&doc_id) {
            set_script_block(doc, 0, ElementKind::Action, "one\ntwo");
        }
        app.selected_block = 0;
        app.block_focus = Some(0);
        let (mut harness, app) = probe_harness(app, editor::show);

        let id = block_id(&doc_id, 0);
        assert!(
            harness.ctx.memory(|memory| memory.has_focus(id)),
            "block 0 should be focused before the arrow key"
        );
        let selected_before = app.borrow().selected_block;

        // Put the caret at the very start so ArrowDown has a line to enter.
        let mut state =
            egui::text_edit::TextEditState::load(&harness.ctx, id).unwrap_or_default();
        state.cursor.set_char_range(Some(egui::text::CCursorRange::one(
            egui::text::CCursor::new(0),
        )));
        state.store(&harness.ctx, id);
        harness.run_steps(1);
        assert_eq!(caret_index(&harness, id), 0, "caret starts on line one");

        harness.key_press(Key::ArrowDown);
        harness.run_steps(2);

        // The bug we are probing: arrows must stay in the text, not move
        // the editor's block selection or the keyboard focus.
        assert_eq!(
            app.borrow().selected_block,
            selected_before,
            "ArrowDown must not change the selected block"
        );
        assert!(
            harness.ctx.memory(|memory| memory.has_focus(id)),
            "ArrowDown must not move focus to another block"
        );
        assert_eq!(
            caret_index(&harness, id),
            4,
            "ArrowDown should move the caret to the start of the second line"
        );
    }

    // ---- Real-pointer probes ---------------------------------------
    //
    // The probes above use `Node::click()`. In egui_kittest 0.37 that is
    // *already* a real pointer sequence (PointerMoved, then a primary
    // button press, then the release), because `Harness::step` gives every
    // queued event its own frame. `Node::click_accesskit()` is the API that
    // sends `accesskit::Action::Click` and bypasses the pointer. This
    // version of kittest has no `simulate_click()`; the helpers below spell
    // the pointer sequence out event by event and, unlike `Node::click()`,
    // re-read the target's rect between frames so a popup that moves or
    // closes is observed rather than clicked at a stale position.

    /// Real app window: the shell is 1440x930.
    const REAL_SCREEN: Vec2 = Vec2::new(1440.0, 930.0);

    /// A harness that can also narrow the drawing column, mimicking the
    /// real shell where the rail, binder and inspector leave the editor
    /// roughly 800 px of the 1440 px window.
    fn real_harness(
        app: PortmanteauApp,
        size: Vec2,
        editor_width: Option<f32>,
        settle: usize,
        draw: fn(&mut PortmanteauApp, &mut egui::Ui),
    ) -> (Harness<'static>, Rc<RefCell<PortmanteauApp>>) {
        let app = Rc::new(RefCell::new(app));
        let ui_app = Rc::clone(&app);
        let mut themed = false;
        let mut ready = false;
        let mut harness = Harness::builder()
            .with_size(size)
            .with_max_steps(96)
            .with_accessibility_check(false)
            .build_ui(move |ui| {
                if !themed {
                    crate::theme::install(ui.ctx());
                    themed = true;
                }
                if !ready {
                    ready = true;
                    return;
                }
                egui::CentralPanel::default().show(ui, |ui| {
                    let Some(width) = editor_width else {
                        draw(&mut ui_app.borrow_mut(), ui);
                        return;
                    };
                    // Centre the editor column, leaving the rest for the
                    // shell's rail/binder/inspector.
                    ui.vertical_centered(|ui| {
                        ui.set_max_width(width);
                        ui.allocate_ui_with_layout(
                            Vec2::new(width, ui.available_height()),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                draw(&mut ui_app.borrow_mut(), ui);
                            },
                        );
                    });
                });
            });
        harness.run_steps(settle);
        (harness, app)
    }

    fn pointer_move(harness: &mut Harness<'_>, pos: Pos2) {
        harness.input_mut().events.push(Event::PointerMoved(pos));
        harness.run_steps(1);
    }

    fn pointer_button(harness: &mut Harness<'_>, pos: Pos2, pressed: bool) {
        harness.input_mut().events.push(Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        harness.run_steps(1);
    }

    fn center_of(harness: &Harness<'_>, role: Role, label: &str) -> Option<Pos2> {
        harness
            .query_by_role_and_label(role, label)
            .map(|node| node.rect().center())
    }

    /// A real primary click: move, re-read the rect, press, hold for
    /// `hold_frames`, re-read, release. The re-reads are the point: a real
    /// pointer cannot click a node that has already disappeared.
    fn real_click(
        harness: &mut Harness<'_>,
        role: Role,
        label: &str,
        hold_frames: usize,
    ) {
        let pos = center_of(harness, role, label)
            .unwrap_or_else(|| panic!("{role:?} {label:?} is not in the tree before the click"));
        pointer_move(harness, pos);
        let down = center_of(harness, role, label).unwrap_or(pos);
        pointer_button(harness, down, true);
        if hold_frames > 0 {
            harness.run_steps(hold_frames);
        }
        let up = center_of(harness, role, label).unwrap_or(down);
        pointer_button(harness, up, false);
    }

    fn empty_multiline_center(harness: &Harness<'_>) -> Option<Pos2> {
        harness
            .get_all_by_role(Role::MultilineTextInput)
            .find(|node| node.value().as_deref() == Some(""))
            .map(|node| node.rect().center())
    }

    /// Focus a script block with a real click and type a character cue.
    fn click_into_empty_character_block(harness: &mut Harness<'_>, doc_id: &str) {
        let pos = empty_multiline_center(harness)
            .expect("the fixture should expose one empty Character input");
        pointer_move(harness, pos);
        let pos = empty_multiline_center(harness)
            .expect("the empty Character input should survive the pointer move");
        pointer_button(harness, pos, true);
        pointer_button(harness, pos, false);
        harness.run_steps(2);
        assert!(
            harness
                .ctx
                .memory(|memory| memory.has_focus(block_id(doc_id, 0))),
            "a real pointer click should focus the Character block"
        );

        harness.input_mut().events.push(Event::Text("ma".into()));
        harness.run_steps(2);
        assert!(
            harness
                .query_by_role_and_label(Role::Button, "Mara Venn")
                .is_some(),
            "typing into the clicked cue should open the completion popup"
        );
    }

    fn set_caret(harness: &Harness<'_>, id: Id, index: usize) {
        let mut state =
            egui::text_edit::TextEditState::load(&harness.ctx, id).unwrap_or_default();
        state.cursor.set_char_range(Some(egui::text::CCursorRange::one(
            egui::text::CCursor::new(index),
        )));
        state.store(&harness.ctx, id);
    }

    #[test]
    fn real_pointer_click_on_a_character_name_fills_the_block() {
        let (app, doc_id) = click_fixture();
        let mut app = app;
        // No queued focus: the pointer click has to do the focusing.
        app.block_focus = None;
        let (mut harness, app) = real_harness(app, SCREEN, None, 4, editor::show);
        click_into_empty_character_block(&mut harness, &doc_id);

        real_click(&mut harness, Role::Button, "Mara Venn", 2);
        harness.run_steps(2);

        assert_eq!(
            block_text(&app.borrow(), &doc_id, 0),
            "Mara Venn",
            "a real pointer click on the suggestion should fill the cue"
        );
        assert!(
            app.borrow().new_character.is_none(),
            "choosing a name with the pointer must not open the new-character modal"
        );
    }

    #[test]
    fn real_pointer_click_on_new_character_opens_the_modal() {
        let (app, doc_id) = click_fixture();
        let mut app = app;
        app.block_focus = None;
        let (mut harness, app) = real_harness(app, SCREEN, None, 4, editor::show);
        click_into_empty_character_block(&mut harness, &doc_id);

        // Extend "MA" into a word that matches no sheet, so the popup's
        // only row is the new-character action.
        harness.input_mut().events.push(Event::Text("zz".into()));
        harness.run_steps(2);

        real_click(&mut harness, Role::Button, "+ New character…", 2);
        harness.run_steps(2);

        let borrowed = app.borrow();
        let state = borrowed
            .new_character
            .as_ref()
            .expect("a real pointer click should open the new-character modal");
        assert_eq!(state.doc_id, doc_id);
        assert_eq!(state.block, 0);
        assert_eq!(
            block_text(&borrowed, &doc_id, 0),
            "mazz",
            "the popup's sentinel insert must be undone before the modal opens"
        );
    }

    #[test]
    fn real_pointer_hover_does_not_dismiss_the_character_popup() {
        let (app, doc_id) = click_fixture();
        let mut app = app;
        app.block_focus = None;
        let (mut harness, app) = real_harness(app, SCREEN, None, 4, editor::show);
        click_into_empty_character_block(&mut harness, &doc_id);

        // A human moves the pointer onto the popup and dwells there before
        // pressing. CompletionPopup disables focus surrender while hovered,
        // so the widget must keep focus and the popup must stay open.
        let pos = center_of(&harness, Role::Button, "Mara Venn")
            .expect("Mara Venn should be in the open popup");
        pointer_move(&mut harness, pos);
        harness.run_steps(6);
        assert!(
            harness
                .query_by_role_and_label(Role::Button, "Mara Venn")
                .is_some(),
            "hovering the popup for several frames must not dismiss it"
        );

        // Finish the click from where the pointer already is.
        let pos = center_of(&harness, Role::Button, "Mara Venn")
            .expect("Mara Venn should still be in the open popup");
        pointer_button(&mut harness, pos, true);
        pointer_button(&mut harness, pos, false);
        harness.run_steps(2);
        assert_eq!(block_text(&app.borrow(), &doc_id, 0), "Mara Venn");
    }

    #[test]
    fn real_pointer_character_popup_works_at_the_real_editor_width() {
        let (app, doc_id) = click_fixture();
        let mut app = app;
        app.block_focus = None;
        // 1440x930 window with ~800 px left for the editor once the rail,
        // binder and inspector are drawn.
        let (mut harness, app) = real_harness(app, REAL_SCREEN, Some(800.0), 4, editor::show);
        click_into_empty_character_block(&mut harness, &doc_id);

        real_click(&mut harness, Role::Button, "Mara Venn", 2);
        harness.run_steps(2);
        assert_eq!(
            block_text(&app.borrow(), &doc_id, 0),
            "Mara Venn",
            "the narrowed editor column should behave like the full-width harness"
        );
    }

    #[test]
    fn real_pointer_selects_the_spelling_language() {
        let mut app = PortmanteauApp::new(None);
        app.settings.spellcheck = false;
        app.settings.language = "en_US".into();
        app.view = View::Settings;
        app.settings_tab = 0;
        let (mut harness, app) = real_harness(app, REAL_SCREEN, None, 4, crate::ui::views::show);

        // Open the ComboBox with the pointer, then pick an item with it.
        // The ComboBox node is unlabelled in older egui builds, so click
        // by role rather than by label.
        let combo = harness.get_all_by_role(Role::ComboBox).nth(1).expect("the spelling language combo").rect().center();
        pointer_move(&mut harness, combo);
        let combo = harness.get_all_by_role(Role::ComboBox).nth(1).expect("the spelling language combo").rect().center();
        pointer_button(&mut harness, combo, true);
        pointer_button(&mut harness, combo, false);
        harness.run_steps(2);
        real_click(&mut harness, Role::Button, "English (UK)", 2);
        harness.run_steps(2);

        assert_eq!(
            app.borrow().settings.language,
            "en_GB",
            "a real pointer click on English (UK) should update the stored language"
        );
    }

    /// Build the multiline fixture and settle it so the focus-lock filter
    /// has been installed by a prior frame.
    fn settled_multiline(
        text: &str,
    ) -> (Harness<'static>, Rc<RefCell<PortmanteauApp>>, String, Id) {
        let (mut app, doc_id) = script_fixture();
        if let Some(doc) = app.ws.project.document_mut(&doc_id) {
            set_script_block(doc, 0, ElementKind::Action, text);
        }
        app.selected_block = 0;
        app.block_focus = Some(0);
        let (harness, app) = real_harness(app, SCREEN, None, 4, editor::show);
        let id = block_id(&doc_id, 0);
        assert!(
            harness.ctx.memory(|memory| memory.has_focus(id)),
            "the block should hold focus after the settle frames"
        );
        (harness, app, doc_id, id)
    }

    #[test]
    fn arrow_down_and_up_stay_in_a_multiline_script_block() {
        let (mut harness, app, _doc_id, id) = settled_multiline("one\ntwo");
        set_caret(&harness, id, 0);
        harness.run_steps(1);
        assert_eq!(caret_index(&harness, id), 0, "caret starts on line one");

        harness.key_press(Key::ArrowDown);
        harness.run_steps(2);
        assert_eq!(
            app.borrow().selected_block,
            0,
            "ArrowDown must not change the selected block"
        );
        assert!(
            harness.ctx.memory(|memory| memory.has_focus(id)),
            "ArrowDown must not move focus to another block"
        );
        assert_eq!(
            caret_index(&harness, id),
            4,
            "ArrowDown should move the caret to the start of the second line"
        );

        harness.key_press(Key::ArrowUp);
        harness.run_steps(2);
        assert!(
            harness.ctx.memory(|memory| memory.has_focus(id)),
            "ArrowUp must not move focus to another block"
        );
        assert_eq!(
            caret_index(&harness, id),
            0,
            "ArrowUp should return the caret to the start of the first line"
        );
        assert_eq!(app.borrow().selected_block, 0);
    }

    /// Word-processor modifiers must keep working in a script block:
    /// Shift+Arrow selects, Ctrl+Arrow jumps a whole word, and a plain
    /// arrow only moves the caret (never focus or the selected block).
    #[test]
    fn script_shift_ctrl_and_plain_arrows_move_the_caret_not_the_focus() {
        let (mut harness, app, _doc_id, id) = settled_multiline("one two three");
        set_caret(&harness, id, 0);
        harness.run_steps(1);
        assert_eq!(caret_index(&harness, id), 0);

        harness.key_press_modifiers(Modifiers::SHIFT, Key::ArrowRight);
        harness.run_steps(2);
        let range = caret_range(&harness, id);
        assert_eq!(
            (range.primary.index.0, range.secondary.index.0),
            (1, 0),
            "Shift+ArrowRight should extend a selection one character"
        );
        assert!(
            harness.ctx.memory(|memory| memory.has_focus(id)),
            "Shift+ArrowRight must not move focus"
        );
        assert_eq!(app.borrow().selected_block, 0);

        set_caret(&harness, id, 0);
        harness.run_steps(1);
        harness.key_press_modifiers(Modifiers::CTRL, Key::ArrowRight);
        harness.run_steps(2);
        let range = caret_range(&harness, id);
        assert_eq!(
            (range.primary.index.0, range.secondary.index.0),
            (3, 3),
            "Ctrl+ArrowRight should jump to the end of the whole word"
        );
        assert!(
            harness.ctx.memory(|memory| memory.has_focus(id)),
            "Ctrl+ArrowRight must not move focus"
        );
        assert_eq!(app.borrow().selected_block, 0);

        set_caret(&harness, id, 4);
        harness.run_steps(1);
        harness.key_press(Key::ArrowLeft);
        harness.run_steps(2);
        assert_eq!(
            caret_index(&harness, id),
            3,
            "a plain arrow moves the caret one character"
        );
        assert!(
            harness.ctx.memory(|memory| memory.has_focus(id)),
            "a plain arrow must not move focus"
        );
        assert_eq!(app.borrow().selected_block, 0);

        harness.key_press(Key::ArrowRight);
        harness.run_steps(2);
        assert_eq!(caret_index(&harness, id), 4);
        assert!(
            harness.ctx.memory(|memory| memory.has_focus(id)),
            "a plain arrow must not move focus"
        );
        assert_eq!(app.borrow().selected_block, 0);
    }

    #[test]
    fn inline_format_toolbar_applies_bold_to_selected_prose() {
        let mut app = PortmanteauApp::new(None);
        app.settings.spellcheck = false;
        app.show_spelling = false;
        app.view = View::Write;
        let doc_id = app
            .ws
            .project
            .documents
            .iter()
            .find(|document| document.kind == DocKind::Chapter)
            .map(|document| document.id.clone())
            .expect("the demo has a prose chapter");
        app.ws
            .project
            .document_mut(&doc_id)
            .unwrap()
            .set_plain_text("hello world");
        app.selected = Some(doc_id.clone());
        let (mut harness, app) = real_harness(app, SCREEN, None, 4, editor::show);
        let id = Id::unique(("prose_body", doc_id.as_str()));

        harness
            .get_all_by_value("hello world")
            .find(|node| node.accesskit_node().role() == Role::MultilineTextInput)
            .expect("the prose flow should be in the accessibility tree")
            .focus();
        harness.run_steps(2);
        let mut state =
            egui::text_edit::TextEditState::load(&harness.ctx, id).unwrap_or_default();
        state.cursor.set_char_range(Some(egui::text::CCursorRange::two(
            egui::text::CCursor::new(0),
            egui::text::CCursor::new(5),
        )));
        state.store(&harness.ctx, id);
        harness.run_steps(3);
        harness.get_by_role_and_label(Role::Button, "B").click();
        harness.run_steps(2);

        let borrowed = app.borrow();
        let content = &borrowed.ws.project.document(&doc_id).unwrap().content;
        let first = match &content.paragraphs[0].content[0] {
            portmanteau_core::InlineContent::Text(run) => run,
            _ => panic!("the first paragraph should begin with a text run"),
        };
        assert_eq!(first.text, "hello");
        assert!(
            first.marks.contains(&portmanteau_core::InlineMark::Bold),
            "the toolbar should apply Bold to the selected text range"
        );
    }

    #[test]
    fn arrow_down_navigates_to_the_next_styled_paragraph_in_one_flow() {
        let (mut app, doc_id) = script_fixture();
        if let Some(doc) = app.ws.project.document_mut(&doc_id) {
            doc.set_script_blocks(vec![
                portmanteau_core::Block::new(ElementKind::Action, "first line"),
                portmanteau_core::Block::new(ElementKind::Dialogue, "next paragraph"),
            ]);
        }
        app.block_focus = Some(0);
        let (mut harness, app) = probe_harness(app, editor::show);
        let id = block_id(&doc_id, 0);
        assert!(harness.ctx.memory(|memory| memory.has_focus(id)));
        set_caret(&harness, id, 0);
        harness.run_steps(1);

        harness.key_press(Key::ArrowDown);
        harness.run_steps(2);

        assert!(harness.ctx.memory(|memory| memory.has_focus(id)));
        assert!(
            caret_index(&harness, id) > 0,
            "ArrowDown should move through the shared styled-text flow"
        );
        assert!(app.borrow().selected_block < 2);
    }

    #[test]
    fn enter_applies_the_current_paragraphs_next_style() {
        let (mut app, doc_id) = script_fixture();
        if let Some(doc) = app.ws.project.document_mut(&doc_id) {
            doc.set_script_blocks(vec![portmanteau_core::Block::new(
                ElementKind::Character,
                "Mara Venn",
            )]);
        }
        app.block_focus = Some(0);
        let (mut harness, app) = probe_harness(app, editor::show);
        let id = block_id(&doc_id, 0);
        assert!(harness.ctx.memory(|memory| memory.has_focus(id)));

        harness.key_press(Key::Enter);
        harness.run_steps(2);

        let borrowed = app.borrow();
        let paragraph_styles: Vec<&str> = borrowed
            .ws
            .project
            .document(&doc_id)
            .unwrap()
            .content
            .paragraphs
            .iter()
            .map(|paragraph| paragraph.style_id.as_str())
            .collect();
        assert_eq!(paragraph_styles, vec!["character", "dialogue"]);
    }

    /// The same word-processor keys on the prose body.
    #[test]
    fn prose_shift_ctrl_and_plain_arrows_move_the_caret_not_the_focus() {
        let mut app = PortmanteauApp::new(None);
        app.settings.spellcheck = false;
        app.show_spelling = false;
        app.view = View::Write;
        app.write_mode = WriteMode::Continuous;
        let doc_id = app
            .ws
            .project
            .documents
            .iter()
            .find(|d| d.kind == DocKind::Chapter)
            .map(|d| d.id.clone())
            .expect("the demo has a prose chapter");
        if let Some(doc) = app.ws.project.document_mut(&doc_id) {
            doc.set_plain_text("one two three");
        }
        app.selected = Some(doc_id.clone());
        let (mut harness, app) = real_harness(app, SCREEN, None, 4, editor::show);
        let id = Id::unique(("prose_body", doc_id.as_str()));

        harness
            .get_all_by_value("one two three")
            .find(|node| node.accesskit_node().role() == Role::MultilineTextInput)
            .expect("the prose body should be a multiline input holding the seed text")
            .focus();
        harness.run_steps(2);
        assert!(
            harness.ctx.memory(|memory| memory.has_focus(id)),
            "the prose body should accept focus"
        );

        set_caret(&harness, id, 0);
        harness.run_steps(1);
        harness.key_press_modifiers(Modifiers::SHIFT, Key::ArrowRight);
        harness.run_steps(2);
        let range = caret_range(&harness, id);
        assert_eq!(
            (range.primary.index.0, range.secondary.index.0),
            (1, 0),
            "Shift+ArrowRight should extend a selection in prose"
        );
        assert!(
            harness.ctx.memory(|memory| memory.has_focus(id)),
            "Shift+ArrowRight must not move focus"
        );

        set_caret(&harness, id, 0);
        harness.run_steps(1);
        harness.key_press_modifiers(Modifiers::CTRL, Key::ArrowRight);
        harness.run_steps(2);
        let range = caret_range(&harness, id);
        assert_eq!(
            (range.primary.index.0, range.secondary.index.0),
            (3, 3),
            "Ctrl+ArrowRight should jump to the end of the whole word in prose"
        );
        assert!(
            harness.ctx.memory(|memory| memory.has_focus(id)),
            "Ctrl+ArrowRight must not move focus"
        );

        set_caret(&harness, id, 4);
        harness.run_steps(1);
        harness.key_press(Key::ArrowLeft);
        harness.run_steps(2);
        assert_eq!(
            caret_index(&harness, id),
            3,
            "a plain arrow moves the prose caret one character"
        );
        assert!(
            harness.ctx.memory(|memory| memory.has_focus(id)),
            "a plain arrow must not move focus"
        );
        assert_eq!(app.borrow().selected_block, 0);
    }

    #[test]
    fn prose_tab_indents_and_shift_tab_takes_it_back() {
        let mut app = PortmanteauApp::new(None);
        app.settings.spellcheck = false;
        app.show_spelling = false;
        app.view = View::Write;
        app.write_mode = WriteMode::Continuous;
        let doc_id = app
            .ws
            .project
            .documents
            .iter()
            .find(|d| d.kind == DocKind::Chapter)
            .map(|d| d.id.clone())
            .expect("the demo has a prose chapter");
        if let Some(doc) = app.ws.project.document_mut(&doc_id) {
            doc.set_plain_text("one two");
        }
        app.selected = Some(doc_id.clone());
        let (mut harness, app) = real_harness(app, SCREEN, None, 4, editor::show);
        let id = Id::unique(("prose_body", doc_id.as_str()));
        harness
            .get_all_by_value("one two")
            .find(|node| node.accesskit_node().role() == Role::MultilineTextInput)
            .expect("the prose body should be a multiline input")
            .focus();
        harness.run_steps(2);

        set_caret(&harness, id, 0);
        harness.run_steps(1);
        harness.key_press(Key::Tab);
        harness.run_steps(2);
        let text = |app: &Rc<RefCell<PortmanteauApp>>| {
            app.borrow().ws.project.document(&doc_id).unwrap().body_text()
        };
        assert_eq!(text(&app), "\tone two", "Tab puts a tab at the caret");
        assert!(harness.ctx.memory(|memory| memory.has_focus(id)), "Tab keeps the focus in the editor");

        harness.key_press_modifiers(Modifiers::SHIFT, Key::Tab);
        harness.run_steps(2);
        assert_eq!(text(&app), "one two", "Shift+Tab takes the tab off the start of the paragraph");
        assert!(harness.ctx.memory(|memory| memory.has_focus(id)));
    }

    #[test]
    fn arrow_down_on_a_single_line_script_block_keeps_focus() {
        let (mut harness, app, _doc_id, id) = settled_multiline("solo");
        set_caret(&harness, id, 0);
        harness.run_steps(1);

        harness.key_press(Key::ArrowDown);
        harness.run_steps(2);
        assert!(
            harness.ctx.memory(|memory| memory.has_focus(id)),
            "ArrowDown at the only line of a one-line block must not move focus"
        );
        assert_eq!(
            app.borrow().selected_block,
            0,
            "a one-line block keeps the selection"
        );
        // egui puts a vertical move with no line below at the end of the
        // only line ("solo" is four bytes). It stayed in this widget.
        assert_eq!(
            caret_index(&harness, id),
            4,
            "ArrowDown on a one-line block moves the caret to the line end"
        );

        harness.key_press(Key::ArrowUp);
        harness.run_steps(2);
        assert!(
            harness.ctx.memory(|memory| memory.has_focus(id)),
            "ArrowUp at the only line must not move focus either"
        );
        assert_eq!(caret_index(&harness, id), 0);
        assert_eq!(app.borrow().selected_block, 0);
    }

    /// The frame that first focuses the block has no stored EventFilter
    /// yet: egui reads the filter at the *start* of a frame, and a freshly
    /// requested focus carries a default filter until the widget has held
    /// focus for one full frame. The editor cancels the pending directional
    /// move for a focused block, so an unmodified arrow in that frame stays
    /// in the text.
    #[test]
    fn arrow_down_in_the_first_focus_frame_stays_in_the_block() {
        let (mut app, doc_id) = script_fixture();
        if let Some(doc) = app.ws.project.document_mut(&doc_id) {
            set_script_block(doc, 0, ElementKind::Action, "one\ntwo");
        }
        app.selected_block = 0;
        app.block_focus = Some(0);

        // Use the hand-driven context so no settle frame runs first.
        let ctx = headless_ctx();
        frame(&mut app, &ctx, vec![key(Key::ArrowDown, Modifiers::NONE)]);

        let id = block_id(&doc_id, 0);
        assert!(
            ctx.memory(|memory| memory.has_focus(id)),
            "an arrow in the frame that first focuses the block must leave \
             focus in the block; it moved to another element instead"
        );
        assert_eq!(app.selected_block, 0);
    }

    #[test]
    fn tab_in_the_first_focus_frame_cycles_the_element() {
        let (mut app, doc_id) = script_fixture();
        app.block_focus = Some(0);
        let ctx = headless_ctx();
        let id = block_id(&doc_id, 0);
        let medium = app.ws.project.document(&doc_id).unwrap().medium;
        let before = block_kind(&app, &doc_id, 0);
        let forward = before.next(medium);
        assert_ne!(before, forward, "the demo medium has more than one kind");

        // The same stale-filter frame as the arrow probe: Tab must cycle the
        // element instead of handing focus to the next widget.
        frame(&mut app, &ctx, vec![key(Key::Tab, Modifiers::NONE)]);
        assert_eq!(
            block_kind(&app, &doc_id, 0),
            forward,
            "Tab in the first focus frame should advance the element type"
        );
        assert!(
            ctx.memory(|memory| memory.has_focus(id)),
            "Tab in the first focus frame must not move focus out of the block"
        );
    }

    /// The frame after the focus request is the second stale-filter frame:
    /// egui resolved the arrow from the default filter at `begin_pass`
    /// before the TextEdit could install its own, so the editor's
    /// cancellation has to cover it too.
    #[test]
    fn arrow_down_on_the_second_frame_after_focus_stays_in_the_block() {
        let (mut app, doc_id) = script_fixture();
        if let Some(doc) = app.ws.project.document_mut(&doc_id) {
            set_script_block(doc, 0, ElementKind::Action, "one\ntwo");
        }
        app.selected_block = 0;
        app.block_focus = Some(0);
        let ctx = headless_ctx();
        let id = block_id(&doc_id, 0);

        // Frame one requests focus; no event yet.
        frame(&mut app, &ctx, Vec::new());
        assert!(
            ctx.memory(|memory| memory.has_focus(id)),
            "the first frame should focus the block"
        );

        frame(&mut app, &ctx, vec![key(Key::ArrowDown, Modifiers::NONE)]);
        assert!(
            ctx.memory(|memory| memory.has_focus(id)),
            "an arrow on the frame after the focus request must not move focus"
        );
        assert_eq!(app.selected_block, 0);
    }

    /// The realistic counterpart of the ignored probe above: a human clicks
    /// into the block and presses an arrow on a later frame. The click's
    /// frame installs the focus-lock filter, so the arrow is claimed by the
    /// TextEdit and focus does not move.
    #[test]
    fn arrow_down_after_a_real_pointer_click_stays_in_the_block() {
        let (mut app, doc_id) = script_fixture();
        if let Some(doc) = app.ws.project.document_mut(&doc_id) {
            set_script_block(doc, 0, ElementKind::Action, "one\ntwo");
        }
        app.block_focus = None;
        let (mut harness, app) = real_harness(app, SCREEN, None, 4, editor::show);

        let by_value = |harness: &Harness<'_>| {
            harness
                .get_all_by_value("one\ntwo")
                .find(|node| node.accesskit_node().role() == Role::MultilineTextInput)
                .map(|node| node.rect().center())
        };
        let pos = by_value(&harness).expect("the multiline block should be in the tree");
        pointer_move(&mut harness, pos);
        let pos = by_value(&harness).expect("the block should survive the pointer move");
        pointer_button(&mut harness, pos, true);
        pointer_button(&mut harness, pos, false);
        harness.run_steps(2);

        let id = block_id(&doc_id, 0);
        assert!(
            harness.ctx.memory(|memory| memory.has_focus(id)),
            "the click should focus the block"
        );
        set_caret(&harness, id, 0);
        harness.run_steps(1);
        harness.key_press(Key::ArrowDown);
        harness.run_steps(2);

        assert!(
            harness.ctx.memory(|memory| memory.has_focus(id)),
            "an arrow after a mouse click must stay in the block"
        );
        assert_eq!(app.borrow().selected_block, 0);
        assert_eq!(caret_index(&harness, id), 4);
    }

    /// The other delivery path: `accesskit::Action::Click` with no pointer
    /// events at all. egui routes it to the same button handler, so the
    /// cue fills too — which is exactly why an AccessKit-driven probe
    /// cannot prove that a *mouse* click works. Kept for comparison.
    #[test]
    fn accesskit_action_click_also_fills_the_block() {
        let (app, doc_id) = click_fixture();
        let (mut harness, app) = real_harness(app, SCREEN, None, 4, editor::show);
        harness.input_mut().events.push(Event::Text("ma".into()));
        harness.run_steps(2);

        harness
            .get_by_role_and_label(Role::Button, "Mara Venn")
            .click_accesskit();
        harness.run_steps(2);

        assert_eq!(
            block_text(&app.borrow(), &doc_id, 0),
            "Mara Venn",
            "the AccessKit action reaches the same button handler"
        );
        assert!(app.borrow().new_character.is_none());
    }

    #[test]
    fn tab_and_shift_tab_cycle_the_element_without_moving_focus() {
        let (mut harness, app, doc_id, id) = settled_multiline("solo");
        let medium = app
            .borrow()
            .ws
            .project
            .document(&doc_id)
            .expect("document still exists")
            .medium;
        let before = block_kind(&app.borrow(), &doc_id, 0);
        let forward = before.next(medium);
        assert_ne!(before, forward, "the demo medium has more than one kind");

        harness.key_press(Key::Tab);
        harness.run_steps(2);
        assert_eq!(
            block_kind(&app.borrow(), &doc_id, 0),
            forward,
            "Tab should advance the element type"
        );
        assert!(
            harness.ctx.memory(|memory| memory.has_focus(id)),
            "Tab should not move focus to another widget"
        );

        harness.key_press_modifiers(Modifiers::SHIFT, Key::Tab);
        harness.run_steps(2);
        assert_eq!(
            block_kind(&app.borrow(), &doc_id, 0),
            before,
            "Shift+Tab should return to the previous element type"
        );
        assert!(
            harness.ctx.memory(|memory| memory.has_focus(id)),
            "Shift+Tab should keep focus on the block"
        );
    }

    #[test]
    fn pointer_drag_selection_crosses_script_paragraph_styles() {
        let (mut app, doc_id) = script_fixture();
        if let Some(doc) = app.ws.project.document_mut(&doc_id) {
            doc.set_script_blocks(vec![
                portmanteau_core::Block::new(ElementKind::Action, "alpha beta"),
                portmanteau_core::Block::new(ElementKind::Dialogue, "gamma delta"),
            ]);
        }
        app.block_focus = None;
        let (mut harness, _app) = real_harness(app, SCREEN, None, 4, editor::show);

        let input_rect = |harness: &Harness<'_>| {
            harness
                .get_all_by_value("alpha beta\ngamma delta")
                .find(|node| {
                    node.accesskit_node().role() == Role::MultilineTextInput
                })
                .map(|node| node.rect())
        };
        let rect = input_rect(&harness).expect("the rich flow input should be exposed");
        let start = Pos2::new(rect.left() + 12.0, rect.top() + 9.0);
        let end = Pos2::new(rect.left() + 210.0, rect.top() + 27.0);

        // Start in the first styled paragraph and release in the second.
        pointer_move(&mut harness, start);
        pointer_button(&mut harness, start, true);
        pointer_move(&mut harness, end);
        pointer_button(&mut harness, end, false);
        harness.run_steps(2);

        let selection = caret_range(&harness, block_id(&doc_id, 0));
        let low = selection
            .primary
            .index
            .0
            .min(selection.secondary.index.0);
        let high = selection
            .primary
            .index
            .0
            .max(selection.secondary.index.0);
        assert_ne!(
            low, high,
            "a real drag across screenplay paragraphs should select text"
        );
        assert!(
            low < "alpha beta".chars().count()
                && high > "alpha beta\ngamma".chars().count() - "gamma".chars().count(),
            "the selection should include characters from both paragraphs; got {low}..{high}"
        );
    }
}

/// Every prose field the writer types into must underline misspellings:
/// the helpers the secondary fields share find them and respect the switch.
#[test]
fn secondary_fields_find_misspellings_and_honour_the_spelling_switch() {
    let app = PortmanteauApp::new(None);
    let text = "A perfectly good sentence with one wrrod wrong.";
    let spans = field_spans(&app.spell, true, text);
    assert_eq!(spans.len(), 1, "{spans:?}");
    assert_eq!(&text[spans[0].0..spans[0].1], "wrrod");
    assert!(field_spans(&app.spell, false, text).is_empty(), "off means off");
}

/// The plain-text field underlines a misspelling in its own layout.
#[test]
fn spelled_text_edit_underlines_in_a_plain_field() {
    let app = PortmanteauApp::new(None);
    let checker = std::rc::Rc::new(app.spell);
    let text = std::rc::Rc::new(std::cell::RefCell::new(String::from("Fine words and a wrrod.")));
    let (c, t) = (checker.clone(), text.clone());
    let mut harness = egui_kittest::Harness::builder()
        .with_size(Vec2::new(500.0, 200.0))
        .with_accessibility_check(false)
        .allow_missing_glyphs()
        .build_ui(move |ui| {
            let (output, _) = spelled_text_edit(
                ui,
                &mut t.borrow_mut(),
                &c,
                true,
                Id::unique("plain_spell_test"),
                egui::FontId::proportional(14.0),
                Color32::BLACK,
                |edit| edit,
            );
            let has_underline = output.galley.job.sections.iter().any(|section| {
                section.format.underline.width > 0.0
            });
            ui.ctx().data_mut(|d| d.insert_temp(Id::unique("underlined"), has_underline));
        });
    harness.run_steps(3);
    let underlined: bool = harness.ctx.data(|d| d.get_temp(Id::unique("underlined"))).unwrap_or(false);
    assert!(underlined, "the misspelled word should carry an underline section");
    assert_eq!(&*text.borrow(), "Fine words and a wrrod.", "drawing does not alter the text");
}

#[test]
fn the_word_being_typed_is_not_underlined_until_the_caret_moves_on() {
    let id = Id::unique("typing-test");
    let spans = vec![(10usize, 13usize)];
    let result = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let out = std::rc::Rc::clone(&result);
    let mut harness = egui_kittest::Harness::new_ui(move |ui| {
        let ctx = ui.ctx().clone();
        ctx.memory_mut(|m| m.request_focus(id));
        let at = |caret: usize| {
            let mut state = egui::text_edit::TextEditState::default();
            state.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(caret))));
            state.store(&ctx, id);
        };
        let mut out = out.borrow_mut();
        out.clear();
        at(13);
        out.push(without_word_being_typed(&ctx, id, "One day I sta", spans.clone()));
        at(11);
        out.push(without_word_being_typed(&ctx, id, "One day I sta", spans.clone()));
        at(14);
        out.push(without_word_being_typed(&ctx, id, "One day I sta ", spans.clone()));
    });
    harness.run_steps(3);
    let result = result.borrow();
    assert!(result[0].is_empty(), "caret at the end of the word: not flagged yet");
    assert_eq!(result[1], vec![(10, 13)], "caret elsewhere in the word is still flagged");
    assert_eq!(result[2], vec![(10, 13)], "once the caret moves on, the word is flagged");
}

/// Every character setting of every style in the project's sheets reaches the
/// editor's text layout: bold, italic, underline, strike-through, capitals, size.
#[test]
fn the_editor_shows_every_character_setting_of_every_style() {
    use portmanteau_core::{ElementStyle, InlineContent, RichDocument, RichParagraph, TextRun};
    let ctx = headless_ctx();
    let project = portmanteau_core::sample::demo();
    let mut failures = Vec::new();
    for sheet in &project.style_sheets {
        for (index, style) in sheet.styles.iter().enumerate() {
            if matches!(style.id.as_str(), "image" | "image-caption") {
                continue;
            }
            let content = RichDocument {
                paragraphs: vec![RichParagraph { parallel: false, drop_cap: false, border: false,
                    style_id: style.id.clone(),
                    content: vec![InlineContent::Text(TextRun::plain("sample words"))],
                }],
            };
            let text = content.editor_text();
            let probes: [(&str, fn(&mut ElementStyle)); 6] = [
                ("bold", |f| f.bold = true),
                ("italic", |f| f.italic = true),
                ("underline", |f| f.underline = true),
                ("strikethrough", |f| f.strikethrough = true),
                ("all caps", |f| f.uppercase = true),
                ("size", |f| f.size = 40.0),
            ];
            for (name, set) in probes {
                let mut sheet = sheet.clone();
                let mut format = ElementStyle { uppercase: false, bold: false, italic: false, underline: false, strikethrough: false, size: 12.0, ..sheet.styles[index].format.clone() };
                set(&mut format);
                sheet.styles[index].format = format;
                let job = script_flow_layout_job(&text, &content, &sheet, &project.styles, 1.0, 600.0, &[]);
                let section = job.sections.first().expect("a section");
                let shown_text = &job.text;
                let ok = match name {
                    "bold" => matches!(&section.format.font_id.family, egui::FontFamily::Name(n) if n.contains("bold")) || section.format.font_id.family == egui::FontFamily::Monospace && false,
                    "italic" => section.format.italics,
                    "underline" => section.format.underline != egui::Stroke::NONE,
                    "strikethrough" => section.format.strikethrough != egui::Stroke::NONE,
                    "all caps" => shown_text.contains("SAMPLE WORDS"),
                    _ => section.format.font_id.size >= 39.0,
                };
                if !ok {
                    failures.push(format!("{} / {} / {name}", sheet.id, style.name));
                }
            }
        }
    }
    let _ = ctx;
    assert!(failures.is_empty(), "the editor ignores:\n{}", failures.join("\n"));
}


/// The spelling list is worked out once per change, counts each word, finds a
/// word's first place, and drops a word the writer ignores.
#[test]
fn the_spelling_list_is_cached_counted_and_points_at_the_first_instance() {
    let mut app = PortmanteauApp::new(None);
    app.settings.spellcheck = true;
    let doc_id = app
        .ws
        .project
        .documents
        .iter()
        .find(|d| d.kind == DocKind::Chapter)
        .map(|d| d.id.clone())
        .unwrap();
    // A lot of misspellings: 3000 distinct made-up words, one repeated.
    let mut text = String::from("Fine start.\nSecond paragraph with zqxfoo here and zqxfoo again.\n");
    for n in 0..3000 {
        text.push_str(&format!("qzx{}w ", "ab".repeat(1 + n % 5) + &n.to_string().replace(|c: char| c.is_ascii_digit(), "q")));
    }
    app.ws.project.document_mut(&doc_id).unwrap().set_plain_text(&text);
    let started = std::time::Instant::now();
    let words = spelling_words(&mut app, &doc_id);
    let first = started.elapsed();
    let again = std::time::Instant::now();
    let cached = spelling_words(&mut app, &doc_id);
    let second = again.elapsed();
    assert_eq!(words, cached);
    assert!(second * 5 < first || second.as_millis() < 20, "the second ask is cheap: {first:?} then {second:?}");
    let foo = words.iter().find(|(w, _)| w == "zqxfoo").expect("listed");
    assert_eq!(foo.1, 2, "counted");

    let request = first_instance(&app, &doc_id, "zqxfoo").expect("found");
    assert_eq!((request.paragraph, request.offset, request.select), (1, 22, 6));

    app.spell.ignore("zqxfoo");
    let after = spelling_words(&mut app, &doc_id);
    assert!(!after.iter().any(|(w, _)| w == "zqxfoo"), "an ignored word leaves the list");
}

/// A manual line break (Shift+Enter) is one character in the editor's text, and
/// the layout must count it: the caret after it sits at the start of the next
/// line, and every character after it keeps its place.
#[test]
fn a_manual_line_break_keeps_the_caret_and_later_characters_in_place() {
    use portmanteau_core::{InlineContent, RichDocument, RichParagraph, TextRun};
    let ctx = headless_ctx();
    let project = portmanteau_core::sample::demo();
    let sheet = project.style_sheets.iter().find(|s| s.id == "prose").unwrap().clone();
    let text_run = |t: &str| InlineContent::Text(TextRun::plain(t));
    let doc = RichDocument {
        paragraphs: vec![
            RichParagraph { parallel: false, drop_cap: false, border: false, style_id: "body".into(), content: vec![text_run("ab"), InlineContent::HardBreak, text_run("cd")] },
            RichParagraph { parallel: false, drop_cap: false, border: false, style_id: "body".into(), content: vec![text_run("ef"), InlineContent::HardBreak] },
            RichParagraph { parallel: false, drop_cap: false, border: false, style_id: "body".into(), content: vec![text_run("gh")] },
        ],
    };
    let text = doc.editor_text();
    let out = ctx.run_ui(RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SCREEN)), ..Default::default() }, |ui| {
        egui::CentralPanel::default().show(ui, |ui| {
            let galley = script_flow_galley(ui, &text, &doc, &sheet, &project.styles, 1.0, 600.0, &[]);
            let y = |c: usize| galley.pos_from_cursor(egui::text::CCursor::new(c)).min.y;
            let x = |c: usize| galley.pos_from_cursor(egui::text::CCursor::new(c)).min.x;
            // "ab⏎cd¶ef⏎¶gh": indexes 0..=12.
            assert_eq!(text.chars().count(), 12);
            assert!(y(3) > y(2), "after the break the caret is on the next line");
            assert!(x(3) < x(2), "at the start of that line");
            assert!(x(4) > x(3), "and 'c' is where it should be, not one place early");
            assert!(y(6) > y(5), "the next paragraph is below");
            // "ef⏎" ends the paragraph with a break: the caret after it is on a line of its own.
            assert!(y(9) > y(8), "a break at the end of a paragraph opens an empty line");
            assert!(y(10) > y(9), "and the next paragraph is below that");
        });
    });
    out.drop_without_applying_deltas();
}

#[test]
fn page_down_at_the_end_of_a_chapter_opens_the_next_document() {
    let mut app = PortmanteauApp::new(None);
    let ids: Vec<String> = app
        .ws
        .project
        .ordered_documents()
        .into_iter()
        .filter(|d| d.include_in_export && !d.kind.is_folder() && !app.ws.project.in_research(d))
        .filter(|d| !d.medium.is_script())
        .map(|d| d.id.clone())
        .collect();
    let first = ids[0].clone();
    let next = app.ws.project.neighbour_document(&first, true).expect("a next document").id.clone();
    let last_paragraph = app.ws.project.document(&first).unwrap().content.paragraphs.len() - 1;
    let end = app.ws.project.document(&first).unwrap().content.paragraphs[last_paragraph].editor_text().chars().count();
    app.open_doc(first.clone());
    app.caret_request = Some(crate::app::CaretRequest { doc_id: first.clone(), paragraph: last_paragraph, offset: end, select: 0, focus: true });
    let mut fixture = click_harness_from(app, first.clone());
    assert_eq!(fixture.app.borrow().selected.as_deref(), Some(first.as_str()));
    fixture.harness.key_press(Key::PageDown);
    fixture.harness.run();
    assert_eq!(fixture.app.borrow().selected.as_deref(), Some(next.as_str()), "Page Down at the end reads on");
    // And the setting turns it off.
    let mut app = PortmanteauApp::new(None);
    app.settings.show_neighbours = false;
    app.open_doc(first.clone());
    app.caret_request = Some(crate::app::CaretRequest { doc_id: first.clone(), paragraph: last_paragraph, offset: end, select: 0, focus: true });
    let mut fixture = click_harness_from(app, first.clone());
    fixture.harness.key_press(Key::PageDown);
    fixture.harness.run();
    assert_eq!(fixture.app.borrow().selected.as_deref(), Some(first.as_str()));
}

#[test]
fn grammar_panel_offers_a_fix_and_applies_it() {
    let mut app = PortmanteauApp::new(None);
    app.settings.spellcheck = false;
    app.settings.language = "en_US".to_owned();
    app.settings.show_neighbours = false;
    app.show_spelling = false;
    app.show_grammar = true;
    app.view = View::Write;
    app.write_mode = WriteMode::Continuous;
    let doc_id = app
        .ws
        .project
        .documents
        .iter()
        .find(|d| d.kind == DocKind::Chapter)
        .map(|d| d.id.clone())
        .expect("the demo has a prose chapter");
    app.ws.project.document_mut(&doc_id).unwrap().set_plain_text("She saw an test of nerve.");
    app.selected = Some(doc_id.clone());

    let app = Rc::new(RefCell::new(app));
    let ui_app = Rc::clone(&app);
    let mut themed = false;
    let mut ready = false;
    let mut harness = Harness::builder()
        .with_size(SCREEN)
        .with_max_steps(64)
        .with_accessibility_check(false)
        .build_ui(move |ui| {
            if !themed {
                crate::theme::install(ui.ctx());
                themed = true;
            }
            if !ready {
                ready = true;
                return;
            }
            egui::CentralPanel::default().show(ui, |ui| {
                editor::show(&mut ui_app.borrow_mut(), ui);
            });
        });
    harness.run_steps(4);

    harness.get_by_label("Incorrect indefinite article.");
    harness.get_by_role_and_label(Role::Button, "a").click();
    harness.run();

    let text = app.borrow().ws.project.document(&doc_id).unwrap().content.editor_text();
    assert_eq!(text, "She saw a test of nerve.");
}
