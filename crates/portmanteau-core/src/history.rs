//! Version history: checkpoints, the automatic snapshots and checkpoints, and the thinning
//! of old automatic ones.
//!
//! A checkpoint does not carry snapshots, and keeps each version of a document's text once
//! (`Project::history`), so a chapter that did not change costs next to nothing.
//!
//! Automatic versions are counted per document (snapshots) and for the whole project
//! (checkpoints). One made because a writing day came round *follows* that day's edits, so
//! it ends up holding the text as the writer left it, even if they just close the app.

use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::model::{new_id, now_stamp, today, Checkpoint, Project, Snapshot};
use crate::RichDocument;

/// When to take an automatic version: after this many words changed, hours of writing, or
/// writing days, whichever comes first. 0 switches that one off.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(default)]
pub struct Trigger {
    pub words: u32,
    pub hours: u32,
    pub days: u32,
}

impl Trigger {
    fn due(&self, c: &VersionCounter) -> bool {
        (self.words > 0 && c.words >= self.words)
            || (self.hours > 0 && c.secs >= self.hours.saturating_mul(3600))
            || (self.days > 0 && c.days >= self.days)
    }
}

/// The writer's choices, kept with their settings rather than with a project.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(default)]
pub struct VersionRules {
    pub snapshots: Trigger,
    pub checkpoints: Trigger,
    /// Say so when a project's history passes this size in megabytes; 0 never.
    pub limit_mb: u32,
}

impl Default for VersionRules {
    fn default() -> Self {
        Self {
            snapshots: Trigger { days: 1, ..Trigger::default() },
            checkpoints: Trigger { days: 7, ..Trigger::default() },
            limit_mb: 500,
        }
    }
}

/// Work done since the last automatic version.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct VersionCounter {
    pub words: u32,
    pub secs: u32,
    pub days: u32,
    pub last_day: String,
    /// The automatic version that today's edits still go into.
    pub following: Option<String>,
}

impl VersionCounter {
    fn edited_on(&mut self, day: &str) {
        if self.last_day != day {
            self.last_day = day.to_string();
            self.days += 1;
        }
    }

    /// Start counting again. Returns whether a writing day brought this version about.
    fn taken(&mut self, rule: Trigger) -> bool {
        let by_day = rule.days > 0 && self.days >= rule.days;
        (self.words, self.secs, self.days) = (0, 0, 0);
        by_day
    }
}

/// How many writing days back every automatic version is kept.
const KEEP_ALL_DAYS: usize = 7;
/// How far back, in calendar days, one a day is kept; before that, one a week.
const KEEP_DAILY: i64 = 90;

/// Which of some automatic versions to keep, given their timestamps newest first. With
/// `hard`, nothing older than the recent writing days is kept more often than weekly.
pub fn thinned(created: &[&str], writing_days: &[String], today: &str, hard: bool) -> Vec<bool> {
    let recent = writing_days.len().checked_sub(KEEP_ALL_DAYS).map(|i| writing_days[i].as_str());
    let date = |s: &str| chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").ok();
    let now = date(today);
    let mut seen = HashSet::new();
    created
        .iter()
        .map(|stamp| {
            let day = stamp.get(..10).unwrap_or(stamp);
            if recent.is_none_or(|first| day >= first) {
                return true;
            }
            let (Some(made), Some(now)) = (date(day), now) else { return true };
            let bucket = if !hard && (now - made).num_days() <= KEEP_DAILY {
                day.to_string()
            } else {
                made.format("%G-W%V").to_string()
            };
            seen.insert(bucket)
        })
        .collect()
}

/// A short stable name for a stored text (FNV-1a, 128 bits).
fn name_of(body: &str) -> String {
    let hash = body.bytes().fold(0x6c62272e07bb014262b821756295c58d_u128, |h, b| {
        (h ^ u128::from(b)).wrapping_mul(0x0000000001000000000000000000013B)
    });
    format!("{hash:032x}")
}

impl Checkpoint {
    /// Made by the writer, so never removed for them.
    pub fn is_yours(&self) -> bool {
        matches!(self.kind.as_str(), "manual" | "milestone")
    }
}

impl Project {
    /// A checkpoint of the project as it is, not yet in the list.
    fn capture(&mut self, label: String, kind: String) -> Checkpoint {
        let words = self.words();
        let mut contents = BTreeMap::new();
        // Set aside what a checkpoint leaves out, so it is not copied just to be dropped.
        let checkpoints = std::mem::take(&mut self.checkpoints);
        let reviews = std::mem::take(&mut self.reviews);
        let mut history = std::mem::take(&mut self.history);
        let mut set_aside = Vec::with_capacity(self.documents.len());
        for doc in &mut self.documents {
            let body = serde_json::to_string(&(&doc.content, &doc.synopsis, &doc.notes)).unwrap_or_default();
            let name = name_of(&body);
            history.entry(name.clone()).or_insert(body);
            contents.insert(doc.id.clone(), name);
            set_aside.push((
                std::mem::take(&mut doc.content),
                std::mem::take(&mut doc.synopsis),
                std::mem::take(&mut doc.notes),
                std::mem::take(&mut doc.snapshots),
            ));
        }
        let payload = serde_json::to_string(self).unwrap_or_default();
        for (doc, (content, synopsis, notes, snapshots)) in self.documents.iter_mut().zip(set_aside) {
            (doc.content, doc.synopsis, doc.notes, doc.snapshots) = (content, synopsis, notes, snapshots);
        }
        (self.checkpoints, self.reviews, self.history) = (checkpoints, reviews, history);
        Checkpoint { id: new_id("cp"), label, created: now_stamp(), kind, words, payload, contents }
    }

    pub fn checkpoint(&mut self, label: impl Into<String>, kind: impl Into<String>) -> String {
        let cp = self.capture(label.into(), kind.into());
        let id = cp.id.clone();
        let automatic = !cp.is_yours();
        self.checkpoints.insert(0, cp);
        if automatic {
            self.thin_history(false);
        }
        self.touch();
        id
    }

    /// The project as it was at a checkpoint (without snapshots or other history).
    pub fn at_checkpoint(&self, checkpoint_id: &str) -> Option<Project> {
        let cp = self.checkpoints.iter().find(|c| c.id == checkpoint_id)?;
        let mut then: Project = serde_json::from_str(&cp.payload).ok()?;
        for doc in &mut then.documents {
            let body = self.history.get(cp.contents.get(&doc.id)?)?;
            let (content, synopsis, notes): (RichDocument, RichDocument, RichDocument) = serde_json::from_str(body).ok()?;
            (doc.content, doc.synopsis, doc.notes) = (content, synopsis, notes);
        }
        Some(then)
    }

    /// Put the project back as it was. Snapshots, checkpoints and the writing log stay as
    /// they are now.
    pub fn restore_checkpoint(&mut self, checkpoint_id: &str) -> bool {
        let Some(mut restored) = self.at_checkpoint(checkpoint_id) else { return false };
        self.freeze_versions();
        // What is being left is kept, so restoring can itself be undone.
        self.checkpoint("Before restore", "restore");
        for doc in &mut restored.documents {
            if let Some(now) = self.document_mut(&doc.id) {
                doc.snapshots = std::mem::take(&mut now.snapshots);
                doc.counter = std::mem::take(&mut now.counter);
            }
        }
        restored.checkpoints = std::mem::take(&mut self.checkpoints);
        restored.history = std::mem::take(&mut self.history);
        restored.writing_days = std::mem::take(&mut self.writing_days);
        restored.counter = std::mem::take(&mut self.counter);
        restored.asset_root = self.asset_root.take();
        restored.activity = std::mem::take(&mut self.activity);
        restored.reviews = std::mem::take(&mut self.reviews);
        *self = restored;
        self.touch();
        true
    }

    /// Stop today's edits going into today's automatic versions: called before anything
    /// that removes or rewrites text wholesale, so they keep what was there.
    pub fn freeze_versions(&mut self) {
        self.counter.following = None;
        for doc in &mut self.documents {
            doc.counter.following = None;
        }
    }

    /// The text of a document was just edited: count it, and take or bring up to date the
    /// automatic versions.
    pub fn note_edit(&mut self, doc_id: &str, rules: &VersionRules) {
        self.note_edit_on(doc_id, rules, &today());
    }

    fn note_edit_on(&mut self, doc_id: &str, rules: &VersionRules, day: &str) {
        if let Err(at) = self.writing_days.binary_search_by(|d| d.as_str().cmp(day)) {
            self.writing_days.insert(at, day.to_string());
        }
        let stamp = format!("{day} {}", &now_stamp()[11..]);
        self.counter.edited_on(day);
        let mut added = false;

        if let Some(doc) = self.document_mut(doc_id) {
            doc.counter.edited_on(day);
            let words = doc.words();
            let following = doc.counter.following.clone();
            if let Some(snap) = doc.snapshots.iter_mut().find(|s| Some(&s.id) == following.as_ref() && s.created.starts_with(day)) {
                (snap.content, snap.words, snap.created) = (doc.content.clone(), words, stamp.clone());
            }
            if rules.snapshots.due(&doc.counter) {
                let snap = Snapshot {
                    id: new_id("snap"),
                    name: String::new(),
                    created: stamp.clone(),
                    note: String::new(),
                    content: doc.content.clone(),
                    words,
                    auto: true,
                };
                if doc.counter.taken(rules.snapshots) {
                    doc.counter.following = Some(snap.id.clone());
                }
                doc.snapshots.insert(0, snap);
                added = true;
            }
        }

        let following = self
            .counter
            .following
            .clone()
            .filter(|id| self.checkpoints.iter().any(|c| &c.id == id && c.created.starts_with(day)));
        let due = rules.checkpoints.due(&self.counter);
        if due {
            let mut cp = self.capture(String::new(), "auto".into());
            cp.created = stamp.clone();
            if self.counter.taken(rules.checkpoints) {
                self.counter.following = Some(cp.id.clone());
            }
            self.checkpoints.insert(0, cp);
            added = true;
        } else if let Some(id) = following {
            let mut cp = self.capture(String::new(), "auto".into());
            (cp.id, cp.created) = (id.clone(), stamp);
            if let Some(old) = self.checkpoints.iter_mut().find(|c| c.id == id) {
                *old = cp;
            }
            self.forget_unused_history();
        }
        if added {
            self.thin_history(false);
        }
    }

    /// Remove automatic versions that have aged out. Returns how many went. The writer's own
    /// are never touched.
    pub fn thin_history(&mut self, hard: bool) -> usize {
        let day = today();
        let days = &self.writing_days;
        let mut removed = 0;
        for doc in &mut self.documents {
            let auto: Vec<&str> = doc.snapshots.iter().filter(|s| s.auto).map(|s| s.created.as_str()).collect();
            let mut keep = thinned(&auto, days, &day, hard).into_iter();
            let before = doc.snapshots.len();
            doc.snapshots.retain(|s| !s.auto || keep.next().unwrap_or(true));
            removed += before - doc.snapshots.len();
        }
        let auto: Vec<&str> = self.checkpoints.iter().filter(|c| !c.is_yours()).map(|c| c.created.as_str()).collect();
        let mut keep = thinned(&auto, days, &day, hard).into_iter();
        let before = self.checkpoints.len();
        self.checkpoints.retain(|c| c.is_yours() || keep.next().unwrap_or(true));
        removed += before - self.checkpoints.len();
        self.forget_unused_history();
        removed
    }

    /// Drop stored texts that no checkpoint refers to any more.
    pub fn forget_unused_history(&mut self) {
        let used: HashSet<&String> = self.checkpoints.iter().flat_map(|c| c.contents.values()).collect();
        self.history.retain(|name, _| used.contains(name));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{DocKind, Medium, ProjectKind};

    fn two_chapters() -> (Project, String, String) {
        let mut p = Project::new("T", ProjectKind::Novel);
        let one = p.add_document(None, "One", DocKind::Chapter, Medium::Prose);
        let two = p.add_document(None, "Two", DocKind::Chapter, Medium::Prose);
        (p, one, two)
    }

    fn write(p: &mut Project, id: &str, day: &str, text: &str) {
        p.document_mut(id).unwrap().content = RichDocument::from_plain_text(text, "body");
        p.note_edit_on(id, &VersionRules::default(), day);
    }

    fn texts(p: &Project, id: &str) -> Vec<String> {
        p.document(id).unwrap().snapshots.iter().map(|s| s.content.editor_text()).collect()
    }

    #[test]
    fn each_chapter_gets_one_snapshot_per_day_it_is_worked_on() {
        let (mut p, one, two) = two_chapters();
        write(&mut p, &one, "2026-03-01", "a");
        write(&mut p, &one, "2026-03-01", "a, later that day");
        write(&mut p, &one, "2026-03-02", "b");
        write(&mut p, &one, "2026-03-03", "c");
        write(&mut p, &two, "2026-03-04", "d");
        assert_eq!(texts(&p, &one), ["c", "b", "a, later that day"]);
        assert_eq!(texts(&p, &two), ["d"]);
        assert!(p.checkpoints.is_empty(), "checkpoints wait for the seventh writing day");
        for day in 5..=7 {
            write(&mut p, &two, &format!("2026-03-0{day}"), "e");
        }
        write(&mut p, &two, "2026-03-07", "as left that evening");
        assert_eq!(p.checkpoints.len(), 1);
        let then = p.at_checkpoint(&p.checkpoints[0].id).unwrap();
        assert_eq!(then.document(&two).unwrap().content.editor_text(), "as left that evening");
    }

    #[test]
    fn a_frozen_snapshot_keeps_what_was_there() {
        let (mut p, one, _) = two_chapters();
        write(&mut p, &one, "2026-03-01", "the good text");
        p.freeze_versions();
        write(&mut p, &one, "2026-03-01", "");
        assert_eq!(texts(&p, &one), ["the good text"]);
    }

    #[test]
    fn words_changed_can_bring_a_snapshot_sooner() {
        let (mut p, one, _) = two_chapters();
        let rules = VersionRules { snapshots: Trigger { words: 100, ..Trigger::default() }, ..VersionRules::default() };
        p.note_edit_on(&one, &rules, "2026-03-01");
        assert!(texts(&p, &one).is_empty());
        p.record_activity("2026-03-01T10", &one, crate::ActivityTotals { added: 60, deleted: 50, ..Default::default() });
        p.note_edit_on(&one, &rules, "2026-03-01");
        assert_eq!(texts(&p, &one).len(), 1);
    }

    #[test]
    fn old_automatic_versions_thin_to_one_a_day_then_one_a_week() {
        let writing: Vec<String> = (1..=8).map(|d| format!("2026-06-{d:02}")).collect();
        let made = ["2026-06-08 10:00", "2026-05-01 18:00", "2026-05-01 09:00", "2026-01-07 09:00", "2026-01-05 09:00"];
        assert_eq!(thinned(&made, &writing, "2026-06-08", false), [true, true, false, true, false]);
        // With fewer than seven writing days, everything is recent.
        assert_eq!(thinned(&made, &writing[..3], "2026-06-08", false), [true; 5]);
    }

    #[test]
    fn an_unchanged_chapter_is_stored_once_and_versions_of_yours_are_never_thinned() {
        let (mut p, one, _) = two_chapters();
        write(&mut p, &one, "2026-03-01", "a");
        p.checkpoint("first", "manual");
        let stored = p.history.len();
        write(&mut p, &one, "2026-03-02", "b");
        p.checkpoint("second", "manual");
        assert_eq!(p.history.len(), stored + 1);
        p.document_mut(&one).unwrap().snapshot("Mine", "");
        for n in 0..40 {
            p.checkpoint(format!("c{n}"), "manual");
        }
        assert_eq!(p.thin_history(true), 0, "nothing is old enough, and these are yours");
        assert_eq!(p.checkpoints.len(), 42);
        assert!(p.restore_checkpoint(&p.checkpoints.last().unwrap().id.clone()));
        assert_eq!(p.document(&one).unwrap().content.editor_text(), "a");
        assert_eq!(p.document(&one).unwrap().snapshots.len(), 3, "snapshots are kept");
        let left = p.at_checkpoint(&p.checkpoints[0].id).unwrap();
        assert_eq!(left.document(&one).unwrap().content.editor_text(), "b", "what was left is kept too");
    }
}
