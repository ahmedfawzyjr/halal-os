#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
Routes of the local API that need a database, a model or another device, and
the checks that decide who may call the API at all.

Each handler takes the services and one dict of parameters (query string for
GET and DELETE, JSON body for POST) and returns JSON, `Audio` or an iterator
that is sent as NDJSON.
"""

import base64
import binascii
import os
import re
import tempfile
import wave
from datetime import date
from typing import Callable, Dict, Iterator, List, Optional, Tuple
from urllib.parse import urlsplit

import feeds
import hadith_store
import hardware
import model_catalog
import quran_text
import system_control
from assistant import SYSTEM, Assistant  # noqa: F401 (SYSTEM is used by local_engine)
from ollama_client import Jobs, OllamaClient, OllamaError, model_name
from places import OVERPASS_URL, Places
from prayer_calc import PrayerCalculationEngine, city_now, gregorian_to_hijri, hijri_month, resolve_city
from prayer_log import PrayerLog
from quran_study import QuranStudy
from reminders import ReminderService
from safe_fetch import FetchError
from services import QadaTracker
from smart_home import NotConfigured, SmartHome
from store import Store
from zakat_ledger import MissingPrice, ZakatLedger

MAX_BODY = 1_000_000
MAX_MEDIA_BODY = 28_000_000
MEDIA_PATHS = ("/api/v1/voice/transcribe", "/api/v1/voice/command", "/api/v1/image/describe")
ARABIC = re.compile(r"[\u0600-\u06ff]")
LOOPBACK = ("127.0.0.1", "localhost", "::1")
APP_ORIGINS = ("tauri://localhost", "http://tauri.localhost", "https://tauri.localhost")


# --- Who may call ---------------------------------------------------------------

def _names(variable: str) -> Tuple[str, ...]:
    return tuple(v.strip().rstrip("/").lower() for v in os.environ.get(variable, "").split(",") if v.strip())


def origin_allowed(origin: str) -> bool:
    """Pages served from this machine, the desktop app, and origins the administrator listed."""
    value = origin.strip().rstrip("/").lower()
    if value in APP_ORIGINS or value in _names("HALAL_ALLOWED_ORIGINS"):
        return True
    try:
        parts = urlsplit(value)
        return parts.scheme in ("http", "https") and parts.hostname in LOOPBACK
    except ValueError:
        return False


def host_allowed(host: str) -> bool:
    """A foreign Host name on a loopback port means DNS rebinding."""
    try:
        name = urlsplit(f"//{host}").hostname or ""
    except ValueError:
        return False
    return name in LOOPBACK or name in _names("HALAL_ALLOWED_HOSTS")


def refusal(headers) -> Optional[str]:
    """Why a request must not be served, or None."""
    if not host_allowed(headers.get("Host", "")):
        return "host not allowed"
    origin = headers.get("Origin")
    if origin is not None:
        return None if origin_allowed(origin) else "origin not allowed"
    if headers.get("Sec-Fetch-Site", "").lower() == "cross-site":
        return "cross-site request refused"
    return None


# --- Services ---------------------------------------------------------------------

class Audio:
    def __init__(self, data: bytes, mime: str = "audio/wav"):
        self.data, self.mime = data, mime


class Services:
    def __init__(self, engine, store: Store, qada_path: str, fallbacks: Dict[str, Callable[..., Dict[str, object]]]):
        self.engine, self.store = engine, store
        self.ollama = OllamaClient()
        self.jobs = Jobs()
        self.assistant = Assistant(store, self.ollama, fallbacks)
        self.study = QuranStudy(store)
        self.hadith_marks = hadith_store.HadithBookmarks(store)
        self.zakat = ZakatLedger(store)
        self.prayers = PrayerLog(store, QadaTracker(qada_path))
        self.places = Places(store)
        self.feeds = feeds.Feeds(store)
        self.home = SmartHome(store)
        self.reminders = ReminderService(store, speak=lambda text: self.voice.speak(text))
        self._voice = None

    @property
    def voice(self):
        if self._voice is None:
            from voice_assistant import AminaVoiceAssistant  # imports local_engine, which imports this module

            self._voice = AminaVoiceAssistant(engine=self.engine)
        return self._voice


Params = Dict[str, object]
ROUTES: Dict[Tuple[str, str], Callable[[Services, Params], object]] = {}


def route(method: str, path: str):
    def add(fn):
        ROUTES[(method, "/api/v1" + path)] = fn
        return fn
    return add


def need(p: Params, name: str) -> object:
    if p.get(name) in (None, ""):
        raise ValueError(f"'{name}' is required")
    return p[name]


def number(p: Params, name: str, default: Optional[int] = None) -> int:
    value = p.get(name, default)
    if value is None or isinstance(value, bool):
        raise ValueError(f"'{name}' must be a whole number")
    return int(value)


def real(p: Params, name: str) -> Optional[float]:
    return None if p.get(name) in (None, "") else float(p[name])


def flag(p: Params, name: str, default: bool = False) -> bool:
    value = p.get(name, default)
    return value if isinstance(value, bool) else str(value).lower() in ("1", "true", "yes")


def opt(p: Params, name: str) -> Optional[str]:
    return None if p.get(name) in (None, "") else str(p[name])


def removed(found: bool) -> Dict[str, object]:
    if not found:
        raise LookupError("nothing to delete")
    return {"deleted": True}


# --- Quran ------------------------------------------------------------------------------
route("GET", "/quran/meta")(lambda s, p: {**quran_text.meta(), "translation_info": quran_text.translation_info()})
route("GET", "/quran/surah")(lambda s, p: quran_text.surah(number(p, "id"), p.get("lang", "")))
route("GET", "/quran/ayah")(lambda s, p: quran_text.ayah(number(p, "surah"), number(p, "ayah"), p.get("lang", "")))
route("GET", "/quran/passage")(lambda s, p: quran_text.passage(str(need(p, "unit")), number(p, "number"), p.get("lang", "")))
route("GET", "/quran/text/search")(lambda s, p: quran_text.search(str(need(p, "q")), str(p.get("in", "auto")), number(p, "limit", 20), number(p, "offset", 0), p.get("lang", "")))
route("GET", "/quran/tafsir")(lambda s, p: quran_text.tafsir(number(p, "surah"), number(p, "ayah")))
route("GET", "/quran/tajweed")(lambda s, p: quran_text.tajweed(number(p, "surah"), number(p, "ayah")))
route("GET", "/quran/words")(lambda s, p: quran_text.words(number(p, "surah"), number(p, "ayah")))
route("GET", "/quran/bookmarks")(lambda s, p: {"bookmarks": s.study.bookmarks()})
route("POST", "/quran/bookmarks")(lambda s, p: s.study.add_bookmark(number(p, "surah"), number(p, "ayah"), str(p.get("label", "")), str(p.get("note", ""))))
route("DELETE", "/quran/bookmarks")(lambda s, p: removed(s.study.delete_bookmark(number(p, "id"))))
route("GET", "/quran/position")(lambda s, p: {"position": s.study.position()})
route("POST", "/quran/position")(lambda s, p: {"position": s.study.set_position(number(p, "surah"), number(p, "ayah"))})
route("GET", "/quran/plans")(lambda s, p: s.study.plan(number(p, "id"), opt(p, "today")) if "id" in p else {"plans": s.study.plans(opt(p, "today"))})
route("DELETE", "/quran/plans")(lambda s, p: removed(s.study.delete_plan(number(p, "id"))))
route("POST", "/quran/plans/day")(lambda s, p: s.study.mark_day(number(p, "id"), number(p, "day"), flag(p, "done", True)))
route("GET", "/quran/memorization")(lambda s, p: {"due": s.study.due(opt(p, "today"), number(p, "limit", 20)), "stats": s.study.memorization_stats(opt(p, "today"))})
route("DELETE", "/quran/memorization")(lambda s, p: removed(s.study.forget(number(p, "surah"), number(p, "ayah"))))
route("POST", "/quran/memorization/review")(lambda s, p: s.study.review(number(p, "surah"), number(p, "ayah"), number(p, "quality"), opt(p, "today")))


@route("POST", "/quran/plans")
def _plan(s: Services, p: Params) -> object:
    last = None if p.get("last") is None else number(p, "last")
    return s.study.create_plan(number(p, "days"), str(p.get("unit", "page")), str(p.get("name", "")), opt(p, "start"), number(p, "first", 1), last)


@route("POST", "/quran/memorization")
def _memorize(s: Services, p: Params) -> object:
    first = number(p, "first")
    return {"added": s.study.memorize(number(p, "surah"), first, number(p, "last", first), opt(p, "today"))}


# --- Hadith --------------------------------------------------------------------------------
route("GET", "/hadith/collections")(lambda s, p: {"collections": hadith_store.collections()})
route("GET", "/hadith")(lambda s, p: hadith_store.get(str(need(p, "collection")), number(p, "number")) if "number" in p
                        else hadith_store.browse(str(need(p, "collection")), number(p, "offset", 0), number(p, "limit", 20)))
route("GET", "/hadith/text/search")(lambda s, p: hadith_store.search(str(need(p, "q")), str(p.get("collection", "all")), number(p, "limit", 20), number(p, "offset", 0)))
route("GET", "/hadith/daily")(lambda s, p: hadith_store.daily(opt(p, "date")))
route("GET", "/hadith/bookmarks")(lambda s, p: {"bookmarks": s.hadith_marks.all()})
route("POST", "/hadith/bookmarks")(lambda s, p: s.hadith_marks.add(str(need(p, "collection")), number(p, "number"), str(p.get("note", ""))))
route("DELETE", "/hadith/bookmarks")(lambda s, p: removed(s.hadith_marks.delete(str(need(p, "collection")), number(p, "number"))))

# --- Zakat ------------------------------------------------------------------------------------
route("GET", "/zakat/assets")(lambda s, p: {"assets": s.zakat.assets()})
route("POST", "/zakat/assets")(lambda s, p: s.zakat.update_asset(number(p, "id"), need(p, "amount")) if "id" in p else
                               s.zakat.add_asset(str(need(p, "kind")), need(p, "amount"), opt(p, "currency"), str(p.get("label", "")), real(p, "karat"), opt(p, "acquired_on")))
route("DELETE", "/zakat/assets")(lambda s, p: removed(s.zakat.delete_asset(number(p, "id"))))
route("GET", "/zakat/prices")(lambda s, p: {"history": s.zakat.price_history(opt(p, "metal")), "max_age_days": s.zakat.max_age_days,
                                            "current": {m: s.zakat.price(m, str(p["currency"])) for m in ("gold", "silver")} if p.get("currency") else None})
route("POST", "/zakat/prices")(lambda s, p: s.zakat.set_price(str(need(p, "metal")), need(p, "price_per_gram"), str(need(p, "currency")), opt(p, "as_of"), str(p.get("source", "entered by user"))))
route("POST", "/zakat/prices/refresh")(lambda s, p: s.zakat.refresh_price(str(need(p, "metal")), str(need(p, "url")), str(need(p, "path")), str(need(p, "currency")), str(p.get("unit", "gram"))))
route("GET", "/zakat/rates")(lambda s, p: {"rates": s.zakat.rates()})
route("POST", "/zakat/rates")(lambda s, p: s.zakat.set_rate(str(need(p, "base")), str(need(p, "quote")), need(p, "rate"), opt(p, "as_of")))
route("GET", "/zakat/assessment")(lambda s, p: s.zakat.assess(str(need(p, "currency")), str(p.get("standard", "gold"))))
route("GET", "/zakat/payments")(lambda s, p: s.zakat.payments(number(p, "hijri_year") if "hijri_year" in p else None))
route("POST", "/zakat/payments")(lambda s, p: s.zakat.add_payment(need(p, "amount"), str(need(p, "currency")), opt(p, "paid_on"), str(p.get("recipient", "")), str(p.get("category", "")), str(p.get("note", ""))))
route("DELETE", "/zakat/payments")(lambda s, p: removed(s.zakat.delete_payment(number(p, "id"))))


# --- Prayer log, reminders, calendar, places --------------------------------------------------------
@route("POST", "/prayer/log")
def _log(s: Services, p: Params) -> object:
    prayer, status = str(need(p, "prayer")), opt(p, "status")
    day = opt(p, "day")
    if status is None:  # "I have prayed": compare the clock with the prayer times of the city
        city = resolve_city(str(need(p, "city")))
        if city is None:
            raise ValueError("unknown city")
        now, offset = city_now(city)
        calc = PrayerCalculationEngine(city["lat"], city["lon"], offset, method=str(city["method"]), quiet=True)
        status, day = s.prayers.status_at(prayer, now, calc), now.date().isoformat()
    return s.prayers.log(prayer, status, day, flag(p, "in_congregation"))


route("GET", "/prayer/log")(lambda s, p: s.prayers.day(opt(p, "day")))
route("GET", "/prayer/stats")(lambda s, p: s.prayers.stats(number(p, "days", 30), opt(p, "today")))
route("GET", "/reminders/settings")(lambda s, p: {**s.reminders.settings(), "running": s.reminders.running})
route("POST", "/reminders/settings")(lambda s, p: s.reminders.configure(p))
route("GET", "/reminders/upcoming")(lambda s, p: {"reminders": s.reminders.upcoming(number(p, "limit", 10))})
route("GET", "/reminders/events")(lambda s, p: {"events": s.reminders.events(number(p, "after", 0), number(p, "limit", 50))})
route("POST", "/reminders/seen")(lambda s, p: {"seen": s.reminders.mark_seen(number(p, "id"))})
@route("GET", "/today")
def today(s: "Services", p: Dict[str, object]) -> Dict[str, object]:
    """What the desktop widget shows: next prayer, date, verse and hadith, for the place in the reminder settings."""
    settings = s.reminders.settings()
    now, calc = s.reminders.here()
    day = now.date()
    meta = quran_text.meta()
    # The same verse as the desktop window (quran.js): no repeat for 17 years
    place = (day - date(1970, 1, 1)).days * 2503 % int(meta["verse_count"])
    surah = next(x for x in meta["surahs"] if place < x["first"] + x["verses"])
    verse = quran_text.ayah(surah["id"], place - surah["first"] + 1, "en")
    return {"city": settings["city"], "lang": settings["lang"], "prayers": calc.get_prayer_times(now), "next_prayer": calc.get_next_prayer(now),
            "hijri": gregorian_to_hijri(day.year, day.month, day.day),
            "verse": {"surah": surah["id"], "ayah": verse["ayah"], "name_ar": surah["name_ar"], "name_en": surah["name_en"], "ar": verse["ar"], "en": verse["tr"]["en"]},
            "hadith": hadith_store.daily(day.isoformat())}


route("GET", "/hijri/month")(lambda s, p: hijri_month(number(p, "year"), number(p, "month"), number(p, "adjust", 0)))
route("GET", "/charities")(lambda s, p: s.places.charities(str(p.get("q", "")), str(p.get("country", "")), str(p.get("cause", "")), flag(p, "zakat_only"), real(p, "lat"), real(p, "lon"), number(p, "limit", 20)))
route("POST", "/charities/import")(lambda s, p: s.places.import_charities(str(need(p, "data")), str(p.get("format", "csv")), str(need(p, "source")), str(p.get("license", ""))))
route("DELETE", "/charities")(lambda s, p: {"deleted": s.places.clear_charities()})
route("POST", "/mosques/fetch")(lambda s, p: s.places.fetch_mosques(float(need(p, "lat")), float(need(p, "lon")), number(p, "radius_m", 5000), str(p.get("url") or OVERPASS_URL)))


# --- Models ----------------------------------------------------------------------------------------------
@route("GET", "/ollama/status")
def _ollama_status(s: Services, p: Params) -> object:
    version = s.ollama.version()
    return {"running": version is not None, "version": version, "url": s.ollama.base, "chat_model": s.assistant.model(), "settings": s.assistant.settings()}


@route("GET", "/models/market")
def _market(s: Services, p: Params) -> object:
    try:
        installed: Optional[List[Dict[str, object]]] = s.ollama.models()
    except OllamaError:
        installed = None
    return model_catalog.marketplace(installed, hardware.memory_bytes().get("total"), str(p.get("task", "")))


def _job(s: Services, kind: str, name: object, steps: Iterator[Dict[str, object]]) -> object:
    return s.jobs.start(kind, model_name(name), steps)


route("GET", "/ollama/models")(lambda s, p: {"models": s.ollama.models(), "loaded": s.ollama.running()})
route("GET", "/ollama/model")(lambda s, p: s.ollama.show(str(need(p, "name"))))
route("DELETE", "/ollama/model")(lambda s, p: s.ollama.delete(str(need(p, "name"))) or {"deleted": True})
route("POST", "/ollama/pull")(lambda s, p: _job(s, "pull", need(p, "name"), _lazy(lambda: s.ollama.pull(str(p["name"])))))
route("GET", "/ollama/jobs")(lambda s, p: s.jobs.get(str(p["id"])) if "id" in p else {"jobs": s.jobs.all()})
route("DELETE", "/ollama/jobs")(lambda s, p: s.jobs.cancel(str(need(p, "id"))))
route("GET", "/hardware")(lambda s, p: hardware.detect(client=s.ollama))
route("POST", "/assistant/settings")(lambda s, p: s.assistant.configure(opt(p, "model"), p.get("use_model", True), p.get("options")))


def _lazy(make: Callable[[], Iterator[Dict[str, object]]]) -> Iterator[Dict[str, object]]:
    """Open the connection in the job's thread, not in the request."""
    yield from make()


@route("POST", "/ollama/create")
def _create(s: Services, p: Params) -> object:
    from ollama_client import QUANT_LEVELS, check_options

    name, base, system = model_name(need(p, "name")), model_name(need(p, "base")), str(p.get("system", ""))
    options, quantize = check_options(p.get("parameters")), opt(p, "quantize")
    if quantize and quantize not in QUANT_LEVELS:
        raise ValueError(f"quantize must be one of {list(QUANT_LEVELS)}")
    return {**_job(s, "create", name, _lazy(lambda: s.ollama.create(name, base, system, options, quantize))),
            "note": "This stores instructions and parameters for an existing model. It does not train it."}


# --- Language tasks ------------------------------------------------------------------------------------------
route("POST", "/ask")(lambda s, p: s.assistant.ask(str(need(p, "question")), str(p.get("lang", "en"))))
route("POST", "/ask/stream")(lambda s, p: s.assistant.ask_stream(str(need(p, "question")), str(p.get("lang", "en"))))
route("POST", "/chat/stream")(lambda s, p: s.assistant.chat_stream(p.get("messages")))
route("POST", "/translate")(lambda s, p: s.assistant.translate(str(p.get("text", "")), str(p.get("target_lang", "ar"))))
route("POST", "/summarize")(lambda s, p: s.assistant.summarize(str(p.get("text", "")), number(p, "max_sentences", 3)))
route("POST", "/code/assist")(lambda s, p: s.assistant.code(str(p.get("code", "")), str(p.get("language", "python")), str(p.get("instruction", ""))))
route("POST", "/email/reply")(lambda s, p: s.assistant.email(str(p.get("subject", "")), str(p.get("body", "")), str(p.get("tone", "formal")), str(p.get("lang", "en"))))


def _media(p: Params, name: str, limit: int) -> bytes:
    try:
        data = base64.b64decode(str(need(p, name)), validate=True)
    except binascii.Error as e:
        raise ValueError(f"'{name}' must be base64") from e
    if not data or len(data) > limit:
        raise ValueError(f"'{name}' must be smaller than {limit} bytes")
    return data


@route("POST", "/image/describe")
def _describe(s: Services, p: Params) -> object:
    data = _media(p, "image", 20_000_000)
    if not data.startswith((b"\x89PNG", b"\xff\xd8\xff", b"GIF8")) and data[8:12] != b"WEBP":
        raise ValueError("send a PNG, JPEG, GIF or WebP image")
    return s.assistant.describe_image(base64.b64encode(data).decode("ascii"), str(p.get("question", "")))


# --- Weather, news, home, system ---------------------------------------------------------------------------------
route("GET", "/feeds/settings")(lambda s, p: s.feeds.settings())
route("POST", "/feeds/settings")(lambda s, p: s.feeds.configure(p))
route("GET", "/weather")(lambda s, p: s.feeds.weather())
route("GET", "/news")(lambda s, p: s.feeds.news(number(p, "limit", 20), (lambda text: s.assistant.summarize(text, 4)) if flag(p, "summarize") else None))
route("GET", "/home")(lambda s, p: s.home.status())
route("POST", "/home/settings")(lambda s, p: s.home.configure(str(need(p, "url")), str(need(p, "token"))))
route("DELETE", "/home/settings")(lambda s, p: s.home.forget() or {"deleted": True})
route("GET", "/home/devices")(lambda s, p: {"devices": s.home.devices()})
route("POST", "/home/action")(lambda s, p: s.home.act(str(need(p, "entity_id")), str(need(p, "action")), real(p, "temperature")))
route("GET", "/system/actions")(lambda s, p: {"actions": system_control.available()})
route("POST", "/system/action")(lambda s, p: system_control.run(str(need(p, "action")), None if p.get("value") is None else number(p, "value")))


# --- Voice -----------------------------------------------------------------------------------------------------------
@route("GET", "/voice/settings")
def _voice(s: Services, p: Params) -> object:
    v = s.voice
    return {"settings": v.settings(), "tts": v.tts_backend, "stt": v.stt_backend, "voices": v.voices()}


def _wav(s: Services, p: Params) -> Dict[str, object]:
    data = _media(p, "audio", 20_000_000)
    with tempfile.TemporaryDirectory(prefix="amina-") as folder:
        path = os.path.join(folder, "in.wav")
        with open(path, "wb") as f:
            f.write(data)
        try:
            with wave.open(path, "rb") as wf:
                if wf.getnframes() > wf.getframerate() * 600:
                    raise ValueError("audio is longer than ten minutes")
        except (wave.Error, EOFError) as e:
            raise ValueError("'audio' must be a WAV file") from e
        return {"text": s.voice.transcribe_audio_file(path, opt(p, "language")), "engine": s.voice.stt_backend}


@route("POST", "/voice/command")
def _voice_command(s: Services, p: Params) -> object:
    """Audio or text with the wake word, unless the user pressed the talk button."""
    heard = str(p["text"]) if p.get("text") else str(_wav(s, p)["text"])
    if not flag(p, "push_to_talk") and not s.voice.contains_wake_word(heard):
        return {"heard": heard, "triggered": False, "reason": "wake_word_missing", "response": ""}
    command = s.voice.strip_wake_word(heard)
    if not command:
        return {"heard": heard, "triggered": True, "reason": "listening", "response": "نعم، أسمعك."}
    return {"heard": heard, "triggered": True, **s.engine.execute_command(command)}


route("POST", "/voice/settings")(lambda s, p: s.voice.configure(p))
route("POST", "/voice/synthesize")(lambda s, p: Audio(s.voice.synthesize(str(need(p, "text")))))
route("POST", "/voice/transcribe")(_wav)


# --- Dispatch ---------------------------------------------------------------------------------------------------------
def dispatch(services: Services, method: str, path: str, params: Params) -> Optional[Tuple[int, object]]:
    """(status, answer), or None when the path is not one of these routes."""
    fn = ROUTES.get((method, path))
    if fn is None:
        return None
    try:
        return 200, fn(services, params)
    except (MissingPrice, feeds.Disabled, NotConfigured) as e:
        return 409, {"error": str(e), "code": {"MissingPrice": "missing_price", "Disabled": "disabled"}.get(type(e).__name__, "not_configured")}
    except KeyError as e:
        return 400, {"error": f"invalid value: {e}"}
    except LookupError as e:
        return 404, {"error": str(e)}
    except (ValueError, TypeError, OverflowError) as e:
        return 400, {"error": str(e)}
    except FetchError as e:
        return 502, {"error": str(e)}
    except (OllamaError, RuntimeError, FileNotFoundError) as e:
        return 503, {"error": str(e)}


def command_shortcuts(services: Services, sentence: str) -> Optional[Dict[str, object]]:
    """Sentences that act on the computer or the home, or ask for weather, news or the daily hadith."""
    wanted = system_control.parse(sentence)
    if wanted:
        try:
            result = system_control.run(*wanted)
        except ValueError as e:
            result = {"action": wanted[0], "done": False, "tool": None, "error": str(e)}
        return {"response": ("Done." if not ARABIC.search(sentence) else "تم.") if result["done"] is not False else f"{'تعذر التنفيذ' if ARABIC.search(sentence) else 'That did not work'}: {result['error']}", "action": "SYSTEM_CONTROL", "data": result, "confidence": 0.95}
    text = quran_text.fold_arabic(sentence) + " " + sentence.lower()
    try:
        if "حديث اليوم" in text or "daily hadith" in text or "hadith of the day" in text:
            h = hadith_store.daily()
            return {"response": f"{h['ar']}\n{h['book_ar']} {h['ref']}", "action": "DAILY_HADITH", "data": h, "confidence": 0.98}
        if "weather" in text or "الطقس" in text or "حاله الجو" in text:
            w = services.feeds.weather()
            return {"response": f"{w.get('description_ar') or w.get('description_en', '')} {w['temperature_c']}°".strip(), "action": "WEATHER", "data": w, "confidence": 0.95}
        if "news" in text.split() or "الاخبار" in text:
            n = services.feeds.news(5)
            titles = [i["title"] for src in n["sources"] for i in src["items"]][:5]
            return {"response": "\n".join(titles) or "لا توجد أخبار.", "action": "NEWS", "data": n, "confidence": 0.95}
        done = services.home.command(sentence)
        if done:
            return {"response": f"تم: {done['name']}", "action": "SMART_HOME", "data": done, "confidence": 0.95}
    except (feeds.Disabled, FetchError) as e:
        return {"response": str(e), "action": "SERVICE_UNAVAILABLE", "confidence": 0.9}
    return None


