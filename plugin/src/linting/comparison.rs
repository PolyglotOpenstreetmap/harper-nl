//! `DutchComparison`: *dan* after a comparative (`groter als hij` → `groter dan hij`) and *als*
//! after equality (`hetzelfde dan de rest` → `hetzelfde als de rest`).
//!
//! *Als* also means *if* (*het is beter als hij komt*), so after a comparative it is only wrong
//! when the clause ends right after the pronoun it compares with.

use harper_core::linting::{Lint, LintKind, Linter};
use harper_core::spell::Dictionary;
use harper_core::{Document, Token, TokenStringExt};

use super::common::{lint, lower, next_word, replace};
use crate::messages::MessageLanguage;

const PRONOUNS: &[&str] = &[
    "ik", "jij", "hij", "zij", "wij", "jullie", "u", "mij", "jou", "hem", "haar", "ons", "hen",
    "hun", "ooit",
];

const COMPARATIVES: &[&str] = &["meer", "minder", "beter", "eerder", "liever", "vaker"];

/// Words after `hetzelfde dan` that show a comparison, not *dan* meaning *then*.
const COMPARED: &[&str] = &[
    "de", "het", "een", "die", "ik", "jij", "hij", "zij", "wij", "mijn", "jouw", "zijn", "haar",
    "onze", "vorig", "vorige", "bij", "in",
];

pub struct DutchComparison<T: Dictionary> {
    dictionary: T,
    language: MessageLanguage,
}

impl<T: Dictionary> DutchComparison<T> {
    pub fn new(dictionary: T, language: MessageLanguage) -> Self {
        Self {
            dictionary,
            language,
        }
    }

    fn is_comparative(&self, word: &str) -> bool {
        COMPARATIVES.contains(&word)
            || (word.ends_with("er")
                && self
                    .dictionary
                    .get_word_metadata_str(word)
                    .is_some_and(|m| m.is_comparative_adjective()))
    }
}

/// Does the clause end after `tokens[at]`?
fn clause_ends(tokens: &[Token], at: usize) -> bool {
    tokens[at + 1..]
        .iter()
        .find(|t| !t.kind.is_space())
        .is_none_or(|t| t.kind.is_punctuation() && !t.kind.is_hyphen())
}

impl<T: Dictionary> Linter for DutchComparison<T> {
    fn lint(&mut self, document: &Document) -> Vec<Lint> {
        let mut lints = Vec::new();
        for sentence in document.iter_sentences() {
            for at in (0..sentence.len()).filter(|&i| sentence[i].kind.is_word()) {
                let Some(link) = next_word(sentence, at) else {
                    continue;
                };
                let Some(other) = next_word(sentence, link) else {
                    continue;
                };
                let [first, joined, compared] =
                    [at, link, other].map(|i| lower(document, &sentence[i]));
                let fixed = match joined.as_str() {
                    "als"
                        if PRONOUNS.contains(&compared.as_str())
                            && clause_ends(sentence, other)
                            && self.is_comparative(&first) =>
                    {
                        "dan"
                    }
                    "dan"
                        if ["dezelfde", "hetzelfde"].contains(&first.as_str())
                            && COMPARED.contains(&compared.as_str()) =>
                    {
                        "als"
                    }
                    _ => continue,
                };
                let message = match self.language {
                    MessageLanguage::Dutch => format!("Na ‘{first}’ volgt ‘{fixed}’."),
                    MessageLanguage::English => format!("Use “{fixed}” after “{first}”."),
                };
                lints.push(lint(
                    sentence[link].span,
                    LintKind::Grammar,
                    message,
                    vec![replace(fixed)],
                ));
            }
        }
        lints
    }

    fn description(&self) -> &str {
        self.language.pick(
            "Zoekt ‘als’ na een vergrotende trap (‘groter als hij’) en ‘dan’ na ‘hetzelfde’.",
            "Finds “als” after a comparative (“groter als hij”) and “dan” after “hetzelfde”.",
        )
    }
}

#[cfg(test)]
mod tests {
    use super::DutchComparison;
    use crate::linting::testing::{assert_clean, assert_fix};
    use crate::messages::MessageLanguage;
    use crate::spell::dutch_dictionary;

    #[test]
    fn comparisons() {
        let rule = || DutchComparison::new(dutch_dictionary(), MessageLanguage::Dutch);
        assert_fix(rule(), "Zij is groter als hij.", "Zij is groter dan hij.");
        assert_fix(
            rule(),
            "Jij kan het beter als mij.",
            "Jij kan het beter dan mij.",
        );
        assert_fix(
            rule(),
            "Dat is hetzelfde dan de vorige keer.",
            "Dat is hetzelfde als de vorige keer.",
        );
        for text in [
            "Zij is groter dan hij.",
            "Het is beter als hij komt.",
            "Zij is even groot als hij.",
            "Hij werkt als kelner als ik.",
            "Als je hetzelfde doet, dan de rest ook.",
        ] {
            assert_clean(rule(), text);
        }
    }
}
