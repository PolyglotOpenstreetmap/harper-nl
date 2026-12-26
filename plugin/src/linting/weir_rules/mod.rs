//! The rules written in [Weir](https://writewithharper.com/docs/weir), one per `.weir` file.
//!
//! `build.rs` collects the files, so adding one is almost the whole edit; the rule also needs a
//! group and a label in `linting/mod.rs`. A file has its message and description in English
//! (`message`, `description`) and in Dutch (`messageNl`, `descriptionNl`), and tests itself.

use harper_core::linting::LintGroup;
use harper_core::weir::WeirLinter;

use crate::messages::MessageLanguage;

/// `(name, source with Dutch messages, source with English messages)`.
const RULES: &[(&str, &str, &str)] = include!(concat!(env!("OUT_DIR"), "/weir_rules.rs"));

pub fn lint_group(language: MessageLanguage) -> LintGroup {
    let mut group = LintGroup::default();
    for (name, dutch, english) in RULES {
        let linter = WeirLinter::new(language.pick(dutch, english))
            .unwrap_or_else(|_| panic!("{name}.weir does not parse"));
        match linter.into_sentence_linter() {
            Ok(linter) => group.add_sentence_expr_linter(*name, linter),
            Err(linter) => group.add_chunk_expr_linter(
                *name,
                linter
                    .into_chunk_linter()
                    .unwrap_or_else(|_| unreachable!("a linter runs on sentences or chunks")),
            ),
        };
    }
    group
}

#[cfg(test)]
fn run_tests(name: &str) {
    let (_, dutch, english) = RULES.iter().find(|r| r.0 == name).unwrap();
    for source in [dutch, english] {
        let failed = WeirLinter::new(source).unwrap().run_tests();
        assert!(failed.is_empty(), "{failed:?}");
    }
}

#[cfg(test)]
mod tests {
    include!(concat!(env!("OUT_DIR"), "/weir_tests.rs"));
}
