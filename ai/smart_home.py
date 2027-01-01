#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""Smart home control through the user's own Home Assistant server (REST API and long-lived token)."""

import json
import os
import re
import sys
from typing import Dict, List, Optional, Tuple

sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "islamic"))

import safe_fetch  # noqa: E402
from quran_text import fold_arabic, fold_latin  # noqa: E402
from store import Store  # noqa: E402

# Locks, alarms, doors and garages are left out on purpose: a misheard sentence must not open a house.
SERVICES: Dict[str, Tuple[str, ...]] = {
    "light": ("turn_on", "turn_off", "toggle"), "switch": ("turn_on", "turn_off", "toggle"), "fan": ("turn_on", "turn_off", "toggle"),
    "media_player": ("turn_on", "turn_off", "media_play_pause", "volume_mute"), "climate": ("turn_on", "turn_off", "set_temperature"), "scene": ("turn_on",),
}
ENTITY = re.compile(r"([a-z_]+)\.[a-z0-9_]+")
_ON = ("turn on", "switch on", "شغل", "افتح", "ولع", "اضي")
_OFF = ("turn off", "switch off", "اطفي", "اطفي", "اقفل", "طفي", "اغلق", "اوقف")


class NotConfigured(Exception):
    """No Home Assistant address and token were saved."""


class SmartHome:
    def __init__(self, store: Store):
        self.store = store

    def _config(self) -> Optional[Dict[str, str]]:
        with self.store.connect() as db:
            row = db.execute("SELECT value FROM settings WHERE name='home_assistant'").fetchone()
        return json.loads(row["value"]) if row else None

    def configure(self, url: str, token: str) -> Dict[str, object]:
        """Checks the address and token against the server before saving them."""
        url, token = str(url).strip().rstrip("/"), str(token).strip()
        try:
            safe_fetch.split_url(url)
        except safe_fetch.FetchError as e:
            raise ValueError(str(e)) from e
        if not 10 <= len(token) <= 2000 or not re.fullmatch(r"[\x21-\x7e]+", token):
            raise ValueError("this does not look like an access token")
        self._call("GET", "/api/", cfg={"url": url, "token": token})
        with self.store.connect() as db:
            db.execute("INSERT OR REPLACE INTO settings VALUES ('home_assistant', ?)", (json.dumps({"url": url, "token": token}),))
        return self.status()

    def forget(self) -> None:
        with self.store.connect() as db:
            db.execute("DELETE FROM settings WHERE name='home_assistant'")

    def status(self) -> Dict[str, object]:
        cfg = self._config()
        return {"configured": bool(cfg), "url": cfg["url"] if cfg else None}  # the token is never returned

    def _call(self, method: str, path: str, payload: Optional[Dict[str, object]] = None, cfg: Optional[Dict[str, str]] = None) -> object:
        cfg = cfg or self._config()
        if not cfg:
            raise NotConfigured("enter the Home Assistant address and token first")
        url = cfg["url"] + path
        status, _, data = safe_fetch.request(url, method, None if payload is None else json.dumps(payload).encode("utf-8"),
                                             {"Authorization": f"Bearer {cfg['token']}", "Content-Type": "application/json"},
                                             configured=[safe_fetch.origin(url)], max_bytes=10_000_000)
        if status == 401:
            raise safe_fetch.FetchError("Home Assistant refused the token")
        if status not in (200, 201):
            raise safe_fetch.FetchError(f"Home Assistant answered with status {status}")
        try:
            return json.loads(data.decode("utf-8")) if data.strip() else {}
        except ValueError as e:
            raise safe_fetch.FetchError("Home Assistant did not return JSON") from e

    def devices(self) -> List[Dict[str, object]]:
        rows = []
        for s in self._call("GET", "/api/states"):
            domain = str(s.get("entity_id", "")).split(".")[0]
            if domain in SERVICES or domain == "sensor":
                attrs = s.get("attributes") or {}
                rows.append({"id": s["entity_id"], "name": attrs.get("friendly_name") or s["entity_id"], "state": s.get("state"), "domain": domain,
                             "unit": attrs.get("unit_of_measurement"), "actions": list(SERVICES.get(domain, ()))})
        return rows

    def act(self, entity_id: str, action: str, temperature: Optional[float] = None) -> Dict[str, object]:
        match = ENTITY.fullmatch(str(entity_id))
        domain = match.group(1) if match else ""
        if action not in SERVICES.get(domain, ()):
            raise ValueError("this device or action is not allowed")
        payload: Dict[str, object] = {"entity_id": entity_id}
        if action == "set_temperature":
            if temperature is None or not 5 <= float(temperature) <= 35:
                raise ValueError("temperature must be between 5 and 35")
            payload["temperature"] = float(temperature)
        changed = self._call("POST", f"/api/services/{domain}/{action}", payload)
        return {"entity_id": entity_id, "action": action, "changed": [{"id": c.get("entity_id"), "state": c.get("state")} for c in changed or []]}

    def command(self, sentence: str) -> Optional[Dict[str, object]]:
        """'turn off the kitchen light' / 'اطفئ نور المطبخ'. None when it is not a command or no device matches."""
        text = f"{fold_arabic(sentence)} {fold_latin(sentence)}"
        action = "turn_off" if any(w in text for w in _OFF) else "turn_on" if any(w in text for w in _ON) else None
        if action is None or not self._config():
            return None
        spoken = set(text.split()) | {w[2:] for w in text.split() if w.startswith("ال")}
        best, score = None, 0
        for d in self.devices():
            if action not in d["actions"]:
                continue
            words = [w.removeprefix("ال") for w in f"{fold_arabic(str(d['name']))} {fold_latin(str(d['name']))}".split()]
            hit = len(set(words) & spoken)
            if words and hit >= len(set(words)) and hit > score:  # every word of the device's name was said
                best, score = d, hit
        if best is None:
            return None
        return {**self.act(str(best["id"]), action), "name": best["name"]}
