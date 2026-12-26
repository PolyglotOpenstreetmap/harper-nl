//! Loads the built `harper_nl.wasm` through `harper-plugin-host`, the way `harper-ls` does.
//! After `plugin/tests/plugin_host.rs` of sk-spell/harper-sk (Apache-2.0).
//!
//! Build it first: `just build-wasm`. Without the module these tests do nothing locally and
//! fail in CI, where it must exist.

use std::path::PathBuf;
use std::time::Instant;

use harper_plugin_api::{LintRequest, PluginLint, PluginSuggestion, Region};
use harper_plugin_host::{LoadedPlugin, PluginHost};

fn wasm_path() -> PathBuf {
    std::env::var_os("HARPER_NL_WASM")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("target/wasm32-unknown-unknown/release/harper_nl.wasm")
        })
}

fn load() -> Option<LoadedPlugin> {
    let path = wasm_path();
    if !path.exists() {
        assert!(
            std::env::var_os("CI").is_none(),
            "{} must exist in CI",
            path.display()
        );
        eprintln!(
            "skipping: {} does not exist (run `just build-wasm`)",
            path.display()
        );
        return None;
    }

    let host = PluginHost::new().unwrap();
    let cache = std::env::temp_dir().join("harper-nl-test-cache");
    let t = Instant::now();
    let plugin = host.load_file_cached(&path, &cache).unwrap();
    eprintln!("load (compile + instantiate): {:?}", t.elapsed());
    Some(plugin)
}

fn lint(plugin: &LoadedPlugin, text: &str) -> Vec<PluginLint> {
    plugin.lint(&LintRequest::plain(text)).unwrap()
}

fn first_replacement(lint: &PluginLint) -> Option<&str> {
    lint.suggestions.iter().find_map(|s| match s {
        PluginSuggestion::ReplaceWith(w) => Some(w.as_str()),
        _ => None,
    })
}

#[test]
fn reports_what_it_is() {
    let Some(plugin) = load() else { return };
    let info = plugin.info();
    assert_eq!(info.id, "nl");
    assert_eq!(info.name, "Nederlands");
    assert_eq!(info.abi, 1);
    let descriptions = plugin.lint_descriptions().unwrap();
    let config = plugin.default_config().unwrap();
    for rule in ["DutchSpellCheck", "DutchVerbEnding", "TeAllenTijde"] {
        assert!(descriptions.contains_key(rule), "{rule}");
        assert!(config.contains_key(rule), "{rule}");
    }
}

#[test]
fn finds_a_misspelling_and_suggests_the_fix() {
    let Some(plugin) = load() else { return };
    let t = Instant::now();
    let lints = lint(&plugin, "Dat is een vreslijke fout.");
    eprintln!("first lint: {:?}", t.elapsed());

    let spell = lints
        .iter()
        .find(|l| l.rule == "DutchSpellCheck")
        .expect("a spelling lint");
    assert_eq!(spell.span, (11, 20));
    assert_eq!(first_replacement(spell), Some("vreselijke"), "{spell:?}");

    let t = Instant::now();
    lint(&plugin, "Nog een zin zonder fout.");
    eprintln!("second lint: {:?}", t.elapsed());
}

#[test]
fn correct_dutch_is_clean() {
    let Some(plugin) = load() else { return };
    // `kinderopvangtoeslagaffaire` is in no word list: the compound rules accept it.
    let lints = lint(
        &plugin,
        "De kinderopvangtoeslagaffaire kostte het kabinet de kop. 's Avonds at zij ijs in \
         IJmuiden, bij de in- en uitvoer van auto's.",
    );
    assert!(lints.is_empty(), "{lints:?}");
}

#[test]
fn grammar_rules_run() {
    let Some(plugin) = load() else { return };
    for (text, rule) in [
        ("Ik wordt morgen dertig.", "DutchVerbEnding"),
        ("Hij is groter als ik.", "DutchComparison"),
        ("U kunt ons ten alle tijden bellen.", "TeAllenTijde"),
    ] {
        let lints = lint(&plugin, text);
        assert!(lints.iter().any(|l| l.rule == rule), "{text}: {lints:?}");
    }
}

#[test]
fn regions_report_spans_in_the_whole_text() {
    let Some(plugin) = load() else { return };
    let text = "```\ncode\n```\nEen vreslijke fout.";
    let start = text.chars().position(|c| c == 'E').unwrap();
    let mut request = LintRequest::plain(text);
    request.regions = Some(vec![Region {
        start,
        end: text.chars().count(),
        format: "plain".into(),
    }]);
    let lints = plugin.lint(&request).unwrap();
    let spell = lints
        .iter()
        .find(|l| l.rule == "DutchSpellCheck")
        .expect("a spelling lint");
    assert_eq!(spell.span, (start + 4, start + 13));
}

#[test]
fn detects_dutch_and_not_its_neighbours() {
    let Some(plugin) = load() else { return };
    let dutch = plugin
        .detect("Het is niet zo dat wij altijd gelijk hebben, maar het gebeurt wel vaak.")
        .unwrap();
    assert!(dutch.is_some_and(|c| c > 0.5), "{dutch:?}");
    for other in [
        "I am happy in the house. You are tired at school. He is at work.",
        "Es ist nicht so, dass wir immer recht haben, aber es kommt oft vor.",
    ] {
        assert_eq!(plugin.detect(other).unwrap(), None, "{other}");
    }
}
