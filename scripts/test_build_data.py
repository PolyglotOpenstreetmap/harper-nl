#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Tests of the translation from OpenTaal's hunspell files, on a dictionary of a few words."""
import json
import os
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import hunspell_nl  # noqa: E402
from expand import expand_word, load_affixes, parse_word_list  # noqa: E402

UPSTREAM = os.path.join(HERE, "..", "upstream", "opentaal-hunspell", "nl")

AFF = """\
SET UTF-8
FLAG long
TRY en
REP 1
REP ei ĳ
SFX Aa Y 2
SFX Aa 0 en [^e]
SFX Aa 0 n e
PFX Bb Y 1
PFX Bb 0 ge .
SFX Dd N 1
SFX Dd 0 je/Zz .
"""


def words(text):
    return {form for form in text.split()}


class Reader(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)

    def write(self, name, text):
        path = os.path.join(self.dir.name, name)
        with open(path, "w", encoding="utf-8") as f:
            f.write(text)
        return path

    def forms(self, dic):
        affixes, *_ = hunspell_nl.read_aff(self.write("nl.aff", AFF))
        entries = hunspell_nl.read_dic(self.write("nl.dic", dic))
        return [{f for f, _, _ in hunspell_nl.forms(e, affixes)} for e in entries]

    def test_conditions(self):
        self.assertEqual(self.forms("2\nboek/Aa\nkade/Aa\n"),
                         [words("boek boeken"), words("kade kaden")])

    def test_prefix_and_suffix_cross_only_when_both_allow_it(self):
        self.assertEqual(self.forms("1\nwerk/AaBb\n"),
                         [words("werk werken gewerk gewerken")])
        self.assertEqual(self.forms("1\nwerk/BbDd\n"),
                         [words("werk werkje gewerk")])

    def test_the_ligature_ij_becomes_two_letters(self):
        self.assertEqual(self.forms("1\nĳs\n"), [words("ijs")])
        *_, hints = hunspell_nl.read_aff(self.write("nl.aff", AFF))
        self.assertEqual(hints["rep"], [["ei", "ij"]])

    def test_continuation_flags_come_with_the_form(self):
        affixes, *_ = hunspell_nl.read_aff(self.write("nl.aff", AFF))
        [entry] = hunspell_nl.read_dic(self.write("nl.dic", "1\nboek/Dd\n"))
        cont = {f: c for f, c, _ in hunspell_nl.forms(entry, affixes)}
        self.assertEqual(cont, {"boek": frozenset(), "boekje": frozenset({"Zz"})})


class CommittedData(unittest.TestCase):
    """The data in the repository hold what the plugin relies on."""

    @classmethod
    def setUpClass(cls):
        data = os.path.join(HERE, "..", "data")
        affixes, _ = load_affixes(os.path.join(data, "annotations.json"))
        cls.forms = {f for w, flags in parse_word_list(os.path.join(data, "dictionary.dict"))
                     for f in expand_word(w, flags, affixes)}
        with open(os.path.join(data, "forbidden.txt"), encoding="utf-8") as f:
            cls.forbidden = {w for w in f.read().split("\n") if w and not w.startswith("#")}
        with open(os.path.join(data, "compounds.json"), encoding="utf-8") as f:
            cls.compounds = json.load(f)

    def test_words(self):
        for word in ("huis", "huizen", "huisje", "gewerkt", "auto's", "ijs", "IJsland",
                     "ideeën", "allermooiste"):
            self.assertIn(word, self.forms)

    def test_no_ligature(self):
        self.assertFalse([f for f in self.forms if "ĳ" in f or "Ĳ" in f])

    def test_no_form_is_forbidden(self):
        self.assertEqual(self.forms & self.forbidden, set())

    def test_every_compound_flag_is_named(self):
        self.assertTrue({"Ca", "Cb", "Cc"} <= set(self.compounds["flags"]))


@unittest.skipUnless(os.path.exists(UPSTREAM + ".dic"), "run `make fetch` first")
class Rebuild(unittest.TestCase):
    def test_two_builds_are_the_same(self):
        with tempfile.TemporaryDirectory() as one, tempfile.TemporaryDirectory() as two:
            for out in (one, two):
                subprocess.run([sys.executable, os.path.join(HERE, "build_data.py"), UPSTREAM,
                                "-o", out], check=True, capture_output=True)
            names = sorted(os.listdir(one))
            self.assertEqual(names, sorted(os.listdir(two)))
            self.assertIn("dictionary.dict", names)
            for name in names:
                with open(os.path.join(one, name), "rb") as a, \
                        open(os.path.join(two, name), "rb") as b:
                    self.assertEqual(a.read(), b.read(), name)


if __name__ == "__main__":
    unittest.main()
