# harper-nl.wasm: Dutch for Harper as a language plugin

One WebAssembly file that Harper's language plugin host loads (`harper-ls`, `harper-cli`). The
plugin system is Dronakurl's (Dronakurl/harper#14, branch `feature/language-plugins`); this crate
follows [harper-sk](https://github.com/sk-spell/harper-sk) and
[harper-german](https://github.com/Dronakurl/harper-german).

## What it does

- `DutchSpellCheck` flags words that are neither in OpenTaal's list nor built from it by the
  compound rules (`src/spell/compounds.rs`). It knows sentence capitals, the digraph IJ, accents
  for stress (*héél*), open parts (*in- en uitvoer*) and hyphen chains. Suggestions use OpenTaal's
  replacement table and put common words first.
- `DutchVerbEnding`: *ik wordt*, *hij word*, *wordt jij*, *is gebeurt*.
- `DutchDiminutiveArticle`: *de huisje*. `DutchComparison`: *groter als*, *hetzelfde dan*.
- `DutchSpacing`, `DutchNumberUnit`, `DutchRepeatedWord`, `DutchSentenceStart`.
- Ten Weir rules for fixed expressions, in `src/linting/weir_rules/`.
- Messages in Dutch and English (a Weir rule has `messageNl` next to `message`). They are Dutch
  until the host names another interface language.
- Language detection, which leaves English, German and Afrikaans alone.

A new rule goes in `src/linting/`, in `RULE_GROUPS` and in `RULE_LABELS`; a test fails if one is
missing.

## How careful the rules are

The rules were tried on 16,000 sentences of Dutch newspaper and encyclopedia text (samples of the
UD Dutch Alpino and LassySmall treebanks, not included here), and the false alarms seen there were
fixed. What the grammar and typography rules still report on it are ten findings, all mistakes
in the text. Other text will have false alarms this one did not. Nor does it say how many
mistakes they miss: the rules cover a few common ones.

The spell check flags about 8,000 words there. hunspell rejects all of those too, except `R&B`.
Three quarters are capitalised, mostly names; many of the rest are foreign words and spellings
from before 1995 (*produktie*).

## Building

```bash
just check         # formatting and clippy
just test          # native tests
just test-plugin   # bake the dictionary, build the module, load it through harper-plugin-host
just lint-text FILE
just release-files # dist/harper-nl.wasm and its sha256
```

`just bake-pack` expands the word list into `pack/dutch.pack`, which is built into the module and
read in place. A pack is used only if it was baked from exactly these data and this code;
otherwise the dictionary is expanded at first use.

Measured on 26 December 2026 with `harper-plugin-host`: the module is 26.3 MB (11.5 MB
compressed). The first load compiles it in about 4 s; loading it from the cache after that takes
about 50 ms, the first check 75 ms and a short sentence after that less than 1 ms.

To release: set `version` in `Cargo.toml`, then push a tag `plugin-v` + that version or publish a
release with that tag on GitHub. The release workflow adds the files.

## Known differences from hunspell

- A chain joined by hyphens is accepted if its parts are right (*comic-cultuur*).
- Stress accents are accepted on any word, as long as a double vowel has both (*één*, not *eén*).
- A few words OpenTaal wants in one fixed case only (KEEPCASE) are also accepted in capitals.
