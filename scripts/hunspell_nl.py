# SPDX-License-Identifier: Apache-2.0
"""hunspell_nl.py — read OpenTaal's nl.aff and nl.dic.

Only what the Dutch dictionary uses is understood: two-character flags (`FLAG long`), affix
rules with continuation flags, COMPOUNDRULE and CHECKCOMPOUNDPATTERN.

OpenTaal writes the Dutch digraph ij as the single character ĳ (U+0133), and hunspell turns the
`ij` people type into it (ICONV). Harper has no such step, so every string is given back with
the two letters `ij`.
"""
import re
from collections import namedtuple

Rule = namedtuple("Rule", "remove add condition cont tags")
Affix = namedtuple("Affix", "flag kind cross rules")
Entry = namedtuple("Entry", "word flags")

TAG_RE = re.compile(r"\bts:(\S+)")


def plain_ij(text):
    return text.replace("ĳ", "ij").replace("Ĳ", "IJ")


def split_flags(text):
    """`FLAG long`: every flag is two characters."""
    return [text[i:i + 2] for i in range(0, len(text), 2)]


def read_aff(path):
    """(affixes by flag, compound rules, compound patterns, suggestion hints)."""
    affixes, rules, patterns = {}, [], []
    hints = {"rep": [], "map": [], "key": [], "try": ""}
    with open(path, encoding="utf-8") as f:
        for raw in f:
            line = raw.rstrip("\n")
            parts = re.split(r"\s#", line, maxsplit=1)[0].split()
            if not parts or line.startswith("#"):
                continue
            key = parts[0]
            if key in ("SFX", "PFX"):
                flag = parts[1]
                if flag not in affixes:
                    affixes[flag] = Affix(flag, "suffix" if key == "SFX" else "prefix",
                                          parts[2] == "Y", [])
                    continue
                add, _, cont = parts[3].partition("/")
                has_condition = len(parts) > 4 and not parts[4].startswith("ts:")
                affixes[flag].rules.append(Rule(
                    "" if parts[2] == "0" else plain_ij(parts[2]),
                    "" if add == "0" else plain_ij(add),
                    parts[4] if has_condition else ".",
                    frozenset(split_flags(cont)),
                    tuple(TAG_RE.findall(line))))
            elif key == "COMPOUNDRULE" and parts[1].startswith("("):
                rules.append(re.findall(r"\((..)\)", parts[1]))
            elif key == "CHECKCOMPOUNDPATTERN" and len(parts) >= 3:
                patterns.append([plain_ij(p) for p in parts[1:3]])
            elif key == "REP" and len(parts) >= 3:
                hints["rep"].append([plain_ij(parts[1]), plain_ij(parts[2])])
            elif key == "MAP" and not parts[1].isdigit():
                hints["map"].append(list(parts[1]))
            elif key == "KEY":
                hints["key"] = [row for row in parts[1].split("|") if row]
            elif key == "TRY":
                hints["try"] = parts[1]
    return affixes, rules, patterns, hints


def read_dic(path):
    """Every entry with its flags; `ij` written as two letters."""
    with open(path, encoding="utf-8") as f:
        lines = f.read().splitlines()
    for line in lines[1:]:                    # the first line is the entry count
        line = line.split("\t")[0].rstrip()
        if not line:
            continue
        word, *flags = re.split(r"(?<!\\)/", line, maxsplit=1)
        yield Entry(plain_ij(word.replace("\\/", "/")),
                    frozenset(split_flags(flags[0])) if flags else frozenset())


def matches(rule, kind, word):
    if kind == "suffix":
        return word.endswith(rule.remove) and (
            rule.condition == "." or re.search(f"(?:{rule.condition})$", word) is not None)
    return word.startswith(rule.remove) and (
        rule.condition == "." or re.match(rule.condition, word) is not None)


def apply(rule, kind, word):
    if kind == "suffix":
        return word[:len(word) - len(rule.remove)] + rule.add
    return rule.add + word[len(rule.remove):]


def forms(entry, affixes):
    """(form, continuation flags, is affixed) for the entry and everything built from it."""
    out = [(entry.word, frozenset(), False)]
    crossing = [(entry.word, frozenset())]
    for flag in sorted(entry.flags & affixes.keys()):
        affix = affixes[flag]
        if affix.kind != "suffix":
            continue
        for rule in affix.rules:
            if matches(rule, "suffix", entry.word):
                form = apply(rule, "suffix", entry.word)
                out.append((form, rule.cont, True))
                if affix.cross:
                    crossing.append((form, rule.cont))
    for flag in sorted(entry.flags & affixes.keys()):
        affix = affixes[flag]
        if affix.kind != "prefix":
            continue
        for base, cont in crossing if affix.cross else crossing[:1]:
            for rule in affix.rules:
                if matches(rule, "prefix", base):
                    out.append((apply(rule, "prefix", base), cont | rule.cont, True))
    return out
