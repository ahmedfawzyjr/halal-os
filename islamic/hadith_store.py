#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
Hadith collections, search, bookmarks and the daily hadith.

  curated   the 60 short Arabic/English entries of quran_hadith.py
  bukhari   Sahih al-Bukhari, Arabic text
  muslim    Sahih Muslim, Arabic text
"""

import gzip
import json
import os
from datetime import date
from functools import lru_cache
from typing import Dict, List, Optional

from quran_hadith import HADITH_CORPUS
from quran_text import DATA_DIR, fold_arabic, fold_latin
from store import Store, clean_text, now_iso, parse_day

BOOKS = ("bukhari", "muslim")
COLLECTIONS = ("curated",) + BOOKS


@lru_cache(maxsize=None)
def _book(slug: str) -> Dict[str, object]:
    with gzip.open(os.path.join(DATA_DIR, "hadith", f"{slug}.json.gz"), "rt", encoding="utf-8") as f:
        return json.load(f)


@lru_cache(maxsize=None)
def _folded(slug: str) -> List[str]:
    if slug == "curated":
        return [" ".join([fold_arabic(" ".join([str(h["title"]), str(h["ar"]), " ".join(h["tags"])])),
                          fold_latin(f"{h['en']} {h['narrator']} {h['book']}")]) for h in HADITH_CORPUS]
    return [fold_arabic(row[2]) for row in _book(slug)["hadiths"]]


@lru_cache(maxsize=None)
def _numbers(slug: str) -> Dict[int, int]:
    if slug == "curated":
        return {int(h["id"]): i for i, h in enumerate(HADITH_CORPUS)}
    return {int(row[0]): i for i, row in enumerate(_book(slug)["hadiths"])}


def _check(slug: str) -> str:
    if slug not in COLLECTIONS:
        raise ValueError(f"collection must be one of {list(COLLECTIONS)}")
    return slug


def collections() -> List[Dict[str, object]]:
    rows: List[Dict[str, object]] = [{
        "id": "curated", "name_en": "Selected hadiths", "name_ar": "أحاديث مختارة", "count": len(HADITH_CORPUS),
        "languages": ["ar", "en"], "graded": True}]
    for slug in BOOKS:
        b = _book(slug)
        rows.append({"id": slug, "name_en": b["name_en"], "name_ar": b["name_ar"], "author": b["author"],
                     "count": len(b["hadiths"]), "languages": ["ar"], "grade": b["grade"], "license": b["license"],
                     "source": b["source"], "sections": {k: v for k, v in b["sections"].items() if v}})
    return rows


def _at(slug: str, i: int) -> Dict[str, object]:
    if slug == "curated":
        h = HADITH_CORPUS[i]
        return {"collection": slug, "number": h["id"], **{k: h[k] for k in ("title", "ar", "en", "book", "book_ar", "ref", "grade", "narrator", "tags")}}
    b = _book(slug)
    number, section, text = b["hadiths"][i]
    return {"collection": slug, "number": number, "ar": text, "book": b["name_en"], "book_ar": b["name_ar"],
            "section": b["sections"].get(str(section), ""), "ref": str(number), "grade": b["grade"]}


def get(slug: str, number: int) -> Dict[str, object]:
    i = _numbers(_check(slug)).get(int(number))
    if i is None:
        raise LookupError("hadith not found")
    return _at(slug, i)


def browse(slug: str, offset: int = 0, limit: int = 20) -> Dict[str, object]:
    total = len(_numbers(_check(slug)))
    offset, limit = max(0, int(offset)), max(1, min(int(limit), 100))
    return {"collection": slug, "total": total, "offset": offset,
            "hadiths": [_at(slug, i) for i in range(offset, min(total, offset + limit))]}


def search(query: str, collection: str = "all", limit: int = 20, offset: int = 0) -> Dict[str, object]:
    if len(query or "") > 300:
        raise ValueError("query is longer than 300 characters")
    slugs = COLLECTIONS if collection == "all" else (_check(collection),)
    phrases = [p for p in (fold_arabic(query or ""), fold_latin(query or "")) if p]
    hits = []
    for rank, slug in enumerate(slugs):
        for i, text in enumerate(_folded(slug)):
            score = 0
            for phrase in phrases:
                words = phrase.split()
                if phrase in text:
                    score = max(score, 100)
                elif len(words) > 1 and all(w in text for w in words):
                    score = max(score, 50)
            if score:
                hits.append((-score, rank, i, slug))
    hits.sort()
    offset, limit = max(0, int(offset)), max(1, min(int(limit), 100))
    return {"query": query, "total": len(hits), "offset": offset,
            "results": [{**_at(slug, i), "score": -s} for s, _, i, slug in hits[offset:offset + limit]]}


def daily(day: Optional[str] = None) -> Dict[str, object]:
    """One curated hadith a day, in turn: the same for everyone on a date, no repeat until all were shown."""
    d = parse_day(day, date.today())
    return {"date": d.isoformat(), **_at("curated", d.toordinal() % len(HADITH_CORPUS))}


class HadithBookmarks:
    def __init__(self, store: Store):
        self.store = store

    def add(self, collection: str, number: int, note: str = "") -> Dict[str, object]:
        item = get(collection, number)
        with self.store.connect() as db:
            db.execute("INSERT INTO hadith_bookmarks VALUES (?,?,?,?) ON CONFLICT (collection, number) DO UPDATE SET note=excluded.note",
                       (collection, int(number), clean_text(note, 2000), now_iso()))
        return {**item, "note": clean_text(note, 2000)}

    def all(self) -> List[Dict[str, object]]:
        with self.store.connect() as db:
            rows = db.execute("SELECT * FROM hadith_bookmarks ORDER BY created_at DESC, collection, number").fetchall()
        return [{**get(r["collection"], r["number"]), "note": r["note"], "created_at": r["created_at"]} for r in rows]

    def delete(self, collection: str, number: int) -> bool:
        with self.store.connect() as db:
            return db.execute("DELETE FROM hadith_bookmarks WHERE collection=? AND number=?", (collection, int(number))).rowcount > 0
