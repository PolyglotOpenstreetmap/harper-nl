//! `DutchRepeatedWord`: a small word typed twice (`de de`). Only words that never follow
//! themselves in a correct sentence; *die die*, *dat dat* and *het het* do.

use harper_core::linting::{Lint, LintKind, Linter, Suggestion};
use harper_core::{Document, Span, TokenStringExt};

use super::common::{lint, lower, next_word};
use crate::messages::MessageLanguage;

const WORDS: &[&str] = &[
    "de", "en", "van", "met", "ik", "hij", "naar", "bij", "niet", "maar", "ook", "of", "om",
];

pub struct DutchRepeatedWord {
    language: MessageLanguage,
}

impl DutchRepeatedWord {
    pub fn new(language: MessageLanguage) -> Self {
        Self { language }
    }
}

impl Linter for DutchRepeatedWord {
    fn lint(&mut self, document: &Document) -> Vec<Lint> {
        let mut lints = Vec::new();
        for sentence in document.iter_sentences() {
            for at in (0..sentence.len()).filter(|&i| sentence[i].kind.is_word()) {
                let word = lower(document, &sentence[at]);
                let Some(next) = next_word(sentence, at) else {
                    continue;
                };
                let second = document.get_span_content(&sentence[next].span);
                // `van Van Dijk`, `de De Ruyterstraat`: the second one starts a name.
                if !WORDS.contains(&word.as_str()) || !second.iter().copied().eq(word.chars()) {
                    continue;
                }
                // `de de facto standaard`, `de de jure eigenaar`: the second one is Latin.
                if word == "de"
                    && next_word(sentence, next).is_some_and(|after| {
                        ["facto", "jure"].contains(&lower(document, &sentence[after]).as_str())
                    })
                {
                    continue;
                }
                lints.push(lint(
                    Span::new(sentence[at].span.end, sentence[next].span.end),
                    LintKind::Repetition,
                    match self.language {
                        MessageLanguage::Dutch => format!("‘{word}’ staat er twee keer."),
                        MessageLanguage::English => format!("“{word}” is written twice."),
                    },
                    vec![Suggestion::Remove],
                ));
            }
        }
        lints
    }

    fn description(&self) -> &str {
        self.language.pick(
            "Zoekt kleine woorden die per ongeluk twee keer zijn getypt, zoals ‘de de’.",
            "Finds small words typed twice by accident, such as “de de”.",
        )
    }
}

#[cfg(test)]
mod tests {
    use super::DutchRepeatedWord;
    use crate::linting::testing::{assert_clean, assert_fix};
    use crate::messages::MessageLanguage;

    #[test]
    fn repeated_words() {
        let rule = || DutchRepeatedWord::new(MessageLanguage::Dutch);
        assert_fix(rule(), "Hij zit in de de tuin.", "Hij zit in de tuin.");
        assert_fix(rule(), "De de tuin is groot.", "De tuin is groot.");
        assert_clean(
            rule(),
            "De man die die auto kocht, zei dat dat het het best was.",
        );
        assert_clean(rule(), "Een boek van Van Dijk.");
        assert_clean(rule(), "Dit is de de facto standaard.");
    }
}
