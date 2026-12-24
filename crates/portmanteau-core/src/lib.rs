//! Portmanteau's domain core.
//!
//! Everything below the UI lives here: the project graph, screenplay blocks,
//! research, story structure, snapshots and export settings. It has no UI or
//! file-system dependencies, so it can be reused by the API, MCP server and
//! the desktop app.

pub mod activity;
pub mod analysis;
pub mod comments;
pub mod compile;
pub mod find;
pub mod history;
pub mod model;
pub mod progress;
pub mod rich_text;
pub mod revision;
pub mod sample;
pub mod script;
pub mod grammar;
pub mod spell;
pub mod spell_dict;
pub mod text;

pub use activity::{ActivityRecord, ActivityTotals};
pub use history::{Trigger, VersionCounter, VersionRules};
pub use comments::{context, locate, Comment, Reply, ReviewInfo, ReviewRecord, MAX_COMMENT_CHARS};
pub use compile::*;
pub use find::{FindHit, FindOptions, FindQuery, FindSource, Finder, HitField, ReplaceScope, SearchGroup};
pub use model::*;
pub use rich_text::{
    ImageObject, InlineContent, LINE_BREAK, NOTE_MARK, NoteObject, NoteRef, PictureAlign, DEFAULT_PICTURE_PADDING, InlineMark,
    PageMargins, ParagraphStyle, RichDocument, RichParagraph, StyleSheet, TextPosition, TextRun,
};
pub use script::ElementKind;
pub use text::{
    count_words, diff_counts, diff_lines, reading_minutes, slugify, slugify_or, truncate_words,
    visible_chars,
    DiffKind, DiffLine,
};
