//! Is a word, as someone wrote it, spelled correctly?
//!
//! Looks the word up, tries it as a compound, and allows what Dutch spelling allows on top of
//! that: a capital at the start of a sentence, all capitals, and accents for stress (*héél*).

use harper_core::spell::Dictionary;

use super::compounds::is_compound;
use super::is_forbidden;

/// The apostrophe and the digraph ij, for which some keyboards and editors write other
/// characters, as the dictionary spells them.
pub fn normalize(word: &[char]) -> Vec<char> {
    word.iter()
        .flat_map(|&c| match c {
            '’' | '‘' | 'ʼ' | '＇' => vec!['\''],
            'ĳ' => vec!['i', 'j'],
            'Ĳ' => vec!['I', 'J'],
            c => vec![c],
        })
        .collect()
}

/// Is `word` in the dictionary or a compound, with a capitalization that fits how it is written?
pub fn is_correct(dictionary: &impl Dictionary, word: &[char]) -> bool {
    let word = normalize(word);
    is_known(dictionary, &word)
        || without_stress(&word).is_some_and(|plain| is_known(dictionary, &plain))
}

fn is_known(dictionary: &impl Dictionary, word: &[char]) -> bool {
    dictionary
        .get_correct_capitalizations_of(word)
        .any(|spelling| capitalization_allows(spelling, word))
        || is_known_compound(word)
}

fn is_known_compound(word: &[char]) -> bool {
    let capitalized = word.first().is_some_and(|c| c.is_uppercase());
    let text = |w: &[char]| w.iter().collect::<String>();
    // Case matters: *griekenland* is forbidden, *Griekenland* is not.
    let compound = |w: &[char], capital| !is_forbidden(&text(w)) && is_compound(w, capital);
    compound(word, capitalized)
        || lower_initial(word).is_some_and(|w| compound(&w, true))
        || (is_all_caps(word) && compound(&lower(word), true))
}

fn lower(word: &[char]) -> Vec<char> {
    word.iter().flat_map(|c| c.to_lowercase()).collect()
}

fn is_all_caps(word: &[char]) -> bool {
    word.iter().any(|c| c.is_alphabetic()) && word.iter().all(|c| !c.is_lowercase())
}

/// `word` with a lowercase initial, if it has a capital one. The digraph ij is one letter, so
/// *IJskast* gives *ijskast*, and *Ijskast* gives nothing.
fn lower_initial(word: &[char]) -> Option<Vec<char>> {
    let capitals = match word {
        ['I', 'J', ..] => 2,
        ['I', 'j', ..] => return None,
        [first, ..] if first.is_uppercase() => 1,
        _ => return None,
    };
    Some(
        word[..capitals]
            .iter()
            .flat_map(|c| c.to_lowercase())
            .chain(word[capitals..].iter().copied())
            .collect(),
    )
}

/// `word` with a capital initial: *IJskast* for *ijskast*.
pub fn capitalize(word: &[char]) -> Vec<char> {
    let capitals = if word.starts_with(&['i', 'j']) { 2 } else { 1 };
    word.iter()
        .enumerate()
        .flat_map(|(i, c)| {
            if i < capitals {
                c.to_uppercase().collect::<Vec<_>>()
            } else {
                vec![*c]
            }
        })
        .collect()
}

/// May the dictionary spelling `spelling` be written as `written`? Both are the same word up to
/// case.
fn capitalization_allows(spelling: &[char], written: &[char]) -> bool {
    spelling == written
        || is_all_caps(written)
        || lower_initial(written).is_some_and(|w| w == spelling)
}

/// `word` without the acute accents that mark stress (*dát*, *vóór*), if it has any and they are
/// placed as Dutch places them. Of a double vowel both letters get one, so *eén* is wrong, and
/// *é* at the end of a longer word is a sound, not stress, so *persé* is not *perse*.
fn without_stress(word: &[char]) -> Option<Vec<char>> {
    const ACUTE: [(char, char); 10] = [
        ('á', 'a'),
        ('é', 'e'),
        ('í', 'i'),
        ('ó', 'o'),
        ('ú', 'u'),
        ('Á', 'A'),
        ('É', 'E'),
        ('Í', 'I'),
        ('Ó', 'O'),
        ('Ú', 'U'),
    ];
    let plain: Vec<char> = word
        .iter()
        .map(|c| ACUTE.iter().find(|(a, _)| a == c).map_or(*c, |(_, p)| *p))
        .collect();
    let stressed = |i: usize| word[i] != plain[i];
    let half_a_vowel =
        (1..word.len()).any(|i| plain[i] == plain[i - 1] && stressed(i) != stressed(i - 1));
    let sounded = word.len() > 3 && word.ends_with(&['é']) && plain[word.len() - 2] != 'e';
    (plain != word && !half_a_vowel && !sounded).then_some(plain)
}

#[cfg(test)]
mod tests {
    use super::{capitalize, is_correct};
    use crate::spell::dutch_dictionary;

    fn correct(word: &str) -> bool {
        is_correct(&*dutch_dictionary(), &word.chars().collect::<Vec<_>>())
    }

    #[test]
    fn capitals() {
        for word in [
            "huis",
            "Huis",
            "HUIS",
            "Amsterdam",
            "AMSTERDAM",
            "Bakfietsmoeder",
        ] {
            assert!(correct(word), "{word}");
        }
        for word in ["amsterdam", "hUis"] {
            assert!(!correct(word), "{word}");
        }
    }

    #[test]
    fn the_digraph_ij_is_one_letter() {
        for word in [
            "ijskast",
            "IJskast",
            "IJSKAST",
            "IJsland",
            "ĳskast",
            "IJsselmeer",
        ] {
            assert!(correct(word), "{word}");
        }
        for word in ["Ijskast", "Ijsland"] {
            assert!(!correct(word), "{word}");
        }
        let ij: Vec<char> = "ijs".chars().collect();
        assert_eq!(capitalize(&ij).iter().collect::<String>(), "IJs");
    }

    #[test]
    fn stress_accents_and_apostrophes() {
        for word in [
            "héél", "vóór", "dít", "één", "auto's", "auto’s", "zo’n", "café",
        ] {
            assert!(correct(word), "{word}");
        }
        for word in ["financiéle", "eén", "éen", "persé"] {
            assert!(!correct(word), "{word}");
        }
    }

    /// Affixes and compounding would allow these, but OpenTaal lists them as wrong.
    #[test]
    fn forbidden_words() {
        for word in ["tientalen", "Tientalen", "laats", "griekenland"] {
            assert!(!correct(word), "{word}");
        }
        // A country and a surname.
        for word in ["Griekenland", "Laats"] {
            assert!(correct(word), "{word}");
        }
    }
}
