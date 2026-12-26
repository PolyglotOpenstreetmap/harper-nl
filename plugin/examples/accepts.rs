//! Prints the words of a file, one per line, that the spell check does not accept.
//! `scripts/check_data.py coverage` compares the answer with hunspell's.

use harper_nl::spell::dutch_dictionary;
use harper_nl::spell::words::is_correct;

fn main() {
    let path = std::env::args().nth(1).expect("usage: accepts FILE");
    let dictionary = dutch_dictionary();
    for word in std::fs::read_to_string(path).unwrap().lines() {
        if !is_correct(&*dictionary, &word.chars().collect::<Vec<_>>()) {
            println!("{word}");
        }
    }
}
