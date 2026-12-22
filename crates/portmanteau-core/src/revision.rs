//! Paragraph-level comparison of two versions of a document, grouped into
//! changes, so a writer can keep or undo each change on its own.
//!
//! One engine for the app, the command API and agents: `paragraph_diff` says
//! what changed (each changed run of paragraphs is one numbered change, a
//! `hunk`), and `revert_hunks` rebuilds the current document with chosen
//! changes put back the way the older version had them. Paragraphs are kept
//! whole, so their styles, marks, links and pictures survive.

use std::ops::Range;

use crate::rich_text::RichDocument;
use crate::text::{DiffKind, DiffLine};

/// One change between an older and a newer version: the paragraphs the older
/// had there and the paragraphs the newer has there (either may be empty).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Hunk {
    pub old: Range<usize>,
    pub new: Range<usize>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Op {
    Same(usize, usize),
    Remove(usize),
    Add(usize),
}

fn keys(doc: &RichDocument) -> Vec<String> {
    doc.paragraphs.iter().map(|p| p.editor_text()).collect()
}

/// Align the paragraphs of `old` with those of `new` (longest common
/// subsequence). Very large pairs fall back to "everything replaced".
fn align(old: &[String], new: &[String]) -> Vec<Op> {
    const MAX_CELLS: usize = 4_000_000;
    let (n, m) = (old.len(), new.len());
    let mut ops = Vec::new();
    if n.saturating_mul(m) > MAX_CELLS {
        ops.extend((0..n).map(Op::Remove));
        ops.extend((0..m).map(Op::Add));
        return ops;
    }
    let width = m + 1;
    let mut table = vec![0u32; (n + 1) * width];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            table[i * width + j] = if old[i] == new[j] {
                table[(i + 1) * width + j + 1] + 1
            } else {
                table[(i + 1) * width + j].max(table[i * width + j + 1])
            };
        }
    }
    let (mut i, mut j) = (0, 0);
    while i < n && j < m {
        if old[i] == new[j] {
            ops.push(Op::Same(i, j));
            i += 1;
            j += 1;
        } else if table[(i + 1) * width + j] >= table[i * width + j + 1] {
            ops.push(Op::Remove(i));
            i += 1;
        } else {
            ops.push(Op::Add(j));
            j += 1;
        }
    }
    ops.extend((i..n).map(Op::Remove));
    ops.extend((j..m).map(Op::Add));
    ops
}

/// Group the aligned paragraphs into changes (runs of removed and added
/// paragraphs between unchanged ones).
fn group(ops: &[Op]) -> Vec<(Hunk, Range<usize>)> {
    let mut hunks = Vec::new();
    let mut k = 0;
    let (mut old_pos, mut new_pos) = (0, 0);
    while k < ops.len() {
        if let Op::Same(..) = ops[k] {
            old_pos += 1;
            new_pos += 1;
            k += 1;
            continue;
        }
        let start = k;
        let (old_from, new_from) = (old_pos, new_pos);
        while k < ops.len() && !matches!(ops[k], Op::Same(..)) {
            match ops[k] {
                Op::Remove(_) => old_pos += 1,
                Op::Add(_) => new_pos += 1,
                Op::Same(..) => {}
            }
            k += 1;
        }
        hunks.push((Hunk { old: old_from..old_pos, new: new_from..new_pos }, start..k));
    }
    hunks
}

/// The changes between two lists of paragraphs given as whatever text decides
/// whether two are the same.
pub fn hunks_by(old: &[String], new: &[String]) -> Vec<Hunk> {
    group(&align(old, new)).into_iter().map(|(hunk, _)| hunk).collect()
}

/// The changes between two versions, in order.
pub fn hunks(old: &RichDocument, new: &RichDocument) -> Vec<Hunk> {
    group(&align(&keys(old), &keys(new))).into_iter().map(|(hunk, _)| hunk).collect()
}

/// A paragraph-by-paragraph comparison as display lines. Each paragraph is
/// one line (`old_line` / `new_line` are paragraph numbers from 1); lines that
/// belong to a change carry its number in `hunk`.
pub fn paragraph_diff(old: &RichDocument, new: &RichDocument) -> Vec<DiffLine> {
    let (old_keys, new_keys) = (keys(old), keys(new));
    let ops = align(&old_keys, &new_keys);
    let mut hunk_of: Vec<Option<u32>> = vec![None; ops.len()];
    for (index, (_, span)) in group(&ops).into_iter().enumerate() {
        for slot in &mut hunk_of[span] {
            *slot = Some(index as u32);
        }
    }
    ops.iter()
        .zip(hunk_of)
        .map(|(op, hunk)| match *op {
            Op::Same(i, j) => DiffLine {
                kind: DiffKind::Same,
                text: new_keys[j].clone(),
                old_line: Some(i as u32 + 1),
                new_line: Some(j as u32 + 1),
                hunk,
            },
            Op::Remove(i) => DiffLine {
                kind: DiffKind::Remove,
                text: old_keys[i].clone(),
                old_line: Some(i as u32 + 1),
                new_line: None,
                hunk,
            },
            Op::Add(j) => DiffLine {
                kind: DiffKind::Add,
                text: new_keys[j].clone(),
                old_line: None,
                new_line: Some(j as u32 + 1),
                hunk,
            },
        })
        .collect()
}

/// `new`, with the changes numbered in `reverted` (as `hunks` / `paragraph_diff`
/// number them) put back the way `old` had them. Other changes stay.
pub fn revert_hunks(old: &RichDocument, new: &RichDocument, reverted: &[usize]) -> RichDocument {
    let ops = align(&keys(old), &keys(new));
    let groups = group(&ops);
    let mut out = new.clone();
    out.paragraphs.clear();
    let mut k = 0;
    while k < ops.len() {
        match ops[k] {
            Op::Same(_, j) => {
                out.paragraphs.push(new.paragraphs[j].clone());
                k += 1;
            }
            _ => {
                let Some((index, (hunk, span))) = groups.iter().enumerate().find(|(_, (_, span))| span.start == k) else {
                    k += 1;
                    continue;
                };
                let source = if reverted.contains(&index) { (old, &hunk.old) } else { (new, &hunk.new) };
                out.paragraphs.extend(source.0.paragraphs[source.1.clone()].iter().cloned());
                k = span.end;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc(text: &str) -> RichDocument {
        RichDocument::from_plain_text(text, "body")
    }

    #[test]
    fn changes_are_numbered_runs_of_changed_paragraphs() {
        let old = doc("one\ntwo\nthree\nfour");
        let new = doc("one\nTWO\nthree\nfour\nfive");
        let found = hunks(&old, &new);
        assert_eq!(found.len(), 2);
        assert_eq!((found[0].old.clone(), found[0].new.clone()), (1..2, 1..2));
        assert_eq!((found[1].old.clone(), found[1].new.clone()), (4..4, 4..5));
        let lines = paragraph_diff(&old, &new);
        assert_eq!(lines.iter().filter(|l| l.hunk == Some(0)).count(), 2);
        assert_eq!(lines.iter().filter(|l| l.hunk == Some(1)).count(), 1);
        assert!(lines.iter().filter(|l| l.kind == DiffKind::Same).all(|l| l.hunk.is_none()));
    }

    #[test]
    fn reverting_one_change_leaves_the_others() {
        let old = doc("one\ntwo\nthree\nfour");
        let new = doc("one\nTWO\nthree\nfour\nfive");
        assert_eq!(revert_hunks(&old, &new, &[0]).plain_text(), "one\ntwo\nthree\nfour\nfive");
        assert_eq!(revert_hunks(&old, &new, &[1]).plain_text(), "one\nTWO\nthree\nfour");
        assert_eq!(revert_hunks(&old, &new, &[0, 1]).plain_text(), old.plain_text());
        assert_eq!(revert_hunks(&old, &new, &[]).plain_text(), new.plain_text());
    }

    #[test]
    fn a_deleted_paragraph_comes_back_with_its_own_style() {
        let mut old = doc("keep\nquote\nend");
        old.paragraphs[1].style_id = "quote".into();
        let new = doc("keep\nend");
        let back = revert_hunks(&old, &new, &[0]);
        assert_eq!(back.plain_text(), "keep\nquote\nend");
        assert_eq!(back.paragraphs[1].style_id, "quote");
    }

    #[test]
    fn identical_documents_have_no_changes() {
        let a = doc("same\ntext");
        assert!(hunks(&a, &a).is_empty());
        assert_eq!(revert_hunks(&a, &a, &[0]).plain_text(), a.plain_text());
    }
}
