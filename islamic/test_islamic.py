#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""Comprehensive unit tests for Halal OS Islamic Services Engine."""

import os
import sys
import unittest
from datetime import date, datetime

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from prayer_calc import (
    CALCULATION_METHODS,
    PrayerCalculationEngine,
    calculate_zakat,
    days_until_ramadan,
    get_islamic_events,
    gregorian_to_hijri,
    hijri_to_gregorian,
)
from quran_hadith import (
    HADITH_CORPUS,
    QURAN_SURAHS,
    get_surah,
    normalize_arabic,
    search_hadith,
    search_quran,
)


def _to_minutes(hhmm: str) -> int:
    h, m = map(int, hhmm.split(":"))
    return h * 60 + m


class TestIslamicPrayerEngine(unittest.TestCase):
    def test_cairo_winter_vs_summer_accuracy(self):
        calc = PrayerCalculationEngine(30.0444, 31.2357, 2.0, method="egyptian", quiet=True)
        winter = calc.get_prayer_times(datetime(2026, 12, 26))
        summer = calc.get_prayer_times(datetime(2026, 6, 21))

        # Verify winter Cairo times within tight astronomical bounds
        self.assertAlmostEqual(_to_minutes(winter["Fajr"]), _to_minutes("05:17"), delta=6)
        self.assertAlmostEqual(_to_minutes(winter["Shuruq"]), _to_minutes("06:49"), delta=6)
        self.assertAlmostEqual(_to_minutes(winter["Dhuhr"]), _to_minutes("11:55"), delta=6)
        self.assertAlmostEqual(_to_minutes(winter["Maghrib"]), _to_minutes("17:02"), delta=6)
        self.assertAlmostEqual(_to_minutes(winter["Isha"]), _to_minutes("18:24"), delta=6)

        # Verify seasonal difference (Cairo summer UTC+2 standard time)
        self.assertLess(_to_minutes(summer["Fajr"]), _to_minutes(winter["Fajr"]) - 100)
        self.assertGreater(_to_minutes(summer["Maghrib"]), _to_minutes(winter["Maghrib"]) + 100)

        # Strict chronological order for both dates
        for schedule in (winter, summer):
            vals = [_to_minutes(schedule[k]) for k in ("Fajr", "Shuruq", "Dhuhr", "Asr", "Maghrib", "Isha")]
            self.assertEqual(vals, sorted(vals), f"Out of order schedule: {schedule}")

    def test_all_12_calculation_methods(self):
        self.assertGreaterEqual(len(CALCULATION_METHODS), 12)
        for method in CALCULATION_METHODS:
            calc = PrayerCalculationEngine(30.0444, 31.2357, 2.0, method=method, quiet=True)
            schedule = calc.get_prayer_times(datetime(2026, 3, 21))
            vals = [_to_minutes(schedule[k]) for k in ("Fajr", "Shuruq", "Dhuhr", "Asr", "Maghrib", "Isha")]
            self.assertEqual(vals, sorted(vals), f"Method {method} out of order: {schedule}")

    def test_hanafi_asr_later_than_shafi(self):
        shafi = PrayerCalculationEngine(30.0444, 31.2357, 2.0, method="egyptian", asr_juristic="shafi", quiet=True)
        hanafi = PrayerCalculationEngine(30.0444, 31.2357, 2.0, method="egyptian", asr_juristic="hanafi", quiet=True)
        s = shafi.get_prayer_times(datetime(2026, 6, 21))
        h = hanafi.get_prayer_times(datetime(2026, 6, 21))
        self.assertGreater(_to_minutes(h["Asr"]), _to_minutes(s["Asr"]) + 30)

    def test_high_latitude_oslo_summer_no_nan(self):
        oslo = PrayerCalculationEngine(59.9139, 10.7522, 1.0, method="mwl", quiet=True)
        schedule = oslo.get_prayer_times(datetime(2026, 6, 21))
        for k, v in schedule.items():
            self.assertRegex(v, r"^\d{2}:\d{2}$", f"Invalid time for {k}: {v}")
        vals = [_to_minutes(schedule[k]) for k in ("Fajr", "Shuruq", "Dhuhr", "Asr", "Maghrib", "Isha")]
        self.assertEqual(vals, sorted(vals), f"Oslo summer schedule out of order: {schedule}")

    def test_qibla_bearing_and_distance_global_cities(self):
        cases = [
            (30.0444, 31.2357, 136.14, 1280),   # Cairo
            (51.5074, -0.1278, 118.99, 4795),   # London
            (40.7128, -74.0060, 58.48, 10305),  # New York
            (35.6762, 139.6503, 293.0, 9490),   # Tokyo
            (-6.2088, 106.8456, 295.15, 7915),  # Jakarta
            (25.2048, 55.2708, 258.4, 1645),    # Dubai
        ]
        for lat, lon, expected_bearing, expected_dist in cases:
            calc = PrayerCalculationEngine(lat, lon, 0.0, quiet=True)
            self.assertAlmostEqual(calc.get_qibla_direction(), expected_bearing, delta=1.5)
            self.assertAlmostEqual(calc.get_qibla_distance_km(), expected_dist, delta=120)

    def test_next_prayer_countdown(self):
        calc = PrayerCalculationEngine(30.0444, 31.2357, 2.0, quiet=True)
        nxt = calc.get_next_prayer(datetime(2026, 12, 26, 10, 0))
        self.assertEqual(nxt["name"], "Dhuhr")
        self.assertGreater(nxt["minutes_remaining"], 60)

        late = calc.get_next_prayer(datetime(2026, 12, 26, 23, 30))
        self.assertEqual(late["name"], "Fajr")
        self.assertGreater(late["minutes_remaining"], 200)

    def test_hijri_conversion_roundtrip_and_events(self):
        for gdate in [(2026, 12, 26), (2026, 3, 20), (2025, 1, 1), (2024, 6, 16)]:
            h = gregorian_to_hijri(*gdate)
            self.assertGreaterEqual(h["month"], 1)
            self.assertLessEqual(h["month"], 12)
            self.assertGreaterEqual(h["day"], 1)
            self.assertLessEqual(h["day"], 30)
            g_back = hijri_to_gregorian(h["year"], h["month"], h["day"])
            self.assertEqual(g_back, gdate)

        ramadan = days_until_ramadan(date(2026, 12, 26))
        self.assertIn("days_remaining", ramadan)
        self.assertGreaterEqual(ramadan["days_remaining"], 0)

        events = get_islamic_events(1447)
        self.assertEqual(len(events), 7)

    def test_zakat_calculations(self):
        res_gold = calculate_zakat(cash=10000, gold_price_per_gram=75.0, standard="gold")
        self.assertTrue(res_gold["is_eligible"])
        self.assertEqual(res_gold["nisab"], 6375.0)
        self.assertEqual(res_gold["zakat_due"], 250.0)

        res_below = calculate_zakat(cash=10000, short_term_debts=5000, gold_price_per_gram=75.0, standard="gold")
        self.assertFalse(res_below["is_eligible"])
        self.assertEqual(res_below["zakat_due"], 0.0)

        res_silver = calculate_zakat(cash=1000, silver_price_per_gram=0.95, standard="silver")
        self.assertTrue(res_silver["is_eligible"])
        self.assertEqual(res_silver["zakat_due"], 25.0)


class TestQuranHadithCorpus(unittest.TestCase):
    def test_all_114_surahs_present(self):
        self.assertEqual(len(QURAN_SURAHS), 114)
        ids = [s["id"] for s in QURAN_SURAHS]
        self.assertEqual(ids, list(range(1, 115)))
        fatiha = get_surah(1)
        self.assertEqual(fatiha["verses"], 7)
        self.assertEqual(len(fatiha["sample_verses"]), 7)

    def test_hadith_corpus_size_and_fields(self):
        self.assertGreaterEqual(len(HADITH_CORPUS), 30)
        for h in HADITH_CORPUS:
            for field in ("title", "ar", "en", "book", "ref", "grade"):
                self.assertTrue(h.get(field), f"Missing {field} in Hadith {h.get('id')}")

    def test_diacritic_insensitive_arabic_search(self):
        self.assertEqual(normalize_arabic("الإِخْلَاص"), normalize_arabic("الاخلاص"))
        quran_hits = search_quran("الاخلاص")
        self.assertTrue(any(s["id"] == 112 for s in quran_hits))

        quran_en = search_quran("Fatiha")
        self.assertEqual(quran_en[0]["id"], 1)

        hadith_hits = search_hadith("الاعمال بالنيات")
        self.assertGreater(len(hadith_hits), 0)
        self.assertEqual(hadith_hits[0]["id"], 1)

    def test_60_hadiths_30_juz_mosques_qada_and_ics(self):
        import tempfile
        from services import QURAN_AJZAA, QadaTracker, export_prayer_ics, find_nearest_mosques

        self.assertEqual(len(HADITH_CORPUS), 60)
        books = {h["book"] for h in HADITH_CORPUS}
        self.assertIn("Sunan an-Nasa'i", books)
        self.assertIn("Sahih al-Bukhari", books)
        self.assertIn("Sahih Muslim", books)
        self.assertEqual(len(QURAN_AJZAA), 30)

        nearest = find_nearest_mosques(30.0444, 31.2357, limit=3)
        self.assertEqual(len(nearest), 3)
        self.assertEqual(nearest[0]["city"], "Cairo")

        with tempfile.TemporaryDirectory() as td:
            tracker = QadaTracker(os.path.join(td, "qada.db"))
            tracker.log_missed("Fajr", 3)
            tracker.log_completed("Fajr", 1)
            self.assertEqual(tracker.get_summary()["Fajr"], 2)

        ics = export_prayer_ics("cairo", days=2, start_date=datetime(2026, 12, 26))
        self.assertIn("BEGIN:VCALENDAR", ics)
        self.assertIn("SUMMARY:Fajr Prayer", ics)
        self.assertEqual(ics.count("BEGIN:VEVENT"), 10)


if __name__ == "__main__":
    unittest.main()
