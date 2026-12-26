# Frequency classes

`classes.tsv` tells the plugin how common a word form is, in four coarse classes, so that
among suggestions of the same kind the common word comes first: for "vreslijke", "vreselijke"
before the rare "vreeslijke".

| Class | The form ranks among the most frequent forms of the list |
|---|---|
| 3 | 2,000 |
| 2 | 20,000 |
| 1 | 200,000 |
| 0 | lower, or not in the list (not written to the file) |

Only forms of the word list (`data/dictionary.dict` expanded through `data/annotations.json`)
are listed, lowercased, so every form comes from OpenTaal. The class is the only thing taken
from the frequency list.

## Source and licence

The classes are derived from the Dutch OpenSubtitles frequency list of
[hermitdave/FrequencyWords](https://github.com/hermitdave/FrequencyWords)
(`content/2018/nl/nl_full.txt`), whose content is licensed under
[CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/). `classes.tsv` is therefore
licensed under CC BY-SA 4.0 as well. It changes the list by reducing the counts to the rank
classes above and keeping only forms that OpenTaal's list contains. See
[`NOTICE`](../../NOTICE).

## Regenerating

```sh
make freq-classes
```

This downloads the list if `nl_full.txt` is not there. `plugin/build.rs` turns the file into
an FST map at build time. The weekly rebuild does not touch it: words OpenTaal adds later have
class 0 until someone regenerates it.
