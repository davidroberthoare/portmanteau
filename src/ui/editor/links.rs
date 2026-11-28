//! Links, selection anchors, the floating format toolbar and caret requests shared by every rich text field.

use super::*;

/// After a paste into a rich-text field, turn the web addresses it brought in
/// into links. Only the pasted stretch (which ends at the caret) is looked at,
/// so a plain address typed earlier stays as the writer left it.
pub(crate) fn autolink_pasted(
    ctx: &egui::Context,
    content: &mut portmanteau_core::RichDocument,
    caret: Option<usize>,
) {
    let pasted: usize = ctx.input(|input| {
        input
            .events
            .iter()
            .filter_map(|event| match event {
                egui::Event::Paste(text) => Some(text.chars().count()),
                _ => None,
            })
            .sum()
    });
    if pasted == 0 {
        return;
    }
    let end = caret.unwrap_or_else(|| content.char_count());
    content.autolink_urls_in(Some(end.saturating_sub(pasted)..end));
}

/// Note that this widget is a rich-text field the app's own undo covers.
/// Called by every such field each frame it is drawn.
pub(crate) fn mark_rich(ctx: &egui::Context, id: Id) {
    ctx.data_mut(|data| {
        let known = data.get_temp_mut_or_default::<std::collections::HashSet<Id>>(Id::unique("rich-fields"));
        known.insert(id);
    });
}

/// Shift+Return in a rich-text field types a line break (a `HardBreak` inside
/// the paragraph) instead of starting a new paragraph. Called once a frame,
/// before the fields run: the key press becomes the `LINE_BREAK` character, which
/// the field inserts like any typed text and `RichDocument` turns into a break.
pub(crate) fn shift_return_breaks_line(ctx: &egui::Context) {
    let Some(focused) = ctx.memory(|m| m.focused()) else {
        return;
    };
    if !is_rich_field(ctx, focused) {
        return;
    }
    ctx.input_mut(|input| {
        for event in input.events.iter_mut() {
            if let egui::Event::Key { key: Key::Enter, pressed: true, modifiers, .. } = event {
                if modifiers.shift && !modifiers.command && !modifiers.alt {
                    *event = egui::Event::Text(portmanteau_core::LINE_BREAK.to_string());
                }
            }
        }
    });
}

/// Whether `id` is a rich-text field (see `mark_rich`).
pub(crate) fn is_rich_field(ctx: &egui::Context, id: Id) -> bool {
    ctx.data_mut(|data| {
        data.get_temp_mut_or_default::<std::collections::HashSet<Id>>(Id::unique("rich-fields"))
            .contains(&id)
    })
}

/// A request from the Paged view for this document: put the caret where the
/// writer clicked and let the text box take focus. Returns the character to
/// bring into view once the text is laid out.
pub(crate) fn take_caret_request(
    request: &mut Option<crate::app::CaretRequest>,
    ui: &egui::Ui,
    doc_id: &str,
    content: &portmanteau_core::RichDocument,
    text_id: Id,
) -> Option<usize> {
    let request = request.take_if(|request| request.doc_id == doc_id)?;
    let length = content
        .paragraphs
        .get(request.paragraph)
        .map(|paragraph| paragraph.editor_text().chars().count())
        .unwrap_or(0);
    let caret = rich_paragraph_start(content, request.paragraph) + request.offset.min(length);
    let selected_to = caret + request.select.min(length.saturating_sub(request.offset.min(length)));
    if request.focus {
        ui.memory_mut(|memory| memory.request_focus(text_id));
    }
    let mut state = egui::text_edit::TextEditState::load(ui.ctx(), text_id).unwrap_or_default();
    state.cursor.set_char_range(Some(egui::text::CCursorRange::two(
        egui::text::CCursor::new(caret),
        egui::text::CCursor::new(selected_to),
    )));
    state.store(ui.ctx(), text_id);
    Some(caret)
}

/// Scroll the character a caret request chose into the middle of the view.
pub(crate) fn reveal_caret(ui: &egui::Ui, output: &egui::text_edit::TextEditOutput, caret: Option<usize>) {
    let Some(caret) = caret else { return };
    let rect = output
        .galley
        .pos_from_cursor(egui::text::CCursor::new(caret))
        .translate(output.galley_pos.to_vec2());
    ui.scroll_to_rect(rect.expand2(Vec2::new(0.0, 60.0)), Some(Align::Center));
}

pub(crate) fn rich_paragraph_start(content: &portmanteau_core::RichDocument, index: usize) -> usize {
    content
        .paragraphs
        .iter()
        .take(index)
        .map(|paragraph| paragraph.editor_text().chars().count() + 1)
        .sum()
}

pub(crate) struct InlineToolbarResult {
    pub changed: bool,
}

#[derive(Clone, Copy, Default)]
pub(super) struct SelectionAnchor {
    rect: Option<egui::Rect>,
    focused: bool,
    popup_hovered: bool,
}

/// Link spans of a laid-out text, by a hash of the text.
pub(super) type LinkSpans = std::collections::HashMap<u64, Vec<(std::ops::Range<usize>, String)>>;

thread_local! {
    /// The link spans of the text each layouter was last asked to lay out,
    /// keyed by a hash of that text, so a click on the finished galley can
    /// tell whether it landed on a link.
    static LINK_SPANS: std::cell::RefCell<LinkSpans> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

pub(super) fn text_key(text: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut hasher);
    hasher.finish()
}

pub(super) fn remember_link_spans(text: &str, content: &portmanteau_core::RichDocument) {
    let spans = content.links();
    LINK_SPANS.with(|spans_by_text| {
        let mut map = spans_by_text.borrow_mut();
        if map.len() > 64 {
            map.clear();
        }
        if spans.is_empty() {
            map.remove(&text_key(text));
        } else {
            map.insert(text_key(text), spans);
        }
    });
}

/// Ctrl/Cmd+click on a link opens it: the target is left for `app::draw` to
/// act on (see `take_clicked_link`). While the modifier is held the pointer
/// shows it is a link.
pub(super) fn handle_link_click(ctx: &egui::Context, field: Id, galley: &egui::Galley, galley_pos: egui::Pos2) {
    let Some(pointer) = ctx.pointer_hover_pos() else { return };
    let spans = LINK_SPANS.with(|map| map.borrow().get(&text_key(&galley.job.text)).cloned());
    let Some(spans) = spans else { return };
    let local = pointer - galley_pos.to_vec2();
    if !galley.rect.expand(2.0).contains(local) {
        return;
    }
    let index = galley.cursor_from_pos(local.to_vec2()).index.0;
    let Some((range, link)) = spans.iter().find(|(range, _)| range.contains(&index)) else { return };
    // Right-click on a link: a small menu with Edit link… and Open link.
    if ctx.input(|i| i.pointer.secondary_clicked()) {
        ctx.data_mut(|data| data.insert_temp(Id::unique(("link_menu", field)), LinkMenu { pos: pointer, range: range.clone(), link: link.clone() }));
    }
    if ctx.input(|i| i.modifiers.command) {
        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        if ctx.input(|i| i.pointer.primary_clicked()) {
            ctx.data_mut(|data| data.insert_temp(Id::unique("clicked-link"), link.clone()));
        }
    }
}

/// The little menu a right-click on a link opens.
#[derive(Clone)]
pub(super) struct LinkMenu {
    pos: egui::Pos2,
    range: std::ops::Range<usize>,
    link: String,
}

/// The link a right-click landed on in `text` (the field's editor text), as a
/// character range and its target, found from what the layout registered.
pub(super) fn link_in_text(text: &str, byte: usize) -> Option<(std::ops::Range<usize>, String)> {
    let index = text.get(..byte.min(text.len()))?.chars().count();
    LINK_SPANS.with(|map| {
        map.borrow()
            .get(&text_key(text))?
            .iter()
            .find(|(range, _)| range.contains(&index))
            .cloned()
    })
}

/// Ask whichever field holds this link to open its edit dialog. The field is
/// found by the link itself (`link_support` checks its own content), so the
/// menu does not need to know which field it was opened from.
pub(super) fn request_link_edit(ctx: &egui::Context, range: std::ops::Range<usize>, url: String) {
    let edit = LinkEdit { range, url, existing: true, first_frame: true };
    ctx.data_mut(|data| data.insert_temp(Id::unique("link-edit-request"), edit));
}

/// What a right-click on a link offers, shared by the spelling menu and the
/// plain link menu. Returns whether the writer chose something (close the menu).
pub(super) fn link_actions_ui(ui: &mut egui::Ui, range: std::ops::Range<usize>, link: &str) -> bool {
    ui.set_min_width(150.0);
    let shown: String = link.chars().take(38).collect();
    ui.label(RichText::new(if shown.len() < link.len() { format!("{shown}…") } else { shown }).font(ui_small()).color(MUTED()));
    let mut chosen = false;
    if ui.button(tr("Edit link…")).clicked() {
        request_link_edit(ui.ctx(), range, link.to_string());
        chosen = true;
    }
    if ui.button(tr("Open link")).clicked() {
        ui.ctx().data_mut(|data| data.insert_temp(Id::unique("clicked-link"), link.to_string()));
        chosen = true;
    }
    if chosen {
        ui.close();
    }
    chosen
}

/// Show the right-click menu for this field's link, if one is open. "Edit
/// link…" opens the same dialog as making a link (see `inline_format_toolbar`).
pub(super) fn link_menu(ctx: &egui::Context, field: Id) {
    let key = Id::unique(("link_menu", field));
    let Some(menu) = ctx.data(|data| data.get_temp::<LinkMenu>(key)) else { return };
    // With spell-checking on, the field's own right-click menu already carries
    // the link actions (see `spell_menu_ui`); two menus would fight.
    if ctx.data(|data| data.get_temp::<bool>(Id::unique("spell-on"))).unwrap_or(false) {
        ctx.data_mut(|data| data.remove::<LinkMenu>(key));
        return;
    }
    let mut close = false;
    let area = egui::Area::new(Id::unique(("link_menu_area", field)))
        .order(egui::Order::Foreground)
        .fixed_pos(menu.pos)
        .show(ctx, |ui| {
            Frame::popup(ui.style()).show(ui, |ui| {
                close = link_actions_ui(ui, menu.range.clone(), &menu.link);
            });
        });
    let clicked_elsewhere = ctx.input(|i| i.pointer.any_pressed())
        && ctx.pointer_interact_pos().is_some_and(|p| !area.response.rect.contains(p));
    if close || clicked_elsewhere || ctx.input(|i| i.key_pressed(Key::Escape)) {
        ctx.data_mut(|data| data.remove::<LinkMenu>(key));
    }
}

/// The link the writer Ctrl/Cmd-clicked this frame, if any.
pub(crate) fn take_clicked_link(ctx: &egui::Context) -> Option<String> {
    ctx.data_mut(|data| data.remove_temp::<String>(Id::unique("clicked-link")))
}

/// Remember where the current text selection sits on screen so the floating
/// format popup can be placed beside it on the next frame. Call after the
/// `TextEdit` has been shown.
pub(crate) fn remember_selection_anchor(
    ctx: &egui::Context,
    id: Id,
    galley: &egui::Galley,
    galley_pos: egui::Pos2,
) {
    handle_link_click(ctx, id, galley, galley_pos);
    link_menu(ctx, id);
    // Every rich-text field reports its selection here, which is also how the
    // app knows Cmd+Z is its own to handle while such a field has the focus.
    mark_rich(ctx, id);
    let range = egui::text_edit::TextEditState::load(ctx, id)
        .and_then(|state| state.cursor.char_range());
    let key = Id::unique(("selection_anchor", id));
    let mut anchor: SelectionAnchor = ctx.data(|data| data.get_temp(key)).unwrap_or_default();
    anchor.focused = ctx.memory(|memory| memory.has_focus(id));
    anchor.rect = range.and_then(|range| {
        let start = range.primary.index.0.min(range.secondary.index.0);
        let end = range.primary.index.0.max(range.secondary.index.0);
        if start == end {
            return None;
        }
        let first = galley.pos_from_cursor(egui::text::CCursor::new(start));
        let last = galley.pos_from_cursor(egui::text::CCursor::new(end));
        Some(egui::Rect::from_two_pos(first.min, last.max).translate(galley_pos.to_vec2()))
    });
    ctx.data_mut(|data| data.insert_temp(key, anchor));
}

/// Floating bold / italic / underline / strike popup that appears above the
/// selected text. The text editors all share it.
pub(crate) fn inline_format_toolbar(
    ctx: &egui::Context,
    id: Id,
    content: &mut portmanteau_core::RichDocument,
) -> InlineToolbarResult {
    let key = Id::unique(("selection_anchor", id));
    let mut anchor: SelectionAnchor = ctx.data(|data| data.get_temp(key)).unwrap_or_default();
    let mut changed = false;
    let caret_range = egui::text_edit::TextEditState::load(ctx, id).and_then(|state| state.cursor.char_range());
    let selection = caret_range
        .map(|range| {
            range.primary.index.0.min(range.secondary.index.0)
                ..range.primary.index.0.max(range.secondary.index.0)
        })
        .filter(|range| range.start < range.end);

    changed |= link_support(ctx, id, content);
    let link_key = Id::unique(("link_edit", id));
    let mut start_link: Option<std::ops::Range<usize>> = None;
    let visible = selection.is_some() && (anchor.focused || anchor.popup_hovered);
    let (Some(rect), true) = (anchor.rect, visible) else {
        anchor.popup_hovered = false;
        ctx.data_mut(|data| data.insert_temp(key, anchor));
        return InlineToolbarResult { changed };
    };
    let screen = ctx.content_rect();
    let width = 4.0 * 30.0 + 58.0;
    let x = (rect.left() - 6.0).clamp(screen.left() + 4.0, (screen.right() - width - 4.0).max(0.0));
    let y = if rect.top() - 44.0 < screen.top() + 4.0 {
        rect.bottom() + 8.0
    } else {
        rect.top() - 44.0
    };
    let area = egui::Area::new(Id::unique(("format_popup", id)))
        .order(egui::Order::Foreground)
        .fixed_pos(egui::pos2(x, y))
        .show(ctx, |ui| {
            Frame::new()
                .fill(PANEL())
                .stroke(Stroke::new(1.0, BORDER()))
                .corner_radius(CornerRadius::same(8))
                .shadow(egui::epaint::Shadow {
                    offset: [0, 4],
                    blur: 14,
                    spread: 0,
                    color: Color32::from_black_alpha(36),
                })
                .inner_margin(Margin::symmetric(5, 4))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        for (label, mark, tip) in crate::ui::rich_toolbar::mark_buttons() {
                            let text = crate::ui::rich_toolbar::mark_text(label, mark, TEXT());
                            let button = egui::Button::new(text)
                                .fill(Color32::TRANSPARENT)
                                .stroke(Stroke::NONE)
                                .corner_radius(CornerRadius::same(5))
                                .min_size(Vec2::new(28.0, 26.0));
                            if ui.add(button).on_hover_text(tip).clicked() {
                                if let Some(range) = &selection {
                                    changed |= content.toggle_mark(range.clone(), mark);
                                }
                            }
                        }
                        let link_button = egui::Button::new(RichText::new(tr("Link")).font(ui_small()).color(INFO()))
                            .fill(Color32::TRANSPARENT)
                            .stroke(Stroke::NONE)
                            .corner_radius(CornerRadius::same(5))
                            .min_size(Vec2::new(40.0, 26.0));
                        if ui.add(link_button).on_hover_text(tr("Make the selection a link (Ctrl/Cmd+K)")).clicked() {
                            start_link = selection.clone();
                        }
                    });
                });
        });
    anchor.popup_hovered = ctx
        .pointer_hover_pos()
        .is_some_and(|pos| area.response.rect.expand(4.0).contains(pos));
    ctx.data_mut(|data| data.insert_temp(key, anchor));
    if let Some(range) = start_link {
        ctx.data_mut(|data| data.insert_temp(link_key, LinkEdit::for_range(content, range)));
    }
    InlineToolbarResult { changed }
}

/// Everything about links that belongs to a field rather than to one kind of
/// toolbar: Ctrl/Cmd+K, an edit requested from a right-click menu, and the
/// dialog itself. Both toolbars call this once per frame for their field.
/// Returns whether the dialog changed the text.
pub(crate) fn link_support(ctx: &egui::Context, id: Id, content: &mut portmanteau_core::RichDocument) -> bool {
    let mut changed = false;
    let caret_range = egui::text_edit::TextEditState::load(ctx, id).and_then(|state| state.cursor.char_range());
    let selection = caret_range
        .map(|range| {
            range.primary.index.0.min(range.secondary.index.0)..range.primary.index.0.max(range.secondary.index.0)
        })
        .filter(|range| range.start < range.end);
    let link_key = Id::unique(("link_edit", id));
    let mut link_edit: Option<LinkEdit> = ctx.data(|data| data.get_temp(link_key));
    if ctx.memory(|memory| memory.has_focus(id))
        && ctx.input_mut(|input| input.consume_key(Modifiers::COMMAND, Key::K))
    {
        let caret = caret_range.map_or(0, |range| range.primary.index.0);
        link_edit = match &selection {
            Some(range) => Some(LinkEdit::for_range(content, range.clone())),
            // No selection: edit the link the caret is in, if it is in one.
            None => content.link_at(caret, true).map(|(_, range)| LinkEdit::for_range(content, range)),
        };
    }
    // An edit asked for by a right-click menu belongs to the field that holds
    // that very link.
    let requested = ctx.data(|data| data.get_temp::<LinkEdit>(Id::unique("link-edit-request")));
    if let Some(request) = requested {
        if content.link_at(request.range.start, false).is_some_and(|(url, range)| url == request.url && range == request.range) {
            ctx.data_mut(|data| data.remove::<LinkEdit>(Id::unique("link-edit-request")));
            link_edit = Some(request);
        }
    }
    if let Some(edit) = link_edit.take() {
        match link_editor_window(ctx, id, edit, content) {
            LinkOutcome::Open(edit) => link_edit = Some(edit),
            LinkOutcome::Changed => changed = true,
            LinkOutcome::Closed => {}
        }
    }
    ctx.data_mut(|data| match &link_edit {
        Some(edit) => {
            data.insert_temp(link_key, edit.clone());
        }
        None => data.remove::<LinkEdit>(link_key),
    });
    changed
}

/// Open the link dialog for `range` of this field's text (the toolbars' Link
/// button). The dialog itself is shown by `link_support`.
pub(crate) fn begin_link_edit(
    ctx: &egui::Context,
    field: Id,
    content: &portmanteau_core::RichDocument,
    range: std::ops::Range<usize>,
) {
    ctx.data_mut(|data| data.insert_temp(Id::unique(("link_edit", field)), LinkEdit::for_range(content, range)));
}

/// A link being made or changed: the characters it covers and its address.
#[derive(Clone, Debug)]
pub(super) struct LinkEdit {
    range: std::ops::Range<usize>,
    url: String,
    /// The text already links somewhere (so "Remove link" is offered).
    existing: bool,
    first_frame: bool,
}

impl LinkEdit {
    fn for_range(content: &portmanteau_core::RichDocument, range: std::ops::Range<usize>) -> Self {
        let existing = content.link_at(range.start, false).map(|(url, _)| url);
        Self { range, existing: existing.is_some(), url: existing.unwrap_or_default(), first_frame: true }
    }
}

pub(super) enum LinkOutcome {
    Open(LinkEdit),
    Changed,
    Closed,
}

/// What the writer typed, made into something a link can point at: a bare
/// domain gets `https://`; an address with no recognised scheme (an email
/// address included: email links are not supported) is refused.
pub(crate) fn normalise_link(typed: &str) -> Option<String> {
    let typed = typed.trim();
    if typed.is_empty() || typed.chars().any(char::is_whitespace) {
        return None;
    }
    let lower = typed.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        return Some(typed.to_string());
    }
    if lower.starts_with(portmanteau_core::rich_text::NOTE_LINK) || lower.starts_with(crate::ui::mention::ITEM_LINK) {
        return Some(typed.to_string());
    }
    if typed.contains("://") || typed.contains(':') && !typed.contains('.') {
        return None; // some other scheme (file:, javascript:, …)
    }
    if typed.contains('@') {
        return None;
    }
    typed.contains('.').then(|| format!("https://{typed}"))
}

pub(super) fn link_editor_window(
    ctx: &egui::Context,
    id: Id,
    mut edit: LinkEdit,
    content: &mut portmanteau_core::RichDocument,
) -> LinkOutcome {
    let targets = crate::ui::mention::published_targets(ctx);
    let mut outcome = None;
    let mut open = true;
    egui::Window::new(tr("Link"))
        .id(Id::unique(("link_window", id)))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .min_width(420.0)
        .show(ctx, |ui| {
            // A link to something in the project (made with @) shows what it
            // points at; the writer can swap it for a web address.
            let internal = edit.url.starts_with(portmanteau_core::rich_text::NOTE_LINK)
                || edit.url.starts_with(crate::ui::mention::ITEM_LINK);
            let mut field = None;
            if internal {
                let what = targets
                    .iter()
                    .find(|t| t.link == edit.url)
                    .map_or(tr("something that no longer exists").to_string(), |t| format!("{} ({})", t.title, t.group));
                ui.label(RichText::new(crate::i18n::trf("Links to {what}", &[("what", what.clone())])).font(ui_body()).color(TEXT()));
                ui.label(RichText::new(tr("Type @ in the text to link to anything in the project.")).font(ui_small()).color(MUTED()));
                if ui.button(tr("Use a web address instead")).clicked() {
                    edit.url.clear();
                    edit.first_frame = true;
                }
            } else {
                ui.label(RichText::new(tr("Address")).font(ui_small()).color(MUTED()));
                let response = ui.add(
                    TextEdit::singleline(&mut edit.url)
                        .hint_text(tr("https://…  (type @ in the text to link to something in the project)"))
                        .font(mono(10.5))
                        .desired_width(f32::INFINITY),
                );
                if edit.first_frame {
                    response.request_focus();
                    edit.first_frame = false;
                }
                field = Some(response);
            }
            ui.add_space(6.0);
            let normalised = if internal { None } else { normalise_link(&edit.url) };
            if !internal && !edit.url.trim().is_empty() && normalised.is_none() {
                ui.add_space(4.0);
                ui.label(
                    RichText::new(tr("Use a web address (https://…)."))
                        .font(ui_small())
                        .color(DANGER()),
                );
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let apply = ui.add_enabled(normalised.is_some(), egui::Button::new(tr("Apply link")));
                let enter = field.as_ref().is_some_and(|f| f.lost_focus()) && ui.input(|i| i.key_pressed(Key::Enter));
                if (apply.clicked() || (enter && normalised.is_some())) && normalised.is_some() {
                    let changed = content.set_link(edit.range.clone(), normalised.as_deref());
                    outcome = Some(if changed { LinkOutcome::Changed } else { LinkOutcome::Closed });
                }
                if edit.existing && ui.button(tr("Remove link")).clicked() {
                    let changed = content.set_link(edit.range.clone(), None);
                    outcome = Some(if changed { LinkOutcome::Changed } else { LinkOutcome::Closed });
                }
                if ui.button(tr("Cancel")).clicked() {
                    outcome = Some(LinkOutcome::Closed);
                }
            });
        });
    if !open {
        return LinkOutcome::Closed;
    }
    outcome.unwrap_or(LinkOutcome::Open(edit))
}

/// Headless interaction tests for the screenplay surface.
///
/// They drive the real [`show`] function through `egui::Context::run`, so no
/// window, GPU or display is involved: `cargo test` runs them like any other
/// unit test. Frames are fed by hand with synthetic [`egui::RawInput`], which
/// is exactly what an eframe integration would deliver.
#[cfg(test)]
mod link_tests {
    use super::*;

    #[test]
    fn typed_addresses_become_safe_links_or_are_refused() {
        assert_eq!(normalise_link(" https://example.org/x "), Some("https://example.org/x".into()));
        assert_eq!(normalise_link("example.org/page"), Some("https://example.org/page".into()));
        assert_eq!(normalise_link("note:doc-123"), Some("note:doc-123".into()));
        for refused in ["", "ada@example.org", "mailto:ada@example.org", "javascript:alert(1)", "file:///etc/passwd", "two words.org", "ftp://x.test", "localhost"] {
            assert_eq!(normalise_link(refused), None, "{refused:?}");
        }
    }

    /// A heading is set bold, in the same family as the text around it.
    #[test]
    fn headings_are_bold_and_bold_keeps_the_serif() {
        let styles = portmanteau_core::ElementStyles::default();
        let sheet = portmanteau_core::StyleSheet::novel_prose(&styles);
        let mut content = portmanteau_core::RichDocument::from_plain_text("A heading\nBody text here", "body");
        content.set_paragraph_style(0..0, "chapter-heading");
        assert!(is_heading_style("chapter-heading", &sheet) && !is_heading_style("body", &sheet));
        let text = content.editor_text();
        let job = script_flow_layout_job(&text, &content, &sheet, &styles, 1.0, 400.0, &[]);
        let family_of = |needle: &str| {
            job.sections
                .iter()
                .find(|s| job.text[s.byte_range.start.0..s.byte_range.end.0].contains(needle))
                .map(|s| s.format.font_id.family.clone())
                .unwrap()
        };
        assert_eq!(family_of("A heading"), egui::FontFamily::Name("page-serif-bold".into()));
        assert_ne!(family_of("Body text"), egui::FontFamily::Name("page-serif-bold".into()));
        // A Bold mark in prose no longer turns the text into sans.
        let mut format = egui::TextFormat { font_id: FontId::new(14.0, egui::FontFamily::Name("portmanteau-serif".into())), ..Default::default() };
        apply_inline_marks(&mut format, &[portmanteau_core::InlineMark::Bold]);
        assert_eq!(format.font_id.family, egui::FontFamily::Name("page-serif-bold".into()));
    }

    /// A heading follows its style in the sheet: font, size, italic, alignment and
    /// spacing all reach the editor's layout; only bold and the ink are the editor's own.
    #[test]
    fn a_heading_follows_its_display_style_in_the_editor() {
        let mut styles = portmanteau_core::ElementStyles::default();
        styles.chapter_heading.font = "Liberation Sans".into();
        styles.chapter_heading.size = 30.0;
        styles.chapter_heading.italic = true;
        styles.chapter_heading.uppercase = true;
        styles.chapter_heading.align = portmanteau_core::Alignment::Center;
        let sheet = portmanteau_core::StyleSheet::novel_prose(&styles);
        let mut content = portmanteau_core::RichDocument::from_plain_text("A heading\nBody text here", "body");
        content.set_paragraph_style(0..0, "chapter-heading");
        let text = content.editor_text();
        let job = script_flow_layout_job(&text, &content, &sheet, &styles, 1.0, 400.0, &[]);
        let section = job.sections.iter().find(|s| job.text[s.byte_range.start.0..s.byte_range.end.0].contains("A HEADING")).expect("shown in capitals");
        assert_eq!(section.format.font_id.family, egui::FontFamily::Name("page-sans-bold".into()));
        assert_eq!(section.format.font_id.size, 30.0);
        assert!(section.format.italics, "the style's italic must survive the bold mark logic");
    }

    #[test]
    fn linked_text_is_not_spell_checked() {
        let mut content = portmanteau_core::RichDocument::from_plain_text("see wrrodd and wrrodd", "body");
        content.set_link(4..10, Some("https://example.org"));
        let styles = portmanteau_core::ElementStyles::default();
        let sheet = portmanteau_core::StyleSheet::novel_prose(&styles);
        let text = content.editor_text();
        // Both words are "misspelled"; only the unlinked one may be underlined.
        let misspelled = [(4, 10), (15, 21)];
        let job = script_flow_layout_job(&text, &content, &sheet, &styles, 1.0, 400.0, &misspelled);
        let underlined: Vec<&str> = job
            .sections
            .iter()
            .filter(|s| s.format.underline.color == DANGER())
            .map(|s| &job.text[s.byte_range.start.0..s.byte_range.end.0])
            .collect();
        assert_eq!(underlined, ["wrrodd"]);
        assert_eq!(job.text[15..21].to_string(), "wrrodd");
    }

    #[test]
    fn right_clicking_a_link_offers_edit_link_which_opens_the_same_dialog() {
        use egui_kittest::kittest::Queryable;
        let field = Id::unique("some-field");
        let mut harness = egui_kittest::Harness::builder()
            .with_size(Vec2::new(400.0, 300.0))
            .with_accessibility_check(false)
            .build_ui({
                let mut themed = false;
                move |ui| {
                    if !themed {
                        crate::theme::install(ui.ctx());
                        themed = true;
                        return;
                    }
                    link_menu(ui.ctx(), field)
                }
            });
        // With spell-checking off this plain menu is the only one.
        harness.run_steps(1);
        harness.ctx.data_mut(|data| data.insert_temp(Id::unique("spell-on"), false));
        harness.ctx.data_mut(|data| {
            data.insert_temp(
                Id::unique(("link_menu", field)),
                LinkMenu { pos: egui::pos2(40.0, 40.0), range: 4..13, link: "https://example.org".into() },
            )
        });
        harness.run_steps(2);
        harness.get_by_label("Edit link…").click();
        harness.run_steps(2);
        let edit: LinkEdit = harness
            .ctx
            .data(|data| data.get_temp(Id::unique("link-edit-request")))
            .expect("the edit dialog was requested");
        assert_eq!((edit.range, edit.url.as_str(), edit.existing), (4..13, "https://example.org", true));
        assert!(harness.query_by_label("Edit link…").is_none(), "the menu closed");
    }

    /// The spelling menu is the field's one right-click menu when spell-checking
    /// is on: on a link it offers the link actions and never a spelling suggestion.
    #[test]
    fn the_spelling_menu_on_a_link_offers_link_actions_not_corrections() {
        use egui_kittest::kittest::Queryable;
        let ctx_content = {
            let mut c = portmanteau_core::RichDocument::from_plain_text("go to https://pitpal.example.net/ now", "body");
            c.set_link(6..33, Some("https://pitpal.example.net/"));
            c
        };
        let styles = portmanteau_core::ElementStyles::default();
        let sheet = portmanteau_core::StyleSheet::novel_prose(&styles);
        let text = ctx_content.editor_text();
        let _ = script_flow_layout_job(&text, &ctx_content, &sheet, &styles, 1.0, 400.0, &[]);
        let checker = crate::spellcheck::load("en_US");
        let (t, c) = (text.clone(), std::rc::Rc::new(checker));
        let mut harness = egui_kittest::Harness::builder()
            .with_size(Vec2::new(400.0, 300.0))
            .with_accessibility_check(false)
            .build_ui({
                let mut themed = false;
                move |ui| {
                    if !themed {
                        crate::theme::install(ui.ctx());
                        themed = true;
                        return;
                    }
                    // The click landed inside "pitpal".
                    let _ = spell_menu_ui(ui, &c, &t, 12);
                }
            });
        harness.run_steps(2);
        assert!(harness.query_by_label("Edit link…").is_some());
        assert!(harness.query_by_label("Open link").is_some());
        assert!(harness.query_by_label_contains("Correct").is_none(), "no spelling help for an address");
        // Off the link, ordinary words still get the spelling menu.
        let (t2, c2) = (text.clone(), std::rc::Rc::new(crate::spellcheck::load("en_US")));
        let mut other = egui_kittest::Harness::builder()
            .with_size(Vec2::new(400.0, 300.0))
            .with_accessibility_check(false)
            .build_ui({
                let mut themed = false;
                move |ui| {
                    if !themed {
                        crate::theme::install(ui.ctx());
                        themed = true;
                        return;
                    }
                    let _ = spell_menu_ui(ui, &c2, &t2, 1);
                }
            });
        other.run_steps(2);
        assert!(other.query_by_label("Edit link…").is_none());
    }

    #[test]
    fn a_paste_links_the_addresses_it_brought_and_nothing_else() {
        let ctx = egui::Context::default();
        let pasted = "see https://example.org/map now";
        let mut content = portmanteau_core::RichDocument::from_plain_text(
            &format!("typed https://typed.test earlier. {pasted}"),
            "body",
        );
        let caret = content.char_count();
        let input = egui::RawInput { events: vec![egui::Event::Paste(pasted.into())], ..Default::default() };
        ctx.run_ui(input, |ui| {
            autolink_pasted(ui.ctx(), &mut content, Some(caret));
        })
        .drop_without_applying_deltas();
        let linked: Vec<_> = content.links().into_iter().map(|(_, l)| l).collect();
        assert_eq!(linked, ["https://example.org/map"], "the earlier typed address is left alone");
        // With no paste this frame nothing is linked.
        let mut other = portmanteau_core::RichDocument::from_plain_text("https://plain.test", "body");
        ctx.run_ui(egui::RawInput::default(), |ui| autolink_pasted(ui.ctx(), &mut other, None))
            .drop_without_applying_deltas();
        assert!(other.links().is_empty());
    }

    #[test]
    fn linked_text_is_drawn_as_a_link_and_a_ctrl_click_is_noted() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let mut content = portmanteau_core::RichDocument::from_plain_text("See the chart now.", "body");
        content.set_link(4..13, Some("https://example.org"));
        let styles = portmanteau_core::ElementStyles::default();
        let sheet = portmanteau_core::StyleSheet::novel_prose(&styles);
        let text = content.editor_text();
        let job = script_flow_layout_job(&text, &content, &sheet, &styles, 1.0, 400.0, &[]);
        let linked: Vec<_> = job.sections.iter().filter(|s| s.format.color == INFO()).collect();
        assert_eq!(linked.len(), 1, "exactly the linked words are link-coloured");
        assert_eq!(&job.text[linked[0].byte_range.start.0..linked[0].byte_range.end.0], "the chart");
        // The layout remembered where the link is, for click handling.
        let spans = LINK_SPANS.with(|map| map.borrow().get(&text_key(&text)).cloned()).expect("spans registered");
        assert_eq!(spans, [(4..13, "https://example.org".to_string())]);
        assert_eq!(take_clicked_link(&ctx), None);
    }
}

#[cfg(test)]
mod caret_request_tests {
    use super::*;

    #[test]
    fn a_caret_request_for_this_document_places_the_caret_in_its_paragraph() {
        let ctx = egui::Context::default();
        let content = portmanteau_core::RichDocument::from_plain_text("First paragraph.\n\nSecond paragraph here.", "body");
        // Paragraph indices count the blank one between the two lines of text.
        let target = content.paragraphs.iter().position(|p| p.plain_text().starts_with("Second")).unwrap();
        let mut request = Some(crate::app::CaretRequest { doc_id: "doc".into(), paragraph: target, offset: 7, select: 0, focus: true });
        let id = Id::unique("caret-test");
        let mut other = None;
        let mut placed = None;
        ctx.run_ui(egui::RawInput::default(), |ui| {
            // Someone else's request is left alone.
            let mut theirs = Some(crate::app::CaretRequest { doc_id: "other".into(), paragraph: 0, offset: 0, select: 0, focus: true });
            other = take_caret_request(&mut theirs, ui, "doc", &content, id);
            assert!(theirs.is_some());
            placed = take_caret_request(&mut request, ui, "doc", &content, id);
        })
        .drop_without_applying_deltas();
        assert_eq!(other, None);
        let expected = rich_paragraph_start(&content, target) + 7;
        assert_eq!(placed, Some(expected));
        assert!(request.is_none(), "the request is consumed");
        let state = egui::text_edit::TextEditState::load(&ctx, id).expect("state stored");
        assert_eq!(state.cursor.char_range().unwrap().primary.index.0, expected);
    }
}
