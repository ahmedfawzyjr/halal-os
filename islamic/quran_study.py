#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""Quran bookmarks, last-read position, khatm plans and spaced-repetition memorization (SM-2)."""

import math
from datetime import date, timedelta
from typing import Dict, List, Optional

import quran_text
from store import Store, clean_text, now_iso, parse_day


class QuranStudy:
    def __init__(self, store: Store):
        self.store = store

    # --- Bookmarks and position -------------------------------------------------
    def add_bookmark(self, surah: int, ayah: int, label: str = "", note: str = "") -> Dict[str, object]:
        s, a = quran_text.check_ref(surah, ayah)
        label, note = clean_text(label, 100), clean_text(note, 2000)
        with self.store.connect() as db:
            db.execute("INSERT INTO quran_bookmarks (surah, ayah, label, note, created_at) VALUES (?,?,?,?,?) "
                       "ON CONFLICT (surah, ayah, label) DO UPDATE SET note = excluded.note", (s, a, label, note, now_iso()))
            row = db.execute("SELECT * FROM quran_bookmarks WHERE surah=? AND ayah=? AND label=?", (s, a, label)).fetchone()
        return dict(row)

    def bookmarks(self) -> List[Dict[str, object]]:
        with self.store.connect() as db:
            return [dict(r) for r in db.execute("SELECT * FROM quran_bookmarks ORDER BY surah, ayah, id")]

    def delete_bookmark(self, bookmark_id: int) -> bool:
        with self.store.connect() as db:
            return db.execute("DELETE FROM quran_bookmarks WHERE id = ?", (int(bookmark_id),)).rowcount > 0

    def set_position(self, surah: int, ayah: int) -> Dict[str, object]:
        s, a = quran_text.check_ref(surah, ayah)
        with self.store.connect() as db:
            db.execute("INSERT INTO quran_position VALUES (1,?,?,?) ON CONFLICT (id) DO UPDATE SET "
                       "surah=excluded.surah, ayah=excluded.ayah, updated_at=excluded.updated_at", (s, a, now_iso()))
        return self.position()

    def position(self) -> Optional[Dict[str, object]]:
        with self.store.connect() as db:
            row = db.execute("SELECT surah, ayah, updated_at FROM quran_position WHERE id = 1").fetchone()
        if row is None:
            return None
        i = quran_text.to_index(row["surah"], row["ayah"])
        return {**dict(row), "page": quran_text.unit_of("page", i), "juz": quran_text.unit_of("juz", i),
                "percent": round(100.0 * (i + 1) / quran_text.TOTAL_AYAHS, 1)}

    # --- Reading plans -------------------------------------------------------------
    def create_plan(self, days: int, unit: str = "page", name: str = "", start: Optional[str] = None,
                    first: int = 1, last: Optional[int] = None) -> Dict[str, object]:
        """Read units first..last (default: the whole Quran) in `days` days."""
        if unit not in ("page", "quarter", "hizb", "juz", "surah", "ayah"):
            raise ValueError("unit must be page, quarter, hizb, juz, surah or ayah")
        top = quran_text.UNITS[unit]
        first, last, days = int(first), int(last or top), int(days)
        if not 1 <= first <= last <= top:
            raise ValueError(f"{unit} range must be within 1..{top}")
        if not 1 <= days <= 3650:
            raise ValueError("days must be between 1 and 3650")
        if days > last - first + 1:
            raise ValueError(f"{days} days is more than {last - first + 1} {unit}s; choose a smaller unit")
        with self.store.connect() as db:
            cur = db.execute("INSERT INTO reading_plans (name, unit, days, start_date, first_unit, last_unit, created_at) "
                             "VALUES (?,?,?,?,?,?,?)", (clean_text(name, 100) or f"Khatm in {days} days", unit, days,
                                                        parse_day(start).isoformat(), first, last, now_iso()))
            plan_id = cur.lastrowid
        return self.plan(plan_id)

    @staticmethod
    def _portion(plan: Dict[str, object], day: int) -> Dict[str, object]:
        total = plan["last_unit"] - plan["first_unit"] + 1
        # Whole units shared out evenly: no day differs from another by more than one unit.
        lo = plan["first_unit"] + (day - 1) * total // plan["days"]
        hi = plan["first_unit"] + day * total // plan["days"] - 1
        a = quran_text.unit_range(plan["unit"], lo)[0]
        b = quran_text.unit_range(plan["unit"], hi)[1]
        return {"day": day, "from_unit": lo, "to_unit": hi, "from": "%d:%d" % quran_text.from_index(a),
                "to": "%d:%d" % quran_text.from_index(b), "ayahs": b - a + 1}

    def plans(self, today: Optional[str] = None) -> List[Dict[str, object]]:
        with self.store.connect() as db:
            ids = [r["id"] for r in db.execute("SELECT id FROM reading_plans ORDER BY id DESC")]
        return [self.plan(i, today, schedule=False) for i in ids]

    def plan(self, plan_id: int, today: Optional[str] = None, schedule: bool = True) -> Dict[str, object]:
        with self.store.connect() as db:
            row = db.execute("SELECT * FROM reading_plans WHERE id = ?", (int(plan_id),)).fetchone()
            if row is None:
                raise LookupError("reading plan not found")
            done = {r["day"]: r["done_on"] for r in db.execute("SELECT day, done_on FROM reading_plan_done WHERE plan_id = ?", (row["id"],))}
        plan = dict(row)
        start = date.fromisoformat(plan["start_date"])
        day_now = (parse_day(today) - start).days + 1
        expected = max(0, min(plan["days"], day_now - 1))  # today still counts as open
        missing = [d for d in range(1, plan["days"] + 1) if d not in done]
        plan.update({
            "done_days": len(done), "percent": round(100.0 * len(done) / plan["days"], 1),
            "end_date": (start + timedelta(days=plan["days"] - 1)).isoformat(),
            "today": self._portion(plan, day_now) if 1 <= day_now <= plan["days"] else None,
            "next": self._portion(plan, missing[0]) if missing else None,
            "days_behind": len([d for d in missing if d <= expected]), "complete": not missing,
        })
        if schedule:
            plan["schedule"] = [{**self._portion(plan, d), "date": (start + timedelta(days=d - 1)).isoformat(),
                                 "done_on": done.get(d)} for d in range(1, plan["days"] + 1)]
        return plan

    def mark_day(self, plan_id: int, day: int, done: bool = True) -> Dict[str, object]:
        plan, day = self.plan(plan_id, schedule=False), int(day)
        if not 1 <= day <= plan["days"]:
            raise ValueError("day is outside the plan")
        with self.store.connect() as db:
            if done:
                db.execute("INSERT OR IGNORE INTO reading_plan_done VALUES (?,?,?)", (plan["id"], day, date.today().isoformat()))
            else:
                db.execute("DELETE FROM reading_plan_done WHERE plan_id = ? AND day = ?", (plan["id"], day))
        return self.plan(plan_id, schedule=False)

    def delete_plan(self, plan_id: int) -> bool:
        with self.store.connect() as db:
            return db.execute("DELETE FROM reading_plans WHERE id = ?", (int(plan_id),)).rowcount > 0

    # --- Memorization (SM-2, Wozniak 1987) --------------------------------------------
    def memorize(self, surah: int, first: int, last: Optional[int] = None, today: Optional[str] = None) -> int:
        """Add a range of ayahs to the memorization deck. Returns how many were new."""
        s, a = quran_text.check_ref(surah, first)
        _, b = quran_text.check_ref(surah, last or first)
        if b < a:
            raise ValueError("the last ayah comes before the first")
        day = parse_day(today).isoformat()
        with self.store.connect() as db:
            before = db.total_changes
            db.executemany("INSERT OR IGNORE INTO memorization (surah, ayah, due, added_at) VALUES (?,?,?,?)",
                           [(s, n, day, now_iso()) for n in range(a, b + 1)])
            return db.total_changes - before

    def due(self, today: Optional[str] = None, limit: int = 20) -> List[Dict[str, object]]:
        with self.store.connect() as db:
            rows = db.execute("SELECT * FROM memorization WHERE due <= ? ORDER BY due, surah, ayah LIMIT ?",
                              (parse_day(today).isoformat(), max(1, min(int(limit), 300)))).fetchall()
        return [{**dict(r), "ar": quran_text.ayah(r["surah"], r["ayah"])["ar"]} for r in rows]

    def review(self, surah: int, ayah: int, quality: int, today: Optional[str] = None) -> Dict[str, object]:
        """quality: 0 (forgotten) .. 5 (perfect). Below 3 the ayah starts again tomorrow."""
        s, a = quran_text.check_ref(surah, ayah)
        q = int(quality)
        if not 0 <= q <= 5:
            raise ValueError("quality must be between 0 and 5")
        day = parse_day(today)
        with self.store.connect() as db:
            row = db.execute("SELECT * FROM memorization WHERE surah=? AND ayah=?", (s, a)).fetchone()
            if row is None:
                raise LookupError("this ayah is not in the memorization deck")
            reps, interval, lapses = row["repetitions"], row["interval_days"], row["lapses"]
            if q < 3:
                reps, interval, lapses = 0, 1, lapses + 1
            else:
                interval = 1 if reps == 0 else 6 if reps == 1 else math.ceil(interval * row["ease"])
                reps += 1
            ease = max(1.3, row["ease"] + 0.1 - (5 - q) * (0.08 + (5 - q) * 0.02))
            due = (day + timedelta(days=interval)).isoformat()
            db.execute("UPDATE memorization SET repetitions=?, interval_days=?, ease=?, due=?, lapses=?, last_review=? "
                       "WHERE surah=? AND ayah=?", (reps, interval, round(ease, 4), due, lapses, day.isoformat(), s, a))
            db.execute("INSERT INTO memorization_reviews (surah, ayah, quality, reviewed_on) VALUES (?,?,?,?)", (s, a, q, day.isoformat()))
            return dict(db.execute("SELECT * FROM memorization WHERE surah=? AND ayah=?", (s, a)).fetchone())

    def forget(self, surah: int, ayah: int) -> bool:
        with self.store.connect() as db:
            return db.execute("DELETE FROM memorization WHERE surah=? AND ayah=?", (int(surah), int(ayah))).rowcount > 0

    def memorization_stats(self, today: Optional[str] = None) -> Dict[str, object]:
        day = parse_day(today).isoformat()
        with self.store.connect() as db:
            total, due, strong = db.execute("SELECT COUNT(*), COALESCE(SUM(due <= ?), 0), COALESCE(SUM(interval_days >= 21), 0) "
                                            "FROM memorization", (day,)).fetchone()
            reviews, good = db.execute("SELECT COUNT(*), COALESCE(SUM(quality >= 3), 0) FROM memorization_reviews").fetchone()
            by_surah = [dict(r) for r in db.execute("SELECT surah, COUNT(*) AS ayahs, SUM(interval_days >= 21) AS strong "
                                                    "FROM memorization GROUP BY surah ORDER BY surah")]
        return {"ayahs": total, "due": due, "strong": strong, "reviews": reviews,
                "retention_percent": round(100.0 * good / reviews, 1) if reviews else None, "surahs": by_surah}
