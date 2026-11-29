//! Tab and Shift+Tab in the writing fields: Tab puts a tab at the caret (over a
//! selection), Shift+Tab takes one tab, or up to four spaces, off the start of
//! the paragraph. The focus stays in the field.

use super::*;

/// What a field that takes Tab itself tells egui: the focus stays put.
pub(crate) fn tab_event_filter() -> egui::EventFilter {
    egui::EventFilter {
        horizontal_arrows: true,
        vertical_arrows: true,
        tab: true,
        escape: false,
    }
}

/// Handle Tab / Shift+Tab for the field `id` whose text is `text`. Returns true
/// when the text changed; the caller then syncs it like any other edit.
pub(crate) fn tab_keys(ui: &egui::Ui, id: Id, text: &mut String) -> bool {
    if !ui.memory(|memory| memory.has_focus(id)) {
        return false;
    }
    // Without this egui would take Tab to mean "next widget".
    ui.memory_mut(|memory| {
        memory.set_focus_lock_filter(
            id,
            tab_event_filter(),
        )
    });
    let (outdent, indent) = ui.input_mut(|input| {
        (
            input.consume_key(Modifiers::SHIFT, Key::Tab),
            input.consume_key(Modifiers::NONE, Key::Tab),
        )
    });
    if !outdent && !indent {
        return false;
    }
    let mut state = egui::text_edit::TextEditState::load(ui.ctx(), id).unwrap_or_default();
    let range = state.cursor.char_range();
    let (primary, secondary) = range
        .map(|range| (range.primary.index.0, range.secondary.index.0))
        .unwrap_or((text.chars().count(), text.chars().count()));
    let mut chars: Vec<char> = text.chars().collect();
    let caret = if indent {
        let (from, to) = (primary.min(secondary), primary.max(secondary));
        chars.splice(from..to.min(chars.len()), ['\t']);
        from + 1
    } else {
        // The start of the paragraph the caret is in.
        let start = chars[..primary.min(chars.len())]
            .iter()
            .rposition(|c| *c == '\n' || *c == portmanteau_core::LINE_BREAK)
            .map_or(0, |i| i + 1);
        let removed = match chars.get(start) {
            Some('\t') => 1,
            Some(' ') => chars[start..].iter().take(4).take_while(|c| **c == ' ').count(),
            _ => 0,
        };
        if removed == 0 {
            return false;
        }
        chars.drain(start..start + removed);
        if primary > start { primary - removed.min(primary - start) } else { primary }
    };
    *text = chars.into_iter().collect();
    state
        .cursor
        .set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(caret))));
    state.store(ui.ctx(), id);
    true
}
