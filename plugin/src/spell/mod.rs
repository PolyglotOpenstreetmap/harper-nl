//! The Dutch dictionary: a list of words, the rules for joining them into compounds, and hints
//! for suggestions.

pub mod compact_dict;
pub mod compounds;
pub mod frequency;
pub mod words;

use std::collections::HashSet;
use std::sync::{Arc, LazyLock};

use harper_core::spell::SuggestionHints;
use harper_core::spell::rune::{AttributeList, parse_word_list};

use compact_dict::{CompactDictionary, expand_in_blocks};

pub const WORD_LIST: &str = include_str!(env!("NL_DICTIONARY"));
const ANNOTATIONS: &str = include_str!(env!("NL_ANNOTATIONS"));

/// Puts what it holds at a multiple of eight bytes, so that the tables of the pack are read in
/// place ([`CompactDictionary::from_static_pack`]).
#[repr(C, align(8))]
struct Aligned<T: ?Sized>(T);
static ALIGNED_PACK: &Aligned<[u8]> = &Aligned(*include_bytes!(env!("NL_PACK_FILE")));

fn pack_stamp() -> u64 {
    env!("NL_PACK_STAMP").parse().unwrap()
}

pub fn attributes() -> AttributeList {
    AttributeList::parse(ANNOTATIONS).expect("Failed to parse the Dutch annotations")
}

/// Expand the word list through the affixes.
pub fn expand_dictionary() -> CompactDictionary {
    let words = parse_word_list(WORD_LIST).expect("Failed to parse the Dutch word list");
    expand_in_blocks(&attributes(), &words)
}

/// The expanded dictionary, written as a pack (see `just bake-pack`).
pub fn bake_pack() -> Vec<u8> {
    expand_dictionary().to_pack(pack_stamp())
}

static DICTIONARY: LazyLock<Arc<CompactDictionary>> = LazyLock::new(|| {
    Arc::new(
        CompactDictionary::from_static_pack(&ALIGNED_PACK.0, pack_stamp())
            .unwrap_or_else(|_| expand_dictionary()),
    )
});

/// The Dutch dictionary, built once.
pub fn dutch_dictionary() -> Arc<CompactDictionary> {
    Arc::clone(&DICTIONARY)
}

static HINTS: LazyLock<SuggestionHints> = LazyLock::new(|| {
    SuggestionHints::from_annotations_json(ANNOTATIONS)
        .expect("Failed to read the Dutch suggestion hints")
});

/// The suggestion hints (REP, MAP, KEY, TRY) from OpenTaal's `nl.aff`.
pub fn suggestion_hints() -> &'static SuggestionHints {
    &HINTS
}

fn word_set(source: &'static str) -> HashSet<&'static str> {
    source
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect()
}

static FORBIDDEN: LazyLock<HashSet<&str>> =
    LazyLock::new(|| word_set(include_str!(env!("NL_FORBIDDEN"))));
static NOSUGGEST: LazyLock<HashSet<&str>> =
    LazyLock::new(|| word_set(include_str!(env!("NL_NOSUGGEST"))));

/// Does OpenTaal list `word` as always wrong, although it could be read as a compound?
pub fn is_forbidden(word: &str) -> bool {
    FORBIDDEN.contains(word)
}

/// Is `word` right but never to be suggested (mostly coarse words)?
pub fn is_never_suggested(word: &str) -> bool {
    NOSUGGEST.contains(word)
}

/// OpenTaal's replacement table (REP): what people write, and what it should be.
pub fn replacements() -> &'static [(String, String)] {
    static TABLE: LazyLock<Vec<(String, String)>> = LazyLock::new(|| {
        let json: serde_json::Value = serde_json::from_str(ANNOTATIONS).unwrap();
        serde_json::from_value(json["suggestions"]["rep"].clone())
            .expect("Failed to read the replacement table")
    });
    &TABLE
}
