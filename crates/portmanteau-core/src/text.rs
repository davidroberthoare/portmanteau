//! Text measurement helpers shared by the UI and exporters.

use serde::{Deserialize, Serialize};

/// Count words the way a writer expects: whitespace-separated tokens.
/// Hyphenated words count once; standalone punctuation does not count.
pub fn count_words(text: &str) -> u32 {
    text.split_whitespace()
        .filter(|w| w.chars().any(|c| c.is_alphanumeric()))
        .count() as u32
}

pub fn reading_minutes(words: u32) -> u32 {
    ((words as f32) / 238.0).ceil() as u32
}

pub fn truncate_words(text: &str, limit: usize) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.len() <= limit {
        text.to_string()
    } else {
        format!("{}…", words[..limit].join(" "))
    }
}

/// Rough character count excluding whitespace, used by the status bar.
pub fn visible_chars(text: &str) -> usize {
    text.chars().filter(|c| !c.is_whitespace()).count()
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum DiffKind {
    Same,
    Add,
    Remove,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct DiffLine {
    pub kind: DiffKind,
    pub text: String,
    pub old_line: Option<u32>,
    pub new_line: Option<u32>,
    /// The change this line belongs to (paragraph comparisons only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hunk: Option<u32>,
}

/// A line-level comparison suitable for showing a writer what changed.
///
/// This is a longest-common-subsequence diff, not a character diff. It is kept
/// in the domain core so the desktop inspector, an agent and a future review
/// export all describe a revision the same way. Very large inputs fall back to
/// a plain remove/add listing rather than allocating a quadratic table.
pub fn diff_lines(old: &str, new: &str) -> Vec<DiffLine> {
    const MAX_CELLS: usize = 4_000_000;

    let a: Vec<&str> = old.lines().collect();
    let b: Vec<&str> = new.lines().collect();
    let n = a.len();
    let m = b.len();

    let mut out = Vec::new();
    if n.saturating_mul(m) > MAX_CELLS {
        for (i, line) in a.iter().enumerate() {
            out.push(DiffLine {
                kind: DiffKind::Remove,
                text: (*line).to_string(),
                old_line: Some(i as u32 + 1),
                new_line: None,
                hunk: None,
            });
        }
        for (j, line) in b.iter().enumerate() {
            out.push(DiffLine {
                kind: DiffKind::Add,
                text: (*line).to_string(),
                old_line: None,
                new_line: Some(j as u32 + 1),
                hunk: None,
            });
        }
        return out;
    }

    let width = m + 1;
    let mut table = vec![0u32; (n + 1) * width];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            table[i * width + j] = if a[i] == b[j] {
                table[(i + 1) * width + j + 1] + 1
            } else {
                table[(i + 1) * width + j].max(table[i * width + j + 1])
            };
        }
    }

    let (mut i, mut j) = (0usize, 0usize);
    let (mut old_no, mut new_no) = (1u32, 1u32);
    while i < n && j < m {
        if a[i] == b[j] {
            out.push(DiffLine {
                kind: DiffKind::Same,
                text: a[i].to_string(),
                old_line: Some(old_no),
                new_line: Some(new_no),
                hunk: None,
            });
            i += 1;
            j += 1;
            old_no += 1;
            new_no += 1;
        } else if table[(i + 1) * width + j] >= table[i * width + j + 1] {
            out.push(DiffLine {
                kind: DiffKind::Remove,
                text: a[i].to_string(),
                old_line: Some(old_no),
                new_line: None,
                hunk: None,
            });
            i += 1;
            old_no += 1;
        } else {
            out.push(DiffLine {
                kind: DiffKind::Add,
                text: b[j].to_string(),
                old_line: None,
                new_line: Some(new_no),
                hunk: None,
            });
            j += 1;
            new_no += 1;
        }
    }
    while i < n {
        out.push(DiffLine {
            kind: DiffKind::Remove,
            text: a[i].to_string(),
            old_line: Some(old_no),
            new_line: None,
            hunk: None,
        });
        i += 1;
        old_no += 1;
    }
    while j < m {
        out.push(DiffLine {
            kind: DiffKind::Add,
            text: b[j].to_string(),
            old_line: None,
            new_line: Some(new_no),
            hunk: None,
        });
        j += 1;
        new_no += 1;
    }
    out
}

/// Counts of added and removed lines, used for the compact change summary.
pub fn diff_counts(lines: &[DiffLine]) -> (usize, usize) {
    let added = lines.iter().filter(|l| l.kind == DiffKind::Add).count();
    let removed = lines.iter().filter(|l| l.kind == DiffKind::Remove).count();
    (added, removed)
}

/// The longest file-name fragment [`slugify`] returns, in characters. Keeps a
/// whole path under the 255-byte file-name limit even for scripts that use
/// three or four bytes a character.
pub const MAX_SLUG_CHARS: usize = 48;

/// Characters that separate words in a file name: white space, controls,
/// ASCII punctuation (which includes everything Windows forbids in a name) and
/// the common punctuation blocks of other scripts. Letters of every script, and
/// the combining marks that belong to them, are kept.
fn is_slug_separator(c: char) -> bool {
    c.is_whitespace()
        || c.is_control()
        || c.is_ascii_punctuation()
        || matches!(c as u32,
            0x00A1..=0x00BF | 0x00D7 | 0x00F7
            | 0x2000..=0x206F
            | 0x2190..=0x2BFF
            | 0x3000..=0x3004 | 0x3008..=0x3020 | 0x3030
            | 0xFF01..=0xFF0F | 0xFF1A..=0xFF20 | 0xFF3B..=0xFF40 | 0xFF5B..=0xFF65
            | 0xFFFD)
}

/// A readable file-name fragment from a title: lower-case, words joined by
/// single dashes, at most [`MAX_SLUG_CHARS`] characters, and never a name
/// Windows reserves (`con`, `nul`, `com1` …). Letters of any script stay
/// ("Été à Kyoto" gives `été-à-kyoto`, "東京の夜" stays as written). Empty when
/// the title has no letters or digits; see [`slugify_or`].
pub fn slugify(text: &str) -> String {
    let mut out = String::new();
    let mut chars = 0;
    let mut dash = false;
    for ch in text.chars() {
        if is_slug_separator(ch) {
            if !dash && !out.is_empty() {
                out.push('-');
                dash = true;
            }
            continue;
        }
        out.extend(ch.to_lowercase());
        dash = false;
        chars += 1;
        if chars >= MAX_SLUG_CHARS {
            break;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    let reserved = matches!(out.as_str(), "con" | "prn" | "aux" | "nul")
        || ((out.starts_with("com") || out.starts_with("lpt"))
            && out.len() == 4
            && out.as_bytes()[3].is_ascii_digit()
            && out.as_bytes()[3] != b'0');
    if reserved {
        out.push_str("-file");
    }
    out
}

/// [`slugify`], or `fallback` when the title gives nothing to use.
pub fn slugify_or(text: &str, fallback: &str) -> String {
    let slug = slugify(text);
    if slug.is_empty() {
        fallback.to_owned()
    } else {
        slug
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugs_keep_letters_of_every_script() {
        assert_eq!(slugify("The Salt Road"), "the-salt-road");
        assert_eq!(slugify("Été à Kyoto"), "été-à-kyoto");
        assert_eq!(slugify("東京の夜"), "東京の夜");
        assert_eq!(slugify("Привет, мир!"), "привет-мир");
        assert_eq!(slugify("¿Qué pasó?"), "qué-pasó");
        assert_eq!(slugify("e\u{301}te\u{301}"), "e\u{301}te\u{301}", "combining marks stay with their letter");
    }

    #[test]
    fn slugs_are_safe_file_names() {
        assert_eq!(slugify("a/b\\c:d*e?f\"g<h>i|j"), "a-b-c-d-e-f-g-h-i-j");
        assert_eq!(slugify("  ...dots...  "), "dots");
        assert_eq!(slugify("CON"), "con-file");
        assert_eq!(slugify("com1"), "com1-file");
        assert_eq!(slugify("com0"), "com0");
        assert_eq!(slugify("!!!"), "");
        assert_eq!(slugify_or("!!!", "untitled"), "untitled");
        let long = slugify(&"é".repeat(200));
        assert_eq!(long.chars().count(), MAX_SLUG_CHARS);
    }

    #[test]
    fn words_ignore_punctuation() {
        assert_eq!(count_words("The sea — and the salt."), 5);
        assert_eq!(count_words(""), 0);
    }

    #[test]
    fn truncation_adds_ellipsis() {
        assert_eq!(truncate_words("one two three four", 2), "one two…");
    }

    #[test]
    fn diff_finds_changed_line() {
        let old = "The tide went out.\nMara waited.\nA boy arrived.";
        let new = "The tide went out.\nMara waited.\nA boy arrived.\nHe held a bucket.";
        let lines = diff_lines(old, new);
        let (added, removed) = diff_counts(&lines);
        assert_eq!((added, removed), (1, 0));
        assert_eq!(lines.last().unwrap().kind, DiffKind::Add);
        assert_eq!(lines.last().unwrap().new_line, Some(4));
    }

    #[test]
    fn diff_handles_replacement() {
        let lines = diff_lines("one\ntwo\nthree", "one\nTWO\nthree");
        assert_eq!(diff_counts(&lines), (1, 1));
    }

    #[test]
    fn diff_of_identical_text_is_all_same() {
        let lines = diff_lines("one\ntwo", "one\ntwo");
        assert!(lines.iter().all(|l| l.kind == DiffKind::Same));
    }
}
