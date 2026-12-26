//! Dutch as a Harper language plugin: the [`LanguagePlugin`] implementation and its WebAssembly
//! exports. After `plugin/src/plugin.rs` of sk-spell/harper-sk (Apache-2.0).

use std::collections::BTreeMap;
use std::sync::Arc;

use harper_core::linting::{FlatConfig, Lint, LintGroup};
use harper_core::parsers::{Markdown, MarkdownOptions, OrgMode, Parser};
use harper_core::spell::{Dictionary, MergedDictionary, MutableDictionary};
use harper_core::{DictWordMetadata, Document, remove_overlaps_map};
use harper_plugin_api::{
    ABI_VERSION, DialectInfo, LanguagePlugin, LintRequest, PluginConfig, PluginInfo, PluginLint,
    Region, RuleGroup, export_plugin, lint_to_plugin,
};

use crate::language_detection::dutch_confidence;
use crate::linting::{RULE_GROUPS, RULE_LABELS, new_curated_dutch};
use crate::messages::MessageLanguage;
use crate::parsers::PlainDutch;
use crate::spell::dutch_dictionary;

/// The `harper-core` this plugin is built against. A test checks it against `Cargo.lock`, so it
/// cannot fall behind the pinned core again (it said 3.3.0 on 3.4.0).
const HARPER_CORE_VERSION: &str = "3.4.0";

pub struct Dutch {
    base: Arc<dyn Dictionary>,
    /// The dictionary the linters were built with: `base`, plus the user's words.
    dictionary: Arc<MergedDictionary>,
    /// The user's words in `dictionary`, to tell whether a request brings other ones.
    user_words: Vec<String>,
    /// The language the linters in `group` write their messages in.
    messages: MessageLanguage,
    group: LintGroup,
}

impl Dutch {
    fn parser(format: &str) -> Box<dyn Parser> {
        match format {
            "markdown" => Box::new(
                Markdown::with_inline_parser(MarkdownOptions::default(), |source| {
                    PlainDutch.parse(source)
                })
                .non_english(),
            ),
            "org" => Box::new(
                OrgMode::with_inline_parser(|source| PlainDutch.parse(source)).non_english(),
            ),
            _ => Box::new(PlainDutch),
        }
    }

    /// Lint `chars` as `format` and report spans relative to `offset`.
    fn lint_chars(&mut self, chars: &[char], format: &str, offset: usize) -> Vec<PluginLint> {
        let parser = Self::parser(format);
        let document = Document::new_from_chars(chars.to_vec().into(), &parser, &*self.dictionary);

        let mut lints: BTreeMap<String, Vec<Lint>> = self.group.organized_lints(&document);
        remove_overlaps_map(&mut lints);

        lints
            .iter()
            .flat_map(|(rule, lints)| {
                lints.iter().map(move |lint| {
                    let mut lint = lint_to_plugin(lint, rule);
                    lint.span = (lint.span.0 + offset, lint.span.1 + offset);
                    lint
                })
            })
            .collect()
    }

    fn apply_config(&mut self, config: &PluginConfig) {
        for (rule, enabled) in config {
            if let Some(enabled) = enabled
                && self.group.contains_key(rule)
            {
                self.group.config.set_rule_enabled(rule, *enabled);
            }
        }
    }

    /// Rebuild the dictionary and the linters with `words` as the user's words.
    fn use_user_words(&mut self, words: Vec<String>) {
        if words == self.user_words {
            return;
        }
        let mut user = MutableDictionary::new();
        user.extend_words(words.iter().map(|w| {
            (
                w.chars().collect::<Vec<char>>(),
                DictWordMetadata::default(),
            )
        }));

        let mut merged = MergedDictionary::new();
        merged.add_dictionary(self.base.clone());
        merged.add_dictionary(Arc::new(user));
        // The linters hold on to the dictionary, so they are rebuilt with the new one.
        self.dictionary = Arc::new(merged);
        self.user_words = words;
        self.rebuild_linters();
    }

    /// Write the messages for an interface in the language `tag` (BCP 47, such as `en-GB`):
    /// Dutch for a Dutch interface, English for any other. `None`, or a tag that is not one,
    /// goes back to the language of the text.
    ///
    /// Called with [`LintRequest::message_language`] on every request.
    pub fn set_message_language(&mut self, tag: Option<&str>) {
        let language = tag
            .and_then(MessageLanguage::for_interface)
            .unwrap_or_default();
        if language != self.messages {
            self.messages = language;
            self.rebuild_linters();
        }
    }

    /// Build the linters again for the current dictionary and message language, keeping the
    /// rules the user switched off.
    fn rebuild_linters(&mut self) {
        let config: FlatConfig = self.group.config.clone();
        self.group =
            new_curated_dutch(self.dictionary.clone(), self.messages).with_lint_config(config);
    }
}

fn names(names: &[&str]) -> Vec<String> {
    names.iter().map(|n| n.to_string()).collect()
}

impl LanguagePlugin for Dutch {
    fn info() -> PluginInfo {
        PluginInfo {
            id: "nl".into(),
            name: "Nederlands".into(),
            plugin_version: env!("CARGO_PKG_VERSION").into(),
            abi: ABI_VERSION,
            harper_core_version: HARPER_CORE_VERSION.into(),
            // The spelling is the same everywhere (Taalunie), so there is one dialect.
            dialects: vec![DialectInfo {
                id: "Standard".into(),
                name: "Standaardnederlands".into(),
                aliases: names(&[
                    "Netherlands",
                    "Belgium",
                    "Flemish",
                    "nl-NL",
                    "nl-BE",
                    "nl_NL",
                    "nl_BE",
                ]),
            }],
            default_dialect: Some("Standard".into()),
            aliases: names(&["Dutch", "Vlaams"]),
        }
    }

    fn new() -> Self {
        let base: Arc<dyn Dictionary> = dutch_dictionary();
        let mut merged = MergedDictionary::new();
        merged.add_dictionary(base.clone());
        let dictionary = Arc::new(merged);
        let messages = MessageLanguage::default();
        Self {
            group: new_curated_dutch(dictionary.clone(), messages),
            base,
            dictionary,
            user_words: Vec::new(),
            messages,
        }
    }

    fn lint(&mut self, req: LintRequest) -> Vec<PluginLint> {
        self.set_message_language(req.message_language.as_deref());
        if let Some(words) = req.user_words.clone() {
            self.use_user_words(words);
        }
        if let Some(config) = &req.config {
            self.apply_config(config);
        }

        let chars: Vec<char> = req.text.chars().collect();

        match &req.regions {
            None => self.lint_chars(&chars, &req.format, 0),
            Some(regions) => regions
                .iter()
                .filter(|Region { start, end, .. }| start < end && *end <= chars.len())
                .flat_map(|region| {
                    self.lint_chars(
                        &chars[region.start..region.end],
                        &region.format,
                        region.start,
                    )
                })
                .collect(),
        }
    }

    fn lint_descriptions(&self) -> BTreeMap<String, String> {
        self.group
            .all_descriptions()
            .into_iter()
            .map(|(rule, description)| (rule.to_owned(), description.to_owned()))
            .collect()
    }

    fn default_config(&self) -> PluginConfig {
        self.group
            .iter_keys()
            .map(|rule| (rule.to_owned(), Some(true)))
            .collect()
    }

    fn rule_groups() -> Vec<RuleGroup> {
        RULE_GROUPS
            .iter()
            .map(|(label, description, rules)| RuleGroup {
                label: (*label).into(),
                description: (*description).into(),
                rules: names(rules),
            })
            .collect()
    }

    fn rule_labels() -> BTreeMap<String, String> {
        RULE_LABELS
            .iter()
            .map(|(rule, label)| ((*rule).into(), (*label).into()))
            .collect()
    }

    /// The forms in the Dutch dictionary, for `harper-cli words --language nl`. The user's
    /// words are not part of it.
    fn words(&mut self, offset: usize, limit: usize) -> Option<Vec<String>> {
        let dictionary = dutch_dictionary();
        Some(
            dictionary
                .spellings(offset..offset.saturating_add(limit))
                .map(str::to_owned)
                .collect(),
        )
    }

    fn detect(text: &str, english_ratio: Option<f32>) -> Option<f32> {
        dutch_confidence(text, english_ratio)
    }
}

export_plugin!(Dutch);

#[cfg(test)]
mod tests {
    use harper_plugin_api::{LanguagePlugin, LintRequest};

    use super::Dutch;

    fn rules(plugin: &mut Dutch, request: LintRequest) -> Vec<String> {
        plugin.lint(request).into_iter().map(|l| l.rule).collect()
    }

    /// `HARPER_CORE_VERSION` is the `harper-core` version locked in `Cargo.lock`.
    #[test]
    fn core_version_matches_the_lock_file() {
        let locked = include_str!("../Cargo.lock")
            .split("[[package]]")
            .find(|p| p.contains("name = \"harper-core\""))
            .and_then(|p| p.lines().find_map(|l| l.strip_prefix("version = ")))
            .map(|v| v.trim_matches('"'));
        assert_eq!(locked, Some(super::HARPER_CORE_VERSION));
    }

    #[test]
    fn answers_to_its_names() {
        let info = Dutch::info();
        for name in ["nl", "Nederlands", "dutch", "nl-BE"] {
            assert!(info.answers_to(name), "{name}");
        }
        assert!(!info.answers_to("de"));
    }

    #[test]
    fn user_words_are_not_flagged() {
        let mut plugin = Dutch::new();
        let mut request = LintRequest::plain("Wij werken met Qwyrtex.");
        assert_eq!(rules(&mut plugin, request.clone()), ["DutchSpellCheck"]);
        request.user_words = Some(vec!["Qwyrtex".into()]);
        assert!(rules(&mut plugin, request).is_empty());
    }

    #[test]
    fn messages_follow_the_interface_and_rules_stay_off() {
        let mut plugin = Dutch::new();
        let mut request = LintRequest::plain("Ik wordt moe.");
        assert!(
            plugin.lint(request.clone())[0]
                .message
                .starts_with("Na ‘ik’")
        );
        request.message_language = Some("en-GB".into());
        assert!(plugin.lint(request.clone())[0].message.starts_with("No -t"));
        request.config = Some([("DutchVerbEnding".into(), Some(false))].into());
        assert!(rules(&mut plugin, request.clone()).is_empty());
        request.config = None;
        request.message_language = None;
        assert!(rules(&mut plugin, request).is_empty());
    }

    #[test]
    fn lists_its_words_page_by_page() {
        let mut plugin = Dutch::new();
        let first = plugin.words(0, 3).unwrap();
        assert_eq!(plugin.words(1, 1).unwrap(), first[1..2]);
        assert!(plugin.words(usize::MAX, 10).unwrap().is_empty());
    }
}
