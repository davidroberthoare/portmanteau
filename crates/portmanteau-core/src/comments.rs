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

/// In a copy that was sent out: what it is and who it came from. A project with
/// this is a review copy.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
pub struct ReviewInfo {
    pub id: String,
    /// The id of the project the copy was made from (the copy has its own).
    pub project_id: String,
    /// Who it was made for.
    pub reader: String,
    #[serde(default)]
    pub message: String,
    pub created: String,
    /// Whether they may change the text, or only comment on it.
    #[serde(default)]
    pub can_edit: bool,
    /// Whether it holds the whole project, or only chapters' text.
    #[serde(default)]
    pub whole: bool,
    /// The comments the copy arrived with. Those can be answered, not changed or removed.
    #[serde(default)]
    pub received: Vec<String>,
}

/// In the author's project: a review copy that was sent out.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
pub struct ReviewRecord {
    pub id: String,
    pub reader: String,
    pub created: String,
    /// The documents the copy held.
    pub documents: Vec<String>,
    /// The comments the copy held: the only ones already here that its return may add to.
    #[serde(default)]
    pub sent: Vec<String>,
    /// Comments from this reader the author deleted, so a later file does not bring them back.
    #[serde(default)]
    pub dismissed: Vec<String>,
    #[serde(default)]
    pub can_edit: bool,
    #[serde(default)]
    pub whole: bool,
    /// For a copy that may be edited: the copy as it was last agreed, as JSON,
    /// so their changes can be told from the author's. Stored in its own file.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub base: String,
}

/// Characters kept on each side of a quote, to find the same place again.
pub const CONTEXT_CHARS: usize = 32;

/// The text just before `start` and just after `end`.
pub fn context(text: &str, start: usize, end: usize) -> (String, String) {
    let chars: Vec<char> = text.chars().collect();
    let start = start.min(chars.len());
    let end = end.clamp(start, chars.len());
    let before = chars[start.saturating_sub(CONTEXT_CHARS)..start].iter().collect();
    let after = chars[end..(end + CONTEXT_CHARS).min(chars.len())].iter().collect();
    (before, after)
}

/// Where a quoted passage is in `text` now: (start, end) in characters. `start` is
/// where it was; `before` and `after` are what surrounded it. `None` when it cannot
/// be told for sure enough, because a comment on the wrong passage is worse than a
/// detached one.
pub fn locate(text: &str, start: usize, quote: &str, before: &str, after: &str) -> Option<(usize, usize)> {
    let text: Vec<char> = text.chars().collect();
    let quote: Vec<char> = quote.chars().collect();
    let before: Vec<char> = before.chars().collect();
    let after: Vec<char> = after.chars().collect();
    let len = quote.len();
    if len == 0 || len > text.len() {
        return None;
    }
    // How much of the surroundings still matches, working outwards from the passage.
    let score = |at: usize| {
        let left = text[..at].iter().rev().zip(before.iter().rev()).take_while(|(a, b)| a == b).count();
        let right = text[at + len..].iter().zip(after.iter()).take_while(|(a, b)| a == b).count();
        (left, right)
    };
    let here = |at: usize| text[at..at + len] == quote[..];
    if start <= text.len() - len && here(start) && score(start) == (before.len(), after.len()) {
        return Some((start, start + len));
    }
    let mut best: Option<(usize, usize)> = None; // (score, position)
    let mut found = 0;
    for at in 0..=text.len() - len {
        if !here(at) {
            continue;
        }
        found += 1;
        let (left, right) = score(at);
        let total = left + right;
        if best.is_none_or(|(s, p)| total > s || (total == s && at.abs_diff(start) < p.abs_diff(start))) {
            best = Some((total, at));
        }
    }
    let (total, at) = best?;
    (total >= 8 || (found == 1 && len >= 12)).then_some((at, at + len))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find(old: &str, passage: &str, new: &str) -> Option<String> {
        let start = old[..old.find(passage).unwrap()].chars().count();
        let (before, after) = context(old, start, start + passage.chars().count());
        locate(new, start, passage, &before, &after).map(|(s, e)| {
            let chars: Vec<char> = new.chars().collect();
            format!("{s}:{}", chars[s..e].iter().collect::<String>())
        })
    }

    #[test]
    fn a_passage_is_found_again_after_the_text_moved() {
        let old = "Été: the tide went out and did not come back.";
        assert_eq!(find(old, "tide", old).as_deref(), Some("9:tide"));
        assert_eq!(find(old, "tide", &format!("A new first line.\n{old}")).as_deref(), Some("27:tide"));
    }

    #[test]
    fn a_repeated_word_is_told_apart_by_its_neighbours() {
        let old = "the cat sat on the mat by the door";
        let new = "Now, the dog sat. the cat sat on the mat by the door";
        let at = find(old, "the mat", new).unwrap();
        assert_eq!(at, "33:the mat");
    }

    #[test]
    fn a_rewritten_passage_is_not_guessed_at() {
        assert_eq!(find("He said no.", "no", "Nobody knows anything now."), None);
        assert_eq!(find("The tide went out.", "tide", "The sea went out."), None);
        // A long passage that is still there once is enough on its own.
        assert!(find("x the harbour wall y", "harbour wall", "completely different harbour wall text").is_some());
    }
}
