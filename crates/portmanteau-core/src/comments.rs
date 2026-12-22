//! Comments: records kept on a document, which the text only points to.
//!
//! A text run lists the ids of the comments on it (`TextRun::comments`), so one
//! passage can carry several. A comment whose id is on no text is *detached*: it
//! is kept, with the passage it was made on (`quote`), and undo can attach it
//! again. Positions count characters of `RichDocument::editor_text`, paragraphs
//! joined by one "\n" (what `search.find` counts).

use serde::{Deserialize, Serialize};

use crate::{new_id, now_stamp};

/// The longest a comment or reply may be, in characters.
pub const MAX_COMMENT_CHARS: usize = 20_000;

/// One comment on a stretch of a document's text. Never printed.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
pub struct Comment {
    pub id: String,
    /// Who wrote it; empty for the owner of this project.
    pub author: String,
    pub created: String,
    /// Plain text.
    pub text: String,
    /// The passage as it was when the comment was made.
    pub quote: String,
    #[serde(default)]
    pub resolved: bool,
    #[serde(default)]
    pub replies: Vec<Reply>,
    /// Set when the comment came from a reader of a review copy.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review_id: Option<String>,
}

impl Comment {
    pub fn new(text: impl Into<String>, quote: impl Into<String>) -> Self {
        Self {
            id: new_id("cmt"),
            created: now_stamp(),
            text: text.into(),
            quote: quote.into(),
            ..Self::default()
        }
    }
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
pub struct Reply {
    pub id: String,
    pub author: String,
    pub created: String,
    pub text: String,
}

impl Reply {
    pub fn new(text: impl Into<String>) -> Self {
        Self { id: new_id("reply"), author: String::new(), created: now_stamp(), text: text.into() }
    }
}

/// In the author's project: a review copy that was sent out.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
pub struct ReviewRecord {
    pub id: String,
    pub reader: String,
    pub created: String,
    /// The documents the copy held.
    pub documents: Vec<String>,
    /// Comments from this reader the author deleted, so a later file does not bring them back.
    #[serde(default)]
    pub dismissed: Vec<String>,
}
