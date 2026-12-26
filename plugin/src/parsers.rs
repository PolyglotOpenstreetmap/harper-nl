//! Dutch text parsers. After `plugin/src/parsers.rs` of sk-spell/harper-sk (Apache-2.0).

use std::sync::LazyLock;

use harper_core::lexing::{FoundToken, lex_english_token, lex_with, lex_word};
use harper_core::parsers::{Parser, condense_abbreviations};
use harper_core::{Punctuation, Span, Token, TokenKind};

/// Splits text into Dutch words, numbers and punctuation.
///
/// These split the same way as in English, so the English lexer is reused, with one exception
/// (see [`lex_dutch_token`]). An abbreviation is one word with its full stops.
#[derive(Clone, Copy)]
pub struct PlainDutch;

impl Parser for PlainDutch {
    fn parse(&self, source: &[char]) -> Vec<Token> {
        let mut tokens = lex_with(source, lex_dutch_token);
        condense_abbreviations(&mut tokens, source, &ABBREVIATION_FORMS);
        split_abbreviations_ending_a_sentence(&mut tokens, source);
        tokens
    }

    /// Not English, so [`Document`](harper_core::Document) skips the English-only models.
    fn is_english(&self) -> bool {
        false
    }
}

/// Abbreviations written with full stops, as they are written inside a sentence. Also matched
/// with a capital first letter.
const ABBREVIATIONS: &[&str] = &[
    "a.d.h.v.",
    "a.g.v.",
    "a.h.w.",
    "a.s.",
    "a.u.b.",
    "afb.",
    "afd.",
    "afz.",
    "al.",
    "alg.",
    "art.",
    "b.d.",
    "b.g.g.",
    "b.v.",
    "bijv.",
    "bijz.",
    "bl.",
    "blz.",
    "bv.",
    "bw.",
    "c.q.",
    "ca.",
    "cf.",
    "d.d.",
    "d.i.",
    "d.m.v.",
    "d.w.z.",
    "dd.",
    "dhr.",
    "div.",
    "dr.",
    "drs.",
    "ds.",
    "e.a.",
    "e.d.",
    "e.e.a.",
    "e.g.",
    "e.o.",
    "e.v.",
    "enz.",
    "etc.",
    "evt.",
    "excl.",
    "fam.",
    "fig.",
    "gebr.",
    "geb.",
    "gem.",
    "h.t.",
    "hfst.",
    "hoofdst.",
    "hr.",
    "i.c.",
    "i.c.m.",
    "i.e.",
    "i.h.a.",
    "i.h.b.",
    "i.h.k.v.",
    "i.i.g.",
    "i.m.",
    "i.m.v.",
    "i.o.",
    "i.o.m.",
    "i.o.v.",
    "i.p.v.",
    "i.r.t.",
    "i.s.m.",
    "i.t.t.",
    "i.v.m.",
    "i.z.g.st.",
    "incl.",
    "ing.",
    "inz.",
    "ir.",
    "jhr.",
    "jl.",
    "jr.",
    "k.k.",
    "km.",
    "lett.",
    "lic.",
    "m.a.w.",
    "m.b.t.",
    "m.b.v.",
    "m.i.",
    "m.i.v.",
    "m.m.v.",
    "m.n.",
    "m.u.v.",
    "max.",
    "mej.",
    "mevr.",
    "mgr.",
    "min.",
    "mld.",
    "mln.",
    "mr.",
    "mw.",
    "n.a.",
    "n.a.v.",
    "n.Chr.",
    "n.o.t.k.",
    "n.v.t.",
    "nl.",
    "no.",
    "nr.",
    "nrs.",
    "o.a.",
    "o.b.v.",
    "o.g.v.",
    "o.i.",
    "o.i.d.",
    "o.l.v.",
    "o.m.",
    "o.t.t.",
    "o.v.v.",
    "o.v.t.",
    "p.",
    "p.a.",
    "p.j.",
    "p.m.",
    "p.p.",
    "p.st.",
    "p.w.",
    "par.",
    "pag.",
    "plm.",
    "plv.",
    "pol.",
    "prof.",
    "red.",
    "ref.",
    "resp.",
    "s.v.p.",
    "sr.",
    "st.",
    "t.a.v.",
    "t.b.v.",
    "t.e.m.",
    "t.g.v.",
    "t.h.v.",
    "t.n.v.",
    "t.o.v.",
    "t.w.v.",
    "t.z.t.",
    "t/m",
    "tel.",
    "u.",
    "v.a.",
    "v.Chr.",
    "v.d.",
    "v.h.",
    "v.l.n.r.",
    "v.w.b.",
    "verg.",
    "vgl.",
    "vlg.",
    "vnl.",
    "vs.",
    "w.o.",
    "w.v.t.t.k.",
    "wnd.",
    "z.g.a.n.",
    "z.i.",
    "z.o.z.",
    "z.s.m.",
    "zgn.",
];

/// The abbreviations that often close a sentence as well (*appels, peren enz.*): before the end
/// of the text, a line break or a word with a capital, their full stop also ends the sentence.
/// The others are usually followed by a name (*dr. Jansen*), so they never do.
const MAY_END_A_SENTENCE: &[&str] = &[
    "a.u.b.",
    "e.a.",
    "e.d.",
    "e.e.a.",
    "e.o.",
    "e.v.",
    "enz.",
    "etc.",
    "incl.",
    "excl.",
    "jl.",
    "jr.",
    "km.",
    "min.",
    "mld.",
    "mln.",
    "n.Chr.",
    "n.o.t.k.",
    "n.v.t.",
    "o.i.d.",
    "p.j.",
    "p.m.",
    "p.p.",
    "p.st.",
    "p.w.",
    "s.v.p.",
    "sr.",
    "t.z.t.",
    "u.",
    "v.Chr.",
    "w.v.t.t.k.",
    "z.g.a.n.",
    "z.o.z.",
    "z.s.m.",
    "b.v.",
];

/// [`ABBREVIATIONS`] and their forms with a capital first letter.
static ABBREVIATION_FORMS: LazyLock<Vec<&'static str>> = LazyLock::new(|| {
    let capitalized = ABBREVIATIONS.iter().map(|a| {
        let mut chars = a.chars();
        let first = chars.next().into_iter().flat_map(char::to_uppercase);
        let form: String = first.chain(chars).collect();
        &*Box::leak(form.into_boxed_str())
    });
    ABBREVIATIONS.iter().copied().chain(capitalized).collect()
});

/// Is `word` one of the abbreviations [`PlainDutch`] joins into one word?
pub fn is_abbreviation(word: &[char]) -> bool {
    matches!(word, [.., '.'] | ['t' | 'T', '/', 'm'])
        && ABBREVIATION_FORMS
            .iter()
            .any(|a| a.chars().eq(word.iter().copied()))
}

/// Give a sentence-closing abbreviation its last full stop back as a sentence end when what
/// follows starts a new sentence.
fn split_abbreviations_ending_a_sentence(tokens: &mut Vec<Token>, source: &[char]) {
    let mut out = Vec::with_capacity(tokens.len());
    for (i, token) in tokens.iter().enumerate() {
        let text: String = token.get_ch(source).iter().collect();
        let closes = token.kind.is_word()
            && text.ends_with('.')
            && MAY_END_A_SENTENCE.contains(&text.as_str())
            && starts_a_sentence(&tokens[i + 1..], source);
        if closes {
            let end = token.span.end;
            let mut word = token.clone();
            word.span = Span::new(token.span.start, end - 1);
            out.push(word);
            out.push(Token {
                span: Span::new(end - 1, end),
                kind: TokenKind::Punctuation(Punctuation::Period),
            });
        } else {
            out.push(token.clone());
        }
    }
    *tokens = out;
}

/// Do `rest`, the tokens after a full stop, begin a new sentence: nothing more, a line break, or
/// a word with a capital letter?
fn starts_a_sentence(rest: &[Token], source: &[char]) -> bool {
    match rest.iter().find(|t| !t.kind.is_space()) {
        None => true,
        Some(t) if t.kind.is_newline() || t.kind.is_paragraph_break() => true,
        Some(t) if t.kind.is_word() => t.get_ch(source)[0].is_uppercase(),
        _ => false,
    }
}

/// The English lexer, except that a word never ends in the middle of letters: it reads two ASCII
/// characters ending in `s` before any other letter as a word (Automattic/harper#774).
pub fn lex_dutch_token(source: &[char]) -> FoundToken {
    let found = lex_english_token(source);
    let cut_inside_a_word = matches!(found.token, TokenKind::Word(_))
        && source
            .get(found.next_index)
            .is_some_and(|c| c.is_alphabetic());
    if cut_inside_a_word {
        lex_word(source).unwrap_or(found)
    } else {
        found
    }
}

#[cfg(test)]
mod tests {
    use harper_core::parsers::Parser;
    use harper_core::spell::MergedDictionary;
    use harper_core::{Document, TokenStringExt};

    use super::PlainDutch;

    fn words(text: &str) -> Vec<String> {
        let chars: Vec<char> = text.chars().collect();
        PlainDutch
            .parse(&chars)
            .into_iter()
            .filter(|t| t.kind.is_word())
            .map(|t| t.get_ch(&chars).iter().collect())
            .collect()
    }

    fn sentences(text: &str) -> usize {
        let chars: Vec<char> = text.chars().collect();
        Document::new_from_chars(chars.into(), &PlainDutch, &MergedDictionary::new())
            .iter_sentences()
            .count()
    }

    #[test]
    fn an_abbreviation_is_one_word() {
        assert_eq!(
            words("Dat is d.w.z. fruit, bijv. appels, i.p.v. brood."),
            [
                "Dat", "is", "d.w.z.", "fruit", "bijv.", "appels", "i.p.v.", "brood"
            ]
        );
        assert_eq!(words("1 t/m 5"), ["t/m"]);
    }

    #[test]
    fn an_abbreviation_ends_a_sentence_only_when_it_can() {
        assert_eq!(sentences("Ik sprak dr. Jansen gisteren."), 1);
        assert_eq!(sentences("Appels, peren enz. zijn fruit."), 1);
        assert_eq!(sentences("Appels, peren enz. Dat is fruit."), 2);
    }

    #[test]
    fn apostrophes_and_diaereses_stay_inside_words() {
        assert_eq!(
            words("foto's zo'n ideeën reünie"),
            ["foto's", "zo'n", "ideeën", "reünie"]
        );
    }
}
