#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""A private SQLite file and the small input checks that the edition modules share."""

import os
import re
import sqlite3
from contextlib import contextmanager
from typing import Iterator


class Database:
    def __init__(self, path: str, schema: str = ""):
        self.path = path
        os.makedirs(os.path.dirname(os.path.abspath(path)), exist_ok=True)
        os.close(os.open(path, os.O_RDWR | os.O_CREAT, 0o600))
        self.add_schema(schema)

    def add_schema(self, schema: str) -> None:
        with self.connect() as db:
            db.executescript(schema)

    @contextmanager
    def connect(self, exclusive: bool = False) -> Iterator[sqlite3.Connection]:
        """One transaction. `exclusive` takes the write lock first, for read-then-write steps."""
        db = sqlite3.connect(self.path, timeout=15, isolation_level=None)
        db.row_factory = sqlite3.Row
        db.execute("PRAGMA foreign_keys = ON")
        db.execute("BEGIN IMMEDIATE" if exclusive else "BEGIN")
        try:
            yield db
            if db.in_transaction:
                db.execute("COMMIT")
        except BaseException:
            if db.in_transaction:
                db.execute("ROLLBACK")
            raise
        finally:
            db.close()


def identifier(value: object, what: str = "name") -> str:
    text = str(value or "").strip()
    if not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9._@\-]{0,99}", text):
        raise ValueError(f"{what} may only hold letters, digits and . _ @ - (at most 100)")
    return text


def text_field(value: object, limit: int, what: str = "text", required: bool = True) -> str:
    text = str(value or "").strip()
    if (required and not text) or len(text) > limit:
        raise ValueError(f"{what} must have 1 to {limit} characters")
    return text
