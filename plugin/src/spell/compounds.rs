//! Which Dutch words may be joined into one.
//!
//! Dutch writes compounds as one word (*kinderopvangtoeslag*), so no list has them all.
//! OpenTaal marks which forms may begin, continue and end a compound, which joints are not
//! allowed (*auto* + *ongeluk* needs a hyphen because the vowels run together) and how numbers
//! are built. This module applies those marks as hunspell does; `scripts/check_data.py
//! coverage` holds the two against each other.

use std::sync::LazyLock;

use fst::raw::{Fst, Output};
use hashbrown::HashSet;
use serde::Deserialize;

use super::is_forbidden;

/// The longest text looked at. Longer than any word people write, short enough to stay quick.
const MAX_LEN: usize = 80;

#[derive(Deserialize)]
struct Source {
    flags: Vec<String>,
    rules: Vec<Vec<String>>,
    forbidden_joints: Vec<(String, String)>,
}

/// One side of a forbidden joint: how the part is spelled there, or a flag it has.
enum Side {
    Text(Vec<char>),
    Flag(u64),
}

struct Compounds {
    /// Every form that may be a part, with one bit per flag.
    parts: Fst<&'static [u8]>,
    begin: u64,
    middle: u64,
    end: u64,
    /// A compound ending in this part is a name and needs a capital (*Kerkstraat*).
    needs_capital: u64,
    rules: Vec<Vec<u64>>,
    forbidden_joints: Vec<(Side, Side)>,
}

static COMPOUNDS: LazyLock<Compounds> = LazyLock::new(|| {
    let source: Source = serde_json::from_str(include_str!(env!("NL_COMPOUNDS")))
        .expect("Failed to parse the Dutch compound rules");
    let bit = |flag: &str| {
        // A flag no part carries stands for nothing.
        source
            .flags
            .iter()
            .position(|f| f == flag)
            .map_or(0, |i| 1u64 << i)
    };
    let side = |text: &str| match text.strip_prefix('/') {
        Some(flag) => Side::Flag(bit(flag)),
        None => Side::Text(text.chars().collect()),
    };
    Compounds {
        parts: Fst::new(&include_bytes!(env!("NL_PARTS_FST"))[..])
            .expect("the compound parts built by build.rs"),
        begin: bit("Ca"),
        middle: bit("Cb"),
        end: bit("Cc"),
        needs_capital: bit("Fu"),
        rules: source
            .rules
            .iter()
            .map(|rule| rule.iter().map(|f| bit(f)).collect())
            .collect(),
        forbidden_joints: source
            .forbidden_joints
            .iter()
            .map(|(left, right)| (side(left), side(right)))
            .collect(),
    }
});

/// A part found in the word: where it starts and ends, and its flags.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Part {
    start: usize,
    end: usize,
    flags: u64,
}

impl Compounds {
    /// Every part that starts at `start`.
    fn parts_at(&self, word: &[char], start: usize) -> Vec<Part> {
        let mut found = Vec::new();
        let mut node = self.parts.root();
        let mut output = Output::zero();
        let mut buffer = [0; 4];
        for (offset, c) in word[start..].iter().enumerate() {
            for &byte in c.encode_utf8(&mut buffer).as_bytes() {
                let Some(index) = node.find_input(byte) else {
                    return found;
                };
                let transition = node.transition(index);
                output = output.cat(transition.out);
                node = self.parts.node(transition.addr);
            }
            if node.is_final() {
                found.push(Part {
                    start,
                    end: start + offset + 1,
                    flags: output.cat(node.final_output()).value(),
                });
            }
        }
        found
    }

    fn may_join(&self, word: &[char], left: Part, right: Part) -> bool {
        let (l, r) = (&word[left.start..left.end], &word[right.start..right.end]);
        let (before, after) = (l[l.len() - 1], r[0]);
        // CHECKCOMPOUNDDUP and CHECKCOMPOUNDCASE.
        if l == r
            || (before != '-' && after != '-' && (before.is_uppercase() || after.is_uppercase()))
        {
            return false;
        }
        !self.forbidden_joints.iter().any(|(ls, rs)| {
            (match ls {
                Side::Text(text) => l.ends_with(text),
                Side::Flag(flag) => left.flags & flag != 0,
            }) && match rs {
                Side::Text(text) => word[right.start..].starts_with(text),
                Side::Flag(flag) => right.flags & flag != 0,
            }
        })
    }

    /// Take the rest of `word` apart after `path`, which is not empty. `last` holds the flags
    /// of which the final part needs one. `dead` remembers the parts that lead nowhere.
    fn complete(
        &self,
        word: &[char],
        last: u64,
        path: &mut Vec<Part>,
        dead: &mut HashSet<Part>,
    ) -> bool {
        let left = path[path.len() - 1];
        for part in self.parts_at(word, left.end) {
            let is_last = part.end == word.len();
            let wanted = if is_last { last } else { self.middle };
            if part.flags & wanted == 0 || dead.contains(&part) || !self.may_join(word, left, part)
            {
                continue;
            }
            path.push(part);
            if is_last || self.complete(word, last, path, dead) {
                return true;
            }
            path.pop();
            // Whether the rest can be completed depends on this part alone.
            dead.insert(part);
        }
        false
    }

    /// The parts of `word` if it is a compound ending in a part with one of the flags `last`.
    fn take_apart(&self, word: &[char], last: u64) -> Option<Vec<Part>> {
        let mut dead = HashSet::new();
        self.parts_at(word, 0)
            .into_iter()
            .filter(|p| p.end < word.len() && p.flags & self.begin != 0)
            .find_map(|first| {
                let mut path = vec![first];
                self.complete(word, last, &mut path, &mut dead)
                    .then_some(path)
            })
    }

    /// Is `word`, from `start`, exactly one part for each flag of `rule`?
    fn follows_rule(&self, word: &[char], start: usize, rule: &[u64]) -> bool {
        let Some((flag, rest)) = rule.split_first() else {
            return start == word.len();
        };
        self.parts_at(word, start)
            .into_iter()
            .any(|p| p.flags & flag != 0 && self.follows_rule(word, p.end, rest))
    }
}

fn in_range(word: &[char]) -> bool {
    (2..=MAX_LEN).contains(&word.len())
}

/// The parts of the compound `word`, spelled as it is in the dictionary (in lowercase unless a
/// part is a name), or `None` if it is not one. `capitalized` says whether it was written with
/// a capital first letter.
pub fn decompose(word: &[char], capitalized: bool) -> Option<Vec<Vec<char>>> {
    if !in_range(word) || is_forbidden(&word.iter().collect::<String>()) {
        return None;
    }
    let compounds = &*COMPOUNDS;
    let parts = compounds.take_apart(word, compounds.end)?;
    if parts.last()?.flags & compounds.needs_capital != 0 && !capitalized {
        return None;
    }
    Some(
        parts
            .iter()
            .map(|p| word[p.start..p.end].to_vec())
            .collect(),
    )
}

/// Is `word` a compound, a number (*tweehonderdvijfentwintig*) or another word that OpenTaal's
/// compound rules build?
pub fn is_compound(word: &[char], capitalized: bool) -> bool {
    decompose(word, capitalized).is_some()
        || (in_range(word)
            && !is_forbidden(&word.iter().collect::<String>())
            && COMPOUNDS
                .rules
                .iter()
                .any(|rule| COMPOUNDS.follows_rule(word, 0, rule)))
}

/// May `word` stand before a hyphen that replaces the rest of a compound, as *bedrijfs* does in
/// *bedrijfs- en privégebruik*, or that ties it to the next word (*ex-minister*)?
pub fn is_open_part(word: &[char]) -> bool {
    if !in_range(word) {
        return false;
    }
    let compounds = &*COMPOUNDS;
    let mut with_hyphen = word.to_vec();
    with_hyphen.push('-');
    [word, &with_hyphen].iter().any(|form| {
        compounds
            .parts_at(form, 0)
            .iter()
            .any(|p| p.end == form.len() && p.flags & compounds.begin != 0)
            || compounds.take_apart(form, compounds.middle).is_some()
    })
}

#[cfg(test)]
mod tests {
    use super::{decompose, is_compound, is_open_part};

    fn chars(word: &str) -> Vec<char> {
        word.chars().collect()
    }

    fn accepted(word: &str) -> bool {
        is_compound(&chars(word), false)
    }

    #[test]
    fn joins_words_as_dutch_does() {
        for word in [
            "kinderopvangtoeslagaffaire",
            "fietsverzekeringsmaatschappij",
            "bakfietsmoeder",
            "meisjesschool",
        ] {
            assert!(accepted(word), "{word}");
        }
    }

    #[test]
    fn refuses_what_opentaal_refuses() {
        // Clashing vowels, a missing linking s, a word twice, a word marked as wrong.
        for word in [
            "autoongeluk",
            "verzekeringmaatschappij",
            "huishuis",
            "xyzzy",
            "fietss",
        ] {
            assert!(!accepted(word), "{word}");
        }
    }

    #[test]
    fn builds_numbers() {
        assert!(accepted("tweehonderdvijfentwintig"));
        assert!(accepted("eenentwintigjarig"));
        assert!(!accepted("vijftweehonderd"));
    }

    #[test]
    fn names_the_parts() {
        let parts: Vec<String> = decompose(&chars("bakfietsmoeder"), false)
            .unwrap()
            .iter()
            .map(|p| p.iter().collect())
            .collect();
        assert_eq!(parts, ["bakfiets", "moeder"]);
    }

    #[test]
    fn knows_parts_that_need_more() {
        for word in ["bedrijfs", "ex", "verzekerings"] {
            assert!(is_open_part(&chars(word)), "{word}");
        }
        assert!(!is_open_part(&chars("bedrijfz")));
    }

    /// A long word made of parts that almost fit must not take exponential time.
    #[test]
    fn stays_quick_on_repetitive_text() {
        let start = std::time::Instant::now();
        let mut word = "spaarfiets".repeat(7);
        word.push_str("qqqq");
        assert!(!accepted(&word));
        assert!(start.elapsed().as_millis() < 500);
    }
}
