//! Grammar check: the Grammar panel under the Write toolbar. English only
//! (Harper, through `portmanteau_core::grammar`); spelling stays with the
//! spell-checker. Like the spelling panel it steps through the problems one at
//! a time and offers the fixes as buttons; nothing is changed until one is
//! clicked.

use super::*;
use portmanteau_core::grammar::{GrammarChecker, GrammarIssue};

/// One problem, placed in the document.
#[derive(Clone)]
pub struct DocIssue {
    pub paragraph: usize,
    /// Characters from the start of the paragraph to the flagged text.
    pub char_offset: usize,
    /// Byte range in the document's `editor_text()`.
    pub start: usize,
    pub end: usize,
    pub issue: GrammarIssue,
}

/// The problems of one document, worked out once per change of the text, the
/// language or the checker's settings.
pub struct GrammarList {
    doc_id: String,
    text_hash: u64,
    generation: u64,
    language: String,
    /// The latest text seen and when it first appeared, so the check waits
    /// until the writer pauses.
    seen_hash: u64,
    seen_at: f64,
    pub issues: Vec<DocIssue>,
}

/// How long the text must stand still before it is checked again.
const PAUSE: f64 = 0.6;

/// Does the spelling language have grammar rules?
pub(crate) fn grammar_available(app: &PortmanteauApp) -> bool {
    GrammarChecker::supports(&app.settings.language)
}

/// The document's grammar problems, from the cache when nothing changed.
pub(super) fn grammar_issues(app: &mut PortmanteauApp, ui: &egui::Ui, doc_id: &str) -> Vec<DocIssue> {
    use std::hash::{Hash, Hasher};
    if !grammar_available(app) {
        return Vec::new();
    }
    let Some(doc) = app.ws.project.document(doc_id) else { return Vec::new() };
    let script = doc.medium.is_script();
    let paragraphs: Vec<(String, bool)> = doc
        .content
        .paragraphs
        .iter()
        .map(|p| {
            // In a script only action and dialogue are sentences.
            let prose = !script || matches!(p.style_id.as_str(), "action" | "dialogue");
            (p.editor_text(), prose)
        })
        .collect();
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    for (text, prose) in &paragraphs {
        text.hash(&mut hasher);
        prose.hash(&mut hasher);
    }
    let text_hash = hasher.finish();
    let now = ui.input(|i| i.time);

    let language = app.settings.language.clone();
    if app.grammar.as_ref().is_none_or(|g| g.language() != language) {
        app.grammar = GrammarChecker::for_language(&language);
    }
    let style = app.settings.grammar_style;
    let Some(checker) = app.grammar.as_mut() else { return Vec::new() };
    checker.set_style(style);
    let generation = checker.generation();

    if let Some(list) = &mut app.grammar_list {
        if list.doc_id == doc_id && list.language == language && list.generation == generation {
            if list.text_hash == text_hash {
                return list.issues.clone();
            }
            // Typing: keep the old answers until the text has been still a moment.
            if list.seen_hash != text_hash {
                list.seen_hash = text_hash;
                list.seen_at = now;
            }
            if now - list.seen_at < PAUSE {
                ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(PAUSE));
                return list.issues.clone();
            }
        }
    }

    let mut issues = Vec::new();
    let mut base = 0usize;
    for (paragraph, (text, prose)) in paragraphs.iter().enumerate() {
        if *prose {
            for issue in checker.check(text) {
                issues.push(DocIssue {
                    paragraph,
                    char_offset: text[..issue.start].chars().count(),
                    start: base + issue.start,
                    end: base + issue.end,
                    issue,
                });
            }
        }
        base += text.len() + 1;
    }
    app.grammar_list = Some(GrammarList {
        doc_id: doc_id.to_owned(),
        text_hash,
        generation,
        language,
        seen_hash: text_hash,
        seen_at: now,
        issues: issues.clone(),
    });
    issues
}

/// The strip under the toolbar: step through the problems with the arrows (each
/// step selects the flagged words in the text), read what is wrong, and click
/// a fix or Ignore. Changes are applied after the draw (AGENTS.md §8).
pub(super) fn grammar_panel(app: &mut PortmanteauApp, ui: &mut egui::Ui, doc_id: &str, issues: &[DocIssue]) {
    enum Act {
        Go(usize),
        Fix(usize, String),
        Ignore(usize),
        Style(bool),
        Close,
    }
    let mut action: Option<Act> = None;
    let index = app.grammar_index.min(issues.len().saturating_sub(1));
    let small = |text: String, color: Color32| RichText::new(text).font(ui_small()).color(color);
    let available = grammar_available(app);
    let mut style = app.settings.grammar_style;
    Frame::new()
        .fill(RAISED())
        .stroke(Stroke::new(1.0, BORDER()))
        .inner_margin(Margin::symmetric(16, 6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                if !available {
                    ui.label(small(
                        tr("Grammar checking covers English only. Choose an English spelling language in Settings to use it.").to_string(),
                        MUTED(),
                    ));
                } else if let Some(current) = issues.get(index) {
                    if ui.add_enabled(index > 0, egui::Button::new("‹").frame(false)).clicked() {
                        action = Some(Act::Go(index - 1));
                    }
                    if ui.add_enabled(index + 1 < issues.len(), egui::Button::new("›").frame(false)).clicked() {
                        action = Some(Act::Go(index + 1));
                    }
                    ui.label(small(format!("{} / {}", index + 1, issues.len()), MUTED()));
                    ui.separator();
                    ui.label(RichText::new(&current.issue.text).font(mono(10.5)).color(ACCENT()));
                    ui.label(small(current.issue.message.clone(), TEXT()));
                    ui.separator();
                    for fix in current.issue.fixes.iter().take(4) {
                        let shown = if fix.replacement.is_empty() { tr("(remove)").to_string() } else { fix.replacement.clone() };
                        let button = egui::Button::new(small(shown, ACCENT()))
                            .fill(RAISED())
                            .corner_radius(CornerRadius::same(4))
                            .min_size(Vec2::new(0.0, 18.0));
                        if ui.add(button).clicked() {
                            action = Some(Act::Fix(index, fix.replacement.clone()));
                        }
                    }
                    if current.issue.fixes.is_empty() {
                        ui.label(small(tr("(no suggestions)").to_string(), MUTED()));
                    }
                    if ui.add(egui::Button::new(small(tr("Ignore").to_string(), TEXT())).frame(false)).clicked() {
                        action = Some(Act::Ignore(index));
                    }
                } else {
                    ui.label(small(tr("No grammar issues found in this document.").to_string(), MUTED()));
                }
                if available {
                    ui.separator();
                    if ui
                        .checkbox(&mut style, small(tr("Style suggestions").to_string(), MUTED()))
                        .on_hover_text(tr("Also list wordiness, repetition and readability, not only mistakes"))
                        .changed()
                    {
                        action = Some(Act::Style(style));
                    }
                }
                if ui.add(egui::Button::new(small(tr("Close").to_string(), MUTED())).frame(false)).clicked() {
                    action = Some(Act::Close);
                }
            });
        });

    match action {
        Some(Act::Go(n)) => {
            app.grammar_index = n;
            if let Some(item) = issues.get(n) {
                app.caret_request = Some(caret_for(doc_id, item));
            }
        }
        Some(Act::Fix(n, replacement)) => {
            let Some(item) = issues.get(n) else { return };
            // Only if the words are still where the check saw them.
            let current = app.ws.project.document(doc_id).map(|doc| doc.content.editor_text());
            if current.as_deref().and_then(|text| text.get(item.start..item.end)) == Some(item.issue.text.as_str()) {
                apply_spell_actions(
                    app,
                    vec![SpellAction::Replace { doc_id: doc_id.to_owned(), range: item.start..item.end, replacement }],
                );
            }
            app.grammar_list = None;
        }
        Some(Act::Ignore(n)) => {
            if let (Some(item), Some(checker)) = (issues.get(n), app.grammar.as_mut()) {
                checker.ignore(&item.issue);
            }
            app.grammar_list = None;
        }
        Some(Act::Style(on)) => {
            app.settings.grammar_style = on;
        }
        Some(Act::Close) => app.show_grammar = false,
        None => {}
    }
}

fn caret_for(doc_id: &str, item: &DocIssue) -> crate::app::CaretRequest {
    crate::app::CaretRequest {
        doc_id: doc_id.to_owned(),
        paragraph: item.paragraph,
        offset: item.char_offset,
        select: item.issue.text.chars().count(),
        focus: true,
    }
}
