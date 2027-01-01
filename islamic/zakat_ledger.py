#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""Zakat assets, dated metal prices and exchange rates, assessment and payment history."""

import math
import re
from datetime import date
from typing import Dict, List, Optional

import safe_fetch
from prayer_calc import ZAKAT_CATEGORIES, calculate_zakat, gregorian_to_hijri
from store import Store, clean_text, now_iso, parse_day

ASSET_KINDS = ("cash", "gold", "silver", "trade_goods", "investments", "receivable", "debt")
GRAMS_PER_TROY_OUNCE = 31.1034768
DEFAULT_MAX_AGE_DAYS = 7


class MissingPrice(ValueError):
    """A price or exchange rate is needed and the user has not entered one."""


def currency_code(value: object) -> str:
    code = str(value or "").strip().upper()
    if not re.fullmatch("[A-Z]{3}", code):
        raise ValueError("currency must be a three-letter code such as EGP")
    return code


def amount(value: object, name: str = "amount", positive: bool = True) -> float:
    number = float(value)
    if not math.isfinite(number) or number < 0 or (positive and number == 0) or number > 1e15:
        raise ValueError(f"{name} must be a positive number")
    return number


class ZakatLedger:
    def __init__(self, store: Store, max_age_days: int = DEFAULT_MAX_AGE_DAYS):
        self.store, self.max_age_days = store, max_age_days

    # --- Prices -----------------------------------------------------------------
    def set_price(self, metal: str, price_per_gram: float, currency: str, as_of: Optional[str] = None,
                  source: str = "entered by user") -> Dict[str, object]:
        """Price of one gram of pure (24 karat / 999) metal."""
        if metal not in ("gold", "silver"):
            raise ValueError("metal must be gold or silver")
        price, day = amount(price_per_gram, "price"), parse_day(as_of)
        if day > date.today():
            raise ValueError("the price date is in the future")
        with self.store.connect() as db:
            db.execute("INSERT INTO metal_prices (metal, currency, price_per_gram, as_of, source) VALUES (?,?,?,?,?)",
                       (metal, currency_code(currency), price, day.isoformat(), clean_text(source, 300)))
        return self.price(metal, currency)

    def price(self, metal: str, currency: str, today: Optional[str] = None) -> Optional[Dict[str, object]]:
        """Latest price in a currency, converted from another one when a rate was entered."""
        code = currency_code(currency)
        with self.store.connect() as db:
            rows = db.execute("SELECT * FROM metal_prices WHERE metal = ? ORDER BY as_of DESC, id DESC", (metal,)).fetchall()
        for row in [r for r in rows if r["currency"] == code] + [r for r in rows if r["currency"] != code]:
            try:
                rate = self.rate(row["currency"], code, today)
            except MissingPrice:
                continue
            age = (parse_day(today) - date.fromisoformat(row["as_of"])).days
            return {"metal": metal, "currency": code, "price_per_gram": row["price_per_gram"] * rate["rate"],
                    "as_of": row["as_of"], "age_days": age, "source": row["source"],
                    "stale": age > self.max_age_days or rate["stale"], "converted_from": None if row["currency"] == code else row["currency"]}
        return None

    def price_history(self, metal: Optional[str] = None) -> List[Dict[str, object]]:
        with self.store.connect() as db:
            return [dict(r) for r in db.execute("SELECT * FROM metal_prices WHERE ? IS NULL OR metal = ? ORDER BY as_of DESC, id DESC LIMIT 500", (metal, metal))]

    def refresh_price(self, metal: str, url: str, path: str, currency: str, unit: str = "gram") -> Dict[str, object]:
        """Read the price from a JSON address chosen by the user, e.g. path 'data.price', unit 'ounce'."""
        if unit not in ("gram", "ounce"):
            raise ValueError("unit must be gram or ounce")
        data = safe_fetch.get_json(url, configured=[safe_fetch.origin(url)])
        value = amount(safe_fetch.pick(data, clean_text(path, 200)), "price")
        if unit == "ounce":
            value /= GRAMS_PER_TROY_OUNCE
        return self.set_price(metal, value, currency, source=f"fetched from {safe_fetch.origin(url)[0]}")

    def set_rate(self, base: str, quote: str, rate: float, as_of: Optional[str] = None, source: str = "entered by user") -> Dict[str, object]:
        """One unit of `base` is worth `rate` units of `quote`."""
        b, q = currency_code(base), currency_code(quote)
        if b == q:
            raise ValueError("the two currencies are the same")
        with self.store.connect() as db:
            db.execute("INSERT OR REPLACE INTO fx_rates VALUES (?,?,?,?,?)",
                       (b, q, amount(rate, "rate"), parse_day(as_of).isoformat(), clean_text(source, 300)))
        return self.rate(b, q)

    def rate(self, base: str, quote: str, today: Optional[str] = None) -> Dict[str, object]:
        if base == quote:
            return {"base": base, "quote": quote, "rate": 1.0, "as_of": None, "stale": False}
        with self.store.connect() as db:
            row = db.execute("SELECT * FROM fx_rates WHERE (base=? AND quote=?) OR (base=? AND quote=?) ORDER BY as_of DESC LIMIT 1",
                             (base, quote, quote, base)).fetchone()
        if row is None:
            raise MissingPrice(f"no exchange rate between {base} and {quote}; enter one first")
        value = row["rate"] if row["base"] == base else 1.0 / row["rate"]
        age = (parse_day(today) - date.fromisoformat(row["as_of"])).days
        return {"base": base, "quote": quote, "rate": value, "as_of": row["as_of"], "stale": age > self.max_age_days}

    def rates(self) -> List[Dict[str, object]]:
        with self.store.connect() as db:
            return [dict(r) for r in db.execute("SELECT * FROM fx_rates ORDER BY base, quote")]

    # --- Assets ----------------------------------------------------------------------
    def add_asset(self, kind: str, value: float, currency: Optional[str] = None, label: str = "",
                  karat: Optional[float] = None, acquired_on: Optional[str] = None) -> Dict[str, object]:
        """Gold and silver are given in grams (gold with its karat); everything else in a currency."""
        if kind not in ASSET_KINDS:
            raise ValueError(f"kind must be one of {list(ASSET_KINDS)}")
        metal = kind in ("gold", "silver")
        code = None if metal else currency_code(currency)
        if kind == "gold":
            karat = float(karat or 24)
            if not 1 <= karat <= 24:
                raise ValueError("karat must be between 1 and 24")
        else:
            karat = None
        day = parse_day(acquired_on).isoformat() if acquired_on else None
        with self.store.connect() as db:
            cur = db.execute("INSERT INTO zakat_assets (kind, label, amount, currency, karat, acquired_on, updated_at) VALUES (?,?,?,?,?,?,?)",
                             (kind, clean_text(label, 100) or kind, amount(value), code, karat, day, now_iso()))
            return dict(db.execute("SELECT * FROM zakat_assets WHERE id=?", (cur.lastrowid,)).fetchone())

    def update_asset(self, asset_id: int, value: float) -> Dict[str, object]:
        with self.store.connect() as db:
            if not db.execute("UPDATE zakat_assets SET amount=?, updated_at=? WHERE id=?",
                              (amount(value, positive=False), now_iso(), int(asset_id))).rowcount:
                raise LookupError("asset not found")
            return dict(db.execute("SELECT * FROM zakat_assets WHERE id=?", (int(asset_id),)).fetchone())

    def delete_asset(self, asset_id: int) -> bool:
        with self.store.connect() as db:
            return db.execute("DELETE FROM zakat_assets WHERE id=?", (int(asset_id),)).rowcount > 0

    def assets(self) -> List[Dict[str, object]]:
        with self.store.connect() as db:
            return [dict(r) for r in db.execute("SELECT * FROM zakat_assets ORDER BY id")]

    def assess(self, currency: str, standard: str = "gold", today: Optional[str] = None) -> Dict[str, object]:
        """Zakat on the recorded assets. Raises MissingPrice instead of guessing a price or a rate."""
        code, std = currency_code(currency), str(standard).strip().lower()
        if std not in ("gold", "silver"):
            raise ValueError("standard must be 'gold' or 'silver'")
        rows, used, warnings = self.assets(), {}, []
        totals = {"cash": 0.0, "investments": 0.0, "trade_goods": 0.0, "receivable": 0.0, "debt": 0.0}
        grams = {"gold": 0.0, "silver": 0.0}
        pending, day = [], parse_day(today)
        for row in rows:
            if row["kind"] in grams:
                grams[row["kind"]] += row["amount"] * ((row["karat"] or 24) / 24.0 if row["kind"] == "gold" else 1.0)
            else:
                rate = self.rate(row["currency"], code, today)
                if rate["stale"]:
                    warnings.append(f"The {row['currency']}/{code} rate is from {rate['as_of']}.")
                totals[row["kind"]] += row["amount"] * rate["rate"]
            if row["acquired_on"] and (day - date.fromisoformat(row["acquired_on"])).days < 354:
                pending.append(row["id"])
        for metal in ("gold", "silver"):
            if std == metal or grams[metal]:
                price = self.price(metal, code, today)
                if price is None:
                    raise MissingPrice(f"no {metal} price in {code}; enter today's price per gram first")
                used[metal] = price
                if price["stale"]:
                    warnings.append(f"The {metal} price is from {price['as_of']} ({price['age_days']} days old). Enter a current one.")
        if pending:
            warnings.append("Some assets have been held for less than a lunar year (see hawl_pending).")
        result = calculate_zakat(
            cash=totals["cash"], gold_grams=grams["gold"], silver_grams=grams["silver"], investments=totals["investments"],
            business_goods=totals["trade_goods"], receivables=totals["receivable"], short_term_debts=totals["debt"],
            gold_price_per_gram=used["gold"]["price_per_gram"] if "gold" in used else None,
            silver_price_per_gram=used["silver"]["price_per_gram"] if "silver" in used else None,
            standard=std, currency=code)
        paid = self._paid_in_year(code, gregorian_to_hijri(day.year, day.month, day.day)["year"], today)
        result.update(prices=used, warnings=sorted(set(warnings)), hawl_pending=pending, assets=len(rows),
                      paid_this_hijri_year=round(paid, 2), remaining=round(max(0.0, result["zakat_due"] - paid), 2))
        return result

    # --- Payments -----------------------------------------------------------------------
    def add_payment(self, value: float, currency: str, paid_on: Optional[str] = None, recipient: str = "",
                    category: str = "", note: str = "") -> Dict[str, object]:
        if category and category not in {c["key"] for c in ZAKAT_CATEGORIES}:
            raise ValueError("category must be one of the eight zakat categories")
        day = parse_day(paid_on)
        year = gregorian_to_hijri(day.year, day.month, day.day)["year"]
        with self.store.connect() as db:
            cur = db.execute("INSERT INTO zakat_payments (paid_on, amount, currency, recipient, category, hijri_year, note) VALUES (?,?,?,?,?,?,?)",
                             (day.isoformat(), amount(value), currency_code(currency), clean_text(recipient, 200), category, year, clean_text(note, 1000)))
            return dict(db.execute("SELECT * FROM zakat_payments WHERE id=?", (cur.lastrowid,)).fetchone())

    def payments(self, hijri_year: Optional[int] = None) -> Dict[str, object]:
        with self.store.connect() as db:
            rows = [dict(r) for r in db.execute("SELECT * FROM zakat_payments WHERE ? IS NULL OR hijri_year = ? ORDER BY paid_on DESC, id DESC",
                                                (hijri_year, hijri_year))]
        totals: Dict[str, Dict[str, float]] = {}
        for r in rows:
            year = totals.setdefault(str(r["hijri_year"]), {})
            year[r["currency"]] = round(year.get(r["currency"], 0.0) + r["amount"], 2)
        return {"payments": rows, "totals_by_hijri_year": totals}

    def delete_payment(self, payment_id: int) -> bool:
        with self.store.connect() as db:
            return db.execute("DELETE FROM zakat_payments WHERE id=?", (int(payment_id),)).rowcount > 0

    def _paid_in_year(self, code: str, year: int, today: Optional[str]) -> float:
        return sum(p["amount"] * self.rate(p["currency"], code, today)["rate"] for p in self.payments(year)["payments"])
