#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
#
# The generated data are derived from OpenTaal/opentaal-hunspell and stay under its licence,
# see NOTICE.
"""build_data.py — translate OpenTaal's hunspell dictionary into the files harper-nl uses.

    dictionary.dict     the word list, one entry per line with its affix flags
    annotations.json    the affix classes, word metadata and suggestion hints
    compound_parts.tsv  every form that may be part of a compound, with its compound flags
    compounds.json      how parts may be joined: number rules and forbidden joints
    forbidden.txt       words that are always wrong, however well they are built
    nosuggest.txt       words that are right but never suggested

dictionary.dict and annotations.json are in Harper's own format. That format cannot say how
compounds are built, which Dutch needs far more than it needs a longer word list, so the other
files carry it to the plugin (plugin/src/spell/compounds.rs).

Usage: build_data.py upstream/opentaal-hunspell/nl -o data [--source-rev REV]
"""
import argparse
import json
import os
import sys
from collections import Counter

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import hunspell_nl as hunspell  # noqa: E402

FORBIDDEN, NOSUGGEST, ONLY_IN_COMPOUND, COMPOUND_PERMIT = "Fw", "NS", "Cx", "Cp"
BEGIN, MIDDLE, END, FORCE_CAPITAL = "Ca", "Cb", "Cc", "Fu"

# OpenTaal tags its affix rules with what the result is (`ts:`). Harper has room for these.
SINGULAR = {"noun": {"is_singular": True}}
PLURAL = {"noun": {"is_plural": True}}
TAG_METADATA = {
    "NN1": SINGULAR, "NN1d": SINGULAR, "NN1r": SINGULAR,
    "NN2": PLURAL, "NN2d": PLURAL, "NN2r": PLURAL,
    "AJe": {"adjective": {}},
    # -er, -er after a changed stem (groter); not -ere and -ers, which never stand before "als".
    "AJc": {"adjective": {"degree": "Comparative"}},
    "AJcn": {"adjective": {"degree": "Comparative"}},
    "VB3": {"verb": {"verb_form": "THIRD_PERSON_SINGULAR"}},
    "VBh": {"verb": {"verb_form": "PRETERITE"}},
    "VBh1": {"verb": {"verb_form": "PRETERITE"}},
}
# The entry that takes the third person -t is the stem, which is the first person singular.
BASE_METADATA = {"VB3": {"verb": {"verb_form": "LEMMA"}}}

# Harper's flags are single characters and OpenTaal's are two, and a class is split by tag, so
# flags are handed out from the Private Use Area: never a letter, `/` or `#`.
FIRST_FLAG = 0xE000

LICENCE = [
    "Dutch dictionary data for Harper.",
    "Derived from OpenTaal/opentaal-hunspell <https://github.com/OpenTaal/opentaal-hunspell>.",
    "Copyright (c) 2020, OpenTaal. All rights reserved.",
    "SPDX-License-Identifier: BSD-3-Clause (full text: LICENSE-OPENTAAL.txt)",
    "GENERATED FILE, do not edit by hand. Rebuild with scripts/build_data.py.",
]


def standalone(form):
    """Can Harper's word list hold `form`, and is it a word when it stands alone?"""
    return bool(form) and not form.endswith("-") and not any(c in form for c in " /#")


def split_by_tag(affixes):
    """({flag: [new flag]}, {new flag: annotation}): one class per affix class and tag.

    Rules whose result only exists inside a compound (a form ending in a hyphen, or with the
    ONLYINCOMPOUND flag) are left to compound_parts.tsv.
    """
    replaces, annotations = {}, {}
    for flag, affix in affixes.items():
        by_tag = {}
        for rule in affix.rules:
            if rule.add.endswith("-") or ONLY_IN_COMPOUND in rule.cont:
                continue
            by_tag.setdefault(rule.tags[0] if rule.tags else "", []).append(rule)
        for tag, rules in by_tag.items():
            new = chr(FIRST_FLAG + len(annotations))
            replaces.setdefault(flag, []).append(new)
            metadata = TAG_METADATA.get(tag)
            annotations[new] = {
                "#": f"OpenTaal {affix.kind} class {flag}" + (f", ts:{tag}" if tag else ""),
                "kind": affix.kind,
                "cross_product": affix.cross,
                "replacements": [{"remove": r.remove, "add": r.add, "condition": r.condition}
                                 for r in rules],
                "target": [{"metadata": metadata}] if metadata else [],
                "base_metadata": BASE_METADATA.get(tag, {}),
            }
    return replaces, annotations


def read_supplement(path):
    """Words OpenTaal lacks, kept by hand: `word<TAB>why`."""
    if not os.path.exists(path):
        return []
    with open(path, encoding="utf-8") as f:
        return [line.split("\t")[0] for line in f.read().splitlines()
                if line and not line.startswith("#")]


def compound_parts(entries, affixes, relevant):
    """{form: flags} for every form that may be part of a compound.

    As in hunspell, a form has the flags of its entry and of the affix that made it, and an
    affixed form may begin or continue a compound only if the affix permits it (Cp).
    """
    parts = {}
    for entry in entries:
        for form, cont, affixed in hunspell.forms(entry, affixes):
            flags = (entry.flags | cont) & relevant
            if affixed:
                # The number and name rules join whole entries.
                flags &= PART_FLAGS
                if COMPOUND_PERMIT not in cont:
                    flags -= {BEGIN, MIDDLE}
            if flags & JOINING or (not affixed and flags - PART_FLAGS):
                parts.setdefault(form, set()).update(flags)
    return parts


JOINING = {BEGIN, MIDDLE, END}
PART_FLAGS = set()


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("hunspell", help="path to the dictionary without .aff/.dic")
    ap.add_argument("-o", "--out", default="data")
    ap.add_argument("--source-rev", default="unknown")
    a = ap.parse_args()

    affixes, rules, patterns, hints = hunspell.read_aff(a.hunspell + ".aff")
    entries = list(hunspell.read_dic(a.hunspell + ".dic"))
    header = LICENCE + [f"Source revision: {a.source_rev}"]
    comment = "".join(f"# {line}\n" for line in header)

    pattern_flags = {side[1:] for p in patterns for side in p if side.startswith("/")}
    PART_FLAGS.update(JOINING | {FORCE_CAPITAL} | pattern_flags)
    relevant = PART_FLAGS | {flag for rule in rules for flag in rule}

    allowed = [e for e in entries if FORBIDDEN not in e.flags]
    forbidden = {e.word for e in entries if FORBIDDEN in e.flags}
    replaces, annotations = split_by_tag(affixes)
    lines, chained, spelled_out = [], set(), 0
    for entry in allowed:
        flags = "".join(new for flag in sorted(entry.flags) for new in replaces.get(flag, []))
        if not standalone(entry.word):
            continue
        if ONLY_IN_COMPOUND in entry.flags or entry.word in forbidden:
            continue
        built = {form for form, cont, _ in hunspell.forms(entry, affixes)
                 if standalone(form) and ONLY_IN_COMPOUND not in cont}
        # A suffix may allow a prefix of its own (mooi+ste, then aller+mooiste). Harper's format
        # has no such step, so the suffixed form becomes an entry with that prefix.
        for form, cont, _ in hunspell.forms(entry, affixes):
            further = "".join(new for flag in sorted(cont) for new in replaces.get(flag, []))
            if further and standalone(form):
                chained.add(f"{form}/{further}")
        if built & forbidden:
            # An affix would make a word OpenTaal forbids. Harper's format has no exceptions,
            # so the right forms are written out one by one.
            lines.extend(sorted(built - forbidden))
            spelled_out += 1
            continue
        lines.append(f"{entry.word}/{flags}" if flags else entry.word)
    lines.extend(sorted(chained))
    known = {e.word for e in allowed}
    supplement = read_supplement(os.path.join(a.out, "supplement.tsv"))
    for word in supplement:
        if word in known:
            print(f"note: '{word}' is an entry of the source now, its line can go",
                  file=sys.stderr)
        else:
            lines.append(word)

    def write(name, text):
        with open(os.path.join(a.out, name), "w", encoding="utf-8") as f:
            f.write(text)

    write("dictionary.dict", f"{len(lines)}\n{comment}" + "\n".join(lines) + "\n")
    write("annotations.json", json.dumps(
        {"#": header, "affixes": annotations, "properties": {}, "suggestions": hints},
        ensure_ascii=False, indent=1) + "\n")

    parts = compound_parts(allowed, affixes, relevant)
    write("compound_parts.tsv", comment + "# form<TAB>compound flags of nl.aff\n" + "".join(
        f"{form}\t{''.join(sorted(flags))}\n" for form, flags in sorted(parts.items())))
    write("compounds.json", json.dumps(
        {"#": header, "flags": sorted(relevant), "rules": rules, "forbidden_joints": patterns},
        ensure_ascii=False, indent=1) + "\n")

    for name, flag in (("forbidden.txt", FORBIDDEN), ("nosuggest.txt", NOSUGGEST)):
        words = sorted({e.word for e in entries if flag in e.flags})
        write(name, comment + "\n".join(words) + "\n")

    counts = Counter(flag for flags in parts.values() for flag in flags)
    print(f"entries: {len(lines):,} ({spelled_out:,} spelled out) · affix classes: {len(annotations)} · compound parts: "
          f"{len(parts):,} (begin {counts[BEGIN]:,}, middle {counts[MIDDLE]:,}, "
          f"end {counts[END]:,})", file=sys.stderr)


if __name__ == "__main__":
    main()
