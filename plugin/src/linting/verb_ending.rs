//! `DutchVerbEnding`: verbs with the wrong ending for the pronoun next to them, the most
//! common grammar mistake in Dutch because most of these forms sound the same.
//!
//! - `ik wordt` → `ik word`, `ik loopt` → `ik loop`;
//! - `hij word` → `hij wordt`, `u vind` → `u vindt`;
//! - `wordt jij` → `word jij`: before *jij* the *-t* drops. Not before *je*, which may also mean
//!   *jouw* (*wordt je broer ook uitgenodigd?*);
//! - `is verhuist` → `is verhuisd`: a participle, not a present tense.

use harper_core::linting::{Lint, LintKind, Linter};
use harper_core::spell::Dictionary;
use harper_core::{Document, Span, Token, TokenStringExt};

use super::common::{like, lint, lower, next_word, previous_word, replace};
use crate::messages::MessageLanguage;

/// Frequent forms in *-t* that are nothing but a verb in the second or third person, so that
/// *ik* before them is wrong. Verb forms in *-dt* need no list.
const T_FORMS: &[(&str, &str)] = &[
    ("begrijpt", "begrijp"),
    ("belt", "bel"),
    ("blijft", "blijf"),
    ("brengt", "breng"),
    ("denkt", "denk"),
    ("doet", "doe"),
    ("draagt", "draag"),
    ("drinkt", "drink"),
    ("gaat", "ga"),
    ("geeft", "geef"),
    ("gelooft", "geloof"),
    ("heeft", "heb"),
    ("helpt", "help"),
    ("hoopt", "hoop"),
    ("hoort", "hoor"),
    ("kijkt", "kijk"),
    ("komt", "kom"),
    ("koopt", "koop"),
    ("krijgt", "krijg"),
    ("leest", "lees"),
    ("loopt", "loop"),
    ("maakt", "maak"),
    ("neemt", "neem"),
    ("probeert", "probeer"),
    ("roept", "roep"),
    ("schrijft", "schrijf"),
    ("slaapt", "slaap"),
    ("speelt", "speel"),
    ("spreekt", "spreek"),
    ("staat", "sta"),
    ("stuurt", "stuur"),
    ("voelt", "voel"),
    ("vraagt", "vraag"),
    ("werkt", "werk"),
    ("woont", "woon"),
    ("zegt", "zeg"),
    ("ziet", "zie"),
    ("zoekt", "zoek"),
];

/// Forms that lose their *-t* before *jij* only.
const BEFORE_JIJ: &[(&str, &str)] = &[
    ("bent", "ben"),
    ("hebt", "heb"),
    ("kunt", "kun"),
    ("zult", "zul"),
    ("wilt", "wil"),
];

/// Stems in *-d*, which sound the same with and without *-t*. Left out are stems that are also
/// other words (*antwoord*, *brand*, *bereid*, *raad*, *strijd*).
const D_STEMS: &[&str] = &[
    "bevind",
    "bied",
    "bind",
    "aanbied",
    "besteed",
    "bestrijd",
    "betreed",
    "glijd",
    "houd",
    "leid",
    "lijd",
    "meld",
    "ondervind",
    "onthoud",
    "rijd",
    "schud",
    "snijd",
    "verbied",
    "verbind",
    "vermijd",
    "vermoed",
    "verspreid",
    "vind",
    "word",
    "zend",
];

/// Subjects that take the *-t* when they come before the verb.
const SUBJECTS: &[&str] = &["hij", "zij", "ze", "u", "jij", "je", "men"];

const AUXILIARIES: &[&str] = &[
    "is", "ben", "bent", "zijn", "was", "waren", "heb", "hebt", "heeft", "hebben", "had", "hadden",
    "wordt", "word", "worden", "werd", "werden",
];

pub struct DutchVerbEnding<T: Dictionary> {
    dictionary: T,
    language: MessageLanguage,
}

impl<T: Dictionary> DutchVerbEnding<T> {
    pub fn new(dictionary: T, language: MessageLanguage) -> Self {
        Self {
            dictionary,
            language,
        }
    }

    fn knows(&self, word: &str) -> bool {
        self.dictionary.contains_exact_word_str(word)
    }

    /// The first person singular of `form`, if `form` is only a verb with the ending *-t*.
    fn without_t(&self, form: &str) -> Option<String> {
        if let Some((_, stem)) = T_FORMS.iter().find(|(f, _)| *f == form) {
            return Some((*stem).to_owned());
        }
        let stem = form.strip_suffix('t').filter(|s| s.ends_with('d'))?;
        self.dictionary
            .get_word_metadata_str(form)
            .is_some_and(|m| m.is_verb_third_person_singular_present_form())
            .then(|| stem.to_owned())
    }

    /// The participle that `form` was meant to be: *gebeurt* → *gebeurd*. Only when the verb
    /// takes *-de* in the past, so *verwacht* and *gebruikt* are left alone.
    fn participle(&self, form: &str) -> Option<String> {
        let stem = form.strip_suffix('t')?;
        let participle = format!("{stem}d");
        let is_third_person = self
            .dictionary
            .get_word_metadata_str(form)
            .is_some_and(|m| m.is_verb_third_person_singular_present_form());
        (is_third_person
            && ["be", "ge", "her", "ont", "ver"]
                .iter()
                .any(|prefix| stem.starts_with(prefix))
            && self.knows(&format!("{stem}de"))
            && !self.knows(&format!("{stem}te"))
            && self.knows(&participle))
        .then_some(participle)
    }

    /// The right spelling of the verb and why, if the word at `at` has the wrong ending.
    fn check(&self, document: &Document, tokens: &[Token], at: usize) -> Option<(String, String)> {
        let verb = lower(document, &tokens[at]);
        let word_at = |i: Option<usize>| i.map(|i| lower(document, &tokens[i]));
        let before_index = previous_word(tokens, at);
        let before = word_at(before_index);
        let before = before.as_deref();
        let after = word_at(next_word(tokens, at));
        let after = after.as_deref();
        let l = self.language;

        if before == Some("ik") {
            // `sneller dan ik wordt`, `jij en ik gaat`: the verb belongs to another subject.
            let other_subject = word_at(before_index.and_then(|i| previous_word(tokens, i)))
                .is_some_and(|w| ["dan", "en", "of", "noch"].contains(&w.as_str()));
            if !other_subject && let Some(stem) = self.without_t(&verb) {
                let why = l.pick("Na ‘ik’ krijgt het werkwoord geen -t", "No -t after “ik”");
                return Some((stem, why.to_owned()));
            }
        }
        if after == Some("jij") && !before.is_some_and(|w| ["hij", "zij", "ze", "u"].contains(&w)) {
            let stem = BEFORE_JIJ
                .iter()
                .find(|(form, _)| *form == verb)
                .map(|(_, stem)| (*stem).to_owned())
                .or_else(|| self.without_t(&verb));
            if let Some(stem) = stem {
                let why = l.pick(
                    "Voor ‘jij’ krijgt het werkwoord geen -t",
                    "No -t when “jij” follows",
                );
                return Some((stem, why.to_owned()));
            }
        }
        if D_STEMS.contains(&verb.as_str())
            && let Some(subject) = before
            // `net als hij vind ik`: the subject comes after the verb.
            && !after.is_some_and(|w| ["ik", "je", "jij"].contains(&w))
            && (SUBJECTS.contains(&subject)
                || (verb == "word" && ["het", "er", "dat", "dit"].contains(&subject)))
        {
            // `ik en hij`, `vind je`: only a subject that does not follow its own verb.
            let governed = word_at(before_index.and_then(|i| previous_word(tokens, i)))
                .is_some_and(|w| D_STEMS.contains(&w.as_str()));
            if !governed {
                let why = match l {
                    MessageLanguage::Dutch => format!("Na ‘{subject}’ krijgt het werkwoord een -t"),
                    MessageLanguage::English => format!("The verb takes -t after “{subject}”"),
                };
                return Some((format!("{verb}t"), why));
            }
        }
        if before.is_some_and(|w| AUXILIARIES.contains(&w))
            // `Wie schulden heeft betaalt rente`: two verbs that each have their own clause.
            && !tokens[..at].iter().any(|t| t.kind.is_word() && lower(document, t) == "wie")
            && let Some(participle) = self.participle(&verb)
        {
            let why = l.pick(
                "Dit is een voltooid deelwoord en eindigt op -d",
                "This is a past participle and ends in -d",
            );
            return Some((participle, why.to_owned()));
        }
        None
    }
}

impl<T: Dictionary> Linter for DutchVerbEnding<T> {
    fn lint(&mut self, document: &Document) -> Vec<Lint> {
        let mut lints = Vec::new();
        for sentence in document.iter_sentences() {
            for at in (0..sentence.len()).filter(|&i| sentence[i].kind.is_word()) {
                let Some((fixed, why)) = self.check(document, sentence, at) else {
                    continue;
                };
                let span: Span<char> = sentence[at].span;
                let fixed = like(document.get_span_content(&span), &fixed);
                let message = match self.language {
                    MessageLanguage::Dutch => format!("{why}: ‘{fixed}’."),
                    MessageLanguage::English => format!("{why}: “{fixed}”."),
                };
                lints.push(lint(
                    span,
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
            "Zoekt werkwoorden met de verkeerde uitgang, zoals ‘ik wordt’, ‘hij vind’ en ‘is gebeurt’.",
            "Finds verbs with the wrong ending, such as “ik wordt”, “hij vind” and “is gebeurt”.",
        )
    }
}

#[cfg(test)]
mod tests {
    use super::DutchVerbEnding;
    use crate::linting::testing::{assert_clean, assert_fix};
    use crate::messages::MessageLanguage;
    use crate::spell::dutch_dictionary;

    fn rule() -> DutchVerbEnding<std::sync::Arc<crate::spell::compact_dict::CompactDictionary>> {
        DutchVerbEnding::new(dutch_dictionary(), MessageLanguage::Dutch)
    }

    #[test]
    fn first_person() {
        assert_fix(rule(), "Ik wordt morgen dertig.", "Ik word morgen dertig.");
        assert_fix(
            rule(),
            "Morgen ga ik, want ik vindt het leuk.",
            "Morgen ga ik, want ik vind het leuk.",
        );
        assert_fix(rule(), "Als ik loopt, praat ik.", "Als ik loop, praat ik.");
        assert_clean(rule(), "Ik word morgen dertig en ik vind het best.");
        assert_clean(rule(), "Iemand die sneller is dan ik wordt kampioen.");
        assert_clean(rule(), "Omdat ik dienst heb en last van mijn rug.");
        assert_clean(rule(), "Ik verwacht dat ik vergeet te komen.");
    }

    #[test]
    fn third_person() {
        assert_fix(
            rule(),
            "Hij word morgen dertig.",
            "Hij wordt morgen dertig.",
        );
        assert_fix(
            rule(),
            "Ik denk dat u vind dat het kan.",
            "Ik denk dat u vindt dat het kan.",
        );
        assert_fix(rule(), "Het word tijd.", "Het wordt tijd.");
        assert_clean(rule(), "Net als hij vind ik dat raar.");
        assert_clean(rule(), "Dat word ik niet.");
        assert_clean(rule(), "Wat vind je ervan?");
        assert_clean(rule(), "Hij wordt boos en zij vindt dat raar.");
    }

    #[test]
    fn before_jij() {
        assert_fix(rule(), "Wordt jij ook moe?", "Word jij ook moe?");
        assert_fix(rule(), "Hoe vindt jij dat?", "Hoe vind jij dat?");
        assert_fix(rule(), "Wanneer gaat jij weg?", "Wanneer ga jij weg?");
        assert_fix(rule(), "Bent jij er al?", "Ben jij er al?");
        assert_clean(rule(), "Wordt je broer ook uitgenodigd?");
        assert_clean(rule(), "Jij wordt moe en jij bent er al.");
    }

    #[test]
    fn participles() {
        assert_fix(
            rule(),
            "Wat er is gebeurt weet ik niet.",
            "Wat er is gebeurd weet ik niet.",
        );
        assert_fix(rule(), "Zij zijn verhuist.", "Zij zijn verhuisd.");
        assert_fix(rule(), "Hij heeft betaalt.", "Hij heeft betaald.");
        assert_clean(rule(), "Zij heeft verwacht dat het is gebruikt.");
        assert_clean(rule(), "Wie schulden heeft betaalt rente.");
        assert_clean(rule(), "Dat gebeurt vaak en hij betaalt altijd.");
    }
}
