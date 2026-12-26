//! What the hand-written rules share.

use harper_core::linting::{Lint, LintKind, Suggestion};
use harper_core::{Document, Span, Token};

use crate::spell::words::{capitalize, normalize};

pub fn lint(span: Span<char>, kind: LintKind, message: String, fixes: Vec<Suggestion>) -> Lint {
    Lint {
        span,
        lint_kind: kind,
        message,
        suggestions: fixes,
        priority: 31,
    }
}

pub fn replace(text: &str) -> Suggestion {
    Suggestion::ReplaceWith(text.chars().collect())
}

/// The text of `token` in lowercase.
pub fn lower(document: &Document, token: &Token) -> String {
    normalize(document.get_span_content(&token.span))
        .iter()
        .flat_map(|c| c.to_lowercase())
        .collect()
}

/// `text` with a capital initial if `original` has one.
pub fn like(original: &[char], text: &str) -> String {
    if original.first().is_some_and(|c| c.is_uppercase()) {
        capitalize(&text.chars().collect::<Vec<_>>())
            .iter()
            .collect()
    } else {
        text.to_owned()
    }
}

/// The word that follows `tokens[at]` with nothing but white space between them.
pub fn next_word(tokens: &[Token], at: usize) -> Option<usize> {
    let next = at + 1 + tokens[at + 1..].iter().position(|t| !t.kind.is_space())?;
    (next > at + 1 && tokens[next].kind.is_word()).then_some(next)
}

/// The word right before `tokens[at]`, likewise.
pub fn previous_word(tokens: &[Token], at: usize) -> Option<usize> {
    let previous = tokens[..at].iter().rposition(|t| !t.kind.is_space())?;
    (previous + 1 < at && tokens[previous].kind.is_word()).then_some(previous)
}
