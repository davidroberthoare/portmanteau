//! A grammar and style checker for English, backed by Harper.
//!
//! [`harper_core`] is an offline, rule-based checker written in Rust; we only
//! wrap it so the rest of the program sees plain data: byte ranges into the
//! text checked, a message and ready-to-apply replacements. Spelling is left to
//! [`crate::spell`] (Hunspell, every language), so Harper's own spelling rule is
//! switched off and the two never flag the same word.
//!
//! Harper knows English only. [`GrammarChecker::supports`] says whether a
//! spelling-language code (`en_CA`, `fr_FR` …) has grammar rules; the callers
//! show nothing for the others.

use std::collections::HashSet;
use std::sync::Arc;

use harper_core::linting::{Lint, LintGroup, LintKind, Linter, Suggestion};
use harper_core::parsers::PlainEnglish;
use harper_core::spell::FstDictionary;
use harper_core::{Dialect, Document};
use serde::{Deserialize, Serialize};

/// One replacement for a flagged stretch of text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GrammarFix {
    /// The text that goes where the flagged stretch is; empty removes it.
    pub replacement: String,
}

/// A grammar or style problem found in a piece of text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GrammarIssue {
    /// Byte range of the flagged text.
    pub start: usize,
    pub end: usize,
    /// The flagged text itself.
    pub text: String,
    /// A short category name (`Agreement`, `Repetition`, `Style`…).
    pub kind: String,
    /// What is wrong, in a sentence.
    pub message: String,
    pub fixes: Vec<GrammarFix>,
    /// 0 is the most important.
    pub priority: u8,
}

impl GrammarIssue {
    /// A stable key for "ignore this one": the kind and the flagged words.
    pub fn key(&self) -> String {
        format!("{}:{}", self.kind, self.text.to_lowercase())
    }
}

/// Kinds that are about taste rather than mistakes; hidden unless the writer
/// asks for style suggestions.
fn is_style(kind: LintKind) -> bool {
    matches!(
        kind,
        LintKind::Style | LintKind::Enhancement | LintKind::Readability | LintKind::Redundancy
    )
}

pub struct GrammarChecker {
    linter: LintGroup,
    language: String,
    dialect: Dialect,
    ignored: HashSet<String>,
    /// Include style and readability suggestions as well as mistakes.
    style: bool,
    generation: u64,
}

impl GrammarChecker {
    /// A checker for a Hunspell language code such as `en_CA`; `None` when
    /// there are no grammar rules for it.
    pub fn for_language(code: &str) -> Option<Self> {
        Self::supports(code).then(|| {
            let mut checker = Self::new(dialect_of(code));
            checker.language = code.to_owned();
            checker
        })
    }

    /// The spelling-language code this checker was made for.
    pub fn language(&self) -> &str {
        &self.language
    }

    /// Does this spelling-language code have grammar rules?
    pub fn supports(code: &str) -> bool {
        code.split(['-', '_']).next() == Some("en")
    }

    pub fn new(dialect: Dialect) -> Self {
        let mut checker = Self {
            linter: Self::build(dialect),
            language: "en_US".to_owned(),
            dialect,
            ignored: HashSet::new(),
            style: false,
            generation: 0,
        };
        checker.configure();
        checker
    }

    fn build(dialect: Dialect) -> LintGroup {
        LintGroup::new_curated(FstDictionary::curated() as Arc<FstDictionary>, dialect)
    }

    /// Spelling is not ours to check here.
    fn configure(&mut self) {
        self.linter.config.set_rule_enabled("SpellCheck", false);
    }

    pub fn dialect(&self) -> Dialect {
        self.dialect
    }

    /// Changes whenever answers can change (an issue ignored, style switched).
    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn set_style(&mut self, style: bool) {
        if self.style != style {
            self.style = style;
            self.generation += 1;
        }
    }

    pub fn ignore(&mut self, issue: &GrammarIssue) {
        self.ignored.insert(issue.key());
        self.generation += 1;
    }

    pub fn forget_ignored(&mut self) {
        if !self.ignored.is_empty() {
            self.ignored.clear();
            self.generation += 1;
        }
    }

    /// Check `text` (plain text, one paragraph or more) and return what to fix,
    /// in reading order.
    pub fn check(&mut self, text: &str) -> Vec<GrammarIssue> {
        if text.trim().is_empty() {
            return Vec::new();
        }
        let document = Document::new_curated(text, &PlainEnglish);
        let source: Vec<char> = text.chars().collect();
        // Byte offset of every char index (and one past the end).
        let mut offsets = Vec::with_capacity(source.len() + 1);
        let mut at = 0;
        for c in &source {
            offsets.push(at);
            at += c.len_utf8();
        }
        offsets.push(at);

        let mut issues: Vec<GrammarIssue> = self
            .linter
            .lint(&document)
            .into_iter()
            .filter(|lint| lint.lint_kind != LintKind::Spelling)
            .filter(|lint| self.style || !is_style(lint.lint_kind))
            .filter_map(|lint| to_issue(&lint, &source, &offsets))
            .filter(|issue| !self.ignored.contains(&issue.key()))
            .collect();
        issues.sort_by_key(|issue| (issue.start, issue.end));
        issues
    }
}

fn to_issue(lint: &Lint, source: &[char], offsets: &[usize]) -> Option<GrammarIssue> {
    let (from, to) = (lint.span.start, lint.span.end);
    if from > to || to > source.len() {
        return None;
    }
    let flagged: String = source[from..to].iter().collect();
    let fixes = lint
        .suggestions
        .iter()
        .map(|suggestion| GrammarFix {
            replacement: match suggestion {
                Suggestion::ReplaceWith(chars) => chars.iter().collect(),
                Suggestion::InsertAfter(chars) => {
                    let mut text = flagged.clone();
                    text.extend(chars.iter());
                    text
                }
                Suggestion::Remove => String::new(),
            },
        })
        .collect();
    Some(GrammarIssue {
        start: offsets[from],
        end: offsets[to],
        text: flagged,
        kind: lint.lint_kind.to_string(),
        message: lint.message.clone(),
        fixes,
        priority: lint.priority,
    })
}

fn dialect_of(code: &str) -> Dialect {
    match code {
        "en_GB" => Dialect::British,
        "en_CA" => Dialect::Canadian,
        "en_AU" => Dialect::Australian,
        "en_IN" => Dialect::Indian,
        _ => Dialect::American,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn checker() -> GrammarChecker {
        GrammarChecker::new(Dialect::American)
    }

    #[test]
    fn finds_a_wrong_article_and_offers_the_fix() {
        let text = "This is an test of the checker.";
        let issues = checker().check(text);
        let issue = issues.iter().find(|i| i.text.contains("an")).expect("an test is flagged");
        assert_eq!(&text[issue.start..issue.end], issue.text);
        assert!(issue.fixes.iter().any(|f| f.replacement == "a"), "{issue:?}");
    }

    #[test]
    fn ranges_are_bytes_even_after_accents() {
        let text = "Café owners say it was an test.";
        let issues = checker().check(text);
        let issue = issues.first().expect("flagged");
        assert_eq!(&text[issue.start..issue.end], issue.text);
    }

    #[test]
    fn clean_text_and_empty_text_have_no_issues() {
        let mut checker = checker();
        assert!(checker.check("").is_empty());
        assert!(checker.check("The tide had gone out.").is_empty());
    }

    #[test]
    fn spelling_is_left_to_the_spell_checker() {
        assert!(checker().check("She wlked to the harbour.").is_empty());
    }

    #[test]
    fn an_ignored_issue_stays_quiet_and_bumps_the_generation() {
        let mut checker = checker();
        let issue = checker.check("This is an test.").remove(0);
        let before = checker.generation();
        checker.ignore(&issue);
        assert!(checker.generation() > before);
        assert!(checker.check("This is an test.").is_empty());
    }

    #[test]
    fn only_english_codes_have_rules() {
        assert!(GrammarChecker::supports("en_CA"));
        assert!(!GrammarChecker::supports("fr_FR"));
        assert!(GrammarChecker::for_language("es_ES").is_none());
    }
}
