#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
☪ Halal OS - Amina AI Local Inference Engine & System Controller
Autonomous Offline Islamic NLU, SQLite FTS5 RAG Index, Real Astronomical
Prayer/Qibla/Hijri/Zakat Services, Local Content Moderation, and Ollama Bridge.
Guarantees 100% Zero Cloud Telemetry and Pure Local Execution.

Server Port: 8088
Endpoints:
  GET  /health                -> Health check & system diagnostics
  GET  /api/health            -> Alias for /health
  GET  /api/v1/status         -> Detailed AI status, model telemetry, Khushu mode state
  POST /api/v1/chat           -> Interactive Arabic/English NLU with real Islamic math & RAG
  POST /api/v1/actions        -> Execute system-level Khushu/security actions
  POST /api/v1/proxy/ollama   -> Transparent bridge to local Ollama instance (11434)
  GET  /api/v1/prayer         -> Real astronomical prayer schedule (12 methods, Shafi/Hanafi)
  GET  /api/v1/qibla          -> Spherical Qibla bearing & distance to Kaaba
  GET  /api/v1/hijri          -> Gregorian-to-Hijri date & Ramadan countdown
  POST /api/v1/zakat          -> Shariah-compliant Zakat calculator
  GET  /api/v1/quran/search   -> Offline diacritic-insensitive Quran search (114 Surahs)
  GET  /api/v1/hadith/search  -> Offline Hadith FTS5/normalized search
  POST /api/v1/moderate       -> Local faith-safety & privacy content moderation

Full Quran and hadith text, study tools, zakat ledger, prayer log, reminders,
Ollama, feeds, smart home and voice routes are in api_routes.py.
"""

import json
import os
import re
import sqlite3
import sys
import time
import urllib.parse
from datetime import datetime
from http.server import BaseHTTPRequestHandler, HTTPServer, ThreadingHTTPServer
from typing import Dict, List, Optional, Tuple

# Ensure stdout/stderr handle UTF-8 cleanly on Windows
if hasattr(sys.stdout, "reconfigure"):
    try:
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
        sys.stderr.reconfigure(encoding="utf-8", errors="replace")
    except Exception:
        pass

# Add repo root so `islamic/` package is importable from any cwd
REPO_ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
ISLAMIC_DIR = os.path.join(REPO_ROOT, "islamic")
if ISLAMIC_DIR not in sys.path:
    sys.path.insert(0, ISLAMIC_DIR)

from prayer_calc import (  # noqa: E402
    CALCULATION_METHODS,
    WORLD_CITIES,
    PrayerCalculationEngine,
    calculate_zakat,
    city_now,
    days_until_ramadan,
    get_islamic_events,
    gregorian_to_hijri,
    resolve_city,
    utc_offset,
)
from quran_hadith import (  # noqa: E402
    HADITH_CORPUS,
    QURAN_SURAHS,
    normalize_arabic,
    search_hadith,
    search_quran,
)
from services import QURAN_AJZAA, QadaTracker, export_prayer_ics  # noqa: E402
from store import Store  # noqa: E402

_AI_DIR = os.path.dirname(os.path.abspath(__file__))
if _AI_DIR not in sys.path:
    sys.path.insert(0, _AI_DIR)

import api_routes  # noqa: E402
import quran_text  # noqa: E402
from federated import run_federated_demo  # noqa: E402
from image_guard import inspect_image  # noqa: E402
from ollama_client import OllamaError  # noqa: E402

LOCAL_MODEL_CATALOG = [
    {"id": "qwen2.5-7b", "family": "Qwen", "params_b": 7.0, "license": "Apache-2.0", "languages": ["ar", "en", "ur", "id", "fr"], "task": "general-chat"},
    {"id": "gemma-2-9b", "family": "Gemma", "params_b": 9.0, "license": "Gemma-Terms", "languages": ["en", "ar", "fr"], "task": "reasoning"},
    {"id": "llama-3.2-3b", "family": "Llama", "params_b": 3.0, "license": "Llama-3.2", "languages": ["en", "fr", "id"], "task": "edge-assistant"},
    {"id": "mistral-7b", "family": "Mistral", "params_b": 7.0, "license": "Apache-2.0", "languages": ["en", "fr"], "task": "coding"},
    {"id": "whisper-small", "family": "Whisper", "params_b": 0.24, "license": "MIT", "languages": ["ar", "en", "ur", "id", "fr"], "task": "speech-to-text"},
    {"id": "piper-ar-kareem", "family": "Piper", "params_b": 0.06, "license": "MIT", "languages": ["ar"], "task": "text-to-speech"},
]

QUANT_BITS = {
    "FP16": 16.0,
    "Q8_0": 8.5,
    "Q6_K": 6.6,
    "Q5_K_M": 5.7,
    "Q4_K_M": 4.85,
    "Q3_K_S": 3.4,
}


def estimate_quantization(params_billions: float, quant: str = "Q4_K_M", context_length: int = 4096) -> Dict[str, object]:
    q = (quant or "Q4_K_M").upper()
    if q not in QUANT_BITS:
        raise ValueError(f"Unsupported quant '{q}'. Choose from {sorted(QUANT_BITS.keys())}")
    bits = QUANT_BITS[q]
    weights_gb = (params_billions * 1e9 * bits / 8.0) / (1024 ** 3)
    kv_cache_gb = (context_length * 0.00012 * max(1.0, params_billions / 7.0))
    total_gb = weights_gb + kv_cache_gb + 0.35
    fp16_gb = (params_billions * 1e9 * 16.0 / 8.0) / (1024 ** 3)
    return {
        "params_billions": params_billions,
        "quant": q,
        "bits_per_weight": bits,
        "weights_gb": round(weights_gb, 2),
        "kv_cache_gb": round(kv_cache_gb, 2),
        "estimated_ram_gb": round(total_gb, 2),
        "compression_ratio": round(fp16_gb / max(0.001, weights_gb), 2),
    }


def code_assist_analyze(code: str, language: str = "python") -> Dict[str, object]:
    """Offline static security & Halal OS convention analyzer for Rust/Go/Python/JS."""
    issues = []
    checks = [
        (r"(?i)(api[_-]?key|secret|password)\s*[:=]\s*['\"][^'\"]{6,}['\"]", "HIGH", "Possible hardcoded secret/credential — load from env or keystore."),
        (r"http://(?!127\.0\.0\.1|localhost)", "MEDIUM", "Cleartext HTTP URL detected — prefer HTTPS."),
        (r"\beval\s*\(", "HIGH", "Dynamic eval() poses code-injection risk."),
        (r"telemetry\.|google-analytics\.com", "HIGH", "Telemetry/analytics endpoint violates Halal OS zero-telemetry policy."),
        (r"\.unwrap\s*\(", "LOW", "Rust .unwrap() can panic in production — consider Result propagation."),
        (r"(?i)select\s+.*\+\s*", "HIGH", "Possible SQL string concatenation — use parameterized queries."),
    ]
    for pat, sev, msg in checks:
        if re.search(pat, code or ""):
            issues.append({"severity": sev, "pattern": pat, "suggestion": msg})
    score = max(0, 100 - sum(30 if i["severity"] == "HIGH" else (15 if i["severity"] == "MEDIUM" else 5) for i in issues))
    return {
        "language": language,
        "security_score": score,
        "issue_count": len(issues),
        "issues": issues,
        "engine": "local-static-code-assistant",
    }


def generate_email_replies(subject: str, body: str, tone: str = "formal", lang: str = "en") -> Dict[str, object]:
    """Generate 3 ready-to-send offline smart replies respecting Arabic/English etiquette."""
    t = (tone or "formal").lower()
    is_ar = (lang or "").lower().startswith("ar") or bool(re.search(r"[\u0600-\u06FF]", f"{subject} {body}"))
    if is_ar:
        replies = [
            f"وعليكم السلام ورحمة الله وبركاته، شكراً لتواصلك بخصوص «{subject or 'رسالتك'}». تم استلامها وسأوافيك بالرد الكامل قريباً بإذن الله.",
            f"أهلاً بك، سأراجع تفاصيل «{subject or 'الموضوع'}» وأعود إليك بعد وقت الصلاة إن شاء الله.",
            f"جزاك الله خيراً على إرسال «{subject or 'التفاصيل'}». أعتذر عن التأخير وسأؤكد الموعد في أقرب فرصة.",
        ]
    else:
        prefix = "Assalamu Alaikum," if t in ("islamic", "polite", "formal") else "Hello,"
        replies = [
            f"{prefix} Thank you for reaching out regarding '{subject or 'your message'}'. I have received it and will follow up shortly.",
            f"{prefix} I appreciate the update on '{subject or 'this matter'}'. I will review and respond right after prayer time, inshaAllah.",
            f"{prefix} Thank you for sharing '{subject or 'this'}'. Let us schedule a brief call to finalize the next steps.",
        ]
    return {"language": "ar" if is_ar else "en", "tone": t, "suggestions": replies, "engine": "local-email-assistant"}


def analyze_document(text: str) -> Dict[str, object]:
    raw = (text or "").strip()
    words = re.findall(r"[\w\u0600-\u06FF]+", raw)
    ar_chars = len(re.findall(r"[\u0600-\u06FF]", raw))
    en_chars = len(re.findall(r"[A-Za-z]", raw))
    lang = "mixed" if (ar_chars > 0 and en_chars > 0) else ("ar" if ar_chars > 0 else "en")
    stop = {"the", "and", "for", "with", "that", "this", "from", "are", "was", "في", "من", "على", "الى", "عن", "مع", "هذا"}
    freq: Dict[str, int] = {}
    for w in words:
        lw = normalize_arabic(w) if ar_chars else w.lower()
        if len(lw) > 2 and lw not in stop:
            freq[lw] = freq.get(lw, 0) + 1
    top_kw = [k for k, _ in sorted(freq.items(), key=lambda x: -x[1])[:8]]
    return {
        "language": lang,
        "word_count": len(words),
        "char_count": len(raw),
        "paragraph_count": len([p for p in raw.splitlines() if p.strip()]),
        "top_keywords": top_kw,
        "summary": summarize_text(raw, max_sentences=2),
        "moderation": moderate_content(raw),
    }


_FIQH_REFERENCES = [
    (["travel", "qasr", "سفر", "قصر"], "Shortening Four-Rak'ah Prayers While Traveling", "Classical majority positions permit shortening Dhuhr, Asr, and Isha from 4 to 2 rak'ahs when traveling past the juristic distance threshold (~80-89 km in contemporary estimates).", "Sahih Muslim 686; Classical Fiqh Manuals"),
    (["zakat", "nisab", "زكاة", "نصاب"], "Zakat Obligation & Nisab", "Zakat is 2.5% annually on zakatable wealth held for one lunar year (Hawl) above Nisab (85g gold or 595g silver depending on scholarly choice).", "Sahih al-Bukhari 1395; Al-Mughni"),
    (["riba", "interest", "loan", "ربا", "فائدة"], "Prohibition of Riba (Usury)", "Interest-bearing loans and predatory usury are strictly prohibited in Islamic jurisprudence; Shariah-compliant alternatives include Murabaha, Mudarabah, and Qard Hasan.", "Surah Al-Baqarah 2:275-279; Sahih Muslim 1598"),
    (["fast", "ramadan", "sawm", "صوم", "صيام", "رمضان"], "Fasting in Ramadan", "Healthy adult Muslims fast from Fajr to Maghrib; travelers and the ill are permitted to break their fast and make up missed days later.", "Surah Al-Baqarah 2:184-185"),
    (["privacy", "amanah", "spy", "خصوصية", "أمانة", "تجسس"], "Privacy & Trust (Amanah)", "Respecting personal privacy, avoiding unwarranted spying (tajassus), and protecting entrusted data align with foundational Quranic ethics.", "Surah Al-Hujurat 49:12; Surah An-Nisa 4:58"),
]


def fiqh_guidance(topic: str) -> Dict[str, object]:
    q = normalize_arabic(topic or "") + " " + (topic or "").lower()
    for keys, title, summary, ref in _FIQH_REFERENCES:
        if any(k in q for k in keys):
            return {
                "topic": topic,
                "matched": True,
                "title": title,
                "summary": summary,
                "sources": ref,
                "disclaimer": "Educational reference only — NOT a binding Fatwa. Consult a qualified local Mufti or scholar for personal rulings.",
            }
    return {
        "topic": topic,
        "matched": False,
        "title": "General Fiqh Reference",
        "summary": "No direct built-in topic matched. Search Quran/Hadith endpoints or consult a qualified Islamic scholar.",
        "sources": "Halal OS Offline Corpus",
        "disclaimer": "Educational reference only — NOT a binding Fatwa. Consult a qualified local Mufti or scholar for personal rulings.",
    }

_GLOSSARY_PATH = os.path.join(ISLAMIC_DIR, "glossary.json")


def _load_glossary_map() -> Dict[str, str]:
    terms: Dict[str, str] = {
        "prayer": "الصلاة",
        "fajr": "الفجر",
        "dhuhr": "الظهر",
        "asr": "العصر",
        "maghrib": "المغرب",
        "isha": "العشاء",
        "qibla": "القبلة",
        "zakat": "الزكاة",
        "charity": "الصدقة",
        "fasting": "الصيام",
        "ramadan": "رمضان",
        "quran": "القرآن",
        "hadith": "الحديث",
        "privacy": "الخصوصية",
        "security": "الأمان",
        "peace": "السلام",
        "salam": "السلام عليكم",
        "trust": "الأمانة",
        "excellence": "الإتقان",
        "mercy": "الرحمة",
        "knowledge": "العلم",
        "mosque": "المسجد",
    }
    try:
        if os.path.isfile(_GLOSSARY_PATH):
            with open(_GLOSSARY_PATH, encoding="utf-8") as f:
                data = json.load(f)
            if isinstance(data, dict):
                for k, v in data.items():
                    if isinstance(v, str):
                        terms[k.lower()] = v
                    elif isinstance(v, dict) and "ar" in v:
                        terms[k.lower()] = str(v["ar"])
    except Exception:
        pass
    return terms


def summarize_text(text: str, max_sentences: int = 3) -> Dict[str, object]:
    """Pure-Python extractive TF-based summarizer supporting Arabic & English."""
    raw = (text or "").strip()
    if not raw:
        return {"summary": "", "sentence_count": 0, "selected_count": 0}
    sentences = [s.strip() for s in re.split(r"(?<=[.!?؟۔])\s+|\n+", raw) if len(s.strip()) > 3]
    if len(sentences) <= max_sentences:
        return {"summary": " ".join(sentences), "sentence_count": len(sentences), "selected_count": len(sentences)}
    stop = {"the", "a", "an", "and", "or", "in", "on", "of", "to", "is", "are", "for", "with", "في", "من", "على", "الى", "و", "ان", "عن"}
    freq: Dict[str, int] = {}
    for s in sentences:
        for tok in re.findall(r"[\w\u0600-\u06FF]+", normalize_arabic(s)):
            if len(tok) > 2 and tok not in stop:
                freq[tok] = freq.get(tok, 0) + 1
    scored = []
    for idx, s in enumerate(sentences):
        toks = re.findall(r"[\w\u0600-\u06FF]+", normalize_arabic(s))
        score = sum(freq.get(t, 0) for t in toks) / max(1, len(toks))
        scored.append((score, idx, s))
    top = sorted(scored, key=lambda x: -x[0])[:max_sentences]
    top_ordered = [s for _, _, s in sorted(top, key=lambda x: x[1])]
    return {
        "summary": " ".join(top_ordered),
        "sentence_count": len(sentences),
        "selected_count": len(top_ordered),
        "engine": "local-extractive-summarizer",
    }


def translate_text(text: str, target_lang: str = "ar") -> Dict[str, object]:
    """Offline bilingual Arabic<->English Islamic & technical glossary translator."""
    en_to_ar = _load_glossary_map()
    ar_to_en = {normalize_arabic(v): k for k, v in en_to_ar.items()}
    target = (target_lang or "ar").strip().lower()
    words = (text or "").split()
    translated = []
    matched = 0
    for w in words:
        clean = re.sub(r"[^\w\u0600-\u06FF]", "", w)
        low = clean.lower()
        norm = normalize_arabic(clean)
        if target == "ar" and low in en_to_ar:
            translated.append(en_to_ar[low])
            matched += 1
        elif target == "en" and norm in ar_to_en:
            translated.append(ar_to_en[norm])
            matched += 1
        else:
            translated.append(w)
    return {
        "source": text,
        "target_lang": target,
        "translated": " ".join(translated),
        "matched_terms": matched,
        "engine": "offline-glossary-translator",
    }

DEFAULT_PORT = 8088
DEFAULT_HOST = "127.0.0.1"
DEFAULT_MODEL = "sovereign-nlu-fts5 + ollama-bridge"
DB_PATH = os.environ.get("HALAL_AI_DB_PATH", os.path.join(os.path.dirname(__file__), "amina_knowledge.db"))


def personal_db_path(db_path: Optional[str]) -> str:
    """Personal records live next to a configured database, never inside the program folder."""
    if db_path or "HALAL_AI_DB_PATH" in os.environ:
        return os.path.join(os.path.dirname(os.path.abspath(db_path or DB_PATH)), "personal.db")
    base = os.environ.get("XDG_DATA_HOME") or os.path.join(os.path.expanduser("~"), ".local", "share")
    return os.path.join(base, "halal-os", "personal.db")


def safe_print(text: str) -> None:
    try:
        print(text)
    except Exception:
        try:
            print(text.encode("ascii", "replace").decode("ascii"))
        except Exception:
            pass


_MODERATION_RULES = [
    ("Gambling/Maysir", [r"\bcasino\b", r"\bpoker\b", r"\bbetting\b", r"\bslots\b", r"قمار", r"مراهن", r"كازينو"]),
    ("Pornography/Fahisha", [r"\bporn\b", r"\bxxx\b", r"\bnude\b", r"\bnsfw\b", r"إباحي", r"اباحي"]),
    ("Usury/Riba", [r"\bpayday[- ]loan\b", r"\bbinary[- ]options\b", r"ربا", r"فائدة ربوية"]),
    ("Intoxicants/Khamr", [r"\bonline[- ]liquor\b", r"\bvodka\b", r"\bwhiskey\b", r"خمر", r"كحوليات"]),
    ("Privacy/Telemetry", [r"google-analytics\.com", r"doubleclick\.net", r"telemetry\.microsoft\.com", r"keylogger"]),
]


def moderate_content(text: str) -> Dict[str, object]:
    """Local rule-based faith-safety and privacy content classifier."""
    lower = (text or "").lower()
    norm = normalize_arabic(text or "")
    flags: List[Dict[str, str]] = []
    for category, patterns in _MODERATION_RULES:
        for pat in patterns:
            if re.search(pat, lower) or re.search(pat, norm):
                flags.append({"category": category, "pattern": pat})
                break
    allowed = len(flags) == 0
    return {
        "allowed": allowed,
        "verdict": "SAFE_HALAL" if allowed else "FLAGGED",
        "risk_score": min(100, len(flags) * 40),
        "flags": flags,
        "engine": "local-sovereign-moderator",
    }


_PRAYERS = r"(fajr|dhuhr|zuhr|asr|maghrib|isha|الفجر|الظهر|العصر|المغرب|العشاء?)"
_PRAYER_QUESTION = re.compile(rf"\b(when|what time|متي|امتي|وقت|موعد|ميعاد|الساعه كام)\b.*\b{_PRAYERS}\b|\b{_PRAYERS}\b.*\b(time|when|امتي|متي|الساعه كام)\b", re.I)


def _detect_city_from_prompt(query: str, default: str = "cairo") -> Tuple[str, Dict[str, object]]:
    q_low = query.lower()
    q_norm = normalize_arabic(query)
    for key, info in WORLD_CITIES.items():
        city_en = key.replace("_", " ")
        city_ar = normalize_arabic(str(info["name_ar"]))
        if city_en in q_low or city_ar in q_norm:
            return key, info
    return default, WORLD_CITIES[default]


def _extract_first_number(text: str) -> Optional[float]:
    cleaned = text.replace(",", "")
    m = re.search(r"(\d+(?:\.\d+)?)", cleaned)
    if m:
        try:
            return float(m.group(1))
        except ValueError:
            return None
    return None


class AminaKnowledgeBase:
    """Offline Islamic & Halal OS Knowledge Base with SQLite FTS5 RAG Index."""

    ZAKAT_NISAB = {
        "gold_grams": 85.0,
        "silver_grams": 595.0,
        "rate": 0.025,
        "rules": "تجب الزكاة في المال إذا بلغ النصاب (85 جرام ذهب أو 595 جرام فضة) وحال عليه الحول الهجري كاملاً.",
    }

    QURAN_SURAS = {
        s["name_ar"]: {
            "id": s["id"],
            "verses": s["verses"],
            "type": s["type_ar"],
            "name_en": s["name_en"],
        }
        for s in QURAN_SURAHS
    }

    def __init__(self, db_path: str = DB_PATH):
        self.db_path = db_path
        self.fts_enabled = False
        self._init_db()

    def _init_db(self) -> None:
        conn = sqlite3.connect(self.db_path)
        try:
            cur = conn.cursor()
            cur.execute(
                """
                CREATE TABLE IF NOT EXISTS knowledge_items (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    category TEXT,
                    title TEXT,
                    content TEXT,
                    source TEXT,
                    keywords TEXT,
                    normalized_text TEXT
                )
                """
            )
            # Migrate older table schema missing normalized_text
            cols = {row[1] for row in cur.execute("PRAGMA table_info(knowledge_items)").fetchall()}
            if "normalized_text" not in cols:
                cur.execute("ALTER TABLE knowledge_items ADD COLUMN normalized_text TEXT")

            try:
                cur.execute(
                    """
                    CREATE VIRTUAL TABLE IF NOT EXISTS knowledge_fts
                    USING fts5(title, content, source, keywords, normalized_text, category, content='knowledge_items', content_rowid='id')
                    """
                )
                self.fts_enabled = True
            except sqlite3.OperationalError:
                self.fts_enabled = False

            count = cur.execute("SELECT COUNT(*) FROM knowledge_items").fetchone()[0]
            if count < 35:
                cur.execute("DELETE FROM knowledge_items")
                rows = []
                for h in HADITH_CORPUS:
                    kw = " ".join(h["tags"])
                    norm = normalize_arabic(f"{h['title']} {h['ar']} {h['book_ar']} {kw}") + f" {h['en'].lower()} {h['book'].lower()}"
                    rows.append(("hadith", str(h["title"]), f"{h['ar']} — {h['en']}", f"{h['book_ar']} ({h['book']} {h['ref']})", kw, norm))

                for s in QURAN_SURAHS:
                    title = f"سورة {s['name_ar']} ({s['name_en']})"
                    content = f"سورة رقم {s['id']}، {s['meaning_en']}، عدد آياتها {s['verses']} آية، {s['type_ar']} ({s['type']})."
                    kw = f"quran سورة {s['name_ar']} {s['name_en']} {s['meaning_en']}"
                    norm = normalize_arabic(f"{title} {content} {kw}")
                    rows.append(("quran_surah", title, content, f"المصحف الشريف - سورة {s['id']}", kw, norm))

                # Halal OS core docs items
                rows.append((
                    "system",
                    "Halal OS Privacy & Zero Telemetry",
                    "Halal OS blocks outbound telemetry using Amanah Security, Safa filtering proxy, and strictly local Amina AI inference.",
                    "Halal OS Core Docs",
                    "privacy telemetry security amanah خصوصية أمان",
                    normalize_arabic("privacy telemetry security amanah خصوصية أمان حماية"),
                ))

                cur.executemany(
                    """
                    INSERT INTO knowledge_items (category, title, content, source, keywords, normalized_text)
                    VALUES (?, ?, ?, ?, ?, ?)
                    """,
                    rows,
                )
                if self.fts_enabled:
                    cur.execute("INSERT INTO knowledge_fts(knowledge_fts) VALUES('rebuild')")
                conn.commit()
        except Exception as e:
            safe_print(f"⚠️ [Amina RAG DB Init Warning]: {e}")
        finally:
            conn.close()

    def rag_search(self, query: str, limit: int = 3) -> List[Dict[str, str]]:
        """Retrieve relevant Islamic knowledge via FTS5 + normalized Arabic matching."""
        q_norm = normalize_arabic(query)
        if not q_norm:
            return []
        tokens = [re.sub(r"[^\w\u0600-\u06FF]", "", t) for t in q_norm.split()]
        tokens = [t for t in tokens if len(t) >= 2]
        if not tokens:
            return []

        results: List[Dict[str, str]] = []
        conn = sqlite3.connect(self.db_path)
        try:
            cur = conn.cursor()
            if self.fts_enabled:
                fts_query = " OR ".join(f'"{t}"*' for t in tokens[:6])
                try:
                    cur.execute(
                        """
                        SELECT category, title, content, source
                        FROM knowledge_fts
                        WHERE knowledge_fts MATCH ?
                        ORDER BY rank
                        LIMIT ?
                        """,
                        (fts_query, limit),
                    )
                    for row in cur.fetchall():
                        results.append({"category": row[0], "title": row[1], "content": row[2], "source": row[3]})
                except sqlite3.OperationalError:
                    pass

            if not results:
                like_clauses = " OR ".join(["normalized_text LIKE ?" for _ in tokens[:6]])
                params = [f"%{t}%" for t in tokens[:6]] + [limit]
                cur.execute(
                    f"SELECT category, title, content, source FROM knowledge_items WHERE {like_clauses} LIMIT ?",
                    params,
                )
                for row in cur.fetchall():
                    results.append({"category": row[0], "title": row[1], "content": row[2], "source": row[3]})
        except Exception as e:
            safe_print(f"⚠️ [Amina RAG Search Error]: {e}")
        finally:
            conn.close()
        return results


class AminaLocalEngine:
    def __init__(self, model_name: str = DEFAULT_MODEL, db_path: Optional[str] = None):
        self.model_name = model_name
        self.boot_time = time.time()
        self.knowledge = AminaKnowledgeBase(db_path=db_path or DB_PATH)
        self.store = Store(personal_db_path(db_path))
        self.services = api_routes.Services(
            self, self.store, os.path.join(os.path.dirname(os.path.abspath(self.knowledge.db_path)), "qada.db"),
            {"translate": translate_text, "summarize": summarize_text, "code": code_assist_analyze, "email": generate_email_replies})
        self.system_status = {
            "khushu_mode": False,
            "active_model": self.model_name,
            "ollama_url": self.services.ollama.base,
            "fts5_enabled": self.knowledge.fts_enabled,
            "total_surahs_indexed": len(QURAN_SURAHS),
            "total_hadiths_indexed": len(HADITH_CORPUS),
            "cloud_telemetry": "LOCAL_ONLY_NO_CLOUD",
            "total_queries_processed": 0,
        }
        safe_print(f"☪ [Amina AI Engine] Booted offline engine: {self.model_name} (FTS5={self.knowledge.fts_enabled})")

    def query_ollama(self, prompt: str, model: Optional[str] = None) -> Optional[str]:
        """Ask the local Ollama server; None when it or the model is not available."""
        chosen = model or self.services.assistant.model()
        if not chosen:
            return None
        try:
            return self.services.ollama.chat(chosen, [{"role": "system", "content": api_routes.SYSTEM}, {"role": "user", "content": prompt}]) or None
        except (OllamaError, ValueError):
            return None

    def execute_command(self, query: str) -> Dict[str, object]:
        """Execute NLU & real astronomical / Islamic corpus / Zakat / Khushu commands."""
        self.system_status["total_queries_processed"] += 1
        query_strip = (query or "").strip()
        query_lower = query_strip.lower()
        query_norm = normalize_arabic(query_strip)
        arabic = not query_strip or bool(re.search(r"[\u0600-\u06ff]", query_strip))
        home = str(self.services.reminders.settings()["city"])

        # 0. Volume, brightness, Wi-Fi, home devices, weather, news, daily hadith
        shortcut = api_routes.command_shortcuts(self.services, query_strip) if query_strip else None
        if shortcut:
            return shortcut

        # 1. Qibla queries -> REAL spherical trigonometry calculation
        if any(k in query_norm or k in query_lower for k in ["القبله", "للقبله", "قبله الصلا", "qibla", "كعب"]):
            city_key, city = _detect_city_from_prompt(query_strip, home)
            calc = PrayerCalculationEngine(city["lat"], city["lon"], city["tz"], method=str(city["method"]), quiet=True)
            bearing = round(calc.get_qibla_direction(), 2)
            dist = round(calc.get_qibla_distance_km(), 1)
            return {
                "response": (
                    f"اتجاه القبلة لمدينة {city['name_ar']} ({city['name']}): "
                    f"{bearing}° من الشمال الحقيقي، والمسافة إلى الكعبة المشرفة {dist} كم."
                    if arabic else f"From {city['name']} the qibla is {bearing}° from true north; the Kaaba is {dist} km away."
                ),
                "action": "OPEN_QIBLA_COMPASS",
                "data": {"city": city_key, "qibla_bearing_deg": bearing, "kaaba_distance_km": dist},
                "confidence": 0.99,
            }

        # 2. Prayer times -> REAL astronomical calculation + next prayer countdown
        asks_when = _PRAYER_QUESTION.search(query_norm) and not any(k in query_norm for k in ("surah", "سوره", "chapter"))
        if asks_when or any(k in query_lower or k in query_norm for k in ["مواقيت", "موعد الصلا", "ميعاد الصلا", "prayer time", "اذان", "adhan"]):
            city_key, city = _detect_city_from_prompt(query_strip, home)
            now, offset = city_now(city)
            calc = PrayerCalculationEngine(city["lat"], city["lon"], offset, method=str(city["method"]), quiet=True)
            schedule = calc.get_prayer_times(now)
            nxt = calc.get_next_prayer(now)
            return {
                "response": (
                    f"مواقيت الصلاة لـ {city['name_ar']} ({now.strftime('%Y-%m-%d')} - {calc.method}):\n"
                    f"• الفجر: {schedule['Fajr']} | الشروق: {schedule['Shuruq']} | الظهر: {schedule['Dhuhr']}\n"
                    f"• العصر: {schedule['Asr']} | المغرب: {schedule['Maghrib']} | العشاء: {schedule['Isha']}\n"
                    f"الصلاة القادمة: {nxt['name']} الساعة {nxt['time']} (متبقي {nxt['formatted_remaining']})."
                    if arabic else
                    f"Prayer times in {city['name']} ({now.strftime('%Y-%m-%d')}, {calc.method}):\n"
                    f"• Fajr {schedule['Fajr']} | Sunrise {schedule['Shuruq']} | Dhuhr {schedule['Dhuhr']}\n"
                    f"• Asr {schedule['Asr']} | Maghrib {schedule['Maghrib']} | Isha {schedule['Isha']}\n"
                    f"Next: {nxt['name']} at {nxt['time']}, in {nxt['formatted_remaining']}."
                ),
                "action": "SHOW_PRAYER_TIMES",
                "data": {"city": city_key, "method": calc.method, "prayers": schedule, "next_prayer": nxt},
                "confidence": 0.98,
            }

        # 3. Khushu / Focus Mode
        if any(k in query_lower or k in query_norm for k in ["khushu", "خشوع", "focus mode", "تفعيل الصلا"]):
            if any(k in query_lower or k in query_norm for k in ["الغاء", "ايقاف", "تعطيل", "disable", "stop", "off"]):
                self.system_status["khushu_mode"] = False
                return {
                    "response": "تم إيقاف وضع الخشوع. عادت الإشعارات إلى وضعها الطبيعي.",
                    "action": "DISABLE_KHUSHU_MODE",
                    "status": self.system_status,
                    "confidence": 0.99,
                }
            self.system_status["khushu_mode"] = True
            return {
                "response": "تم تفعيل وضع الخشوع بنجاح (Khushu Mode). تم كتم الإشعارات المشتتة داخل الجلسة المحلية.",
                "action": "ENABLE_KHUSHU_MODE",
                "status": self.system_status,
                "confidence": 0.99,
            }

        # 4. Zakat calculation -> REAL numeric computation when amount is provided
        if any(k in query_lower or k in query_norm for k in ["zakat", "زكا", "نصاب", "nisab"]):
            amount = _extract_first_number(query_strip)
            if amount is not None and amount > 0:
                metal = "silver" if ("فض" in query_norm or "silver" in query_lower) else "gold"
                price = self.services.zakat.price(metal, "USD")
                calc_res = calculate_zakat(cash=amount, standard=metal, **({f"{metal}_price_per_gram": price["price_per_gram"]} if price else {}))
                if price:
                    calc_res["price_as_of"], calc_res["price_stale"] = price["as_of"], price["stale"]
                status_ar = f"واجبة بمقدار {calc_res['zakat_due']} {calc_res['currency']}" if calc_res["is_eligible"] else "غير واجبة (أقل من النصاب)"
                return {
                    "response": (
                        f"حساب الزكاة لمبلغ {amount:.2f} {calc_res['currency']} (معيار {calc_res['standard']}):\n"
                        f"• النصاب الحالي: {calc_res['nisab']} {calc_res['currency']}\n"
                        f"• الحالة: {status_ar}"
                        + (f"\n• سعر الجرام بتاريخ {price['as_of']}" + (" (قديم، أدخل سعر اليوم)" if price["stale"] else "") if price
                           else "\n⚠️ لم تُدخل سعر اليوم، فاستُخدم سعر مثال قديم. أدخل سعر الجرام الحالي قبل الاعتماد على النتيجة.")
                    ),
                    "action": "OPEN_ZAKAT_CALCULATOR",
                    "data": calc_res,
                    "confidence": 0.98,
                }
            return {
                "response": (
                    f"حاسبة الزكاة الشرعية:\n• نصاب الذهب: {self.knowledge.ZAKAT_NISAB['gold_grams']} جم\n"
                    f"• نصاب الفضة: {self.knowledge.ZAKAT_NISAB['silver_grams']} جم\n"
                    f"• النسبة: 2.5% عند بلوغ النصاب ومرور حول هجري كامل."
                    if arabic else
                    f"Zakat is 2.5% of what has stayed above the nisab for a lunar year.\n• Gold nisab: {self.knowledge.ZAKAT_NISAB['gold_grams']} g\n"
                    f"• Silver nisab: {self.knowledge.ZAKAT_NISAB['silver_grams']} g"
                ),
                "action": "OPEN_ZAKAT_CALCULATOR",
                "data": self.knowledge.ZAKAT_NISAB,
                "confidence": 0.97,
            }

        # 5. Security & diagnostics (honest reporting)
        if any(k in query_lower or k in query_norm for k in ["security", "امان", "خصوصي", "firewall", "حماي", "privacy", "amanah"]):
            return {
                "response": (
                    "تقرير خدمة أمينة المحلي:\n"
                    "• معالجة الذكاء الاصطناعي: محلية (لا توجد مكالمات سحابية خارجية).\n"
                    "• فهرس المعرفة SQLite FTS5: " + ("نشط" if self.knowledge.fts_enabled else "وضع التطابق البديل") + "\n"
                    "• ملاحظة: لفحص الملفات أو قواعد الجدار الناري الفعلية استخدم halal-security أو security/yara_scanner.py."
                ),
                "action": "RUN_SECURITY_DIAGNOSTICS",
                "status": self.system_status,
                "confidence": 0.95,
            }

        # 6. Quran Surah lookup (all 114 surahs)
        if any(k in query_lower or k in query_norm for k in ["quran", "قران", "سور", "تلاو", "مصحف", "surah"]):
            cleaned = re.sub(r"(اقرا|اقرأ|سورة|سوره|قران|قرآن|مصحف|surah|quran|read)", " ", query_norm).strip()
            hits = search_quran(cleaned, limit=3) if cleaned else []
            if hits:
                s = hits[0]
                return {
                    "response": (
                        f"سورة {s['name_ar']} ({s['name_en']} - {s['meaning_en']}) | رقم {s['id']} | "
                        f"عدد الآيات: {s['verses']} | {s['type_ar']}."
                    ),
                    "action": "RECITATION_START",
                    "surah_id": s["id"],
                    "surah_name": s["name_ar"],
                    "data": s,
                    "confidence": 0.97,
                }
            return {
                "response": "المصحف الشريف مفهرس بالكامل (114 سورة). اذكر اسم السورة أو رقمها للبحث السريع.",
                "action": "OPEN_QURAN_APP",
                "confidence": 0.94,
            }

        # 7. Hijri Calendar -> REAL conversion & Ramadan countdown
        if any(k in query_lower or k in query_norm for k in ["hijri", "هجري", "تقويم", "calendar", "تاريخ", "رمضان", "ramadan"]):
            now = datetime.now()
            hijri = gregorian_to_hijri(now.year, now.month, now.day)
            ramadan = days_until_ramadan(now.date())
            ram_msg = (
                f"نحن الآن في اليوم {ramadan['ramadan_day']} من رمضان."
                if ramadan["in_ramadan"]
                else f"المتبقي على رمضان {ramadan['hijri_year']} هـ حوالي {ramadan['days_remaining']} يوماً."
            )
            return {
                "response": f"التاريخ الهجري اليوم: {hijri['formatted_ar']} ({hijri['formatted_en']}). {ram_msg}" if arabic else
                            f"Today is {hijri['formatted_en']}. " + (f"It is day {ramadan['ramadan_day']} of Ramadan." if ramadan["in_ramadan"] else f"About {ramadan['days_remaining']} days until Ramadan {ramadan['hijri_year']}."),
                "action": "OPEN_HIJRI_CALENDAR",
                "data": {"hijri": hijri, "ramadan": ramadan},
                "confidence": 0.98,
            }

        # 8. A question for the installed model, answered from the Quran and hadith texts
        if query_strip and len(query_strip) <= 2000 and self.services.assistant.model():
            answer = self.services.assistant.ask(query_strip)
            if answer["used_model"]:
                return {"response": answer["answer"], "action": "OLLAMA_LLM_GENERATION", "model": answer["engine"], "grounded": answer["grounded"],
                        "cited": answer["cited"], "results": answer["sources"], "disclaimer": answer["disclaimer"], "confidence": 0.9 if answer["grounded"] else 0.5}

        # 9. Local FTS5 / RAG search
        rag_hits = self.knowledge.rag_search(query_strip, limit=3)
        if rag_hits:
            hit = rag_hits[0]
            return {
                "response": f"[{hit['source']} — {hit['title']}]\n{hit['content']}",
                "action": "RAG_KNOWLEDGE_RETRIEVAL",
                "source": hit["source"],
                "title": hit["title"],
                "results": rag_hits,
                "confidence": 0.92,
            }

        # 10. Optional local Ollama instance
        ollama_reply = self.query_ollama(query_strip)
        if ollama_reply:
            return {
                "response": ollama_reply,
                "action": "OLLAMA_LLM_GENERATION",
                "model": "ollama/local",
                "confidence": 0.90,
            }

        return {
            "response": (
                "وعليكم السلام ورحمة الله. أنا أمينة (محرك محلي أوفلاين). "
                "يمكنني حساب مواقيت الصلاة الفلكية، اتجاه القبلة، التاريخ الهجري، الزكاة، "
                "والبحث في فهرس القرآن (114 سورة) والأحاديث الصحيحة."
                if arabic else
                "I am Amina, and I run on this computer. I can tell prayer times, the qibla and the Hijri date, "
                "work out zakat, and search the Quran and the hadith."
            ),
            "action": "GENERAL_NLU_RESPONSE",
            "confidence": 0.85,
        }


class HalalAIHTTPRequestHandler(BaseHTTPRequestHandler):
    engine: Optional[AminaLocalEngine] = None

    timeout = 60  # an idle connection must not hold a thread for ever

    def _set_cors_headers(self, status: int = 200, mime: str = "application/json; charset=utf-8", length: Optional[int] = None) -> None:
        self.send_response(status)
        self.send_header("Content-Type", mime)
        if length is not None:
            self.send_header("Content-Length", str(length))
        origin = self.headers.get("Origin")
        if origin and api_routes.origin_allowed(origin):
            self.send_header("Access-Control-Allow-Origin", origin.replace("\r", "").replace("\n", ""))
        self.send_header("Vary", "Origin")
        self.send_header("Access-Control-Allow-Methods", "GET, POST, DELETE, OPTIONS")
        self.send_header("Access-Control-Allow-Headers", "Content-Type, Authorization")
        self.send_header("X-Content-Type-Options", "nosniff")
        self.send_header("X-Halal-Engine", "Amina-AI-v2.0")
        self.end_headers()

    def _send_bytes(self, data: bytes, mime: str, status: int = 200) -> None:
        self._set_cors_headers(status, mime, len(data))
        self.wfile.write(data)

    def _send_json(self, payload: object, status: int = 200) -> None:
        self._send_bytes(json.dumps(payload, ensure_ascii=False).encode("utf-8"), "application/json; charset=utf-8", status)

    def _send_stream(self, events) -> None:
        """One JSON object per line; the connection closes at the end."""
        self._set_cors_headers(200, "application/x-ndjson; charset=utf-8")
        try:
            for event in events:
                self.wfile.write(json.dumps(event, ensure_ascii=False).encode("utf-8") + b"\n")
                self.wfile.flush()
        except (BrokenPipeError, ConnectionResetError):
            events.close()  # the reader left: stop the model as well

    def _refused(self) -> bool:
        reason = api_routes.refusal(self.headers)
        if reason:
            self.close_connection = True
            self._send_json({"error": reason}, 403)
        return bool(reason)

    def _dispatch(self, method: str, path: str, params: Dict[str, object]) -> bool:
        answer = api_routes.dispatch(self.engine.services, method, path, params)
        if answer is None:
            return False
        status, payload = answer
        if isinstance(payload, api_routes.Audio):
            self._send_bytes(payload.data, payload.mime)
        elif hasattr(payload, "__next__"):
            self._send_stream(payload)
        else:
            self._send_json(payload, status)
        return True

    def do_OPTIONS(self) -> None:
        if not self._refused():
            self._set_cors_headers(204)

    def do_DELETE(self) -> None:
        if self._refused():
            return
        parsed = urllib.parse.urlparse(self.path)
        params: Dict[str, object] = dict(urllib.parse.parse_qsl(parsed.query))
        if not self._dispatch("DELETE", parsed.path, params):
            self._send_json({"error": "Unknown DELETE route"}, 404)

    def do_GET(self) -> None:
        if self._refused():
            return
        parsed = urllib.parse.urlparse(self.path)
        path = parsed.path
        qs = urllib.parse.parse_qs(parsed.query)
        if self._dispatch("GET", path, {k: v[0] for k, v in qs.items()}):
            return

        if path in ("/health", "/api/health"):
            self._send_json({
                "status": "healthy",
                "service": "Amina AI Local Engine",
                "version": "2.0.0",
                "uptime": round(time.time() - self.engine.boot_time, 2),
                "fts5_enabled": self.engine.knowledge.fts_enabled,
                "telemetry": "LOCAL_ONLY_NO_CLOUD",
            })
        elif path in ("/api/v1/status", "/status"):
            self._send_json(self.engine.system_status)
        elif path == "/api/v1/prayer":
            try:
                city_cfg = resolve_city(qs.get("city", [""])[0]) if "city" in qs else WORLD_CITIES["cairo"]
                if city_cfg is None:
                    self._send_json({"error": "Unknown city"}, 400)
                    return
                lat = float(qs["lat"][0]) if "lat" in qs else float(city_cfg["lat"])
                lon = float(qs["lon"][0]) if "lon" in qs else float(city_cfg["lon"])
                method = qs["method"][0] if "method" in qs else str(city_cfg["method"])
                asr = qs["asr"][0] if "asr" in qs else "shafi"
                local_now, _ = city_now(city_cfg)
                dt = datetime.strptime(qs["date"][0], "%Y-%m-%d") if "date" in qs else local_now
                tz = float(qs["tz"][0]) if "tz" in qs else utc_offset(city_cfg["zone"], dt.date(), float(city_cfg["tz"]))
                calc = PrayerCalculationEngine(lat, lon, tz, method=method, asr_juristic=asr, quiet=True)
                self._send_json({
                    "date": dt.strftime("%Y-%m-%d"),
                    "coordinates": {"lat": lat, "lon": lon, "tz": tz},
                    "method": calc.method,
                    "available_methods": sorted(CALCULATION_METHODS.keys()),
                    "asr": calc.asr_juristic,
                    "prayers": calc.get_prayer_times(dt),
                    "next_prayer": calc.get_next_prayer(dt),
                    "qibla_bearing_deg": round(calc.get_qibla_direction(), 2),
                })
            except Exception as e:
                self._send_json({"error": str(e)}, 400)
        elif path == "/api/v1/qibla":
            try:
                city_cfg = resolve_city(qs.get("city", [""])[0]) if "city" in qs else WORLD_CITIES["cairo"]
                if city_cfg is None:
                    self._send_json({"error": "Unknown city"}, 400)
                    return
                lat = float(qs["lat"][0]) if "lat" in qs else float(city_cfg["lat"])
                lon = float(qs["lon"][0]) if "lon" in qs else float(city_cfg["lon"])
                calc = PrayerCalculationEngine(lat, lon, 0.0, quiet=True)
                self._send_json({
                    "coordinates": {"lat": lat, "lon": lon},
                    "qibla_bearing_deg": round(calc.get_qibla_direction(), 2),
                    "kaaba_distance_km": round(calc.get_qibla_distance_km(), 1),
                })
            except Exception as e:
                self._send_json({"error": str(e)}, 400)
        elif path == "/api/v1/hijri":
            try:
                dt = datetime.strptime(qs["date"][0], "%Y-%m-%d").date() if "date" in qs else datetime.now().date()
                hijri = gregorian_to_hijri(dt.year, dt.month, dt.day)
                self._send_json({
                    "gregorian": dt.isoformat(),
                    "hijri": hijri,
                    "ramadan": days_until_ramadan(dt),
                    "events": get_islamic_events(hijri["year"]),
                })
            except Exception as e:
                self._send_json({"error": str(e)}, 400)
        elif path == "/api/v1/quran/search":
            q = qs.get("q", [""])[0]
            # `results` are matching surahs (names); `ayahs` is the full-text search.
            try:
                limit = max(1, min(int(qs.get("limit", ["10"])[0]), 200))
                results = search_quran(q, limit=limit)
                self._send_json({"query": q, "count": len(results), "results": results, "ayahs": quran_text.search(q, limit=limit)})
            except ValueError as e:
                self._send_json({"error": str(e)}, 400)
        elif path == "/api/v1/quran/juz":
            self._send_json({"count": len(QURAN_AJZAA), "ajzaa": QURAN_AJZAA})
        elif path == "/api/v1/hadith/search":
            q = qs.get("q", [""])[0]
            try:
                results = search_hadith(q, limit=max(1, min(int(qs.get("limit", ["10"])[0]), 200)))
                self._send_json({"query": q, "count": len(results), "results": results})
            except ValueError as e:
                self._send_json({"error": str(e)}, 400)
        elif path == "/api/v1/mosques":
            try:
                lat = float(qs.get("lat", ["30.0444"])[0])
                lon = float(qs.get("lon", ["31.2357"])[0])
                limit = int(qs.get("limit", ["5"])[0])
                self._send_json({"mosques": self.engine.services.places.nearest_mosques(lat, lon, limit)})
            except Exception as e:
                self._send_json({"error": str(e)}, 400)
        elif path == "/api/v1/qada":
            qdb = os.path.join(os.path.dirname(self.engine.knowledge.db_path), "qada.db")
            self._send_json({"summary": QadaTracker(qdb).get_summary()})
        elif path == "/api/v1/models":
            self._send_json({"count": len(LOCAL_MODEL_CATALOG), "models": LOCAL_MODEL_CATALOG, "quant_profiles": sorted(QUANT_BITS.keys())})
        elif path == "/api/v1/federated/demo":
            self._send_json(run_federated_demo())
        elif path == "/api/v1/prayer/ics":
            city = qs.get("city", ["cairo"])[0]
            try:
                days = int(qs.get("days", ["7"])[0])
            except ValueError as e:
                self._send_json({"error": str(e)}, 400)
                return
            self._send_bytes(export_prayer_ics(city=city, days=days).encode("utf-8"), "text/calendar; charset=utf-8")
        else:
            self._send_json({"error": "Endpoint not found"}, 404)

    def do_POST(self) -> None:
        if self._refused():
            return
        limit = api_routes.MAX_MEDIA_BODY if self.path in api_routes.MEDIA_PATHS else api_routes.MAX_BODY
        declared = self.headers.get("Content-Length", "0")
        if self.headers.get("Transfer-Encoding") or not declared.isdigit() or int(declared) > limit:
            self.close_connection = True
            self._send_json({"error": f"send a Content-Length of at most {limit} bytes"}, 413)
            return
        try:
            body = self.rfile.read(int(declared)).decode("utf-8")
            req_data = json.loads(body) if body.strip() else {}
        except ValueError:
            self._send_json({"error": "Invalid JSON body"}, 400)
            return
        if not isinstance(req_data, dict):
            self._send_json({"error": "The body must be a JSON object"}, 400)
            return
        if self._dispatch("POST", self.path, req_data):
            return

        if self.path == "/api/v1/chat":
            prompt = str(req_data.get("prompt", req_data.get("query", "")))
            self._send_json(self.engine.execute_command(prompt))
        elif self.path == "/api/v1/actions":
            action = str(req_data.get("action", ""))
            if action == "ENABLE_KHUSHU":
                self.engine.system_status["khushu_mode"] = True
                self._send_json({"status": "success", "message": "Khushu mode activated", "khushu_mode": True})
            elif action == "DISABLE_KHUSHU":
                self.engine.system_status["khushu_mode"] = False
                self._send_json({"status": "success", "message": "Khushu mode deactivated", "khushu_mode": False})
            elif action == "SECURITY_SCAN":
                self._send_json({"status": "success", "diagnostics": self.engine.system_status})
            else:
                self._send_json({"status": "error", "message": f"Unknown action: {action}"}, 400)
        elif self.path == "/api/v1/zakat":
            try:
                res = calculate_zakat(
                    cash=float(req_data.get("cash", 0)),
                    gold_grams=float(req_data.get("gold_grams", 0)),
                    silver_grams=float(req_data.get("silver_grams", 0)),
                    investments=float(req_data.get("investments", 0)),
                    business_goods=float(req_data.get("business_goods", 0)),
                    receivables=float(req_data.get("receivables", 0)),
                    short_term_debts=float(req_data.get("short_term_debts", 0)),
                    immediate_expenses=float(req_data.get("immediate_expenses", 0)),
                    gold_price_per_gram=None if req_data.get("gold_price_per_gram") is None else float(req_data["gold_price_per_gram"]),
                    silver_price_per_gram=None if req_data.get("silver_price_per_gram") is None else float(req_data["silver_price_per_gram"]),
                    standard=str(req_data.get("standard", "gold")),
                    currency=str(req_data.get("currency", "USD")),
                )
                self._send_json(res)
            except Exception as e:
                self._send_json({"error": str(e)}, 400)
        elif self.path == "/api/v1/moderate":
            text = str(req_data.get("text", ""))
            self._send_json(moderate_content(text))
        elif self.path == "/api/v1/document/analyze":
            self._send_json(analyze_document(str(req_data.get("text", ""))))
        elif self.path == "/api/v1/fatwa/guidance":
            self._send_json(fiqh_guidance(str(req_data.get("topic", ""))))
        elif self.path == "/api/v1/models/quantize":
            try:
                res = estimate_quantization(
                    float(req_data.get("params_billions", 7.0)),
                    str(req_data.get("quant", "Q4_K_M")),
                    int(req_data.get("context_length", 4096)),
                )
                self._send_json(res)
            except Exception as e:
                self._send_json({"error": str(e)}, 400)
        elif self.path == "/api/v1/image/analyze":
            try:
                img_path = str(req_data.get("path", ""))
                self._send_json(inspect_image(img_path))
            except Exception as e:
                self._send_json({"error": str(e)}, 400)
        elif self.path == "/api/v1/qada":
            try:
                qdb = os.path.join(os.path.dirname(self.engine.knowledge.db_path), "qada.db")
                tracker = QadaTracker(qdb)
                prayer = str(req_data.get("prayer", ""))
                count = int(req_data.get("count", 1))
                op = str(req_data.get("op", "missed"))
                summary = tracker.log_completed(prayer, count) if op == "completed" else tracker.log_missed(prayer, count)
                self._send_json({"status": "success", "summary": summary})
            except Exception as e:
                self._send_json({"error": str(e)}, 400)
        elif self.path == "/api/v1/proxy/ollama":
            prompt = str(req_data.get("prompt", ""))
            model = str(req_data["model"]) if req_data.get("model") else None
            reply = self.engine.query_ollama(prompt, model)
            self._send_json({
                "response": reply or "Local Ollama engine unreachable. Using offline NLU.",
                "fallback": reply is None,
            })
        else:
            self._send_json({"error": "Unknown POST route"}, 404)

    def log_message(self, format: str, *args: object) -> None:
        pass


def create_server(host: str = DEFAULT_HOST, port: int = DEFAULT_PORT, db_path: Optional[str] = None) -> HTTPServer:
    if host not in api_routes.LOOPBACK and os.environ.get("HALAL_AI_ALLOW_REMOTE") != "1":
        raise ValueError("The API has no login and holds personal records, so it only listens on this machine.")
    engine = AminaLocalEngine(db_path=db_path)
    handler_cls = type(
        "BoundHalalAIHandler",
        (HalalAIHTTPRequestHandler,),
        {"engine": engine},
    )
    server = ThreadingHTTPServer((host, port), handler_cls)
    server.daemon_threads = True
    return server


def run_server(port: int = DEFAULT_PORT, host: str = DEFAULT_HOST) -> None:
    httpd = create_server(host=host, port=port)
    actual_port = httpd.server_address[1]
    safe_print(f"☪ [Amina AI Server] Running on http://{host}:{actual_port}")
    safe_print("☪ [Amina AI Server] Endpoints: /health /api/v1/status /api/v1/chat /api/v1/prayer /api/v1/qibla /api/v1/hijri /api/v1/zakat /api/v1/quran/search /api/v1/hadith/search /api/v1/moderate")
    reminders = httpd.RequestHandlerClass.engine.services.reminders
    reminders.start()
    try:
        httpd.serve_forever()
    except KeyboardInterrupt:
        safe_print("\n☪ [Amina AI Server] Shutting down gracefully...")
    finally:
        reminders.stop()
        httpd.server_close()


if __name__ == "__main__":
    # Auto-start server whenever --serve/-s, --port/-p, or --host is passed
    should_serve = any(flag in sys.argv for flag in ("--serve", "-s", "--port", "-p", "--host"))
    if should_serve:
        port = DEFAULT_PORT
        host = DEFAULT_HOST
        for i, a in enumerate(sys.argv):
            if a in ("--port", "-p") and i + 1 < len(sys.argv):
                port = int(sys.argv[i + 1])
            elif a.startswith("--port="):
                port = int(a.split("=", 1)[1])
            elif a == "--host" and i + 1 < len(sys.argv):
                host = sys.argv[i + 1]
            elif a.startswith("--host="):
                host = a.split("=", 1)[1]
        run_server(port=port, host=host)
    else:
        engine = AminaLocalEngine()
        test_queries = [
            "تفعيل وضع الخشوع للصلاة",
            "احسب زكاة مبلغ 10000",
            "مواقيت الصلاة في القاهرة",
            "اتجاه القبلة في لندن",
            "ما هي سورة الإخلاص؟",
            "الاعمال بالنيات",
            "كم التاريخ الهجري اليوم؟",
        ]
        safe_print("\n--- [Amina AI Local NLU Diagnostic Suite] ---")
        for q in test_queries:
            res = engine.execute_command(q)
            safe_print(f"\n[Query]: {q}\n[Action]: {res.get('action')}\n[Reply]: {res.get('response')}")
        safe_print("\n--------------------------------------------")
        safe_print("To start the REST server: python ai/local_engine.py --serve --port 8088")
