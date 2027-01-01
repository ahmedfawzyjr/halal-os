#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
Append-only audit log. Every entry holds the SHA-256 of the one before, so a
changed, removed or reordered entry breaks the chain.

Someone who can rewrite the whole file can also rebuild the whole chain. To
detect that, keep the value of head() somewhere else and pass it to verify().
"""

import hashlib
import json
import time
from typing import Dict, Iterator, List, Optional

from database import Database

SCHEMA = """
CREATE TABLE IF NOT EXISTS audit (
    seq INTEGER PRIMARY KEY, at REAL NOT NULL, actor TEXT NOT NULL, action TEXT NOT NULL, target TEXT NOT NULL,
    detail TEXT NOT NULL, prev TEXT NOT NULL, hash TEXT NOT NULL);
CREATE TRIGGER IF NOT EXISTS audit_no_update BEFORE UPDATE ON audit BEGIN SELECT RAISE(ABORT, 'the audit log is append-only'); END;
CREATE TRIGGER IF NOT EXISTS audit_no_delete BEFORE DELETE ON audit BEGIN SELECT RAISE(ABORT, 'the audit log is append-only'); END;
"""
START = "0" * 64


def entry_hash(seq: int, at: float, actor: str, action: str, target: str, detail: str, prev: str) -> str:
    return hashlib.sha256(json.dumps([seq, at, actor, action, target, detail, prev], ensure_ascii=False).encode("utf-8")).hexdigest()


class AuditLog:
    def __init__(self, database: Database):
        self.database = database
        database.add_schema(SCHEMA)

    def append(self, actor: str, action: str, target: str = "", detail: Optional[Dict[str, object]] = None) -> int:
        body = json.dumps(detail or {}, ensure_ascii=False, sort_keys=True)
        with self.database.connect(exclusive=True) as db:
            last = db.execute("SELECT seq, hash FROM audit ORDER BY seq DESC LIMIT 1").fetchone()
            seq, prev, at = (last["seq"] + 1, last["hash"], time.time()) if last else (1, START, time.time())
            db.execute("INSERT INTO audit VALUES (?,?,?,?,?,?,?,?)", (seq, at, actor, action, target, body, prev, entry_hash(seq, at, actor, action, target, body, prev)))
        return seq

    def head(self) -> Dict[str, object]:
        with self.database.connect() as db:
            last = db.execute("SELECT seq, hash FROM audit ORDER BY seq DESC LIMIT 1").fetchone()
        return {"seq": last["seq"], "hash": last["hash"]} if last else {"seq": 0, "hash": START}

    def verify(self, known_head: Optional[Dict[str, object]] = None) -> Dict[str, object]:
        prev, expected = START, 1
        seen_known = known_head is None or int(known_head["seq"]) == 0
        with self.database.connect() as db:
            for r in db.execute("SELECT * FROM audit ORDER BY seq"):
                good = entry_hash(r["seq"], r["at"], r["actor"], r["action"], r["target"], r["detail"], r["prev"])
                if r["seq"] != expected or r["prev"] != prev or r["hash"] != good:
                    return {"intact": False, "broken_at": expected, "entries": expected - 1}
                if known_head and r["seq"] == int(known_head["seq"]):
                    if r["hash"] != known_head["hash"]:
                        return {"intact": False, "broken_at": r["seq"], "entries": expected, "reason": "history was rewritten"}
                    seen_known = True
                prev, expected = r["hash"], expected + 1
        if not seen_known:
            return {"intact": False, "broken_at": expected, "entries": expected - 1, "reason": "entries are missing at the end"}
        return {"intact": True, "broken_at": None, "entries": expected - 1}

    def entries(self, limit: int = 100, before: Optional[int] = None, action: str = "", actor: str = "") -> List[Dict[str, object]]:
        with self.database.connect() as db:
            rows = db.execute("SELECT * FROM audit WHERE (? IS NULL OR seq < ?) AND (? = '' OR action = ?) AND (? = '' OR actor = ?) ORDER BY seq DESC LIMIT ?",
                              (before, before, action, action, actor, actor, max(1, min(int(limit), 1000)))).fetchall()
        return [{**dict(r), "detail": json.loads(r["detail"])} for r in rows]

    def export(self) -> Iterator[str]:
        """Every entry as a JSON line, oldest first."""
        with self.database.connect() as db:
            for r in db.execute("SELECT * FROM audit ORDER BY seq"):
                yield json.dumps({**dict(r), "detail": json.loads(r["detail"])}, ensure_ascii=False)
