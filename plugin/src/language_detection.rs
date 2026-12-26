//! Is a text Dutch?
//!
//! Dutch has no letters of its own, so this counts common words. The neighbours share many of
//! them (*in*, *is*, *van*, *die*), so words only German, English or Afrikaans uses count
//! against. No dictionary is needed: a host can ask before the plugin loads.

use harper_core::parsers::Parser;

use crate::parsers::PlainDutch;

/// Common Dutch words that are not common words of English, German or Afrikaans.
const DUTCH: &[&str] = &[
    "aan", "alleen", "altijd", "bij", "daar", "dan", "dat", "deze", "dit", "door", "een", "en",
    "er", "ga", "gaan", "geen", "goed", "haar", "hebben", "heeft", "heel", "het", "hier", "hij",
    "hoe", "hun", "ik", "ja", "je", "jij", "jullie", "kan", "komt", "kunnen", "maar", "meer",
    "met", "mijn", "moet", "naar", "niet", "nog", "nu", "om", "omdat", "onze", "ook", "op", "over",
    "te", "toen", "tot", "uit", "van", "veel", "voor", "waar", "wat", "werd", "wij", "wordt",
    "zal", "zich", "zij", "zijn", "zou", "ze", "de", "als", "deed", "heb", "bent", "ben",
];

/// Words shared with a neighbour: weak evidence.
const SHARED: &[&str] = &["in", "is", "was", "die", "of", "we", "had", "me", "u"];

const FOREIGN: &[&str] = &[
    // English
    "the", "and", "to", "that", "for", "with", "are", "this", "from", "have", "not", "but", "they",
    "you", "he", "she", "his", "their", "which", "were", "has", "would", "it", "be", "by", "my",
    // German
    "und", "der", "das", "ist", "nicht", "ich", "ein", "eine", "mit", "auf", "für", "von", "zu",
    "den", "dem", "sich", "auch", "wir", "sie", "sind", "im", "wird", // Afrikaans
    "nie", "'n", "het", "hy", "sy", "ons", "vir", "ek", "wees", "deur", "wat", "jou",
];

/// Words that show Afrikaans when they come often; Dutch does not have them.
const AFRIKAANS: &[&str] = &["nie", "hy", "vir", "ek", "deur", "'n"];

/// How sure we are that `text` is Dutch, from 0 to 1, or `None` if it does not look Dutch or is
/// too short to say. `english_ratio` is the share of its words in Harper's English dictionary,
/// if the host knows it.
pub fn dutch_confidence(text: &str, english_ratio: Option<f32>) -> Option<f32> {
    let chars: Vec<char> = text.chars().collect();
    let words: Vec<String> = PlainDutch
        .parse(&chars)
        .iter()
        .filter(|t| t.kind.is_word())
        .map(|t| t.get_ch(&chars).iter().collect::<String>().to_lowercase())
        .collect();
    if words.len() < 4 {
        return None;
    }
    let share = |list: &[&str]| {
        words.iter().filter(|w| list.contains(&w.as_str())).count() as f32 / words.len() as f32
    };
    let dutch = share(DUTCH);
    let foreign = words
        .iter()
        .filter(|w| FOREIGN.contains(&w.as_str()) && !DUTCH.contains(&w.as_str()))
        .count() as f32
        / words.len() as f32;
    if foreign >= dutch
        || (share(AFRIKAANS) >= 0.05 && share(AFRIKAANS) * 4.0 > dutch)
        || english_ratio.is_some_and(|r| r > 0.85)
    {
        return None;
    }
    match dutch {
        d if d >= 0.25 => Some(0.93),
        d if d >= 0.15 || (d >= 0.1 && d + share(SHARED) >= 0.2) => Some(0.85),
        d if d >= 0.08 && foreign < 0.03 => Some(0.6),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::dutch_confidence;

    fn confidence(text: &str) -> Option<f32> {
        dutch_confidence(text, None)
    }

    #[test]
    fn recognizes_dutch() {
        for text in [
            "Het is vandaag mooi weer en ik ga naar het strand.",
            "De gemeente heeft besloten dat de brug volgend jaar wordt vervangen.",
            "Wij hebben geen idee waar hij is gebleven.",
            "Kun je mij morgen even bellen over de vergadering?",
        ] {
            assert!(confidence(text).is_some_and(|c| c >= 0.6), "{text}");
        }
    }

    #[test]
    fn leaves_the_neighbours_alone() {
        for text in [
            "The house is in the middle of our street and we have a garden.",
            "Das Haus ist sehr alt, und der Garten wird im Sommer nicht gepflegt.",
            "Hy het nie geweet dat sy vir hom gewag het nie, want hy was laat.",
            "Vďaka tomu sa vrátil späť a prišlo päť rokov.",
            "Le chat dort dans le jardin et nous allons à la maison.",
            "Katten sover i haven, og vi går hjem til middag.",
        ] {
            assert_eq!(confidence(text), None, "{text}");
        }
    }

    #[test]
    fn says_nothing_about_a_few_words() {
        assert_eq!(confidence("Het huis"), None);
        assert_eq!(confidence(""), None);
    }
}
