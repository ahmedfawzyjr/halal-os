#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""The vendored Quran, tafsir, tajweed and hadith files, and the search over them."""

import importlib.util
import os
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import hadith_store
import quran_text
from quran_hadith import QURAN_SURAHS, SURAH_VERSES
from services import QURAN_AJZAA
from store import Store

spec = importlib.util.spec_from_file_location("vendor_quran", os.path.join(os.path.dirname(HERE), "tools", "vendor_quran.py"))
vendor_quran = importlib.util.module_from_spec(spec)
spec.loader.exec_module(vendor_quran)


class TestVendoredFiles(unittest.TestCase):
    def test_checksums_and_counts(self):
        self.assertEqual(vendor_quran.check(), [])

    def test_full_quran_114_surahs_6236_verses(self):
        for lang in ("ar",) + quran_text.LANGUAGES:
            surahs = quran_text._load(f"quran/{lang}.json")["surahs"]
            self.assertEqual([len(s) for s in surahs], [s["verses"] for s in QURAN_SURAHS], lang)
            self.assertEqual(sum(map(len, surahs)), 6236)
            self.assertTrue(all(v.strip() for s in surahs for v in s))

    def test_two_arabic_editions_agree(self):
        report = quran_text._load("manifest.json")["report"]["cross_check"]
        self.assertEqual(report["letter_differences"], [])
        self.assertEqual(report["identical_after_normalisation"] + len(report["sign_or_spacing_differences"]), 6236)
        self.assertLessEqual(len(report["sign_or_spacing_differences"]), 7)

    def test_surah_samples_come_from_the_verified_text(self):
        self.assertEqual(SURAH_VERSES[2][0]["ar"], quran_text.ayah(2, 255)["ar"])
        self.assertEqual([v["ayah"] for v in SURAH_VERSES[1]], list(range(1, 8)))

    def test_notice_names_every_file(self):
        with open(os.path.join(quran_text.DATA_DIR, "NOTICE.md"), encoding="utf-8") as f:
            notice = f.read()
        for name in quran_text._load("manifest.json")["files"]:
            self.assertIn(name, notice)

    def test_vendor_tool_refuses_a_changed_download(self):
        real = vendor_quran.fetch
        vendor_quran.fetch = lambda url: b"tampered"
        try:
            with self.assertRaises(SystemExit):
                vendor_quran.npm_files("@quran.ws/text", ["data/hafs.json"])
            with self.assertRaises(SystemExit):
                vendor_quran.fetch_sha256(*vendor_quran.TAJWEED_EDITION)
        finally:
            vendor_quran.fetch = real


class TestQuranText(unittest.TestCase):
    def test_structure(self):
        self.assertEqual([quran_text.unit_range("juz", j["juz"]) for j in QURAN_AJZAA],
                         [(quran_text.to_index(*j["start"]), quran_text.to_index(*j["end"])) for j in QURAN_AJZAA])
        covered = [i for p in range(1, 605) for i in range(quran_text.unit_range("page", p)[0], quran_text.unit_range("page", p)[1] + 1)]
        self.assertEqual(sorted(set(covered)), list(range(6236)))
        for i in (0, 6, 7, 292, 6235):
            self.assertEqual(quran_text.to_index(*quran_text.from_index(i)), i)
        self.assertEqual(quran_text.ayah(2, 255)["page"], 42)
        self.assertTrue(quran_text.ayah(32, 15)["sajda"])

    def test_surah_basmala_and_attribution(self):
        s = quran_text.surah(112, "en,fr,id,ur")
        self.assertEqual(s["count"], 4)
        self.assertEqual(s["basmala"], quran_text.ayah(1, 1)["ar"])
        self.assertIsNone(quran_text.surah(9)["basmala"])
        self.assertIsNone(quran_text.surah(1)["basmala"])
        self.assertIn("QuranEnc.com", s["attribution"]["en"])
        self.assertIn("v1.1.2", s["attribution"]["en"])
        self.assertEqual(set(s["ayahs"][0]["tr"]), {"en", "fr", "id", "ur"})

    def test_bad_references(self):
        for args in ((0, 1), (115, 1), (1, 8), (2, 0)):
            with self.assertRaises(ValueError):
                quran_text.ayah(*args)
        with self.assertRaises(ValueError):
            quran_text.ayah(1, 1, "de")

    def test_arabic_search_ignores_diacritics_and_spelling(self):
        for query in ("الصراط المستقيم", "ٱلصِّرَٰطَ ٱلۡمُسۡتَقِيمَ"):
            keys = [r["key"] for r in quran_text.search(query)["results"]]
            self.assertIn("1:6", keys)
        self.assertEqual(quran_text.search("قل هو الله أحد")["results"][0]["key"], "112:1")
        self.assertEqual(quran_text.search("السماوات", "ar")["results"][0]["matched_lang"], "ar")
        self.assertEqual(sum(r["score"] >= 80 for r in quran_text.search("يا أيها الذين آمنوا", "ar", 200)["results"]), 89)
        # a verse whose plain spelling is missing in the source is still found
        self.assertIn("43:18", [r["key"] for r in quran_text.search("في الحلية وهو في الخصام", "ar")["results"]])

    def test_translation_search(self):
        self.assertIn("2:153", [r["key"] for r in quran_text.search("Allah is with the patient", "en")["results"]])
        self.assertIn("1:1", [r["key"] for r in quran_text.search("misericordieux", "fr")["results"]])
        self.assertTrue(quran_text.search("zzzz", "en")["total"] == 0)
        self.assertEqual(quran_text.search("")["total"], 0)
        page2 = quran_text.search("Allah", "en", limit=5, offset=5)
        self.assertEqual(page2["count"], 5)
        self.assertNotEqual(page2["results"][0]["key"], quran_text.search("Allah", "en", limit=5)["results"][0]["key"])
        with self.assertRaises(ValueError):
            quran_text.search("x" * 301)

    def test_tafsir(self):
        t = quran_text.tafsir(112, 1)
        self.assertTrue(t["own_entry"])
        self.assertIn("الجلالين", t["name"])
        joined = quran_text.tafsir(2, 82)
        self.assertFalse(joined["own_entry"])
        self.assertEqual(joined["commented_at"], "2:81")
        self.assertTrue(joined["text"])

    def test_tajweed_offsets_point_at_the_right_letters(self):
        t = quran_text.tajweed(112, 1)
        qalqala = [s for s in t["spans"] if s["topic"] == "qalqalah"]
        self.assertTrue(qalqala and qalqala[0]["text"].startswith("د"))
        text = quran_text._load("quran/ar.json")["surahs"]
        for key, spans in quran_text._load("quran/tajweed.json.gz")["spans"].items():
            s, a = map(int, key.split(":"))
            for start, end, _ in spans:
                self.assertTrue(0 <= start < end <= len(text[s - 1][a - 1]), key)

    def test_words_with_and_without_the_optional_morphology(self):
        plain = quran_text.words(1, 2)
        self.assertEqual([w["plain"] for w in plain["words"]], ["الحمد", "لله", "رب", "العالمين"])
        self.assertFalse(plain["morphology"])
        self.assertFalse(plain["glosses"])
        with tempfile.TemporaryDirectory() as td:
            path = os.path.join(td, "m.txt")
            with open(path, "w", encoding="utf-8") as f:
                f.write("1:3:1:1\tٱل\tP\tDET|PREF|LEM:ال\n1:3:1:2\tرَّحْمَٰنِ\tN\tROOT:رحم|LEM:رَحْمٰن|MS|GEN|ADJ\n"
                        "1:3:2:1\tٱل\tP\tDET|PREF|LEM:ال\n1:3:2:2\tرَّحِيمِ\tN\tROOT:رحم|LEM:رَحِيم|MS|GEN|ADJ\n")
            w = quran_text.words(1, 3, path)
            self.assertTrue(w["morphology"])
            self.assertEqual([(x["root"], x["pos"]) for x in w["words"]], [("رحم", "noun")] * 2)
            self.assertFalse(quran_text.words(1, 2, path)["morphology"])


class TestHadithStore(unittest.TestCase):
    def test_collections(self):
        got = {c["id"]: c["count"] for c in hadith_store.collections()}
        self.assertEqual(got, {"curated": 60, "bukhari": 7580, "muslim": 7360})

    def test_search_get_browse(self):
        r = hadith_store.search("انما الاعمال بالنيات", "bukhari")
        self.assertEqual(r["results"][0]["number"], 1)
        self.assertEqual(r["results"][0]["section"], "Revelation")
        self.assertGreater(hadith_store.search("patience")["total"], 0)
        self.assertEqual(hadith_store.browse("muslim", 7359)["hadiths"][0]["collection"], "muslim")
        with self.assertRaises(LookupError):
            hadith_store.get("bukhari", 999999)
        with self.assertRaises(ValueError):
            hadith_store.get("unknown", 1)

    def test_daily_hadith_cycles_without_repeats(self):
        ids = [hadith_store.daily(f"2027-01-{d:02d}")["number"] for d in range(1, 32)]
        self.assertEqual(len(set(ids)), 31)
        self.assertEqual(hadith_store.daily("2027-01-05"), hadith_store.daily("2027-01-05"))

    def test_bookmarks_persist(self):
        with tempfile.TemporaryDirectory() as td:
            path = os.path.join(td, "i.db")
            marks = hadith_store.HadithBookmarks(Store(path))
            marks.add("bukhari", 1, "intention")
            marks.add("curated", 5)
            marks.add("bukhari", 1, "changed")
            again = hadith_store.HadithBookmarks(Store(path)).all()
            self.assertEqual({(m["collection"], m["number"], m["note"]) for m in again}, {("bukhari", 1, "changed"), ("curated", 5, "")})
            self.assertTrue(marks.delete("bukhari", 1))
            self.assertFalse(marks.delete("bukhari", 1))


if __name__ == "__main__":
    unittest.main()
