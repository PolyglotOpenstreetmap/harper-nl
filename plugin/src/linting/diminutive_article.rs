//! `DutchDiminutiveArticle`: every singular diminutive takes *het*, so `de huisje` is
//! `het huisje` and `deze boekje` is `dit boekje`. `die` is left alone, because it is a relative
//! pronoun as well (*de vrouw die brood bakt*).

use harper_core::linting::{Lint, LintKind, Linter};
use harper_core::spell::Dictionary;
use harper_core::{Document, TokenStringExt};

use super::common::{like, lint, lower, next_word, replace};
use crate::messages::MessageLanguage;
use crate::spell::compounds::decompose;

/// Diminutives OpenTaal lists as words of their own, so without their grammar.
const LISTED: &[&str] = &["meisje", "sprookje", "beetje", "toetje", "ijsje", "kaartje"];

pub struct DutchDiminutiveArticle<T: Dictionary> {
    dictionary: T,
    language: MessageLanguage,
}

impl<T: Dictionary> DutchDiminutiveArticle<T> {
    pub fn new(dictionary: T, language: MessageLanguage) -> Self {
        Self {
            dictionary,
            language,
        }
    }

    fn is_singular_diminutive(&self, word: &str) -> bool {
        if !word.ends_with("je") {
            return false;
        }
        LISTED.contains(&word)
            || match self.dictionary.get_word_metadata_str(word) {
                Some(metadata) => metadata.is_singular_noun() && !metadata.is_plural_noun(),
                // A compound has the gender of its last part.
                None => decompose(&word.chars().collect::<Vec<_>>(), false)
                    .and_then(|parts| parts.last().map(|p| p.iter().collect::<String>()))
                    .is_some_and(|last| self.is_singular_diminutive(&last)),
            }
    }
}

impl<T: Dictionary> Linter for DutchDiminutiveArticle<T> {
    fn lint(&mut self, document: &Document) -> Vec<Lint> {
        let mut lints = Vec::new();
        for sentence in document.iter_sentences() {
            for (at, token) in sentence.iter().enumerate() {
                if !token.kind.is_word() {
                    continue;
                }
                let right = match lower(document, token).as_str() {
                    "de" => "het",
                    "deze" => "dit",
                    _ => continue,
                };
                let Some(noun) = next_word(sentence, at).map(|i| &sentence[i]) else {
                    continue;
                };
                let written = document.get_span_content(&noun.span);
                let text: String = written.iter().collect();
                // A name (`de Rietje`) has its own article, and in `de huisje-boompje-idylle` the
                // article belongs to the last word.
                if written.iter().any(|c| c.is_uppercase())
                    || document.get_source().get(noun.span.end) == Some(&'-')
                    || !self.is_singular_diminutive(&text)
                {
                    continue;
                }
                let fixed = like(document.get_span_content(&token.span), right);
                let message = match self.language {
                    MessageLanguage::Dutch => {
                        format!("Een verkleinwoord is onzijdig: ‘{right} {text}’.")
                    }
                    MessageLanguage::English => {
                        format!("Diminutives are neuter: “{right} {text}”.")
                    }
                };
                lints.push(lint(
                    token.span,
                    LintKind::Agreement,
                    message,
                    vec![replace(&fixed)],
                ));
            }
        }
        lints
    }

    fn description(&self) -> &str {
        self.language.pick(
            "Zoekt ‘de’ en ‘deze’ voor een verkleinwoord in het enkelvoud, zoals ‘de huisje’.",
            "Finds “de” and “deze” before a singular diminutive, such as “de huisje”.",
        )
    }
}

#[cfg(test)]
mod tests {
    use super::DutchDiminutiveArticle;
    use crate::linting::testing::{assert_clean, assert_fix};
    use crate::messages::MessageLanguage;
    use crate::spell::dutch_dictionary;

    #[test]
    fn singular_diminutives_take_het() {
        let rule = || DutchDiminutiveArticle::new(dutch_dictionary(), MessageLanguage::Dutch);
        assert_fix(rule(), "De huisje staat daar.", "Het huisje staat daar.");
        assert_fix(rule(), "Ik lees deze boekje.", "Ik lees dit boekje.");
        assert_fix(rule(), "Zie je de meisje?", "Zie je het meisje?");
        assert_fix(
            rule(),
            "Waar is de bakfietssleuteltje?",
            "Waar is het bakfietssleuteltje?",
        );
    }

    #[test]
    fn other_words_keep_their_article() {
        let rule = || DutchDiminutiveArticle::new(dutch_dictionary(), MessageLanguage::Dutch);
        for text in [
            "De huisjes staan daar.",
            "Het huisje staat daar.",
            "De franje en de oranje vlag.",
            "Deze Rietje woont hier.",
            "De vrouw die beetje bij beetje bijkomt.",
        ] {
            assert_clean(rule(), text);
        }
    }
}
