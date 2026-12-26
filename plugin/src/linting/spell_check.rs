//! `DutchSpellCheck`: words that are not in the dictionary and are no compound either.

use std::collections::HashSet;

use harper_core::linting::{Lint, LintKind, Linter, Suggestion};
use harper_core::spell::{Dictionary, SuggestionHints, suggest_correct_spelling_with_hints};
use harper_core::{Document, Span, Token};

use crate::messages::MessageLanguage;
use crate::parsers::is_abbreviation;
use crate::spell::compounds::{is_compound, is_open_part};
use crate::spell::frequency::frequency_class;
use crate::spell::words::{capitalize, is_correct, normalize};
use crate::spell::{is_never_suggested, suggestion_hints};

const MAX_SUGGESTIONS: usize = 5;

/// How many words near the misspelling are ranked. The search cuts its results in alphabetical
/// order, so a small limit would drop good ones.
const CANDIDATE_LIMIT: usize = 200;

/// Nothing longer gets suggestions: looking for them gets expensive with the length.
const MAX_SUGGESTED_LEN: usize = 40;

/// Shorter words are no compounds, and their neighbours are in the dictionary.
const MIN_COMPOUND_LEN: usize = 7;

/// What stands after an apostrophe as a word: *'s avonds*, *'t is*, *'n beetje*.
const CLITICS: &[&str] = &["s", "t", "n", "k", "m", "r", "ie"];

pub struct DutchSpellCheck<T: Dictionary> {
    dictionary: T,
    hints: &'static SuggestionHints,
    language: MessageLanguage,
}

impl<T: Dictionary> DutchSpellCheck<T> {
    pub fn new(dictionary: T, language: MessageLanguage) -> Self {
        Self {
            dictionary,
            hints: suggestion_hints(),
            language,
        }
    }

    fn message(&self, word: &str, suggestions: &[String]) -> String {
        let listed = suggestions.join(", ");
        match (self.language, suggestions.is_empty()) {
            (MessageLanguage::Dutch, true) => format!("‘{word}’ staat niet in het woordenboek."),
            (MessageLanguage::Dutch, false) => {
                format!("‘{word}’ is misschien verkeerd gespeld. Bedoelde u: {listed}?")
            }
            (MessageLanguage::English, true) => {
                format!("“{word}” is not in the Dutch dictionary.")
            }
            (MessageLanguage::English, false) => {
                format!("“{word}” may be misspelled. Did you mean: {listed}?")
            }
        }
    }

    /// Are all words of `text` spelled correctly?
    fn all_correct(&self, text: &[char]) -> bool {
        text.split(|c| *c == ' ')
            .all(|word| !word.is_empty() && is_correct(&self.dictionary, word))
    }

    /// The corrections OpenTaal's replacement table (REP) makes. `^` and `$` stand for the
    /// start and end of the word and `_` for a space. Unlike the ranking in harper-core this
    /// also finds compounds and phrases.
    fn replacements(&self, word: &[char]) -> Vec<Vec<char>> {
        let text: String = word.iter().collect();
        let mut found = Vec::new();
        for (from, to) in crate::spell::replacements() {
            let (pattern, at_start) = from
                .strip_prefix('^')
                .map_or((&**from, false), |p| (p, true));
            let (pattern, at_end) = pattern
                .strip_suffix('$')
                .map_or((pattern, false), |p| (p, true));
            for (at, _) in text.match_indices(pattern) {
                let end = at + pattern.len();
                if (at_start && at != 0) || (at_end && end != text.len()) {
                    continue;
                }
                let fixed: Vec<char> = [&text[..at], &to.replace('_', " "), &text[end..]]
                    .concat()
                    .chars()
                    .collect();
                if !found.contains(&fixed) && fixed != word && self.all_correct(&fixed) {
                    found.push(fixed);
                }
            }
        }
        found
    }

    /// Compounds one letter away from `word`: a letter less, more or different, or two swapped.
    fn compounds_near(&self, word: &[char]) -> Vec<Vec<char>> {
        if word.len() < MIN_COMPOUND_LEN {
            return Vec::new();
        }
        let mut near: Vec<Vec<char>> = Vec::new();
        for i in 0..=word.len() {
            if i + 1 < word.len() {
                let mut swapped = word.to_vec();
                swapped.swap(i, i + 1);
                near.push(swapped);
            }
            if i < word.len() {
                near.push([&word[..i], &word[i + 1..]].concat());
            }
            // The linking letters first; they are what goes wrong most in compounds.
            for c in "sne-tradiolgkupmcbhvjwfzyx".chars() {
                near.push([&word[..i], &[c], &word[i..]].concat());
                if i < word.len() {
                    near.push([&word[..i], &[c], &word[i + 1..]].concat());
                }
            }
        }
        let mut seen = HashSet::new();
        near.retain(|w| w != word && is_compound(w, false) && seen.insert(w.clone()));
        near
    }

    fn suggestions(&self, word: &[char]) -> Vec<String> {
        if word.len() > MAX_SUGGESTED_LEN {
            return Vec::new();
        }
        let written = normalize(word);
        // Compared in lowercase, except where the capitals themselves are wrong.
        let small: Vec<char> = written.iter().flat_map(|c| c.to_lowercase()).collect();

        let mut found: Vec<Vec<char>> = Vec::new();
        // The same letters with other capitals: *amsterdam*, *Ijsland*.
        if is_correct(&self.dictionary, &capitalize(&small)) {
            found.push(capitalize(&small));
        }
        // A replacement that gives a word from the list is surer than one that gives a compound
        // the list does not have (*vreslijke* is *vreselijke*, not *vrees* + *lijke*).
        let (mut listed, built): (Vec<_>, Vec<_>) =
            self.replacements(&small).into_iter().partition(|c| {
                c.split(|c| *c == ' ')
                    .all(|w| self.dictionary.contains_word(w))
            });
        listed.sort_by_cached_key(|c| std::cmp::Reverse(frequency_class(c)));
        // A rare word waits for the common ones that are as near (*vreeslijke*).
        let (listed, rare): (Vec<_>, Vec<_>) =
            listed.into_iter().partition(|c| frequency_class(c) > 0);
        found.extend(listed);
        let mut ranked = suggest_correct_spelling_with_hints(
            &small,
            CANDIDATE_LIMIT,
            2,
            &self.dictionary,
            self.hints,
        );
        // The more common word first within each kind of edit (as harper-sk does), and the words
        // no one uses last: *vreslijke* is *vreselijke* sooner than *vreeslijke*.
        ranked.sort_by_cached_key(|c| {
            (
                frequency_class(c) == 0,
                self.hints.classify(&small, c),
                std::cmp::Reverse(frequency_class(c)),
            )
        });
        let near = self.compounds_near(&small);
        // One letter wrong in a long word is a likelier story than two.
        let (close, far): (Vec<_>, Vec<_>) = ranked
            .into_iter()
            .map(<[char]>::to_vec)
            .partition(|c| edit_distance_is_one(&small, c));
        found.extend(close);
        found.extend(rare);
        found.extend(built);
        found.extend(near);
        found.extend(far);

        let capitalized = written.first().is_some_and(|c| c.is_uppercase());
        let all_caps = written.len() > 1 && written.iter().all(|c| !c.is_lowercase());
        let mut out: Vec<String> = Vec::new();
        for candidate in found {
            let spelled: String = candidate.iter().collect();
            let shown: String = if all_caps {
                spelled.to_uppercase()
            } else if capitalized {
                capitalize(&candidate).iter().collect()
            } else {
                spelled.clone()
            };
            if is_never_suggested(&spelled) || shown.chars().eq(word.iter().copied()) {
                continue;
            }
            // *Riet* and *riet* are one suggestion.
            let same = out
                .iter_mut()
                .find(|s| s.to_lowercase() == shown.to_lowercase());
            match same {
                Some(kept) if shown.chars().next().is_some_and(|c| c.is_lowercase()) => {
                    *kept = shown;
                }
                Some(_) => {}
                None => out.push(shown),
            }
            if out.len() == MAX_SUGGESTIONS {
                break;
            }
        }
        out
    }

    /// May the word at `span` be left alone? `joined_left` and `joined_right` say whether a
    /// hyphen ties it to what stands there.
    fn is_accepted(&self, source: &[char], span: Span<char>, joined: (bool, bool)) -> bool {
        let word = &source[span.start..span.end];
        let normal = normalize(word);
        let small: Vec<char> = normal.iter().flat_map(|c| c.to_lowercase()).collect();
        let hyphen_after = source.get(span.end) == Some(&'-');
        let hyphen_before = span.start > 0 && source[span.start - 1] == '-';
        let apostrophe_before =
            span.start > 0 && matches!(source[span.start - 1], '\'' | '’' | '‘');
        // A name for a thing, not a word: `A4`, `B12`, `3D`, `10e`.
        word.iter().any(|c| c.is_ascii_digit())
            || is_correct(&self.dictionary, word)
            || is_abbreviation(word)
            // The parser gave the full stop back as the end of the sentence.
            || (source.get(span.end) == Some(&'.')
                && is_abbreviation(&source[span.start..=span.end]))
            || (apostrophe_before
                && CLITICS.contains(&small.iter().collect::<String>().as_str()))
            // `in- en uitvoer`, `bedrijfs- en privégebruik`, `ex-minister`.
            || (hyphen_after && (is_open_part(&normal) || is_open_part(&small)))
            // `x-as`, `e-mail`.
            || (word.len() == 1 && (joined.0 || joined.1))
            // `zonnepanelen en -collectoren`, `65-jarige`.
            || (hyphen_before && is_correct(&self.dictionary, &[&['-'], &small[..]].concat()))
    }
}

/// Is `b` one edit (a letter less, more or different, or two neighbours swapped) from `a`?
fn edit_distance_is_one(a: &[char], b: &[char]) -> bool {
    let b: Vec<char> = b.iter().flat_map(|c| c.to_lowercase()).collect();
    let start = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let (a, b) = (&a[start..], &b[start..]);
    match (a, b) {
        ([], [_]) | ([_], []) => true,
        ([], _) | (_, []) => false,
        ([x, a_rest @ ..], [y, b_rest @ ..]) => {
            a_rest == b_rest
                || a_rest == b
                || a == b_rest
                || matches!((a_rest, b_rest), ([x2, ar @ ..], [y2, br @ ..])
                    if x == y2 && y == x2 && ar == br)
        }
    }
}

/// Runs of words and numbers joined by hyphens: *Noord-Holland*, *10-jarige*, or one word.
fn chains(tokens: &[Token]) -> Vec<Vec<&Token>> {
    let mut chains: Vec<Vec<&Token>> = Vec::new();
    let mut tied = false;
    for (i, token) in tokens.iter().enumerate() {
        let is_part = token.kind.is_word() || token.kind.is_number();
        if is_part {
            match chains.last_mut() {
                Some(chain) if tied => chain.push(token),
                _ => chains.push(vec![token]),
            }
        }
        // A hyphen ties two parts only when it touches both.
        tied = token.kind.is_hyphen()
            && i > 0
            && (tokens[i - 1].kind.is_word() || tokens[i - 1].kind.is_number());
    }
    chains
}

impl<T: Dictionary> Linter for DutchSpellCheck<T> {
    fn lint(&mut self, document: &Document) -> Vec<Lint> {
        let source = document.get_source();
        let tokens: Vec<Token> = document.get_tokens().to_vec();
        let mut lints = Vec::new();
        for chain in chains(&tokens) {
            let whole: Span<char> = Span::new(chain[0].span.start, chain[chain.len() - 1].span.end);
            // `'s-Gravenhage`, `'s-Hertogenbosch`.
            let with_apostrophe = whole.start.saturating_sub(1);
            if chain.len() > 1
                && [whole.start, with_apostrophe]
                    .iter()
                    .any(|&start| is_correct(&self.dictionary, &source[start..whole.end]))
            {
                continue;
            }
            for (i, token) in chain.iter().enumerate() {
                let joined = (i > 0, i + 1 < chain.len());
                if !token.kind.is_word() || self.is_accepted(source, token.span, joined) {
                    continue;
                }
                let word = document.get_span_content(&token.span);
                let suggestions = self.suggestions(word);
                lints.push(Lint {
                    span: token.span,
                    lint_kind: LintKind::Spelling,
                    message: self.message(&word.iter().collect::<String>(), &suggestions),
                    suggestions: suggestions
                        .iter()
                        .map(|s| Suggestion::ReplaceWith(s.chars().collect()))
                        .collect(),
                    priority: 20,
                });
            }
        }
        lints
    }

    fn description(&self) -> &str {
        self.language.pick(
            "Zoekt spelfouten. Samenstellingen worden herkend, ook als ze niet in het woordenboek staan.",
            "Finds misspellings. Compounds are recognized even when they are not in the dictionary.",
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{DutchSpellCheck, edit_distance_is_one};
    use crate::linting::testing::{assert_clean, lints};
    use crate::messages::MessageLanguage;
    use crate::spell::dutch_dictionary;

    fn rule() -> DutchSpellCheck<std::sync::Arc<crate::spell::compact_dict::CompactDictionary>> {
        DutchSpellCheck::new(dutch_dictionary(), MessageLanguage::Dutch)
    }

    fn flagged(text: &str) -> Vec<String> {
        let (document, lints) = lints(rule(), text);
        lints
            .iter()
            .map(|l| document.get_span_content_str(&l.span))
            .collect()
    }

    fn suggestions(word: &str) -> Vec<String> {
        rule().suggestions(&word.chars().collect::<Vec<_>>())
    }

    #[test]
    fn correct_text_is_clean() {
        for text in [
            "De kinderopvangtoeslagaffaire kostte het kabinet de kop.",
            "'s Avonds eet ik 'n appel en 't is altijd lekker.",
            "De in- en uitvoer van bedrijfs- en privégebruik.",
            "Een ex-minister uit Noord-Holland woont in 's-Gravenhage.",
            "De 10-jarige kocht een A4-schrift voor €5,50.",
            "IJsland heeft veel ijs, zei drs. Jansen, d.w.z. gletsjers enz.",
            "Dát is een héél mooi idee, zo’n reünie.",
            "Tweehonderdvijfentwintig foto's via e-mail.",
        ] {
            assert_clean(rule(), text);
        }
    }

    #[test]
    fn misspellings_are_flagged() {
        assert_eq!(flagged("Dit is een vreslijke fout."), ["vreslijke"]);
        assert_eq!(flagged("Ik woon in amsterdam."), ["amsterdam"]);
        assert_eq!(flagged("Het is koud op Ijsland."), ["Ijsland"]);
        assert_eq!(
            flagged("De autoongelukken van vandaag."),
            ["autoongelukken"]
        );
    }

    #[test]
    fn the_likely_word_comes_first() {
        for (wrong, right) in [
            ("vreslijke", "vreselijke"),
            ("amsterdam", "Amsterdam"),
            ("Ijsland", "IJsland"),
            ("zowiezo", "sowieso"),
            ("ideeen", "ideeën"),
            ("Onmiddelijk", "Onmiddellijk"),
            ("autoongeluk", "auto-ongeluk"),
            ("interresant", "interessant"),
        ] {
            let found = suggestions(wrong);
            assert_eq!(
                found.first().map(String::as_str),
                Some(right),
                "{wrong}: {found:?}"
            );
        }
    }

    #[test]
    fn compounds_are_suggested() {
        for (wrong, right) in [
            ("bakfietsmoedr", "bakfietsmoeder"),
            ("verzekeringmaatschappij", "verzekeringsmaatschappij"),
        ] {
            let found = suggestions(wrong);
            assert!(found.iter().any(|s| s == right), "{wrong}: {found:?}");
        }
    }

    #[test]
    fn one_edit() {
        let one = |a: &str, b: &str| {
            let chars = |s: &str| s.chars().collect::<Vec<_>>();
            edit_distance_is_one(&chars(a), &chars(b))
        };
        assert!(one("huis", "huid"));
        assert!(one("huis", "huiss") && one("huiss", "huis") && one("hius", "huis"));
        assert!(!one("huis", "huis") && !one("huis", "haas"));
    }
}
