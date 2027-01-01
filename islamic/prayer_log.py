#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""Daily prayer log with streaks. A missed prayer is added to the Qada counter, a correction removes it."""

from datetime import date, datetime, timedelta
from typing import Dict, List, Optional

from prayer_calc import PrayerCalculationEngine
from store import Store, now_iso, parse_day

PRAYERS = ("Fajr", "Dhuhr", "Asr", "Maghrib", "Isha")
STATUSES = ("on_time", "late", "missed")


class PrayerLog:
    def __init__(self, store: Store, qada=None):
        self.store, self.qada = store, qada

    @staticmethod
    def status_at(prayer: str, prayed_at: datetime, calc: PrayerCalculationEngine) -> str:
        """on_time inside the prayer's window, late after it. Raises ValueError before it opens."""
        name = PRAYERS[[p.lower() for p in PRAYERS].index(prayer.lower())]
        times = calc.get_prayer_times(prayed_at)
        now = prayed_at.strftime("%H:%M")
        if name == "Isha" and now < times["Fajr"]:
            return "on_time"  # after midnight, still the night of the day before
        if now < times[name]:
            raise ValueError(f"{name} begins at {times[name]}")
        end = {"Fajr": times["Shuruq"], "Dhuhr": times["Asr"], "Asr": times["Maghrib"], "Maghrib": times["Isha"]}.get(name)
        return "on_time" if end is None or now < end else "late"

    def log(self, prayer: str, status: str, day: Optional[str] = None, in_congregation: bool = False) -> Dict[str, object]:
        name = str(prayer).strip().capitalize()
        if name not in PRAYERS:
            raise ValueError(f"prayer must be one of {list(PRAYERS)}")
        if status not in STATUSES:
            raise ValueError(f"status must be one of {list(STATUSES)}")
        d = parse_day(day)
        if d > date.today() + timedelta(days=1):  # one day of slack for time zones ahead of this machine
            raise ValueError("the day is in the future")
        with self.store.connect() as db:
            old = db.execute("SELECT status FROM prayer_log WHERE day=? AND prayer=?", (d.isoformat(), name)).fetchone()
            db.execute("INSERT OR REPLACE INTO prayer_log VALUES (?,?,?,?,?)",
                       (d.isoformat(), name, status, int(bool(in_congregation) and status != "missed"), now_iso()))
        was_missed = bool(old) and old["status"] == "missed"
        if self.qada is not None and was_missed != (status == "missed"):
            (self.qada.log_missed if status == "missed" else self.qada.log_completed)(name, 1)
        return self.day(d.isoformat())

    def day(self, day: Optional[str] = None) -> Dict[str, object]:
        d = parse_day(day).isoformat()
        with self.store.connect() as db:
            rows = {r["prayer"]: r for r in db.execute("SELECT * FROM prayer_log WHERE day=?", (d,))}
        return {"day": d, "prayers": {p: {"status": rows[p]["status"], "in_congregation": bool(rows[p]["in_congregation"])}
                                      if p in rows else None for p in PRAYERS}, "complete": len(rows) == 5}

    def stats(self, days: int = 30, today: Optional[str] = None) -> Dict[str, object]:
        end = parse_day(today)
        days = max(1, min(int(days), 3660))
        with self.store.connect() as db:
            rows = db.execute("SELECT day, prayer, status, in_congregation FROM prayer_log WHERE day <= ?", (end.isoformat(),)).fetchall()
        by_day: Dict[str, Dict[str, str]] = {}
        for r in rows:
            by_day.setdefault(r["day"], {})[r["prayer"]] = r["status"]
        since = (end - timedelta(days=days - 1)).isoformat()
        recent = [r for r in rows if r["day"] >= since]
        counts = {s: sum(r["status"] == s for r in recent) for s in STATUSES}
        history = [{"day": d, **by_day.get(d, {})} for d in ((end - timedelta(days=i)).isoformat() for i in range(days))]
        return {
            "from": since, "to": end.isoformat(), "counts": counts, "logged": len(recent), "unlogged": days * 5 - len(recent),
            "on_time_percent": round(100.0 * counts["on_time"] / len(recent), 1) if recent else None,
            "in_congregation": sum(r["in_congregation"] for r in recent),
            "streak_prayed": self._streak(by_day, end, ("on_time", "late")),
            "streak_on_time": self._streak(by_day, end, ("on_time",)),
            "longest_prayed": self._longest(by_day, ("on_time", "late")), "history": history,
        }

    @staticmethod
    def _full(day: Dict[str, str], accepted) -> bool:
        return len(day) == 5 and all(s in accepted for s in day.values())

    def _streak(self, by_day: Dict[str, Dict[str, str]], end: date, accepted) -> int:
        """Full days in a row. Today only counts once complete, and breaks the run only if a prayer fell short."""
        today = by_day.get(end.isoformat(), {})
        if any(s not in accepted for s in today.values()):
            return 0
        count, d = int(self._full(today, accepted)), end - timedelta(days=1)
        while self._full(by_day.get(d.isoformat(), {}), accepted):
            count, d = count + 1, d - timedelta(days=1)
        return count

    def _longest(self, by_day: Dict[str, Dict[str, str]], accepted) -> int:
        best = run = 0
        previous: Optional[date] = None
        good: List[date] = sorted(date.fromisoformat(d) for d, v in by_day.items() if self._full(v, accepted))
        for d in good:
            run = run + 1 if previous and d - previous == timedelta(days=1) else 1
            best, previous = max(best, run), d
        return best
