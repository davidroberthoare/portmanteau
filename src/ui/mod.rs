//! Desktop screens. Each workspace is a small module so new views can be added
//! without disturbing the others.

pub mod binder;
pub mod editor;
pub mod find_bar;
pub mod find_ui;
pub mod import_review;
pub mod inspector;
pub mod mention;
pub mod preview;
pub mod rich_toolbar;
pub mod stats_window;
pub mod views;

/// The name to show for a document: its title, or a translated "Untitled
/// chapter" / "Untitled scene" while the writer has not named it yet. Use it
/// wherever a title is displayed (never as text to edit: the field itself stays
/// empty and shows the same words as a hint, see `title_hint`).
pub fn display_title(doc: &portmanteau_core::Document) -> String {
    if doc.title.trim().is_empty() {
        title_hint(doc).to_owned()
    } else {
        doc.title.clone()
    }
}

/// The placeholder of an empty title field, by kind of document.
pub fn title_hint(doc: &portmanteau_core::Document) -> &'static str {
    use crate::i18n::tr;
    match doc.kind {
        portmanteau_core::DocKind::Scene => tr("Untitled scene"),
        portmanteau_core::DocKind::Chapter => tr("Untitled chapter"),
        _ => tr("Untitled"),
    }
}
