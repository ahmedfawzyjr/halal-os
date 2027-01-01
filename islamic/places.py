#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
Charity and mosque finder over data the user supplies or fetches.

Halal OS ships no list of charities and recommends none: every record keeps
the source it came from. Mosques can be added from OpenStreetMap (ODbL).
"""

import csv
import io
import json
import math
from typing import Dict, List, Optional
from urllib.parse import quote

import safe_fetch
from services import WORLD_MOSQUES, _haversine_km
from store import Store, clean_text

OVERPASS_URL = "https://overpass-api.de/api/interpreter"
MAX_ROWS = 20000
MOSQUES = """CREATE TABLE IF NOT EXISTS mosques (
    id INTEGER PRIMARY KEY, name TEXT NOT NULL, city TEXT NOT NULL DEFAULT '', lat REAL NOT NULL, lon REAL NOT NULL,
    source TEXT NOT NULL, license TEXT NOT NULL DEFAULT '', external_id TEXT UNIQUE)"""


def coordinate(value: object, limit: float) -> Optional[float]:
    if value in (None, ""):
        return None
    number = float(value)
    if not math.isfinite(number) or abs(number) > limit:
        raise ValueError("coordinates are out of range")
    return number


def _flag(value: object) -> Optional[int]:
    text = str(value if value is not None else "").strip().lower()
    return 1 if text in ("1", "true", "yes", "نعم") else 0 if text in ("0", "false", "no", "لا") else None


class Places:
    def __init__(self, store: Store):
        self.store = store
        with store.connect() as db:
            db.execute(MOSQUES)

    # --- Charities --------------------------------------------------------------
    def import_charities(self, text: str, fmt: str, source: str, license: str = "") -> Dict[str, object]:
        """CSV with a header row or a JSON list. Columns: name (required), country, city, lat, lon, url, causes, accepts_zakat, registration."""
        source = clean_text(source, 300)
        if not source:
            raise ValueError("say where this list comes from (source)")
        if fmt == "csv":
            rows = list(csv.DictReader(io.StringIO(text.lstrip("\ufeff"))))
        elif fmt == "json":
            rows = json.loads(text)
        else:
            raise ValueError("format must be csv or json")
        if not isinstance(rows, list) or len(rows) > MAX_ROWS or not all(isinstance(r, dict) for r in rows):
            raise ValueError(f"expected a list of at most {MAX_ROWS} records")
        good, rejected = [], []
        for n, r in enumerate(rows, 1):
            try:
                name, url = clean_text(r.get("name"), 200), clean_text(r.get("url"), 500)
                if not name:
                    raise ValueError("no name")
                if url and not url.startswith(("https://", "http://")):
                    raise ValueError("url must start with https:// or http://")
                causes = r.get("causes") or ""
                causes = ";".join(causes) if isinstance(causes, list) else causes
                good.append((name, clean_text(r.get("country"), 100), clean_text(r.get("city"), 100), coordinate(r.get("lat"), 90),
                             coordinate(r.get("lon"), 180), url, clean_text(causes, 300).lower(), _flag(r.get("accepts_zakat")),
                             clean_text(r.get("registration"), 100), source, clean_text(license, 200)))
            except (ValueError, TypeError) as e:
                rejected.append({"row": n, "reason": str(e)})
        with self.store.connect() as db:
            db.executemany("INSERT OR REPLACE INTO charities (name, country, city, lat, lon, url, causes, accepts_zakat, registration, source, license) "
                           "VALUES (?,?,?,?,?,?,?,?,?,?,?)", good)
        return {"imported": len(good), "rejected": rejected[:50], "rejected_count": len(rejected)}

    def charities(self, query: str = "", country: str = "", cause: str = "", zakat_only: bool = False,
                  lat: Optional[float] = None, lon: Optional[float] = None, limit: int = 20) -> Dict[str, object]:
        with self.store.connect() as db:
            rows = [dict(r) for r in db.execute("SELECT * FROM charities ORDER BY name")]
        total = len(rows)
        q = query.strip().casefold()
        rows = [r for r in rows if (not q or q in f"{r['name']} {r['city']} {r['causes']}".casefold())
                and (not country or r["country"].casefold() == country.strip().casefold())
                and (not cause or cause.strip().casefold() in r["causes"].split(";") or cause.strip().casefold() in r["causes"])
                and (not zakat_only or r["accepts_zakat"] == 1)]
        if lat is not None and lon is not None:
            for r in rows:
                r["distance_km"] = round(_haversine_km(lat, lon, r["lat"], r["lon"]), 1) if r["lat"] is not None and r["lon"] is not None else None
            rows.sort(key=lambda r: (r["distance_km"] is None, r["distance_km"] or 0))
        return {"total_in_directory": total, "count": len(rows), "charities": rows[:max(1, min(int(limit), 200))],
                "note": "Halal OS does not vet these organisations. Each entry names its source." if total
                else "The directory is empty. Import a CSV or JSON list from a source you trust."}

    def clear_charities(self) -> int:
        with self.store.connect() as db:
            return db.execute("DELETE FROM charities").rowcount

    # --- Mosques ------------------------------------------------------------------
    def import_osm(self, data: object) -> int:
        """Store the elements of an Overpass API answer."""
        elements = data.get("elements") if isinstance(data, dict) else None
        if not isinstance(elements, list):
            raise ValueError("this is not an Overpass answer")
        rows = []
        for e in elements[:MAX_ROWS]:
            tags = e.get("tags") or {}
            point = e.get("center") or e
            if tags.get("amenity") != "place_of_worship" or tags.get("religion") != "muslim" or "lat" not in point:
                continue
            name = tags.get("name") or tags.get("name:en") or tags.get("name:ar") or "Mosque (no name recorded)"
            rows.append((clean_text(name[:200], 200), clean_text(str(tags.get("addr:city", ""))[:100], 100), coordinate(point["lat"], 90),
                         coordinate(point["lon"], 180), f"{e.get('type')}/{e.get('id')}"))
        with self.store.connect() as db:
            db.executemany("INSERT INTO mosques (name, city, lat, lon, source, license, external_id) VALUES (?,?,?,?,'OpenStreetMap contributors','ODbL',?) "
                           "ON CONFLICT (external_id) DO UPDATE SET name=excluded.name, city=excluded.city, lat=excluded.lat, lon=excluded.lon", rows)
        return len(rows)

    def fetch_mosques(self, lat: float, lon: float, radius_m: int = 5000, url: str = OVERPASS_URL) -> Dict[str, object]:
        """Ask an Overpass server for mosques near a point. This sends the (rounded) position to that server."""
        lat, lon = coordinate(lat, 90), coordinate(lon, 180)
        if lat is None or lon is None:
            raise ValueError("lat and lon are required")
        radius = max(100, min(int(radius_m), 50000))
        query = (f'[out:json][timeout:25];nwr["amenity"="place_of_worship"]["religion"="muslim"]'
                 f"(around:{radius},{round(lat, 2)},{round(lon, 2)});out center tags 2000;")
        status, _, body = safe_fetch.request(url, "POST", ("data=" + quote(query)).encode(),
                                             {"Content-Type": "application/x-www-form-urlencoded"},
                                             configured=[safe_fetch.origin(url)], timeout=40, max_bytes=10_000_000)
        if status != 200:
            raise safe_fetch.FetchError(f"the map server answered with status {status}")
        return {"stored": self.import_osm(json.loads(body)), "source": "OpenStreetMap contributors", "license": "ODbL"}

    def nearest_mosques(self, lat: float, lon: float, limit: int = 5) -> List[Dict[str, object]]:
        with self.store.connect() as db:
            own = [dict(r) for r in db.execute("SELECT name, city, lat, lon, source, license FROM mosques")]
        rows = []
        for m in own + [dict(m, source="built-in") for m in WORLD_MOSQUES]:
            dist = _haversine_km(lat, lon, float(m["lat"]), float(m["lon"]))
            rows.append({**m, "distance_km": round(dist, 2), "est_drive_min": max(1, round(dist / 0.8))})
        rows.sort(key=lambda r: r["distance_km"])
        return rows[:max(1, min(int(limit), 100))]
