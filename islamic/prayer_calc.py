#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
Halal OS Islamic Calculation Services (halal-islamic)
Real astronomical solar position formulas (NOAA / PrayTimes) for prayer times
across 12+ standard calculation methods, Shafi/Hanafi Asr, high-latitude fallback,
spherical trigonometry Qibla bearing & Haversine distance, Gregorian <-> Hijri
lunar calendar conversion, Islamic events, and Shariah Zakat engine.
"""

import argparse
import json
import math
import sys
from datetime import date as date_cls, datetime, timedelta, timezone as timezone_cls
from typing import Dict, List, Optional, Tuple

# Ensure stdout/stderr handle UTF-8 cleanly on Windows
if hasattr(sys.stdout, "reconfigure"):
    try:
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
        sys.stderr.reconfigure(encoding="utf-8", errors="replace")
    except Exception:
        pass

KAABA_LAT = 21.422487
KAABA_LON = 39.826206
EARTH_RADIUS_KM = 6371.0088

# 12 standard Islamic prayer calculation methods
CALCULATION_METHODS: Dict[str, Dict[str, Optional[float]]] = {
    "egyptian": {"name": "Egyptian General Authority of Survey", "fajr": 19.5, "isha": 17.5, "isha_min": None, "maghrib": 0.8333},
    "mwl": {"name": "Muslim World League", "fajr": 18.0, "isha": 17.0, "isha_min": None, "maghrib": 0.8333},
    "isna": {"name": "Islamic Society of North America", "fajr": 15.0, "isha": 15.0, "isha_min": None, "maghrib": 0.8333},
    "umm_al_qura": {"name": "Umm Al-Qura University, Makkah", "fajr": 18.5, "isha": None, "isha_min": 90.0, "maghrib": 0.8333},
    "karachi": {"name": "University of Islamic Sciences, Karachi", "fajr": 18.0, "isha": 18.0, "isha_min": None, "maghrib": 0.8333},
    "tehran": {"name": "Institute of Geophysics, University of Tehran", "fajr": 17.7, "isha": 14.0, "isha_min": None, "maghrib": 4.5},
    "jafari": {"name": "Shia Ithna-Ashari (Jafari)", "fajr": 16.0, "isha": 14.0, "isha_min": None, "maghrib": 4.0},
    "gulf": {"name": "Gulf Region", "fajr": 19.5, "isha": None, "isha_min": 90.0, "maghrib": 0.8333},
    "kuwait": {"name": "Kuwait", "fajr": 18.0, "isha": 17.5, "isha_min": None, "maghrib": 0.8333},
    "qatar": {"name": "Qatar", "fajr": 18.0, "isha": None, "isha_min": 90.0, "maghrib": 0.8333},
    "singapore": {"name": "MUIS Singapore", "fajr": 20.0, "isha": 18.0, "isha_min": None, "maghrib": 0.8333},
    "turkey": {"name": "Diyanet Isleri Baskanligi, Turkey", "fajr": 18.0, "isha": 17.0, "isha_min": None, "maghrib": 0.8333},
}

METHOD_ALIASES = {
    "egypt": "egyptian",
    "makkah": "umm_al_qura",
    "mecca": "umm_al_qura",
    "ummalqura": "umm_al_qura",
    "muslim_world_league": "mwl",
    "diyanet": "turkey",
}

WORLD_CITIES: Dict[str, Dict[str, object]] = {
    "cairo": {"name": "Cairo, Egypt", "name_ar": "القاهرة", "lat": 30.0444, "lon": 31.2357, "tz": 2.0, "method": "egyptian"},
    "makkah": {"name": "Makkah, Saudi Arabia", "name_ar": "مكة المكرمة", "lat": 21.4225, "lon": 39.8262, "tz": 3.0, "method": "umm_al_qura"},
    "madinah": {"name": "Madinah, Saudi Arabia", "name_ar": "المدينة المنورة", "lat": 24.4672, "lon": 39.6111, "tz": 3.0, "method": "umm_al_qura"},
    "riyadh": {"name": "Riyadh, Saudi Arabia", "name_ar": "الرياض", "lat": 24.7136, "lon": 46.6753, "tz": 3.0, "method": "umm_al_qura"},
    "dubai": {"name": "Dubai, UAE", "name_ar": "دبي", "lat": 25.2048, "lon": 55.2708, "tz": 4.0, "method": "gulf"},
    "istanbul": {"name": "Istanbul, Turkey", "name_ar": "إسطنبول", "lat": 41.0082, "lon": 28.9784, "tz": 3.0, "method": "turkey"},
    "london": {"name": "London, UK", "name_ar": "لندن", "lat": 51.5074, "lon": -0.1278, "tz": 0.0, "method": "mwl"},
    "new_york": {"name": "New York, USA", "name_ar": "نيويورك", "lat": 40.7128, "lon": -74.0060, "tz": -5.0, "method": "isna"},
    "jakarta": {"name": "Jakarta, Indonesia", "name_ar": "جاكرتا", "lat": -6.2088, "lon": 106.8456, "tz": 7.0, "method": "singapore"},
    "kuala_lumpur": {"name": "Kuala Lumpur, Malaysia", "name_ar": "كوالالمبور", "lat": 3.1390, "lon": 101.6869, "tz": 8.0, "method": "singapore"},
    "tokyo": {"name": "Tokyo, Japan", "name_ar": "طوكيو", "lat": 35.6762, "lon": 139.6503, "tz": 9.0, "method": "mwl"},
    "karachi": {"name": "Karachi, Pakistan", "name_ar": "كراتشي", "lat": 24.8607, "lon": 67.0011, "tz": 5.0, "method": "karachi"},
    "lahore": {"name": "Lahore, Pakistan", "name_ar": "لاهور", "lat": 31.5204, "lon": 74.3587, "tz": 5.0, "method": "karachi"},
    "paris": {"name": "Paris, France", "name_ar": "باريس", "lat": 48.8566, "lon": 2.3522, "tz": 1.0, "method": "mwl"},
    "berlin": {"name": "Berlin, Germany", "name_ar": "برلين", "lat": 52.5200, "lon": 13.4050, "tz": 1.0, "method": "mwl"},
    "toronto": {"name": "Toronto, Canada", "name_ar": "تورونتو", "lat": 43.6532, "lon": -79.3832, "tz": -5.0, "method": "isna"},
    "sydney": {"name": "Sydney, Australia", "name_ar": "سيدني", "lat": -33.8688, "lon": 151.2093, "tz": 10.0, "method": "mwl"},
    "moscow": {"name": "Moscow, Russia", "name_ar": "موسكو", "lat": 55.7558, "lon": 37.6173, "tz": 3.0, "method": "mwl"},
    "oslo": {"name": "Oslo, Norway", "name_ar": "أوسلو", "lat": 59.9139, "lon": 10.7522, "tz": 1.0, "method": "mwl"},
}

# The numeric "tz" above is standard time. The zone gives the clock people actually use (summer time).
_CITY_ZONES = {
    "cairo": "Africa/Cairo", "makkah": "Asia/Riyadh", "madinah": "Asia/Riyadh", "riyadh": "Asia/Riyadh",
    "dubai": "Asia/Dubai", "istanbul": "Europe/Istanbul", "london": "Europe/London", "new_york": "America/New_York",
    "jakarta": "Asia/Jakarta", "kuala_lumpur": "Asia/Kuala_Lumpur", "tokyo": "Asia/Tokyo", "karachi": "Asia/Karachi",
    "lahore": "Asia/Karachi", "paris": "Europe/Paris", "berlin": "Europe/Berlin", "toronto": "America/Toronto",
    "sydney": "Australia/Sydney", "moscow": "Europe/Moscow", "oslo": "Europe/Oslo",
}
for _key, _zone in _CITY_ZONES.items():
    WORLD_CITIES[_key]["zone"] = _zone

HIJRI_MONTHS_AR = [
    "مُحَرَّم", "صَفَر", "رَبِيع الأَوَّل", "رَبِيع الآخِر",
    "جُمَادَى الأُولَى", "جُمَادَى الآخِرَة", "رَجَب", "شَعْبَان",
    "رَمَضَان", "شَوَّال", "ذُو القَعْدَة", "ذُو الحِجَّة",
]

HIJRI_MONTHS_EN = [
    "Muharram", "Safar", "Rabi' al-Awwal", "Rabi' al-Thani",
    "Jumada al-Ula", "Jumada al-Akhirah", "Rajab", "Sha'ban",
    "Ramadan", "Shawwal", "Dhu al-Qi'dah", "Dhu al-Hijjah",
]

ZAKAT_CATEGORIES = [
    {"key": "fuqara", "ar": "الفقراء", "en": "The Poor (Al-Fuqara)"},
    {"key": "masakin", "ar": "المساكين", "en": "The Needy (Al-Masakin)"},
    {"key": "amilina", "ar": "العاملون عليها", "en": "Zakat Administrators"},
    {"key": "muallafa", "ar": "المؤلفة قلوبهم", "en": "Reconciliation of Hearts"},
    {"key": "riqab", "ar": "في الرقاب", "en": "Freeing Captives / Debt Relief"},
    {"key": "gharimin", "ar": "الغارمون", "en": "Those in Debt"},
    {"key": "sabilillah", "ar": "في سبيل الله", "en": "In the Cause of Allah"},
    {"key": "ibnsabil", "ar": "ابن السبيل", "en": "The Wayfarer / Stranded Traveler"},
]


def _fix_angle(a: float) -> float:
    a = a - 360.0 * math.floor(a / 360.0)
    return a + 360.0 if a < 0.0 else a


def _fix_hour(h: float) -> float:
    h = h - 24.0 * math.floor(h / 24.0)
    return h + 24.0 if h < 0.0 else h


def _dtr(deg: float) -> float:
    return math.radians(deg)


def _rtd(rad: float) -> float:
    return math.degrees(rad)


def _julian_day(year: int, month: int, day: int) -> float:
    if month <= 2:
        year -= 1
        month += 12
    a = math.floor(year / 100.0)
    b = 2 - a + math.floor(a / 4.0)
    return (
        math.floor(365.25 * (year + 4716))
        + math.floor(30.6001 * (month + 1))
        + day
        + b
        - 1524.5
    )


def _sun_position(jd: float) -> Tuple[float, float]:
    """Returns (declination_deg, equation_of_time_hours) for a given Julian Day."""
    d = jd - 2451545.0
    g = _fix_angle(357.529 + 0.98560028 * d)
    q = _fix_angle(280.459 + 0.98564736 * d)
    l_sun = _fix_angle(q + 1.915 * math.sin(_dtr(g)) + 0.020 * math.sin(_dtr(2.0 * g)))

    e = 23.439 - 0.00000036 * d
    ra = _rtd(math.atan2(math.cos(_dtr(e)) * math.sin(_dtr(l_sun)), math.cos(_dtr(l_sun)))) / 15.0
    ra = _fix_hour(ra)
    decl = _rtd(math.asin(math.sin(_dtr(e)) * math.sin(_dtr(l_sun))))

    eqt = q / 15.0 - ra
    if eqt > 12.0:
        eqt -= 24.0
    elif eqt < -12.0:
        eqt += 24.0
    return decl, eqt


def _format_time(hours: float) -> str:
    h = _fix_hour(hours)
    total_minutes = int(round(h * 60.0)) % (24 * 60)
    hh = total_minutes // 60
    mm = total_minutes % 60
    return f"{hh:02d}:{mm:02d}"


def normalize_method(method: str) -> str:
    key = (method or "egyptian").strip().lower().replace("-", "_").replace(" ", "_")
    key = METHOD_ALIASES.get(key, key)
    if key not in CALCULATION_METHODS:
        raise ValueError(f"Unsupported calculation method '{method}'. Valid: {sorted(CALCULATION_METHODS.keys())}")
    return key


def _trunc_div(a: int, b: int) -> int:
    """Truncating integer division matching C/Rust `/` for exact calendar math."""
    return int(a / b)


def _gregorian_to_jd(year: int, month: int, day: int) -> int:
    m = month
    y = year
    d = day
    return (
        _trunc_div(1461 * (y + 4800 + _trunc_div(m - 14, 12)), 4)
        + _trunc_div(367 * (m - 2 - 12 * _trunc_div(m - 14, 12)), 12)
        - _trunc_div(3 * _trunc_div(y + 4900 + _trunc_div(m - 14, 12), 100), 4)
        + d
        - 32075
    )


def _jd_to_gregorian(jd: int) -> Tuple[int, int, int]:
    l = jd + 68569
    n = _trunc_div(4 * l, 146097)
    l = l - _trunc_div(146097 * n + 3, 4)
    i = _trunc_div(4000 * (l + 1), 1461001)
    l = l - _trunc_div(1461 * i, 4) + 31
    j = _trunc_div(80 * l, 2447)
    g_day = l - _trunc_div(2447 * j, 80)
    l = _trunc_div(j, 11)
    g_month = j + 2 - 12 * l
    g_year = 100 * (n - 49) + i + l
    return int(g_year), int(g_month), int(g_day)


def gregorian_to_hijri(year: int, month: int, day: int) -> Dict[str, object]:
    """Fliegel-Van Flandern / Kuwaiti tabular Gregorian-to-Hijri converter."""
    jd = _gregorian_to_jd(year, month, day)
    l = jd - 1948440 + 10632
    n = _trunc_div(l - 1, 10631)
    l = l - 10631 * n + 354
    j = _trunc_div(10985 - l, 5316) * _trunc_div(50 * l, 17719) + _trunc_div(l, 5670) * _trunc_div(43 * l, 15238)
    l = l - _trunc_div(30 - j, 15) * _trunc_div(17719 * j, 50) - _trunc_div(j, 16) * _trunc_div(15238 * j, 43) + 29
    h_month = _trunc_div(24 * l, 709)
    h_day = l - _trunc_div(709 * h_month, 24)
    h_year = 30 * n + j - 30
    idx = max(0, min(11, h_month - 1))
    return {
        "year": int(h_year),
        "month": int(h_month),
        "day": int(h_day),
        "month_name_ar": HIJRI_MONTHS_AR[idx],
        "month_name_en": HIJRI_MONTHS_EN[idx],
        "formatted_ar": f"{h_day} {HIJRI_MONTHS_AR[idx]} {h_year} هـ",
        "formatted_en": f"{h_day} {HIJRI_MONTHS_EN[idx]} {h_year} AH",
    }


def hijri_to_gregorian(year: int, month: int, day: int) -> Tuple[int, int, int]:
    """Exact inverse of gregorian_to_hijri using Fliegel-Van Flandern tabular JD."""
    jd = (
        _trunc_div(11 * year + 3, 30)
        + 354 * year
        + 30 * month
        - _trunc_div(month - 1, 2)
        + day
        + 1948440
        - 385
    )
    return _jd_to_gregorian(jd)


def hijri_month(year: int, month: int, adjust_days: int = 0) -> Dict[str, object]:
    """
    Every day of a Hijri month with its Gregorian date, weekday and occasion.
    `adjust_days` (-2..2) moves the tabular calendar to match a local moon sighting.
    """
    if not 1 <= month <= 12 or not 1 <= year <= 9999:
        raise ValueError("Hijri year or month is out of range")
    if not -2 <= adjust_days <= 2:
        raise ValueError("adjust_days must be between -2 and 2")
    first = date_cls(*hijri_to_gregorian(year, month, 1)) + timedelta(days=adjust_days)
    after = date_cls(*(hijri_to_gregorian(year, month + 1, 1) if month < 12 else hijri_to_gregorian(year + 1, 1, 1)))
    length = (after + timedelta(days=adjust_days) - first).days
    occasions = {e["hijri"]: e for e in get_islamic_events(year)}
    days = []
    for n in range(1, length + 1):
        g = first + timedelta(days=n - 1)
        event = occasions.get(f"{n} {HIJRI_MONTHS_EN[month - 1]} {year} AH")
        days.append({"day": n, "gregorian": g.isoformat(), "weekday": g.isoweekday(),
                     "event_en": event["name_en"] if event else None, "event_ar": event["name_ar"] if event else None,
                     "white_day": 13 <= n <= 15})
    return {"year": year, "month": month, "name_ar": HIJRI_MONTHS_AR[month - 1], "name_en": HIJRI_MONTHS_EN[month - 1],
            "length": length, "adjust_days": adjust_days, "method": "tabular", "days": days}


def days_until_ramadan(ref_date: Optional[date_cls] = None) -> Dict[str, object]:
    if ref_date is None:
        ref_date = datetime.now().date()
    h = gregorian_to_hijri(ref_date.year, ref_date.month, ref_date.day)
    target_h_year = h["year"] if h["month"] < 9 else (h["year"] + 1 if h["month"] > 9 else h["year"])
    in_ramadan = h["month"] == 9
    if in_ramadan:
        return {"in_ramadan": True, "hijri_year": h["year"], "ramadan_day": h["day"], "days_remaining": 0}
    gy, gm, gd = hijri_to_gregorian(target_h_year, 9, 1)
    ramadan_start = date_cls(gy, gm, gd)
    delta = (ramadan_start - ref_date).days
    return {
        "in_ramadan": False,
        "hijri_year": target_h_year,
        "estimated_start_gregorian": ramadan_start.isoformat(),
        "days_remaining": max(0, delta),
    }


def get_islamic_events(hijri_year: int) -> List[Dict[str, object]]:
    events = [
        ("Islamic New Year", "رأس السنة الهجرية", 1, 1),
        ("Day of Ashura", "يوم عاشوراء", 1, 10),
        ("Start of Ramadan", "بداية شهر رمضان", 9, 1),
        ("Laylat al-Qadr (27th night)", "ليلة القدر (27 رمضان)", 9, 27),
        ("Eid al-Fitr", "عيد الفطر المبارك", 10, 1),
        ("Day of Arafah", "يوم عرفة", 12, 9),
        ("Eid al-Adha", "عيد الأضحى المبارك", 12, 10),
    ]
    result = []
    for name_en, name_ar, hm, hd in events:
        gy, gm, gd = hijri_to_gregorian(hijri_year, hm, hd)
        result.append({
            "name_en": name_en,
            "name_ar": name_ar,
            "hijri": f"{hd} {HIJRI_MONTHS_EN[hm - 1]} {hijri_year} AH",
            "gregorian": f"{gy:04d}-{gm:02d}-{gd:02d}",
        })
    return result


def utc_offset(zone: Optional[str], day: date_cls, fallback: float = 0.0) -> float:
    """UTC offset in hours at noon of `day` in an IANA zone; `fallback` when no time zone data is installed."""
    if not zone:
        return float(fallback)
    try:
        from zoneinfo import ZoneInfo

        offset = datetime(day.year, day.month, day.day, 12, tzinfo=ZoneInfo(zone)).utcoffset()
    except (KeyError, ValueError, OSError):  # ZoneInfoNotFoundError is a KeyError
        return float(fallback)
    return offset.total_seconds() / 3600.0


def city_now(city: Dict[str, object], now_utc: Optional[datetime] = None) -> Tuple[datetime, float]:
    """Current wall-clock time in a WORLD_CITIES entry and its UTC offset."""
    moment = (now_utc or datetime.now(timezone_cls.utc)).replace(tzinfo=None)
    offset = utc_offset(city.get("zone"), moment.date(), float(city["tz"]))
    return moment + timedelta(hours=offset), offset


# Used only when a caller gives no price. They are examples, far below the market, and every
# result that relies on them says so.
EXAMPLE_GOLD_PRICE = 75.0
EXAMPLE_SILVER_PRICE = 0.95
ZAKAT_PRICE_WARNING = (
    "No current gold/silver price was given, so an outdated example price was used. "
    "Enter today's price per gram before relying on this result."
)


def calculate_zakat(
    cash: float = 0.0,
    gold_grams: float = 0.0,
    silver_grams: float = 0.0,
    investments: float = 0.0,
    business_goods: float = 0.0,
    receivables: float = 0.0,
    short_term_debts: float = 0.0,
    immediate_expenses: float = 0.0,
    gold_price_per_gram: Optional[float] = None,
    silver_price_per_gram: Optional[float] = None,
    standard: str = "gold",
    currency: str = "USD",
) -> Dict[str, object]:
    """Calculates Zakat (2.5% of net zakatable wealth >= Nisab). Flags results that rest on example prices."""
    std = standard.strip().lower()
    if std not in ("gold", "silver"):
        raise ValueError("standard must be 'gold' or 'silver'")
    needs_gold = std == "gold" or gold_grams > 0
    needs_silver = std == "silver" or silver_grams > 0
    example = (needs_gold and gold_price_per_gram is None) or (needs_silver and silver_price_per_gram is None)
    gold_price_per_gram = EXAMPLE_GOLD_PRICE if gold_price_per_gram is None else float(gold_price_per_gram)
    silver_price_per_gram = EXAMPLE_SILVER_PRICE if silver_price_per_gram is None else float(silver_price_per_gram)
    numbers = (cash, gold_grams, silver_grams, investments, business_goods, receivables, short_term_debts,
               immediate_expenses, gold_price_per_gram, silver_price_per_gram)
    if not all(math.isfinite(float(n)) for n in numbers):
        raise ValueError("amounts must be finite numbers")
    if gold_price_per_gram <= 0 or silver_price_per_gram <= 0:
        raise ValueError("metal prices must be positive")
    nisab = 595.0 * silver_price_per_gram if std == "silver" else 85.0 * gold_price_per_gram
    total_assets = (
        max(0.0, cash)
        + max(0.0, gold_grams) * gold_price_per_gram
        + max(0.0, silver_grams) * silver_price_per_gram
        + max(0.0, investments)
        + max(0.0, business_goods)
        + max(0.0, receivables)
    )
    total_liabilities = max(0.0, short_term_debts) + max(0.0, immediate_expenses)
    net_wealth = max(0.0, total_assets - total_liabilities)
    eligible = net_wealth >= nisab
    zakat_due = round(net_wealth * 0.025, 2) if eligible else 0.0
    return {
        "price_is_example": example,
        "price_warning": ZAKAT_PRICE_WARNING if example else None,
        "gold_price_per_gram": gold_price_per_gram if needs_gold else None,
        "silver_price_per_gram": silver_price_per_gram if needs_silver else None,
        "currency": currency,
        "standard": std,
        "nisab": round(nisab, 2),
        "total_assets": round(total_assets, 2),
        "total_liabilities": round(total_liabilities, 2),
        "net_wealth": round(net_wealth, 2),
        "is_eligible": eligible,
        "zakat_due": zakat_due,
        "rate": 0.025,
        "categories": ZAKAT_CATEGORIES,
    }


class PrayerCalculationEngine:
    def __init__(
        self,
        latitude: float,
        longitude: float,
        timezone: float,
        method: str = "egyptian",
        asr_juristic: str = "shafi",
        quiet: bool = False,
    ):
        self.lat = float(latitude)
        self.lon = float(longitude)
        self.tz = float(timezone)
        self.method = normalize_method(method)
        self.asr_juristic = (asr_juristic or "shafi").strip().lower()
        if self.asr_juristic not in ("shafi", "hanafi"):
            raise ValueError("asr_juristic must be 'shafi' or 'hanafi'")
        if not quiet:
            sign = "+" if self.tz >= 0 else ""
            print(
                f"[Islamic Services] Engine calibrated: {self.lat:.4f}°, {self.lon:.4f}° "
                f"(UTC{sign}{self.tz}, method={self.method}, asr={self.asr_juristic})"
            )

    def get_qibla_direction(self) -> float:
        """Calculates Qibla bearing angle (0-360° clockwise from true North)."""
        mecca_lat = _dtr(KAABA_LAT)
        mecca_lon = _dtr(KAABA_LON)
        curr_lat = _dtr(self.lat)
        curr_lon = _dtr(self.lon)
        lon_diff = mecca_lon - curr_lon

        y = math.sin(lon_diff) * math.cos(mecca_lat)
        x = math.cos(curr_lat) * math.sin(mecca_lat) - math.sin(curr_lat) * math.cos(mecca_lat) * math.cos(lon_diff)
        bearing = (_rtd(math.atan2(y, x)) + 360.0) % 360.0
        return bearing

    def get_qibla_distance_km(self) -> float:
        """Calculates great-circle Haversine distance to the Kaaba in km."""
        phi1 = _dtr(self.lat)
        phi2 = _dtr(KAABA_LAT)
        dphi = _dtr(KAABA_LAT - self.lat)
        dlam = _dtr(KAABA_LON - self.lon)
        a = math.sin(dphi / 2.0) ** 2 + math.cos(phi1) * math.cos(phi2) * math.sin(dlam / 2.0) ** 2
        c = 2.0 * math.atan2(math.sqrt(a), math.sqrt(max(0.0, 1.0 - a)))
        return EARTH_RADIUS_KM * c

    def _hour_angle(self, altitude_deg: float, decl_deg: float) -> Optional[float]:
        num = math.sin(_dtr(altitude_deg)) - math.sin(_dtr(self.lat)) * math.sin(_dtr(decl_deg))
        den = math.cos(_dtr(self.lat)) * math.cos(_dtr(decl_deg))
        if abs(den) < 1e-12:
            return None
        cos_h = num / den
        if cos_h < -1.0 or cos_h > 1.0:
            return None
        return _rtd(math.acos(cos_h)) / 15.0

    def _compute_solar_hours(self, year: int, month: int, day: int) -> Dict[str, float]:
        jd_base = _julian_day(year, month, day) - self.lon / 360.0
        params = CALCULATION_METHODS[self.method]
        fajr_angle = float(params["fajr"])
        isha_angle = params["isha"]
        isha_min = params["isha_min"]
        maghrib_angle = float(params["maghrib"] or 0.8333)
        asr_factor = 2.0 if self.asr_juristic == "hanafi" else 1.0

        t = {
            "fajr": 5.0 / 24.0,
            "sunrise": 6.0 / 24.0,
            "dhuhr": 12.0 / 24.0,
            "asr": 15.0 / 24.0,
            "sunset": 18.0 / 24.0,
            "maghrib": 18.0 / 24.0,
            "isha": 19.5 / 24.0,
        }

        out: Dict[str, float] = {}
        for _ in range(2):
            _, eqt_d = _sun_position(jd_base + t["dhuhr"])
            dhuhr = _fix_hour(12.0 - eqt_d)

            decl_sr, eqt_sr = _sun_position(jd_base + t["sunrise"])
            ha_sr = self._hour_angle(-0.8333, decl_sr)
            sunrise = (_fix_hour(12.0 - eqt_sr) - ha_sr) if ha_sr is not None else (dhuhr - 6.0)

            decl_ss, eqt_ss = _sun_position(jd_base + t["sunset"])
            ha_ss = self._hour_angle(-0.8333, decl_ss)
            sunset = (_fix_hour(12.0 - eqt_ss) + ha_ss) if ha_ss is not None else (dhuhr + 6.0)

            night = _fix_hour(sunrise - sunset)

            decl_f, eqt_f = _sun_position(jd_base + t["fajr"])
            ha_f = self._hour_angle(-fajr_angle, decl_f)
            if ha_f is not None:
                fajr = _fix_hour(12.0 - eqt_f) - ha_f
            else:
                fajr = sunrise - night * min(0.5, fajr_angle / 60.0)

            decl_a, eqt_a = _sun_position(jd_base + t["asr"])
            asr_alt = _rtd(math.atan(1.0 / (asr_factor + math.tan(abs(_dtr(self.lat - decl_a))))))
            ha_a = self._hour_angle(asr_alt, decl_a)
            asr = (_fix_hour(12.0 - eqt_a) + ha_a) if ha_a is not None else (dhuhr + 3.0)

            if maghrib_angle > 1.0:
                decl_m, eqt_m = _sun_position(jd_base + t["maghrib"])
                ha_m = self._hour_angle(-maghrib_angle, decl_m)
                maghrib = (_fix_hour(12.0 - eqt_m) + ha_m) if ha_m is not None else (sunset + 0.25)
            else:
                maghrib = sunset

            if isha_min is not None:
                isha = maghrib + (float(isha_min) / 60.0)
            else:
                decl_i, eqt_i = _sun_position(jd_base + t["isha"])
                ha_i = self._hour_angle(-float(isha_angle), decl_i)
                if ha_i is not None:
                    isha = _fix_hour(12.0 - eqt_i) + ha_i
                else:
                    isha = sunset + night * min(0.5, float(isha_angle) / 60.0)

            max_diff = night * 0.5
            if _fix_hour(sunrise - fajr) > max_diff:
                fajr = sunrise - night * (fajr_angle / 60.0)
            if isha_min is None and _fix_hour(isha - sunset) > max_diff:
                isha = sunset + night * (float(isha_angle) / 60.0)

            out = {
                "fajr": fajr,
                "sunrise": sunrise,
                "dhuhr": dhuhr,
                "asr": asr,
                "sunset": sunset,
                "maghrib": maghrib,
                "isha": isha,
            }
            for k, v in out.items():
                t[k] = _fix_hour(v) / 24.0

        offset = self.tz - self.lon / 15.0
        for k in out:
            out[k] = _fix_hour(out[k] + offset)
        return out

    def get_prayer_times(self, date: Optional[datetime] = None) -> Dict[str, str]:
        """Returns astronomically calculated HH:MM prayer schedule for the given date."""
        if date is None:
            date = datetime.now()
        hours = self._compute_solar_hours(date.year, date.month, date.day)
        return {
            "Fajr": _format_time(hours["fajr"]),
            "Shuruq": _format_time(hours["sunrise"]),
            "Dhuhr": _format_time(hours["dhuhr"]),
            "Asr": _format_time(hours["asr"]),
            "Maghrib": _format_time(hours["maghrib"]),
            "Isha": _format_time(hours["isha"]),
        }

    def get_next_prayer(self, now: Optional[datetime] = None) -> Dict[str, object]:
        if now is None:
            now = datetime.now()
        times = self.get_prayer_times(now)
        curr_min = now.hour * 60 + now.minute
        order = ["Fajr", "Shuruq", "Dhuhr", "Asr", "Maghrib", "Isha"]
        for name in order:
            hh, mm = map(int, times[name].split(":"))
            p_min = hh * 60 + mm
            if p_min > curr_min:
                diff = p_min - curr_min
                return {
                    "name": name,
                    "time": times[name],
                    "minutes_remaining": diff,
                    "formatted_remaining": f"{diff // 60:02d}h {diff % 60:02d}m",
                }
        tomorrow = now + timedelta(days=1)
        tmrw_fajr = self.get_prayer_times(tomorrow)["Fajr"]
        hh, mm = map(int, tmrw_fajr.split(":"))
        diff = (24 * 60 - curr_min) + (hh * 60 + mm)
        return {
            "name": "Fajr",
            "time": tmrw_fajr,
            "minutes_remaining": diff,
            "formatted_remaining": f"{diff // 60:02d}h {diff % 60:02d}m",
        }


def resolve_city(name: str) -> Optional[Dict[str, object]]:
    q = (name or "").strip().lower().replace(" ", "_")
    if q in WORLD_CITIES:
        return WORLD_CITIES[q]
    for key, info in WORLD_CITIES.items():
        if q in key or q in str(info["name"]).lower() or q in str(info["name_ar"]):
            return info
    return None


def main() -> None:
    parser = argparse.ArgumentParser(description="Halal OS Astronomical Islamic Calculation Engine")
    parser.add_argument("--city", help="City preset (e.g. cairo, makkah, london, new_york, jakarta)")
    parser.add_argument("--lat", type=float, default=None, help="Latitude in degrees")
    parser.add_argument("--lon", type=float, default=None, help="Longitude in degrees")
    parser.add_argument("--tz", type=float, default=None, help="UTC timezone offset in hours")
    parser.add_argument("--method", default=None, help="Calculation method (egyptian, mwl, isna, umm_al_qura, ...)")
    parser.add_argument("--asr", default="shafi", choices=["shafi", "hanafi"], help="Asr juristic school")
    parser.add_argument("--date", default=None, help="ISO date YYYY-MM-DD (default: today)")
    parser.add_argument("--json", action="store_true", help="Output machine-readable JSON")
    args = parser.parse_args()

    city_cfg = resolve_city(args.city) if args.city else WORLD_CITIES["cairo"]
    if city_cfg is None:
        print(f"Error: Unknown city '{args.city}'", file=sys.stderr)
        sys.exit(1)

    lat = args.lat if args.lat is not None else float(city_cfg["lat"])
    lon = args.lon if args.lon is not None else float(city_cfg["lon"])
    tz = args.tz if args.tz is not None else float(city_cfg["tz"])
    method = args.method if args.method is not None else str(city_cfg["method"])
    target_dt = datetime.strptime(args.date, "%Y-%m-%d") if args.date else datetime.now()

    calc = PrayerCalculationEngine(lat, lon, tz, method=method, asr_juristic=args.asr, quiet=args.json)
    prayers = calc.get_prayer_times(target_dt)
    qibla = calc.get_qibla_direction()
    dist = calc.get_qibla_distance_km()
    hijri = gregorian_to_hijri(target_dt.year, target_dt.month, target_dt.day)
    ramadan = days_until_ramadan(target_dt.date())

    if args.json:
        print(
            json.dumps(
                {
                    "date": target_dt.strftime("%Y-%m-%d"),
                    "hijri": hijri,
                    "ramadan": ramadan,
                    "coordinates": {"lat": lat, "lon": lon, "tz": tz},
                    "method": calc.method,
                    "asr": calc.asr_juristic,
                    "prayers": prayers,
                    "qibla_bearing_deg": round(qibla, 2),
                    "kaaba_distance_km": round(dist, 1),
                },
                ensure_ascii=False,
                indent=2,
            )
        )
        return

    print("☪ Halal OS Islamic Native Engine")
    print(f"  Date          : {target_dt.strftime('%Y-%m-%d')} | {hijri['formatted_ar']} ({hijri['formatted_en']})")
    print("\n--- Calculated Schedule ---")
    for name, t in prayers.items():
        print(f"  {name:8}: {t}")
    print(f"  Qibla Bearing : {qibla:.2f}° from True North ({dist:.1f} km to Kaaba)")


if __name__ == "__main__":
    main()
