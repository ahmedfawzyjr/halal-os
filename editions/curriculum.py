#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
Islamic studies courses, built from the texts that ship with Halal OS: Quran
reading and memorization, tajweed rules with examples from the Quran, and the
selected hadiths. Lessons hold references, so the text always comes from the
verified files. A teacher should review a course before using it.
"""

import os
import sys
from functools import lru_cache
from typing import Dict, List

sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "islamic"))

import quran_text  # noqa: E402
from quran_hadith import HADITH_CORPUS, QURAN_SURAHS  # noqa: E402

COURSES = {
    "memorize-juz": {"title_en": "Memorise one juz", "title_ar": "حفظ جزء", "weeks": 24, "options": {"juz": 30}},
    "read-quran": {"title_en": "Read the whole Quran", "title_ar": "ختمة قراءة", "weeks": 30, "options": {}},
    "tajweed": {"title_en": "Tajweed rules", "title_ar": "أحكام التجويد", "weeks": 12, "options": {}},
    "hadith": {"title_en": "Selected hadiths", "title_ar": "أحاديث مختارة", "weeks": 20, "options": {}},
}


def courses() -> List[Dict[str, object]]:
    return [{"id": k, **v} for k, v in COURSES.items()]


def _split(total: int, parts: int) -> List[range]:
    """`total` items in `parts` runs whose sizes differ by at most one."""
    return [range(i * total // parts, (i + 1) * total // parts) for i in range(parts)]


@lru_cache(maxsize=1)
def _tajweed_topics() -> List[Dict[str, object]]:
    """Each rule with up to three short ayahs in which it occurs."""
    book = quran_text._load("quran/tajweed.json.gz")
    examples: Dict[int, List[str]] = {}
    texts = quran_text._load("quran/ar.json")["surahs"]
    for key, spans in book["spans"].items():
        s, a = map(int, key.split(":"))
        if len(texts[s - 1][a - 1]) > 80:
            continue
        for _, _, rule in spans:
            found = examples.setdefault(rule, [])
            if len(found) < 3 and key not in found:
                found.append(key)
    topics: Dict[str, Dict[str, object]] = {}
    for i, rule in enumerate(book["rules"]):
        if i in examples:
            topic = topics.setdefault(rule["topic"], {"topic": rule["topic"], "title_ar": rule["topic_ar"], "rules": []})
            topic["rules"].append({"id": rule["id"], "name_ar": rule["name_ar"], "case_ar": rule["case_ar"], "examples": examples[i]})
    return list(topics.values())


def build(course: str, weeks: int = 0, juz: int = 30) -> Dict[str, object]:
    if course not in COURSES:
        raise ValueError(f"course must be one of {list(COURSES)}")
    info = COURSES[course]
    weeks = int(weeks or info["weeks"])
    if not 1 <= weeks <= 104:
        raise ValueError("weeks must be between 1 and 104")
    lessons: List[Dict[str, object]] = []
    if course == "memorize-juz":
        first, last = quran_text.unit_range("juz", juz)
        refs = [quran_text.from_index(i) for i in range(first, last + 1)]
        if juz == 30:  # the usual order for beginners: from the short surahs at the end
            refs.sort(key=lambda r: (-r[0], r[1]))
        for n, part in enumerate(_split(len(refs), weeks), 1):
            chosen = [refs[i] for i in part]
            groups: List[Dict[str, object]] = []
            for s, a in chosen:
                if groups and groups[-1]["surah"] == s:
                    groups[-1]["to"] = a
                else:
                    groups.append({"surah": s, "name_ar": QURAN_SURAHS[s - 1]["name_ar"], "name_en": QURAN_SURAHS[s - 1]["name_en"], "from": a, "to": a})
            lessons.append({"week": n, "kind": "memorize", "passages": groups, "ayahs": len(chosen), "review_weeks": [w for w in (n - 1, n - 4) if w > 0]})
    elif course == "read-quran":
        for n, part in enumerate(_split(604, weeks), 1):
            first, last = quran_text.unit_range("page", part[0] + 1)[0], quran_text.unit_range("page", part[-1] + 1)[1]
            lessons.append({"week": n, "kind": "read", "pages": [part[0] + 1, part[-1] + 1],
                            "from": "%d:%d" % quran_text.from_index(first), "to": "%d:%d" % quran_text.from_index(last)})
    elif course == "tajweed":
        rules = [{**r, "topic_ar": t["title_ar"]} for t in _tajweed_topics() for r in t["rules"]]
        weeks = min(weeks, len(rules))
        for n, part in enumerate(_split(len(rules), weeks), 1):
            lessons.append({"week": n, "kind": "tajweed", "rules": [rules[i] for i in part]})
    else:
        weeks = min(weeks, len(HADITH_CORPUS))
        for n, part in enumerate(_split(len(HADITH_CORPUS), weeks), 1):
            lessons.append({"week": n, "kind": "hadith", "hadiths": [
                {"collection": "curated", "number": HADITH_CORPUS[i]["id"], "title": HADITH_CORPUS[i]["title"], "ref": HADITH_CORPUS[i]["ref"]} for i in part]})
    return {"course": course, "title_en": info["title_en"], "title_ar": info["title_ar"], "weeks": weeks, "lessons": lessons}
