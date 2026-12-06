//! The bundled Hunspell dictionaries (shared by the egui shell and the command API).
//!
//! The Hunspell dictionaries are compiled into the
//! binary so the app stays offline and self-contained.

use crate::spell::SpellChecker;

/// Spelling languages offered in Settings, as `(code, label)`.
pub const LANGUAGES: &[(&str, &str)] = &[
    ("en_CA", "English (Canada)"),
    ("en_US", "English (US)"),
    ("en_GB", "English (UK)"),
    ("fr_FR", "Français"),
    ("es_ES", "Español"),
];

/// The spelling language of a new install, and the one English falls back to.
pub const DEFAULT_LANGUAGE: &str = "en_CA";

/// The dictionary that goes with an interface language, when there is one.
/// English keeps whichever English the writer already uses (`current`).
pub fn for_interface(code: &str, current: &str) -> Option<&'static str> {
    let base = code.split(['-', '_']).next().unwrap_or("");
    match base {
        "fr" => Some("fr_FR"),
        "es" => Some("es_ES"),
        "en" if !current.starts_with("en_") => Some(DEFAULT_LANGUAGE),
        _ => None,
    }
}

/// Build the checker for `language`, falling back to Canadian English for an
/// unknown code.
pub fn load(language: &str) -> SpellChecker {
    let (aff, dic) = match language {
        "en_US" => (
            include_str!("../../../assets/dict/en_US.aff"),
            include_str!("../../../assets/dict/en_US.dic"),
        ),
        "en_GB" => (
            include_str!("../../../assets/dict/en_GB.aff"),
            include_str!("../../../assets/dict/en_GB.dic"),
        ),
        "fr_FR" => (
            include_str!("../../../assets/dict/fr_FR.aff"),
            include_str!("../../../assets/dict/fr_FR.dic"),
        ),
        "es_ES" => (
            include_str!("../../../assets/dict/es_ES.aff"),
            include_str!("../../../assets/dict/es_ES.dic"),
        ),
        _ => (
            include_str!("../../../assets/dict/en_CA.aff"),
            include_str!("../../../assets/dict/en_CA.dic"),
        ),
    };
    SpellChecker::new(aff, dic)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_dictionary_loads_and_checks_its_own_language() {
        for (code, word, wrong) in [("en_CA", "garden", "gardn"), ("en_US", "garden", "gardn"), ("fr_FR", "jardin", "jardn"), ("es_ES", "jardín", "jardn")] {
            let checker = load(code);
            assert!(checker.is_correct(word), "{code} should accept {word}");
            assert!(!checker.is_correct(wrong), "{code} should reject {wrong}");
        }
    }

    #[test]
    fn interface_languages_pick_a_dictionary() {
        assert_eq!(for_interface("fr", "en_US"), Some("fr_FR"));
        assert_eq!(for_interface("es-MX", "en_US"), Some("es_ES"));
        assert_eq!(for_interface("en", "en_GB"), None);
        assert_eq!(for_interface("en", "fr_FR"), Some("en_CA"));
        assert_eq!(for_interface("en", "en_US"), None);
        assert_eq!(for_interface("de", "en_US"), None);
    }

    #[test]
    fn canadian_english_is_the_default_and_spells_the_canadian_way() {
        assert_eq!(DEFAULT_LANGUAGE, "en_CA");
        assert_eq!(LANGUAGES[0], ("en_CA", "English (Canada)"));
        assert_eq!(crate::AppSettings::default().language, "en_CA");
        let ca = load("en_CA");
        // -our, -re, -ize and doubled l in travelling are Canadian...
        for word in ["colour", "favourite", "centre", "theatre", "organize", "analyze", "travelling", "cheque", "licence"] {
            assert!(ca.is_correct(word), "en_CA should accept {word}");
        }
        // ... the American -or, -er and the British -ise are not.
        for word in ["color", "center", "theater", "organise", "analyse"] {
            assert!(!ca.is_correct(word), "en_CA should flag {word}");
        }
        // Unknown codes fall back to Canadian English; US English stays available.
        assert!(!load("xx").is_correct("color"));
        let us = load("en_US");
        assert!(us.is_correct("color") && !us.is_correct("colour"));
    }
}
