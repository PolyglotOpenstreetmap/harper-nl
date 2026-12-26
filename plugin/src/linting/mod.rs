//! Dutch linters.

mod common;
pub mod comparison;
pub mod diminutive_article;
pub mod repeated_word;
pub mod sentence_start;
pub mod spacing;
pub mod spell_check;
pub mod verb_ending;
pub mod weir_rules;

use std::sync::Arc;

use harper_core::linting::LintGroup;
use harper_core::spell::Dictionary;

use crate::messages::MessageLanguage;

/// Every Dutch linter, all enabled, checking words against `dictionary` and writing its
/// messages in `language`.
pub fn new_curated_dutch(
    dictionary: Arc<impl Dictionary + 'static>,
    language: MessageLanguage,
) -> LintGroup {
    let mut group = LintGroup::empty();
    group.merge_from(weir_rules::lint_group(language));
    group.add(
        "DutchSpellCheck",
        spell_check::DutchSpellCheck::new(dictionary.clone(), language),
    );
    group.add(
        "DutchVerbEnding",
        verb_ending::DutchVerbEnding::new(dictionary.clone(), language),
    );
    group.add(
        "DutchDiminutiveArticle",
        diminutive_article::DutchDiminutiveArticle::new(dictionary.clone(), language),
    );
    group.add(
        "DutchComparison",
        comparison::DutchComparison::new(dictionary.clone(), language),
    );
    group.add(
        "DutchRepeatedWord",
        repeated_word::DutchRepeatedWord::new(language),
    );
    group.add("DutchSpacing", spacing::DutchSpacing::new(language));
    group.add("DutchNumberUnit", spacing::DutchNumberUnit::new(language));
    group.add(
        "DutchSentenceStart",
        sentence_start::DutchSentenceStart::new(dictionary, language),
    );
    group.set_all_rules_to(Some(true));
    group
}

/// The themes the rules are listed under in a host's settings: `(label, description, rules)`.
/// Dutch, because the host asks for them before it says which language its interface uses.
pub const RULE_GROUPS: &[(&str, &str, &[&str])] = &[
    (
        "Spelling",
        "Woorden die niet in het woordenboek staan.",
        &["DutchSpellCheck"],
    ),
    (
        "Grammatica",
        "Werkwoordsvormen, lidwoorden en vergelijkingen.",
        &[
            "DutchVerbEnding",
            "DutchDiminutiveArticle",
            "DutchComparison",
            "HunHebben",
        ],
    ),
    (
        "Vaste uitdrukkingen",
        "Uitdrukkingen en woorden die vaak worden verward.",
        &[
            "TeAllenTijde",
            "TenAanzienVan",
            "IrriterenAan",
            "MetBetrekkingTot",
            "VanTevoren",
            "TerPlaatse",
            "OpZijnMinst",
            "DureKosten",
            "Enigste",
        ],
    ),
    (
        "Spaties en hoofdletters",
        "Spaties, herhaalde woorden, eenheden en het begin van de zin.",
        &[
            "DutchSpacing",
            "DutchNumberUnit",
            "DutchRepeatedWord",
            "DutchSentenceStart",
        ],
    ),
];

/// The names the rules are listed under in a host's settings, `(rule, label)`.
pub const RULE_LABELS: &[(&str, &str)] = &[
    ("DutchSpellCheck", "Spelfouten"),
    ("DutchVerbEnding", "Werkwoorden met d, t of dt"),
    ("DutchDiminutiveArticle", "Het bij verkleinwoorden"),
    ("DutchComparison", "Groter dan, hetzelfde als"),
    ("DutchRepeatedWord", "Herhaalde woorden"),
    ("DutchSpacing", "Spaties tussen woorden en bij leestekens"),
    ("DutchNumberUnit", "Spatie tussen getal en eenheid"),
    ("DutchSentenceStart", "Hoofdletter aan het begin van de zin"),
    ("HunHebben", "‘hun hebben’ in plaats van ‘zij hebben’"),
    ("TeAllenTijde", "Te allen tijde"),
    ("TenAanzienVan", "Ten aanzien van"),
    ("IrriterenAan", "Zich ergeren aan"),
    ("MetBetrekkingTot", "Met betrekking tot"),
    ("VanTevoren", "Van tevoren"),
    ("TerPlaatse", "Ter plaatse"),
    ("OpZijnMinst", "Op zijn minst"),
    ("DureKosten", "Hoge kosten"),
    ("Enigste", "Enige in plaats van enigste"),
];

#[cfg(test)]
mod testing {
    use harper_core::Document;
    use harper_core::linting::{Lint, Linter};

    use crate::parsers::PlainDutch;
    use crate::spell::dutch_dictionary;

    pub fn lints(mut rule: impl Linter, text: &str) -> (Document, Vec<Lint>) {
        let document = Document::new(text, &PlainDutch, &*dutch_dictionary());
        let lints = rule.lint(&document);
        (document, lints)
    }

    /// Applying the first suggestion of every lint in `text` gives `expected`.
    #[track_caller]
    pub fn assert_fix(rule: impl Linter, text: &str, expected: &str) {
        let (_, mut lints) = lints(rule, text);
        assert!(!lints.is_empty(), "nothing found in: {text}");
        lints.sort_by_key(|l| std::cmp::Reverse(l.span.start));
        let mut fixed: Vec<char> = text.chars().collect();
        for lint in &lints {
            lint.suggestions[0].apply(lint.span, &mut fixed);
        }
        assert_eq!(fixed.iter().collect::<String>(), expected);
    }

    #[track_caller]
    pub fn assert_clean(rule: impl Linter, text: &str) {
        let messages: Vec<String> = lints(rule, text).1.into_iter().map(|l| l.message).collect();
        assert!(messages.is_empty(), "{text}: {messages:?}");
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::{RULE_GROUPS, RULE_LABELS, new_curated_dutch};
    use crate::messages::MessageLanguage;
    use crate::spell::dutch_dictionary;

    #[test]
    fn every_rule_has_one_group_one_label_and_a_description() {
        for language in [MessageLanguage::Dutch, MessageLanguage::English] {
            let group = new_curated_dutch(dutch_dictionary(), language);
            let rules: BTreeSet<&str> = group.iter_keys().collect();
            let grouped: Vec<&str> = RULE_GROUPS.iter().flat_map(|g| g.2).copied().collect();
            assert_eq!(grouped.len(), rules.len());
            assert_eq!(grouped.into_iter().collect::<BTreeSet<_>>(), rules);
            assert_eq!(RULE_LABELS.len(), rules.len());
            assert_eq!(
                RULE_LABELS.iter().map(|l| l.0).collect::<BTreeSet<_>>(),
                rules
            );
            assert!(group.all_descriptions().values().all(|d| !d.is_empty()));
        }
    }
}
