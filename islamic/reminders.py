#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
Adhan, iqama, Ramadan and Eid notifications.

ReminderService runs in a thread. When a reminder is due it calls notify-send
(when installed) and always stores an event, which the API hands to the shell.
"""

import argparse
import json
import shutil
import subprocess
import threading
import time
import urllib.request
from datetime import date, datetime, timedelta, timezone
from typing import Callable, Dict, List, Optional

from prayer_calc import WORLD_CITIES, PrayerCalculationEngine, gregorian_to_hijri, utc_offset
from store import Store

PRAYERS = ("Fajr", "Dhuhr", "Asr", "Maghrib", "Isha")
AR = {"Fajr": "الفجر", "Dhuhr": "الظهر", "Asr": "العصر", "Maghrib": "المغرب", "Isha": "العشاء"}
DEFAULTS: Dict[str, object] = {
    "enabled": True, "lang": "ar", "city": "cairo", "lat": None, "lon": None, "zone": None, "tz": None,
    "method": None, "asr": "shafi", "adhan": True, "iqama": True, "before_minutes": 0, "events": True, "voice": False,
    "iqama_minutes": {"Fajr": 20, "Dhuhr": 15, "Asr": 15, "Maghrib": 5, "Isha": 15},
}
# Hijri (month, day) -> English and Arabic. The Hijri date is tabular: the sighting can differ by a day.
HIJRI_EVENTS = {
    (9, 1): ("Ramadan", "رمضان"), (10, 1): ("Eid al-Fitr", "عيد الفطر"),
    (12, 9): ("Day of Arafah", "يوم عرفة"), (12, 10): ("Eid al-Adha", "عيد الأضحى"),
}
GRACE = timedelta(minutes=10)  # after sleep or a restart an older reminder is no longer useful


def validate_settings(changes: Dict[str, object]) -> Dict[str, object]:
    unknown = set(changes) - set(DEFAULTS)
    if unknown:
        raise ValueError(f"unknown settings: {sorted(unknown)}")
    out = dict(changes)
    for key in ("enabled", "adhan", "iqama", "events", "voice"):
        if key in out and not isinstance(out[key], bool):
            raise ValueError(f"{key} must be true or false")
    if out.get("lang", "ar") not in ("ar", "en"):
        raise ValueError("lang must be ar or en")
    if "city" in out and out["city"] not in WORLD_CITIES:
        raise ValueError("unknown city")
    if "before_minutes" in out and not 0 <= int(out["before_minutes"]) <= 60:
        raise ValueError("before_minutes must be between 0 and 60")
    if "iqama_minutes" in out:
        table = out["iqama_minutes"]
        if not isinstance(table, dict) or set(table) - set(PRAYERS) or any(not 0 <= int(v) <= 90 for v in table.values()):
            raise ValueError("iqama_minutes must give 0..90 minutes for prayer names")
        out["iqama_minutes"] = {**DEFAULTS["iqama_minutes"], **{k: int(v) for k, v in table.items()}}
    if out.get("zone"):
        if utc_offset(out["zone"], date.today(), 99.0) == 99.0:
            raise ValueError("unknown time zone")
    for key, low, high in (("lat", -90, 90), ("lon", -180, 180), ("tz", -12, 14)):
        if out.get(key) is not None and not low <= float(out[key]) <= high:
            raise ValueError(f"{key} is out of range")
    return out


class ReminderService:
    def __init__(self, store: Store, clock: Optional[Callable[[], datetime]] = None, speak: Optional[Callable[[str], object]] = None):
        self.store = store
        self.clock = clock or (lambda: datetime.now(timezone.utc))
        self.speak = speak
        self._stop = threading.Event()
        self._thread: Optional[threading.Thread] = None

    # --- Settings ------------------------------------------------------------------
    def settings(self) -> Dict[str, object]:
        with self.store.connect() as db:
            row = db.execute("SELECT value FROM settings WHERE name='reminders'").fetchone()
        return {**DEFAULTS, **(json.loads(row["value"]) if row else {})}

    def configure(self, changes: Dict[str, object]) -> Dict[str, object]:
        merged = {**self.settings(), **validate_settings(changes)}
        with self.store.connect() as db:
            db.execute("INSERT OR REPLACE INTO settings VALUES ('reminders', ?)", (json.dumps(merged),))
        return merged

    # --- Schedule -------------------------------------------------------------------
    def _place(self, cfg: Dict[str, object], day: date):
        city = WORLD_CITIES[str(cfg["city"])]
        own = cfg["lat"] is not None and cfg["lon"] is not None
        if own:
            offset = utc_offset(cfg["zone"], day, float(cfg["tz"] if cfg["tz"] is not None else round(float(cfg["lon"]) / 15)))
            lat, lon, method = float(cfg["lat"]), float(cfg["lon"]), cfg["method"] or "mwl"
        else:
            offset = utc_offset(city["zone"], day, float(city["tz"]))
            lat, lon, method = city["lat"], city["lon"], cfg["method"] or city["method"]
        return PrayerCalculationEngine(lat, lon, offset, method=str(method), asr_juristic=str(cfg["asr"]), quiet=True), offset

    def here(self):
        """The chosen place's own time now, and its prayer calculation."""
        cfg = self.settings()
        day = self._local_day(self.clock(), cfg)
        calc, offset = self._place(cfg, day)
        return self.clock().astimezone(timezone(timedelta(hours=offset))).replace(tzinfo=None), calc

    def plan(self, day: date, cfg: Optional[Dict[str, object]] = None) -> List[Dict[str, object]]:
        """Reminders of one local day, in order. Times are local wall-clock with their UTC offset."""
        cfg = cfg or self.settings()
        calc, offset = self._place(cfg, day)
        zone = timezone(timedelta(hours=offset))
        english = cfg["lang"] == "en"
        rows: List[Dict[str, object]] = []

        def add(kind: str, name: str, at: datetime, title: str, body: str) -> None:
            rows.append({"kind": kind, "key": f"{kind}:{day.isoformat()}:{name}", "due_at": at.isoformat(), "title": title, "body": body})

        times = calc.get_prayer_times(datetime(day.year, day.month, day.day))
        for p in PRAYERS:
            hh, mm = map(int, times[p].split(":"))
            at = datetime(day.year, day.month, day.day, hh, mm, tzinfo=zone)
            label = ("Jumuah" if english else "الجمعة") if p == "Dhuhr" and day.weekday() == 4 else (p if english else AR[p])
            if cfg["before_minutes"]:
                n = int(cfg["before_minutes"])
                add("before", p, at - timedelta(minutes=n), f"{label} in {n} minutes" if english else f"بقي {n} دقيقة على {label}", times[p])
            if cfg["adhan"]:
                add("adhan", p, at, f"Time for {label}" if english else f"حان وقت صلاة {label}", times[p])
            if cfg["iqama"]:
                later = at + timedelta(minutes=int(cfg["iqama_minutes"][p]))
                add("iqama", p, later, f"Iqama for {label}" if english else f"إقامة صلاة {label}", later.strftime("%H:%M"))
        if cfg["events"]:
            note = "Calculated date; follow the local moon sighting." if english else "تاريخ حسابي، والعبرة برؤية الهلال في بلدك."
            for ahead, hour in ((1, 20), (0, 6)):
                target = day + timedelta(days=ahead)
                h = gregorian_to_hijri(target.year, target.month, target.day)
                names = HIJRI_EVENTS.get((h["month"], h["day"]))
                if names:
                    name = names[0] if english else names[1]
                    if ahead:
                        title = f"{name} is expected tomorrow" if english else f"غداً {name} بإذن الله"
                    else:
                        title = f"Today is {name}" if english else f"اليوم {name}"
                    add("event", f"{names[0]}-{ahead}", datetime(day.year, day.month, day.day, hour, tzinfo=zone), title, note)
        return sorted(rows, key=lambda r: r["due_at"])

    def upcoming(self, limit: int = 10) -> List[Dict[str, object]]:
        now = self.clock()
        cfg = self.settings()
        local = self._local_day(now, cfg)
        rows = [r for d in range(3) for r in self.plan(local + timedelta(days=d), cfg)]
        return [r for r in rows if datetime.fromisoformat(r["due_at"]) > now][:max(1, min(int(limit), 50))]

    def _local_day(self, now: datetime, cfg: Dict[str, object]) -> date:
        _, offset = self._place(cfg, now.date())
        return (now + timedelta(hours=offset)).date()

    # --- Delivery ----------------------------------------------------------------------
    @staticmethod
    def deliver(title: str, body: str, urgent: bool = False) -> str:
        binary = shutil.which("notify-send")
        if not binary:
            return "event"
        try:
            done = subprocess.run([binary, "--app-name=Halal OS", f"--urgency={'critical' if urgent else 'normal'}", "--", title, body],
                                  check=False, timeout=5, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        except (OSError, subprocess.TimeoutExpired):
            return "event"
        return "notify-send" if done.returncode == 0 else "event"

    def tick(self) -> List[Dict[str, object]]:
        """Fire everything that became due. A reminder is recorded first, so it can never fire twice."""
        cfg = self.settings()
        if not cfg["enabled"]:
            return []
        now = self.clock()
        fired = []
        day = self._local_day(now, cfg)
        for row in self.plan(day - timedelta(days=1), cfg) + self.plan(day, cfg):
            if not timedelta(0) <= now - datetime.fromisoformat(row["due_at"]) <= GRACE:
                continue
            with self.store.connect() as db:
                cur = db.execute("INSERT OR IGNORE INTO reminder_events (kind, key, title, body, due_at, fired_at, delivered_by) VALUES (?,?,?,?,?,?,'event')",
                                 (row["kind"], row["key"], row["title"], row["body"], row["due_at"], now.isoformat()))
                if not cur.rowcount:
                    continue
                event_id = cur.lastrowid
            how = self.deliver(row["title"], row["body"], row["kind"] == "adhan")
            if cfg["voice"] and self.speak is not None and row["kind"] in ("adhan", "before") and self.speak(row["title"]):
                how += "+voice"
            with self.store.connect() as db:
                db.execute("UPDATE reminder_events SET delivered_by=? WHERE id=?", (how, event_id))
            fired.append({"id": event_id, **row, "delivered_by": how})
        return fired

    def events(self, after: int = 0, limit: int = 50) -> List[Dict[str, object]]:
        with self.store.connect() as db:
            return [dict(r) for r in db.execute("SELECT * FROM reminder_events WHERE id > ? ORDER BY id LIMIT ?", (int(after), max(1, min(int(limit), 200))))]

    def mark_seen(self, event_id: int) -> bool:
        with self.store.connect() as db:
            return db.execute("UPDATE reminder_events SET seen=1 WHERE id=?", (int(event_id),)).rowcount > 0

    def start(self, interval: float = 15.0) -> None:
        if self._thread and self._thread.is_alive():
            return
        self._stop.clear()

        def loop() -> None:
            while not self._stop.is_set():
                try:
                    self.tick()
                except Exception as e:  # the thread must outlive one bad tick (e.g. a locked database)
                    print(f"[reminders] {e}")
                self._stop.wait(interval)

        self._thread = threading.Thread(target=loop, name="halal-reminders", daemon=True)
        self._thread.start()

    def stop(self) -> None:
        self._stop.set()
        if self._thread:
            self._thread.join(timeout=5)

    @property
    def running(self) -> bool:
        return bool(self._thread and self._thread.is_alive())


def watch(base: str, interval: float = 10.0, rounds: Optional[int] = None, speak: Optional[Callable[[str], object]] = None) -> int:
    """
    Show the events of the system-wide API service in a user's desktop session.
    The service itself has no access to that session, so it can only record them.
    """
    url = base.rstrip("/") + "/api/v1/reminders/events?after="
    last, shown, first = 0, 0, True
    while rounds is None or rounds > 0:
        try:
            with urllib.request.urlopen(f"{url}{last}", timeout=5) as resp:
                rows = json.loads(resp.read().decode("utf-8"))["events"]
        except (OSError, ValueError, KeyError):
            rows = []
        for row in rows:
            last = max(last, row["id"])
            old = first and datetime.now(timezone.utc) - datetime.fromisoformat(row["fired_at"]) > GRACE
            if row["delivered_by"] == "event" and not old:
                shown += ReminderService.deliver(row["title"], row["body"], row["kind"] == "adhan") == "notify-send"
                if speak is not None and row["kind"] in ("adhan", "before"):
                    speak(row["title"])
        if len(rows) < 50:
            first = False
            if rounds is not None:
                rounds -= 1
            if rounds != 0:
                time.sleep(interval)
    return shown


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description="Show prayer reminders of the local Halal OS service as desktop notifications")
    parser.add_argument("--watch", default="http://127.0.0.1:8088", metavar="URL")
    watch(parser.parse_args().watch)
