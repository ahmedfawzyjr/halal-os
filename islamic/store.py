#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""Shared SQLite helper for the personal Islamic services (bookmarks, plans, zakat, prayers)."""

import os
import sqlite3
from contextlib import contextmanager
from datetime import date, datetime
from typing import Iterator, Optional

SCHEMA = """
CREATE TABLE IF NOT EXISTS quran_bookmarks (
    id INTEGER PRIMARY KEY, surah INTEGER NOT NULL, ayah INTEGER NOT NULL, label TEXT NOT NULL DEFAULT '',
    note TEXT NOT NULL DEFAULT '', created_at TEXT NOT NULL, UNIQUE (surah, ayah, label));
CREATE TABLE IF NOT EXISTS quran_position (
    id INTEGER PRIMARY KEY CHECK (id = 1), surah INTEGER NOT NULL, ayah INTEGER NOT NULL, updated_at TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS reading_plans (
    id INTEGER PRIMARY KEY, name TEXT NOT NULL, unit TEXT NOT NULL, days INTEGER NOT NULL, start_date TEXT NOT NULL,
    first_unit INTEGER NOT NULL, last_unit INTEGER NOT NULL, created_at TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS reading_plan_done (
    plan_id INTEGER NOT NULL REFERENCES reading_plans(id) ON DELETE CASCADE, day INTEGER NOT NULL,
    done_on TEXT NOT NULL, PRIMARY KEY (plan_id, day));
CREATE TABLE IF NOT EXISTS memorization (
    surah INTEGER NOT NULL, ayah INTEGER NOT NULL, repetitions INTEGER NOT NULL DEFAULT 0,
    interval_days INTEGER NOT NULL DEFAULT 0, ease REAL NOT NULL DEFAULT 2.5, due TEXT NOT NULL,
    lapses INTEGER NOT NULL DEFAULT 0, added_at TEXT NOT NULL, last_review TEXT, PRIMARY KEY (surah, ayah));
CREATE TABLE IF NOT EXISTS memorization_reviews (
    id INTEGER PRIMARY KEY, surah INTEGER NOT NULL, ayah INTEGER NOT NULL, quality INTEGER NOT NULL, reviewed_on TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS hadith_bookmarks (
    collection TEXT NOT NULL, number INTEGER NOT NULL, note TEXT NOT NULL DEFAULT '', created_at TEXT NOT NULL,
    PRIMARY KEY (collection, number));
CREATE TABLE IF NOT EXISTS prayer_log (
    day TEXT NOT NULL, prayer TEXT NOT NULL, status TEXT NOT NULL, in_congregation INTEGER NOT NULL DEFAULT 0,
    updated_at TEXT NOT NULL, PRIMARY KEY (day, prayer));
CREATE TABLE IF NOT EXISTS metal_prices (
    id INTEGER PRIMARY KEY, metal TEXT NOT NULL, currency TEXT NOT NULL, price_per_gram REAL NOT NULL,
    as_of TEXT NOT NULL, source TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS fx_rates (
    base TEXT NOT NULL, quote TEXT NOT NULL, rate REAL NOT NULL, as_of TEXT NOT NULL, source TEXT NOT NULL,
    PRIMARY KEY (base, quote));
CREATE TABLE IF NOT EXISTS zakat_assets (
    id INTEGER PRIMARY KEY, kind TEXT NOT NULL, label TEXT NOT NULL, amount REAL NOT NULL, currency TEXT,
    karat REAL, acquired_on TEXT, updated_at TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS zakat_payments (
    id INTEGER PRIMARY KEY, paid_on TEXT NOT NULL, amount REAL NOT NULL, currency TEXT NOT NULL,
    recipient TEXT NOT NULL DEFAULT '', category TEXT NOT NULL DEFAULT '', hijri_year INTEGER NOT NULL, note TEXT NOT NULL DEFAULT '');
CREATE TABLE IF NOT EXISTS charities (
    id INTEGER PRIMARY KEY, name TEXT NOT NULL, country TEXT NOT NULL DEFAULT '', city TEXT NOT NULL DEFAULT '',
    lat REAL, lon REAL, url TEXT NOT NULL DEFAULT '', causes TEXT NOT NULL DEFAULT '', accepts_zakat INTEGER,
    registration TEXT NOT NULL DEFAULT '', source TEXT NOT NULL, license TEXT NOT NULL DEFAULT '',
    UNIQUE (name, country, city));
CREATE TABLE IF NOT EXISTS reminder_events (
    id INTEGER PRIMARY KEY, kind TEXT NOT NULL, key TEXT NOT NULL UNIQUE, title TEXT NOT NULL, body TEXT NOT NULL,
    due_at TEXT NOT NULL, fired_at TEXT NOT NULL, delivered_by TEXT NOT NULL, seen INTEGER NOT NULL DEFAULT 0);
CREATE TABLE IF NOT EXISTS settings (name TEXT PRIMARY KEY, value TEXT NOT NULL);
"""


class Store:
    """One SQLite file. Each operation opens its own connection, so threads can share the object."""

    def __init__(self, path: str):
        self.path = path
        folder = os.path.dirname(os.path.abspath(path))
        os.makedirs(folder, exist_ok=True)
        # Personal religious and financial records: private from the first byte on.
        os.close(os.open(path, os.O_RDWR | os.O_CREAT, 0o600))
        try:
            os.chmod(path, 0o600)
        except OSError:
            pass
        with self.connect() as db:
            db.executescript(SCHEMA)

    @contextmanager
    def connect(self) -> Iterator[sqlite3.Connection]:
        db = sqlite3.connect(self.path, timeout=10)
        db.row_factory = sqlite3.Row
        db.execute("PRAGMA foreign_keys = ON")
        try:
            with db:
                yield db
        finally:
            db.close()


def now_iso() -> str:
    return datetime.now().replace(microsecond=0).isoformat()


def parse_day(value: Optional[str], default: Optional[date] = None) -> date:
    """Strict ISO date; raises ValueError for anything else."""
    if value in (None, ""):
        return default or date.today()
    return date.fromisoformat(str(value))


def clean_text(value: object, limit: int = 500) -> str:
    text = str(value or "").strip()
    if len(text) > limit:
        raise ValueError(f"text is longer than {limit} characters")
    return text
