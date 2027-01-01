#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""Plans, memorization, zakat ledger, prayer log, reminders, charity and mosque finder, safe_fetch."""

import json
import os
import sys
import tempfile
import threading
import time
import unittest
from datetime import date, datetime, timedelta, timezone
from http.server import BaseHTTPRequestHandler, HTTPServer
from unittest import mock

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import safe_fetch
from places import Places
from prayer_calc import WORLD_CITIES, PrayerCalculationEngine, calculate_zakat, hijri_month, hijri_to_gregorian, utc_offset
from prayer_log import PRAYERS, PrayerLog
from quran_study import QuranStudy
from reminders import ReminderService, watch
from services import QadaTracker
from store import Store
from zakat_ledger import GRAMS_PER_TROY_OUNCE, MissingPrice, ZakatLedger


class TempStore(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.path = os.path.join(self.tmp.name, "islamic.db")
        self.store = Store(self.path)


def serve(routes):
    """routes: path -> (status, headers, body). Returns (server, base url, list of requests)."""
    seen = []

    class H(BaseHTTPRequestHandler):
        def _answer(self):
            body = self.rfile.read(int(self.headers.get("Content-Length", 0)))
            seen.append((self.command, self.path, dict(self.headers), body))
            status, headers, out = routes.get(self.path.split("?")[0], (404, {}, b""))
            self.send_response(status)
            for k, v in headers.items():
                self.send_header(k, v)
            self.send_header("Content-Length", str(len(out)))
            self.end_headers()
            self.wfile.write(out)

        do_GET = do_POST = _answer

        def log_message(self, *a):
            pass

    server = HTTPServer(("127.0.0.1", 0), H)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return server, f"http://127.0.0.1:{server.server_address[1]}", seen


class TestQuranStudy(TempStore):
    def test_database_is_private(self):
        if os.name == "posix":
            self.assertEqual(os.stat(self.path).st_mode & 0o777, 0o600)

    def test_bookmarks_and_position_persist(self):
        study = QuranStudy(self.store)
        self.assertIsNone(study.position())
        mark = study.add_bookmark(2, 255, "daily", "before sleep")
        study.add_bookmark(2, 255, "daily", "changed")
        study.set_position(18, 10)
        again = QuranStudy(Store(self.path))
        self.assertEqual([(b["surah"], b["ayah"], b["note"]) for b in again.bookmarks()], [(2, 255, "changed")])
        self.assertEqual((again.position()["page"], again.position()["juz"]), (294, 15))
        self.assertTrue(again.delete_bookmark(mark["id"]))
        with self.assertRaises(ValueError):
            study.add_bookmark(1, 8)

    def test_khatm_plan_covers_the_whole_quran_once(self):
        study = QuranStudy(self.store)
        for unit, days in (("page", 30), ("page", 7), ("juz", 30), ("hizb", 11), ("quarter", 100), ("ayah", 365)):
            plan = study.create_plan(days, unit, start="2027-01-01")
            units = [u for d in plan["schedule"] for u in range(d["from_unit"], d["to_unit"] + 1)]
            self.assertEqual(units, list(range(1, plan["last_unit"] + 1)), (unit, days))
            self.assertEqual(plan["schedule"][0]["from"], "1:1")
            self.assertEqual(plan["schedule"][-1]["to"], "114:6")
            sizes = {d["to_unit"] - d["from_unit"] + 1 for d in plan["schedule"]}
            self.assertLessEqual(max(sizes) - min(sizes), 1)
        with self.assertRaises(ValueError):
            study.create_plan(31, "juz")

    def test_plan_progress(self):
        study = QuranStudy(self.store)
        pid = study.create_plan(30, "juz", start="2027-01-01")["id"]
        study.mark_day(pid, 1)
        study.mark_day(pid, 2)
        plan = study.plan(pid, "2027-01-05")
        self.assertEqual((plan["done_days"], plan["days_behind"], plan["today"]["day"], plan["next"]["day"]), (2, 2, 5, 3))
        self.assertEqual(plan["percent"], 6.7)
        self.assertEqual(study.mark_day(pid, 2, False)["done_days"], 1)
        for d in range(1, 31):
            study.mark_day(pid, d)
        self.assertTrue(study.plan(pid)["complete"])
        self.assertTrue(study.delete_plan(pid))
        with self.assertRaises(LookupError):
            study.plan(pid)

    def test_sm2_intervals(self):
        study = QuranStudy(self.store)
        self.assertEqual(study.memorize(112, 1, 4, "2027-01-01"), 4)
        self.assertEqual(study.memorize(112, 1, 4, "2027-01-01"), 0)
        self.assertEqual(len(study.due("2027-01-01")), 4)
        day, intervals = date(2027, 1, 1), []
        for _ in range(4):
            card = study.review(112, 1, 4, day.isoformat())
            intervals.append(card["interval_days"])
            day = date.fromisoformat(card["due"])
        self.assertEqual(intervals, [1, 6, 15, 38])  # SM-2 with ease 2.5 and quality 4
        lapsed = study.review(112, 1, 1, day.isoformat())
        self.assertEqual((lapsed["repetitions"], lapsed["interval_days"], lapsed["lapses"]), (0, 1, 1))
        for _ in range(12):
            lapsed = study.review(112, 1, 0, day.isoformat())
        self.assertEqual(lapsed["ease"], 1.3)
        stats = study.memorization_stats("2027-01-01")
        self.assertEqual((stats["ayahs"], stats["due"]), (4, 3))
        with self.assertRaises(ValueError):
            study.review(112, 1, 6)
        with self.assertRaises(LookupError):
            study.review(1, 1, 5)


class TestZakat(TempStore):
    def test_example_price_is_flagged(self):
        r = calculate_zakat(cash=10000)
        self.assertTrue(r["price_is_example"])
        self.assertIn("outdated", r["price_warning"])
        self.assertFalse(calculate_zakat(cash=10000, gold_price_per_gram=140)["price_is_example"])
        self.assertTrue(calculate_zakat(cash=1, silver_grams=5, gold_price_per_gram=140)["price_is_example"])
        for bad in ({"gold_price_per_gram": 0}, {"gold_price_per_gram": float("nan")}, {"cash": float("inf"), "gold_price_per_gram": 1}):
            with self.assertRaises(ValueError):
                calculate_zakat(**bad)

    def test_assessment_needs_a_price_and_a_rate(self):
        z = ZakatLedger(self.store)
        z.add_asset("cash", 1000, "USD")
        with self.assertRaises(MissingPrice):
            z.assess("USD")
        z.set_price("gold", 100, "USD")
        z.add_asset("cash", 50000, "EGP")
        with self.assertRaises(MissingPrice):
            z.assess("USD")

    def test_assets_in_several_currencies_and_karats(self):
        z, today = ZakatLedger(self.store), date.today().isoformat()
        z.set_price("gold", 100, "USD", today)
        z.set_price("silver", 1, "USD", today)
        z.set_rate("USD", "EGP", 50, today)
        z.add_asset("cash", 100000, "EGP")          # 2,000 USD
        z.add_asset("gold", 100, karat=21)          # 87.5 g pure = 8,750 USD
        z.add_asset("silver", 200)                  # 200 USD
        z.add_asset("trade_goods", 1050, "USD")
        z.add_asset("debt", 2000, "USD")
        r = z.assess("USD")
        self.assertAlmostEqual(r["net_wealth"], 10000)
        self.assertEqual((r["nisab"], r["zakat_due"], r["warnings"]), (8500.0, 250.0, []))
        self.assertAlmostEqual(z.assess("EGP")["zakat_due"], 12500)
        z.add_payment(2500, "EGP", today, "neighbour", "fuqara")
        after = z.assess("USD")
        self.assertEqual((after["paid_this_hijri_year"], after["remaining"]), (50.0, 200.0))
        self.assertEqual(len(ZakatLedger(Store(self.path)).payments()["payments"]), 1)
        with self.assertRaises(ValueError):
            z.add_payment(1, "USD", category="friends")

    def test_old_price_warns(self):
        z = ZakatLedger(self.store, max_age_days=7)
        z.set_price("gold", 100, "USD", (date.today() - timedelta(days=8)).isoformat())
        z.add_asset("cash", 20000, "USD", acquired_on=date.today().isoformat())
        r = z.assess("USD")
        self.assertTrue(r["prices"]["gold"]["stale"])
        self.assertTrue(any("8 days old" in w for w in r["warnings"]))
        self.assertEqual(len(r["hawl_pending"]), 1)
        z.set_price("gold", 101, "USD")
        self.assertFalse(z.price("gold", "USD")["stale"])
        with self.assertRaises(ValueError):
            z.set_price("gold", 1, "USD", (date.today() + timedelta(days=1)).isoformat())

    def test_refresh_from_a_user_configured_address(self):
        server, base, _ = serve({"/p": (200, {}, json.dumps({"rates": [{"xau": 3110.34768}]}).encode()), "/bad": (200, {}, b'{"rates": []}')})
        self.addCleanup(server.server_close)
        self.addCleanup(server.shutdown)
        z = ZakatLedger(self.store)
        p = z.refresh_price("gold", base + "/p", "rates.0.xau", "USD", "ounce")
        self.assertAlmostEqual(p["price_per_gram"], 3110.34768 / GRAMS_PER_TROY_OUNCE)
        self.assertEqual(p["as_of"], date.today().isoformat())
        with self.assertRaises(safe_fetch.FetchError):
            z.refresh_price("gold", base + "/bad", "rates.0.xau", "USD")


class TestPrayerLog(TempStore):
    def test_streaks_and_statistics(self):
        log, end = PrayerLog(self.store), date.today()
        for back in range(1, 6):
            for p in PRAYERS:
                log.log(p, "late" if back == 3 and p == "Fajr" else "on_time", (end - timedelta(days=back)).isoformat(), p == "Isha")
        log.log("Fajr", "on_time")  # today is still open
        s = log.stats(7)
        self.assertEqual((s["streak_prayed"], s["streak_on_time"], s["longest_prayed"]), (5, 2, 5))
        self.assertEqual((s["counts"], s["unlogged"], s["in_congregation"]), ({"on_time": 25, "late": 1, "missed": 0}, 9, 5))
        log.log("Dhuhr", "missed")
        self.assertEqual(log.stats(7)["streak_prayed"], 0)

    def test_missed_prayer_feeds_qada(self):
        qada = QadaTracker(os.path.join(self.tmp.name, "qada.db"))
        log = PrayerLog(self.store, qada)
        log.log("Asr", "missed")
        log.log("Asr", "missed")
        self.assertEqual(qada.get_summary()["Asr"], 1)
        log.log("Asr", "late")
        self.assertEqual(qada.get_summary()["Asr"], 0)
        for bad in (("Witr", "missed", None), ("Asr", "great", None), ("Asr", "on_time", "2999-01-01")):
            with self.assertRaises(ValueError):
                log.log(*bad)

    def test_status_from_the_clock(self):
        calc = PrayerCalculationEngine(30.0444, 31.2357, 2.0, quiet=True)
        t = calc.get_prayer_times(datetime(2027, 1, 10))
        at = lambda hhmm: datetime(2027, 1, 10, *map(int, hhmm.split(":")))
        self.assertEqual(PrayerLog.status_at("fajr", at(t["Fajr"]), calc), "on_time")
        self.assertEqual(PrayerLog.status_at("fajr", at(t["Shuruq"]), calc), "late")
        self.assertEqual(PrayerLog.status_at("isha", at("01:00"), calc), "on_time")
        with self.assertRaises(ValueError):
            PrayerLog.status_at("asr", at(t["Dhuhr"]), calc)


class TestReminders(TempStore):
    def test_summer_time(self):
        if utc_offset("Europe/London", date(2026, 7, 1), 99) == 99:
            self.skipTest("no time zone data on this machine")
        self.assertEqual(utc_offset("Europe/London", date(2026, 7, 1)), 1.0)
        self.assertEqual(utc_offset("Europe/London", date(2026, 1, 1)), 0.0)
        self.assertEqual(utc_offset("no/where", date(2026, 1, 1), 3.5), 3.5)
        self.assertTrue(all("zone" in c for c in WORLD_CITIES.values()))

    def _service(self, moment):
        self.now = moment
        return ReminderService(self.store, clock=lambda: self.now)

    def test_adhan_and_iqama_fire_once_through_notify_send(self):
        r = self._service(datetime(2027, 1, 10, tzinfo=timezone.utc))
        r.configure({"city": "makkah", "lang": "en"})
        adhan = next(x for x in r.plan(date(2027, 1, 10)) if x["key"] == "adhan:2027-01-10:Dhuhr")
        out = os.path.join(self.tmp.name, "calls")
        fake = os.path.join(self.tmp.name, "notify-send")
        with open(fake, "w") as f:
            f.write(f'#!/bin/sh\nprintf "%s|" "$@" >> "{out}"\n')
        os.chmod(fake, 0o755)
        with mock.patch.dict(os.environ, {"PATH": self.tmp.name + os.pathsep + os.environ["PATH"]}):
            self.now = datetime.fromisoformat(adhan["due_at"]) - timedelta(seconds=1)
            self.assertEqual(r.tick(), [])
            self.now += timedelta(seconds=30)
            fired = r.tick()
            self.assertEqual([(f["kind"], f["title"], f["delivered_by"]) for f in fired], [("adhan", "Time for Dhuhr", "notify-send")])
            self.assertEqual(r.tick(), [])
            self.assertEqual(ReminderService(Store(self.path), clock=lambda: self.now).tick(), [])  # after a restart too
            self.now += timedelta(minutes=15)
            self.assertEqual([f["kind"] for f in r.tick()], ["iqama"])
        with open(out) as f:
            self.assertIn("|--|Time for Dhuhr|", f.read())
        events = r.events()
        self.assertEqual([e["kind"] for e in events], ["adhan", "iqama"])
        self.assertEqual(r.events(after=events[0]["id"])[0]["kind"], "iqama")
        self.assertTrue(r.mark_seen(events[0]["id"]))

    def test_without_notify_send_the_event_is_still_recorded(self):
        r = self._service(datetime(2027, 1, 10, tzinfo=timezone.utc))
        self.now = datetime.fromisoformat(r.plan(date(2027, 1, 10))[0]["due_at"])
        with mock.patch("reminders.shutil.which", return_value=None):
            self.assertEqual(r.tick()[0]["delivered_by"], "event")

    def test_late_start_does_not_replay_the_day(self):
        r = self._service(datetime(2027, 1, 10, 21, 59, tzinfo=timezone.utc))
        self.assertEqual(r.tick(), [])

    def test_eid_and_ramadan(self):
        r = self._service(datetime(2027, 1, 1, tzinfo=timezone.utc))
        r.configure({"lang": "en"})
        eid = date(*hijri_to_gregorian(1448, 10, 1))
        eve = [x["title"] for x in r.plan(eid - timedelta(days=1)) if x["kind"] == "event"]
        morning = [x for x in r.plan(eid) if x["kind"] == "event"]
        self.assertEqual(eve, ["Eid al-Fitr is expected tomorrow"])
        self.assertEqual(morning[0]["title"], "Today is Eid al-Fitr")
        self.assertIn("moon sighting", morning[0]["body"])
        self.assertTrue(any("Ramadan" in x["title"] for x in r.plan(date(*hijri_to_gregorian(1448, 9, 1)))))

    def test_thread_runs_and_stops(self):
        r = self._service(datetime(2027, 1, 10, tzinfo=timezone.utc))
        self.now = datetime.fromisoformat(r.plan(date(2027, 1, 10))[0]["due_at"])
        with mock.patch("reminders.shutil.which", return_value=None):
            r.start(0.02)
            deadline = time.time() + 5
            while not r.events() and time.time() < deadline:
                time.sleep(0.02)
            self.assertTrue(r.running)
            r.stop()
        self.assertEqual(len(r.events()), 1)
        self.assertFalse(r.running)

    def test_settings_are_checked(self):
        r = self._service(datetime(2027, 1, 10, tzinfo=timezone.utc))
        for bad in ({"city": "atlantis"}, {"x": 1}, {"adhan": "yes"}, {"lat": 91}, {"before_minutes": 100}, {"iqama_minutes": {"Fajr": 900}}):
            with self.assertRaises(ValueError):
                r.configure(bad)
        r.configure({"lat": 59.91, "lon": 10.75, "zone": "Europe/Oslo", "before_minutes": 10, "iqama_minutes": {"Fajr": 30}})
        self.assertEqual(r.settings()["iqama_minutes"]["Isha"], 15)
        self.assertEqual(len(r.upcoming(50)) > 20, True)


class TestWatcher(unittest.TestCase):
    def test_session_watcher_shows_service_events(self):
        fresh = datetime.now(timezone.utc).isoformat()
        rows = [{"id": 1, "kind": "adhan", "title": "old", "body": "", "fired_at": "2020-01-01T00:00:00+00:00", "delivered_by": "event"},
                {"id": 2, "kind": "adhan", "title": "now", "body": "", "fired_at": fresh, "delivered_by": "event"},
                {"id": 3, "kind": "iqama", "title": "shown already", "body": "", "fired_at": fresh, "delivered_by": "notify-send"}]
        server, base, _ = serve({"/api/v1/reminders/events": (200, {}, json.dumps({"events": rows}).encode())})
        self.addCleanup(server.server_close)
        self.addCleanup(server.shutdown)
        with mock.patch.object(ReminderService, "deliver", return_value="notify-send") as deliver:
            self.assertEqual(watch(base, 0, rounds=1), 1)
        deliver.assert_called_once_with("now", "", True)


class TestHijriMonth(unittest.TestCase):
    def test_every_month_is_complete(self):
        previous = None
        for year in (1447, 1448, 1449):
            for month in range(1, 13):
                m = hijri_month(year, month)
                self.assertIn(m["length"], (29, 30))
                first = date.fromisoformat(m["days"][0]["gregorian"])
                if previous:
                    self.assertEqual(first - previous, timedelta(days=1))
                previous = date.fromisoformat(m["days"][-1]["gregorian"])
        self.assertEqual(hijri_month(1448, 10)["days"][0]["event_en"], "Eid al-Fitr")
        shifted = hijri_month(1448, 10, 1)["days"][0]["gregorian"]
        self.assertEqual(date.fromisoformat(shifted) - date.fromisoformat(hijri_month(1448, 10)["days"][0]["gregorian"]), timedelta(days=1))
        with self.assertRaises(ValueError):
            hijri_month(1448, 13)


class TestPlaces(TempStore):
    def test_charity_directory_holds_only_user_data(self):
        p = Places(self.store)
        self.assertEqual(p.charities()["total_in_directory"], 0)
        csv_text = ("name,country,city,lat,lon,url,causes,accepts_zakat\n"
                    "Example A,EG,Cairo,30.04,31.23,https://a.example,water;orphans,yes\n"
                    "Example B,UK,London,51.5,-0.12,https://b.example,food,no\n"
                    ",UK,,,,,,\nBad,UK,,999,0,,,\nScript,UK,,,,javascript:alert(1),,\n")
        r = p.import_charities(csv_text, "csv", "test list")
        self.assertEqual((r["imported"], r["rejected_count"]), (2, 3))
        self.assertEqual([c["name"] for c in p.charities(zakat_only=True)["charities"]], ["Example A"])
        self.assertEqual([c["name"] for c in p.charities(cause="food")["charities"]], ["Example B"])
        near = p.charities(lat=51, lon=0)["charities"]
        self.assertEqual((near[0]["name"], near[0]["source"]), ("Example B", "test list"))
        with self.assertRaises(ValueError):
            p.import_charities("[]", "json", "")

    def test_mosques_from_a_map_server(self):
        answer = {"elements": [
            {"type": "node", "id": 1, "lat": 30.0, "lon": 31.0, "tags": {"amenity": "place_of_worship", "religion": "muslim", "name": "Test Mosque"}},
            {"type": "way", "id": 2, "center": {"lat": 30.001, "lon": 31.0}, "tags": {"amenity": "place_of_worship", "religion": "muslim"}},
            {"type": "node", "id": 3, "lat": 30.0, "lon": 31.0, "tags": {"amenity": "cafe"}}]}
        server, base, seen = serve({"/api": (200, {}, json.dumps(answer).encode())})
        self.addCleanup(server.server_close)
        self.addCleanup(server.shutdown)
        p = Places(self.store)
        for _ in range(2):
            self.assertEqual(p.fetch_mosques(30.00049, 31.0001, 3000, base + "/api")["stored"], 2)
        self.assertIn(b"3000%2C30.0%2C31.0", seen[0][3])  # only a rounded position leaves the machine
        near = p.nearest_mosques(30.0, 31.0, 3)
        self.assertEqual([m["name"] for m in near[:2]], ["Test Mosque", "Mosque (no name recorded)"])
        self.assertEqual(near[0]["license"], "ODbL")
        self.assertEqual(near[2]["source"], "built-in")


class TestSafeFetch(unittest.TestCase):
    def test_private_and_odd_addresses_are_refused(self):
        for url in ("file:///etc/passwd", "ftp://example.com/", "http://127.0.0.1:1/", "http://localhost:1/", "http://[::1]/", "http://10.0.0.1/",
                    "http://169.254.169.254/latest/meta-data", "http://0.0.0.0/", "http://user:pw@example.com/", "http://[::ffff:127.0.0.1]/", "gopher://x", ""):
            with self.assertRaises(safe_fetch.FetchError, msg=url):
                safe_fetch.request(url, timeout=1)

    def test_configured_host_redirects_and_size(self):
        other, other_base, other_seen = serve({"/secret": (200, {}, b"internal")})
        server, base, seen = serve({"/ok": (200, {}, b"hello"), "/hop": (302, {"Location": "/ok"}, b""), "/out": (302, {"Location": other_base + "/secret"}, b""),
                                    "/file": (302, {"Location": "file:///etc/passwd"}, b""), "/loop": (302, {"Location": "/loop"}, b"")})
        for s in (other, server):
            self.addCleanup(s.server_close)
            self.addCleanup(s.shutdown)
        mine = [safe_fetch.origin(base)]
        self.assertEqual(safe_fetch.request(base + "/hop", configured=mine)[2], b"hello")
        for path in ("/out", "/file", "/loop"):
            with self.assertRaises(safe_fetch.FetchError):
                safe_fetch.request(base + path, configured=mine)
        self.assertEqual(other_seen, [])  # the redirect to another private port was never followed
        with self.assertRaises(safe_fetch.FetchError):
            safe_fetch.request(base + "/ok", configured=mine, max_bytes=3)
        # a token is not carried to a second host, even when both are configured
        safe_fetch.request(base + "/out", configured=mine + [safe_fetch.origin(other_base)], headers={"Authorization": "Bearer t"})
        self.assertNotIn("Authorization", other_seen[0][2])
        self.assertEqual(seen[-1][2]["Authorization"], "Bearer t")


if __name__ == "__main__":
    unittest.main()
