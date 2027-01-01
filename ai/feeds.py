#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
Weather and news from addresses the user entered. Both are off by default: a
request tells the other server that this machine exists and, for weather, a
rounded position.
"""

import html
import json
import os
import re
import sys
import time
import xml.etree.ElementTree as ET
from typing import Callable, Dict, List, Optional

sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "islamic"))

import safe_fetch  # noqa: E402
from store import Store  # noqa: E402

DEFAULTS = {
    "weather": {"enabled": False, "provider": "open-meteo", "url": "https://api.open-meteo.com/v1/forecast", "lat": None, "lon": None, "paths": {}},
    "news": {"enabled": False, "feeds": []},
}
MAX_FEEDS = 30
CACHE_SECONDS = 600
_WMO = {0: ("Clear", "صحو"), 1: ("Mostly clear", "صحو غالباً"), 2: ("Partly cloudy", "غائم جزئياً"), 3: ("Overcast", "غائم"), 45: ("Fog", "ضباب"), 48: ("Fog", "ضباب"),
        51: ("Drizzle", "رذاذ"), 61: ("Light rain", "مطر خفيف"), 63: ("Rain", "مطر"), 65: ("Heavy rain", "مطر غزير"), 71: ("Light snow", "ثلج خفيف"),
        73: ("Snow", "ثلج"), 75: ("Heavy snow", "ثلج كثيف"), 80: ("Showers", "زخات مطر"), 81: ("Showers", "زخات مطر"), 82: ("Heavy showers", "زخات غزيرة"),
        95: ("Thunderstorm", "عاصفة رعدية"), 96: ("Thunderstorm with hail", "عاصفة رعدية مع برد"), 99: ("Thunderstorm with hail", "عاصفة رعدية مع برد")}


class Disabled(Exception):
    """The user has not switched this service on."""


def parse_feed(data: bytes, limit: int = 20) -> Dict[str, object]:
    """RSS 2.0, RSS 1.0 or Atom. Document types are refused, so entities cannot expand."""
    if re.search(rb"<!\s*(DOCTYPE|ENTITY)", data, re.I):
        raise safe_fetch.FetchError("feeds with a document type are not accepted")
    try:
        root = ET.fromstring(data)
    except ET.ParseError as e:
        raise safe_fetch.FetchError("the address did not return a readable feed") from e
    local = lambda e: e.tag.rsplit("}", 1)[-1]

    def text(node, *names: str) -> str:
        for name in names:
            for child in node:
                if local(child) == name:
                    raw = html.unescape("".join(child.itertext()))
                    clean = re.sub(r"\s+", " ", html.unescape(re.sub(r"<[^>]+>", " ", raw))).strip()
                    if clean:
                        return clean
        return ""

    if local(root) not in ("rss", "RDF", "feed"):
        raise safe_fetch.FetchError("the address did not return a readable feed")
    channel = next((e for e in root if local(e) == "channel"), root)
    items = []
    for node in root.iter():
        if local(node) not in ("item", "entry"):
            continue
        link = text(node, "link") or next((c.get("href", "") for c in node if local(c) == "link" and c.get("rel", "alternate") == "alternate"), "")
        items.append({"title": text(node, "title")[:300], "summary": text(node, "description", "summary", "content", "encoded")[:2000],
                      "link": link if link.startswith(("https://", "http://")) else "", "published": text(node, "pubDate", "published", "updated", "date")[:60]})
        if len(items) >= limit:
            break
    return {"title": text(channel, "title")[:200], "items": items}


class Feeds:
    def __init__(self, store: Store):
        self.store = store
        self._cache: Dict[str, tuple] = {}

    def settings(self) -> Dict[str, Dict[str, object]]:
        with self.store.connect() as db:
            row = db.execute("SELECT value FROM settings WHERE name='feeds'").fetchone()
        saved = json.loads(row["value"]) if row else {}
        return {k: {**v, **saved.get(k, {})} for k, v in DEFAULTS.items()}

    def configure(self, changes: Dict[str, Dict[str, object]]) -> Dict[str, Dict[str, object]]:
        merged = self.settings()
        for section, values in changes.items():
            if section not in DEFAULTS or not isinstance(values, dict) or set(values) - set(DEFAULTS[section]):
                raise ValueError("unknown feed setting")
            merged[section].update(values)
        w, n = merged["weather"], merged["news"]
        if not isinstance(w["enabled"], bool) or not isinstance(n["enabled"], bool):
            raise ValueError("enabled must be true or false")
        if w["provider"] not in ("open-meteo", "json"):
            raise ValueError("provider must be open-meteo or json")
        if not isinstance(w["paths"], dict) or set(w["paths"]) - {"temperature", "description", "humidity", "wind"}:
            raise ValueError("paths may name temperature, description, humidity and wind")
        if w["enabled"] and w["provider"] == "open-meteo" and (w["lat"] is None or w["lon"] is None):
            raise ValueError("weather needs lat and lon")
        if w["enabled"] and w["provider"] == "json" and not w["paths"].get("temperature"):
            raise ValueError("a json weather source needs paths.temperature")
        for key, top in (("lat", 90), ("lon", 180)):
            if w[key] is not None and not abs(float(w[key])) <= top:
                raise ValueError(f"{key} is out of range")
        if not isinstance(n["feeds"], list) or len(n["feeds"]) > MAX_FEEDS:
            raise ValueError(f"feeds must be a list of at most {MAX_FEEDS} addresses")
        try:
            for url in [w["url"], *n["feeds"]]:
                safe_fetch.split_url(url)
        except safe_fetch.FetchError as e:
            raise ValueError(str(e)) from e
        with self.store.connect() as db:
            db.execute("INSERT OR REPLACE INTO settings VALUES ('feeds', ?)", (json.dumps(merged),))
        self._cache.clear()
        return merged

    def _get(self, url: str) -> bytes:
        kept = self._cache.get(url)
        if kept and time.monotonic() - kept[0] < CACHE_SECONDS:
            return kept[1]
        status, _, data = safe_fetch.request(url, configured=[safe_fetch.origin(url)])
        if status != 200:
            raise safe_fetch.FetchError(f"{safe_fetch.origin(url)[0]} answered with status {status}")
        self._cache[url] = (time.monotonic(), data)
        return data

    def weather(self) -> Dict[str, object]:
        cfg = self.settings()["weather"]
        if not cfg["enabled"]:
            raise Disabled("weather is off; switch it on in the settings")
        url = str(cfg["url"])
        if cfg["provider"] == "open-meteo":
            # Two decimals (about 1 km) are enough for a forecast.
            url += ("&" if "?" in url else "?") + (f"latitude={float(cfg['lat']):.2f}&longitude={float(cfg['lon']):.2f}"
                                                   "&current=temperature_2m,relative_humidity_2m,wind_speed_10m,weather_code")
        try:
            data = json.loads(self._get(url).decode("utf-8"))
        except ValueError as e:
            raise safe_fetch.FetchError("the weather server did not return JSON") from e
        if cfg["provider"] == "open-meteo":
            now = safe_fetch.pick(data, "current")
            words = _WMO.get(int(now.get("weather_code", -1)), ("", ""))
            out = {"temperature_c": now.get("temperature_2m"), "humidity_percent": now.get("relative_humidity_2m"), "wind_kmh": now.get("wind_speed_10m"),
                   "description_en": words[0], "description_ar": words[1], "observed_at": now.get("time")}
            if out["temperature_c"] is None:
                raise safe_fetch.FetchError("the weather server sent no temperature")
        else:
            names = {"temperature": "temperature_c", "description": "description_en", "humidity": "humidity_percent", "wind": "wind_kmh"}
            out = {names[k]: safe_fetch.pick(data, str(path)) for k, path in cfg["paths"].items()}
        return {**out, "source": safe_fetch.origin(url)[0]}

    def news(self, limit: int = 20, summarize: Optional[Callable[[str], Dict[str, object]]] = None) -> Dict[str, object]:
        cfg = self.settings()["news"]
        if not cfg["enabled"]:
            raise Disabled("news is off; switch it on in the settings")
        if not cfg["feeds"]:
            raise Disabled("no news feed has been added")
        sources, errors, limit = [], [], max(1, min(int(limit), 50))
        for url in cfg["feeds"]:
            try:
                feed = parse_feed(self._get(url), limit)
            except safe_fetch.FetchError as e:
                errors.append({"url": url, "error": str(e)})
                continue
            entry: Dict[str, object] = {"url": url, **feed}
            if summarize and feed["items"]:
                entry["digest"] = summarize("\n".join(f"{i['title']}. {i['summary'][:400]}" for i in feed["items"][:10]))
            sources.append(entry)
        return {"sources": sources, "errors": errors}
