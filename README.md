# harper-nl

Dutch for [Harper](https://github.com/Automattic/harper), the offline grammar and spell
checker: a language plugin, `harper-nl.wasm`, and the data it is built from.

**The dictionary is the work of [Stichting OpenTaal](https://www.opentaal.org).** This
repository translates [OpenTaal/opentaal-hunspell](https://github.com/OpenTaal/opentaal-hunspell)
into files the plugin can read, and keeps that translation re-runnable. It follows
[sk-spell/harper-sk](https://github.com/sk-spell/harper-sk), which does this for Slovak, and
uses code of [harper-german](https://github.com/Dronakurl/harper-german). It is unofficial, and
neither OpenTaal nor Harper has reviewed it.

Nederlandse handleiding: [docs/handleiding.nl.md](docs/handleiding.nl.md).

## Using it

The module needs a Harper with the language plugin host, which official Harper does not have
yet. `harper-ls` and `harper-cli` with the host come without a language, so the builds in the
`tools-v…` [releases of harper-sk](https://github.com/sk-spell/harper-sk/releases) (Linux and
Windows) work for Dutch as well. Or build them from the
[`feature/language-plugins`](https://github.com/Dronakurl/harper/tree/feature/language-plugins)
branch.

```sh
harper-cli plugin install harper-nl.wasm
harper-cli lint --language nl tekst.txt
```

`harper-ls` recognises Dutch documents of ten words or more; set `fallbackLanguage` to `"nl"`
for shorter ones.

Unlike harper-sk, this repository does not build browser and Thunderbird add-ons or the tools
themselves.

## What is in here

| Path | What it is |
|---|---|
| `data/dictionary.dict` | word list: 175,369 entries, expanding to 342,902 word forms |
| `data/annotations.json` | affix classes and suggestion hints (REP, MAP, KEY, TRY) |
| `data/compound_parts.tsv`, `compounds.json` | which forms may be joined into compounds, and how |
| `data/forbidden.txt`, `nosuggest.txt` | words that are always wrong; words never suggested |
| `data/frequency/classes.tsv` | how common a word is, to order suggestions ([more](data/frequency/README.md)) |
| `plugin/` | the plugin: spell check, grammar rules, language detection ([more](plugin/README.md)) |
| `scripts/build_data.py`, `hunspell_nl.py` | `nl.aff` + `nl.dic` → `data/` |
| `scripts/check_data.py`, `expand.py` | the checks against hunspell |

Everything in `data/` is generated. Do not edit it by hand: fix the generator, or report the
word to [OpenTaal](https://github.com/OpenTaal/opentaal-wordlist/issues). Words OpenTaal lacks
and the plugin needs can go in `data/supplement.tsv` (`word<TAB>why`), which does not exist yet.

## Rebuilding

```sh
make                 # clone or update OpenTaal's files, then regenerate data/
make build UPSTREAM=../opentaal-hunspell
make check           # unit tests and the checks against hunspell (needs hunspell and Rust)
```

The scripts need Python 3 and git, no packages. The files name the OpenTaal revision they came
from. A workflow rebuilds them every Monday and opens a pull request if they changed.

## How Dutch differs from Slovak here

**Compounds.** Dutch writes them as one word, so no list has them all. OpenTaal marks which
forms may begin, continue and end a compound, which joints are wrong (*auto* + *ongeluk* is
*auto-ongeluk*) and how numbers are built. Harper's dictionary format cannot say any of this,
so it travels in files of its own and the plugin applies it.

**No trim.** Slovak expands to 2.9 million forms and has to be cut down to fit in memory. Dutch
has 343,000, so the plugin holds the whole list, and there are no trim scripts.

**The letter ij.** OpenTaal writes it as one character (`ĳ`), people type two. The data have
two, and the plugin reads either. As a capital it is *IJ*: *IJsland*, not *Ijsland*.

## How faithful is it

hunspell with OpenTaal's files is the judge. Both checks run in CI.

| Check | Question | Current |
|---|---|---|
| precision | is every form we generate a word hunspell accepts? | 41 are not, 0.012 % |
| coverage | of the 200,000 most common words in subtitles, which do we judge differently? | hunspell accepts, we reject: 0 |
| | | hunspell rejects, we accept: 173 words, 0.002 % of the text |

The 41 are superlatives such as *alleraangeleerdst*. Most of the 173 are accents for stress
(*jíj*, *móet*), which Dutch spelling allows on any word. The precision check skips genitives of
names in -ij (*Meijs*), which hunspell misses because it reads `ĳ` as one character.

## Licensing

Mixed, file by file. [`NOTICE`](NOTICE) has the full statement.

- **`data/`**: BSD-3-Clause, from OpenTaal ([text](LICENSE-OPENTAAL.txt)).
- **`data/frequency/classes.tsv`**: CC BY-SA 4.0, from the OpenSubtitles frequency list of
  [hermitdave/FrequencyWords](https://github.com/hermitdave/FrequencyWords)
  ([text](LICENSE-CC-BY-SA-4.0)).
- **Everything else**: Apache-2.0, like Harper ([text](LICENSE-APACHE-2.0)).

`harper-nl.wasm` contains all three.
