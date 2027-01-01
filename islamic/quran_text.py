#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
Full offline Quran: Arabic text, translations, tajweed, tafsir, structure and search.
Reads the files that tools/vendor_quran.py wrote; nothing here changes the text.
"""

import gzip
import json
import os
import re
import unicodedata
from bisect import bisect_right
from functools import lru_cache
from typing import Dict, List, Optional, Tuple

from quran_hadith import QURAN_SURAHS, normalize_arabic

DATA_DIR = os.path.join(os.path.dirname(os.path.abspath(__file__)), "data")
LANGUAGES = ("en", "fr", "id", "ur")
UNITS = {"juz": 30, "hizb": 60, "quarter": 240, "page": 604, "surah": 114, "ayah": 6236}
TOTAL_AYAHS = 6236

_OPEN_TANWIN = re.compile("[\u08f0-\u08f2]")
_FOOTNOTE = re.compile(r"\[\d+\]")


@lru_cache(maxsize=None)
def _load(name: str) -> Dict[str, object]:
    path = os.path.join(DATA_DIR, *name.split("/"))
    opener = gzip.open if name.endswith(".gz") else open
    with opener(path, "rt", encoding="utf-8") as f:
        return json.load(f)


def meta() -> Dict[str, object]:
    return _load("quran/meta.json")


def check_ref(surah: object, ayah: object = 1) -> Tuple[int, int]:
    s, a = int(surah), int(ayah)
    if not 1 <= s <= 114:
        raise ValueError("surah must be between 1 and 114")
    if not 1 <= a <= int(QURAN_SURAHS[s - 1]["verses"]):
        raise ValueError(f"surah {s} has {QURAN_SURAHS[s - 1]['verses']} ayahs")
    return s, a


def to_index(surah: int, ayah: int) -> int:
    """0-based position of an ayah in the whole Quran."""
    return int(meta()["surahs"][surah - 1]["first"]) + ayah - 1


def from_index(index: int) -> Tuple[int, int]:
    if not 0 <= index < TOTAL_AYAHS:
        raise ValueError("ayah index out of range")
    firsts = [s["first"] for s in meta()["surahs"]]
    s = bisect_right(firsts, index)
    return s, index - firsts[s - 1] + 1


@lru_cache(maxsize=None)
def _starts(unit: str) -> List[int]:
    if unit == "ayah":
        return list(range(TOTAL_AYAHS))
    if unit == "surah":
        return [s["first"] for s in meta()["surahs"]]
    if unit not in UNITS:
        raise ValueError(f"unit must be one of {sorted(UNITS)}")
    return [to_index(s, a) for s, a in meta()[unit]]


def unit_range(unit: str, number: int) -> Tuple[int, int]:
    """First and last ayah index (inclusive) of a juz, hizb, quarter, page, surah or ayah."""
    starts = _starts(unit)
    if not 1 <= number <= len(starts):
        raise ValueError(f"{unit} must be between 1 and {len(starts)}")
    last = starts[number] - 1 if number < len(starts) else TOTAL_AYAHS - 1
    # Two pages can open inside the same ayah; the page still shows that ayah.
    return starts[number - 1], max(starts[number - 1], last)


def unit_of(unit: str, index: int) -> int:
    return bisect_right(_starts(unit), index)


def _langs(langs: object) -> List[str]:
    wanted = [x for x in (langs.split(",") if isinstance(langs, str) else list(langs or [])) if x]
    for lang in wanted:
        if lang not in LANGUAGES:
            raise ValueError(f"language must be one of {list(LANGUAGES)}")
    return wanted


def translation_info() -> List[Dict[str, object]]:
    keys = ("id", "lang", "dir", "name", "publisher", "version", "url", "license", "attribution")
    return [{k: _load(f"quran/{lang}.json")[k] for k in keys} for lang in LANGUAGES]


def ayah(surah: int, number: int, langs: object = ()) -> Dict[str, object]:
    s, a = check_ref(surah, number)
    i = to_index(s, a)
    item: Dict[str, object] = {
        "surah": s, "ayah": a, "key": f"{s}:{a}", "ar": _load("quran/ar.json")["surahs"][s - 1][a - 1],
        "juz": unit_of("juz", i), "hizb": unit_of("hizb", i), "page": unit_of("page", i),
        "sajda": [s, a] in meta()["sajda"],
    }
    wanted = _langs(langs)
    if wanted:
        item["tr"] = {}
        notes = {}
        for lang in wanted:
            book = _load(f"quran/{lang}.json")
            item["tr"][lang] = book["surahs"][s - 1][a - 1]
            note = book["notes"].get(f"{s}:{a}")
            if note:
                notes[lang] = note
        if notes:
            item["notes"] = notes
    return item


def _attribution(langs: List[str]) -> Dict[str, str]:
    return {lang: str(_load(f"quran/{lang}.json")["attribution"]) for lang in langs}


def passage(unit: str, number: int, langs: object = ()) -> Dict[str, object]:
    """All ayahs of one juz, hizb, quarter, page or surah."""
    first, last = unit_range(unit, int(number))
    wanted = _langs(langs)
    return {
        "unit": unit, "number": int(number), "count": last - first + 1,
        "from": "%d:%d" % from_index(first), "to": "%d:%d" % from_index(last),
        "ayahs": [ayah(*from_index(i), wanted) for i in range(first, last + 1)],
        "attribution": _attribution(wanted),
    }


def surah(number: int, langs: object = ()) -> Dict[str, object]:
    s, _ = check_ref(number)
    out = passage("surah", s, langs)
    info = QURAN_SURAHS[s - 1]
    out.update({k: info[k] for k in ("id", "name_ar", "name_en", "meaning_en", "verses", "type", "type_ar")})
    # The basmala is printed above every surah except al-Fatiha (where it is ayah 1) and at-Tawba.
    out["basmala"] = None if s in (1, 9) else _load("quran/ar.json")["surahs"][0][0]
    return out


# --- Search -----------------------------------------------------------------

def fold_arabic(text: str, dagger_alef: str = "ا") -> str:
    """Letters only. In Uthmani script a dagger alef stands for a written alef in modern spelling."""
    text = _OPEN_TANWIN.sub("", text).replace("\u0670", dagger_alef)
    text = re.sub("[\u06de\u06e9]", " ", text)
    text = normalize_arabic(text).replace("ء", "")
    text = re.sub(r"\s+", " ", re.sub("[^\u0621-\u064a ]", " ", text)).strip()
    return re.sub(r"(^| )يا (?=\S)", r"\1يا", text)  # the vocative is written joined or apart


def fold_latin(text: str) -> str:
    """Lower case without accents, footnote numbers or punctuation: 'Allāh[2]' -> 'allah'."""
    text = unicodedata.normalize("NFKD", _FOOTNOTE.sub("", text))
    text = "".join(c for c in text if not unicodedata.combining(c)).casefold()
    return re.sub(r"\s+", " ", re.sub(r"[^\w\s]", " ", re.sub("[ʿʾ'’‘`]", "", text))).strip()


@lru_cache(maxsize=None)
def _index(lang: str) -> List[Tuple[str, ...]]:
    """Searchable forms of every ayah, in mushaf order."""
    if lang == "ar":
        plain = [v for s in _load("quran/ar-plain.json")["surahs"] for v in s]
        uthmani = [v for s in _load("quran/ar.json")["surahs"] for v in s]
        return [(fold_arabic(p), fold_arabic(u), fold_arabic(u, "")) for p, u in zip(plain, uthmani)]
    fold = fold_arabic if lang == "ur" else fold_latin
    return [(fold(v),) for s in _load(f"quran/{lang}.json")["surahs"] for v in s]


def _score(forms: Tuple[str, ...], phrase: str, words: List[str]) -> int:
    best = 0
    for form in forms:
        padded = f" {form} "
        if f" {phrase} " in padded:
            best = max(best, 100)
        elif phrase in form:
            best = max(best, 80)
        elif len(words) > 1 and all(f" {w} " in padded for w in words):
            best = max(best, 60)
        elif len(words) > 1 and all(w in form for w in words):
            best = max(best, 40)
    return best


def search(query: str, lang: str = "auto", limit: int = 20, offset: int = 0, langs: object = ()) -> Dict[str, object]:
    """Search the whole Quran. lang: ar, en, fr, id, ur, or auto (Arabic letters -> ar and ur, else all Latin)."""
    query = (query or "").strip()
    if len(query) > 300:
        raise ValueError("query is longer than 300 characters")
    limit, offset = max(1, min(int(limit), 200)), max(0, int(offset))
    if lang == "auto":
        books = ["ar", "ur"] if re.search("[\u0600-\u06ff]", query) else ["en", "fr", "id"]
    elif lang in ("ar",) + LANGUAGES:
        books = [lang]
    else:
        raise ValueError("unknown language")
    hits: Dict[int, Tuple[int, str]] = {}
    for book in books:
        phrase = fold_arabic(query) if book in ("ar", "ur") else fold_latin(query)
        words = phrase.split()
        if not phrase:
            continue
        for i, forms in enumerate(_index(book)):
            score = _score(forms, phrase, words)
            if score and score > hits.get(i, (0, ""))[0]:
                hits[i] = (score, book)
        if book == "ar" and hits:
            break  # an Arabic match is a match in the Quran itself; the Urdu book is only a second choice
    ordered = sorted(hits.items(), key=lambda kv: (-kv[1][0], kv[0]))
    shown = _langs(langs) or [b for b in books if b != "ar"]
    rows = []
    for i, (score, book) in ordered[offset:offset + limit]:
        row = ayah(*from_index(i), shown if langs else ([book] if book != "ar" else []))
        row.update(score=score, matched_lang=book, surah_name_ar=QURAN_SURAHS[row["surah"] - 1]["name_ar"],
                   surah_name_en=QURAN_SURAHS[row["surah"] - 1]["name_en"])
        rows.append(row)
    return {"query": query, "total": len(hits), "offset": offset, "count": len(rows), "results": rows,
            "attribution": _attribution(sorted({r["matched_lang"] for r in rows} - {"ar"} | set(_langs(langs))))}


# --- Tafsir, tajweed, words -----------------------------------------------------

def tafsir(surah_id: int, number: int) -> Dict[str, object]:
    s, a = check_ref(surah_id, number)
    book = _load("quran/tafsir-jalalayn.json.gz")
    rows = book["surahs"][s - 1]
    found = a
    # The book comments some ayahs together with the one before; point there instead of showing nothing.
    while found > 1 and not rows[found - 1]:
        found -= 1
    return {"surah": s, "ayah": a, "text": rows[found - 1], "commented_at": f"{s}:{found}", "own_entry": found == a,
            "name": book["name"], "author": book["author"], "lang": "ar", "license": book["license"], "source": book["source"]}


def tajweed(surah_id: int, number: int) -> Dict[str, object]:
    s, a = check_ref(surah_id, number)
    book = _load("quran/tajweed.json.gz")
    text = _load("quran/ar.json")["surahs"][s - 1][a - 1]
    spans = []
    for start, end, rule in book["spans"].get(f"{s}:{a}", []):
        r = book["rules"][rule]
        spans.append({"start": start, "end": end, "text": text[start:end], "rule": r["id"], "name_ar": r["name_ar"],
                      "explanation_ar": r["case_ar"], "topic": r["topic"], "topic_ar": r["topic_ar"], "status": r["status"]})
    return {"surah": s, "ayah": a, "ar": text, "spans": spans, "source": book["source"], "license": book["license"]}


_POS = {"N": "noun", "V": "verb", "P": "particle"}


@lru_cache(maxsize=2)
def _morphology(path: str) -> Dict[Tuple[int, int, int], Dict[str, object]]:
    words: Dict[Tuple[int, int, int], Dict[str, object]] = {}
    with open(path, encoding="utf-8") as f:
        for line in f:
            parts = line.rstrip("\n").split("\t")
            if len(parts) != 4:
                continue
            s, a, w, _ = map(int, parts[0].split(":"))
            entry = words.setdefault((s, a, w), {"segments": [], "root": None, "lemma": None, "pos": None})
            features = parts[3].split("|")
            entry["segments"].append({"text": parts[1], "pos": _POS.get(parts[2], parts[2]), "features": features})
            if "PREF" not in features and "SUFF" not in features:
                entry["pos"] = entry["pos"] or _POS.get(parts[2], parts[2])
            for feat in features:
                if feat.startswith("ROOT:"):
                    entry["root"] = entry["root"] or feat[5:]
                elif feat.startswith("LEM:") and "PREF" not in features and "SUFF" not in features:
                    entry["lemma"] = entry["lemma"] or feat[4:]
    return words


def words(surah_id: int, number: int, morphology_path: Optional[str] = None) -> Dict[str, object]:
    """Words of an ayah in both spellings, with root and grammar when the optional GPL file is installed."""
    s, a = check_ref(surah_id, number)
    uthmani = [w for w in _load("quran/ar.json")["surahs"][s - 1][a - 1].split(" ") if w != "\u06de"]
    plain = _load("quran/ar-plain.json")["surahs"][s - 1][a - 1].split()
    path = morphology_path or os.environ.get("HALAL_QURAN_MORPHOLOGY", "")
    have = bool(path) and os.path.isfile(path)
    table = _morphology(path) if have else {}
    aligned = sum(1 for k in table if k[:2] == (s, a)) == len(uthmani) if have else False
    rows = []
    for n, word in enumerate(uthmani, 1):
        row: Dict[str, object] = {"n": n, "ar": word}
        if len(plain) == len(uthmani):
            row["plain"] = plain[n - 1]
        if aligned:
            row.update(table[(s, a, n)])
        rows.append(row)
    return {"surah": s, "ayah": a, "words": rows, "morphology": aligned,
            "morphology_source": "Quranic Arabic Corpus 0.4, GNU GPL, Kais Dukes" if aligned else None,
            "glosses": False}
