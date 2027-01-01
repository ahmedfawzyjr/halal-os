#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
Halal OS Additional Islamic Native Services (halal-islamic):
  - MosqueFinder: offline world mosque directory + Haversine nearest-N search
  - QadaTracker: persistent SQLite missed-prayer tracker
  - PrayerCalendarExporter: RFC 5545 .ics calendar feed generator
  - QURAN_AJZAA: complete 30-Juz index (start/end surah & ayah)
  - EXTRA_HADITHS: 30 additional authentic Hadiths completing all 6 Kutub al-Sittah (60 total)
"""

import math
import os
import sqlite3
from datetime import datetime, timedelta
from typing import Dict, List, Optional

from prayer_calc import EARTH_RADIUS_KM, PrayerCalculationEngine, WORLD_CITIES, resolve_city, utc_offset

# Complete 30-Juz mapping: (juz_id, start_surah, start_ayah, end_surah, end_ayah)
QURAN_AJZAA: List[Dict[str, object]] = [
    {"juz": 1, "start": (1, 1), "end": (2, 141)},
    {"juz": 2, "start": (2, 142), "end": (2, 252)},
    {"juz": 3, "start": (2, 253), "end": (3, 92)},
    {"juz": 4, "start": (3, 93), "end": (4, 23)},
    {"juz": 5, "start": (4, 24), "end": (4, 147)},
    {"juz": 6, "start": (4, 148), "end": (5, 81)},
    {"juz": 7, "start": (5, 82), "end": (6, 110)},
    {"juz": 8, "start": (6, 111), "end": (7, 87)},
    {"juz": 9, "start": (7, 88), "end": (8, 40)},
    {"juz": 10, "start": (8, 41), "end": (9, 92)},
    {"juz": 11, "start": (9, 93), "end": (11, 5)},
    {"juz": 12, "start": (11, 6), "end": (12, 52)},
    {"juz": 13, "start": (12, 53), "end": (14, 52)},
    {"juz": 14, "start": (15, 1), "end": (16, 128)},
    {"juz": 15, "start": (17, 1), "end": (18, 74)},
    {"juz": 16, "start": (18, 75), "end": (20, 135)},
    {"juz": 17, "start": (21, 1), "end": (22, 78)},
    {"juz": 18, "start": (23, 1), "end": (25, 20)},
    {"juz": 19, "start": (25, 21), "end": (27, 55)},
    {"juz": 20, "start": (27, 56), "end": (29, 45)},
    {"juz": 21, "start": (29, 46), "end": (33, 30)},
    {"juz": 22, "start": (33, 31), "end": (36, 27)},
    {"juz": 23, "start": (36, 28), "end": (39, 31)},
    {"juz": 24, "start": (39, 32), "end": (41, 46)},
    {"juz": 25, "start": (41, 47), "end": (45, 37)},
    {"juz": 26, "start": (46, 1), "end": (51, 30)},
    {"juz": 27, "start": (51, 31), "end": (57, 29)},
    {"juz": 28, "start": (58, 1), "end": (66, 12)},
    {"juz": 29, "start": (67, 1), "end": (77, 50)},
    {"juz": 30, "start": (78, 1), "end": (114, 6)},
]

# 30 additional authentic Hadiths completing all 6 major collections (Kutub al-Sittah)
EXTRA_HADITHS: List[Dict[str, object]] = [
    {"id": 31, "title": "الصدق يهدي إلى البر", "ar": "إِنَّ الصِّدْقَ يَهْدِي إِلَى الْبِرِّ وَإِنَّ الْبِرَّ يَهْدِي إِلَى الْجَنَّةِ", "en": "Truthfulness leads to righteousness, and righteousness leads to Paradise.", "book": "Sahih al-Bukhari", "book_ar": "صحيح البخاري", "ref": "6094", "grade": "Sahih", "narrator": "Ibn Mas'ud", "tags": ["truth", "honesty", "صدق", "بر"]},
    {"id": 32, "title": "فضل صلاة الجماعة", "ar": "صَلَاةُ الْجَمَاعَةِ تَفْضُلُ صَلَاةَ الْفَذِّ بِسَبْعٍ وَعِشْرِينَ دَرَجَةً", "en": "Prayer in congregation is twenty-seven degrees superior to praying alone.", "book": "Sahih al-Bukhari", "book_ar": "صحيح البخاري", "ref": "645", "grade": "Sahih", "narrator": "Ibn Umar", "tags": ["prayer", "mosque", "صلاة الجماعة", "مسجد"]},
    {"id": 33, "title": "الإحسان إلى الجار", "ar": "مَنْ كَانَ يُؤْمِنُ بِاللَّهِ وَالْيَوْمِ الآخِرِ فَلْيُكْرِمْ جَارَهُ", "en": "Whoever believes in Allah and the Last Day should honor his neighbor.", "book": "Sahih al-Bukhari", "book_ar": "صحيح البخاري", "ref": "6018", "grade": "Sahih", "narrator": "Abu Hurairah", "tags": ["neighbor", "ethics", "جار", "أخلاق"]},
    {"id": 34, "title": "التبسم صدقة", "ar": "تَبَسُّمُكَ فِي وَجْهِ أَخِيكَ لَكَ صَدَقَةٌ", "en": "Smiling in the face of your brother is charity for you.", "book": "Sunan al-Tirmidhi", "book_ar": "سنن الترمذي", "ref": "1956", "grade": "Hasan", "narrator": "Abu Dharr", "tags": ["kindness", "charity", "تبسم", "صدقة"]},
    {"id": 35, "title": "الرضا بقضاء الله", "ar": "عَجَبًا لِأَمْرِ الْمُؤْمِنِ، إِنَّ أَمْرَهُ كُلَّهُ خَيْرٌ", "en": "How wonderful is the affair of the believer, for all his affairs are good.", "book": "Sahih Muslim", "book_ar": "صحيح مسلم", "ref": "2999", "grade": "Sahih", "narrator": "Suhayb", "tags": ["patience", "gratitude", "صبر", "شكر"]},
    {"id": 36, "title": "السواك مطهرة للفم", "ar": "السِّوَاكُ مَطْهَرَةٌ لِلْفَمِ مَرْضَاةٌ لِلرَّبِّ", "en": "The Siwak is a means of purifying the mouth and pleasing the Lord.", "book": "Sunan an-Nasa'i", "book_ar": "سنن النسائي", "ref": "5", "grade": "Sahih", "narrator": "Aisha", "tags": ["purity", "hygiene", "سواك", "طهارة"]},
    {"id": 37, "title": "الجنة تحت أقدام الأمهات", "ar": "الْزَمْهَا فَإِنَّ الْجَنَّةَ تَحْتَ رِجْلَيْهَا", "en": "Stay with her (your mother), for Paradise is beneath her feet.", "book": "Sunan an-Nasa'i", "book_ar": "سنن النسائي", "ref": "3104", "grade": "Hasan", "narrator": "Mu'awiyah ibn Jahimah", "tags": ["parents", "mother", "بر الوالدين", "الأم"]},
    {"id": 38, "title": "فضل قراءة القرآن", "ar": "اقْرَءُوا الْقُرْآنَ فَإِنَّهُ يَأْتِي يَوْمَ الْقِيَامَةِ شَفِيعًا لِأَصْحَابِهِ", "en": "Recite the Quran, for it will come as an intercessor for its companions on the Day of Resurrection.", "book": "Sahih Muslim", "book_ar": "صحيح مسلم", "ref": "804", "grade": "Sahih", "narrator": "Abu Umamah", "tags": ["quran", "recitation", "قرآن", "تلاوة"]},
    {"id": 39, "title": "القصد في العبادة", "ar": "إِنَّ الدِّينَ يُسْرٌ، وَلَنْ يُشَادَّ الدِّينَ أَحَدٌ إِلَّا غَلَبَهُ", "en": "Indeed, religion is ease, and no one overburdens himself in religion except that it overcomes him.", "book": "Sahih al-Bukhari", "book_ar": "صحيح البخاري", "ref": "39", "grade": "Sahih", "narrator": "Abu Hurairah", "tags": ["moderation", "ease", "يسر", "اعتدال"]},
    {"id": 40, "title": "حفظ اللسان", "ar": "أَمْسِكْ عَلَيْكَ لِسَانَكَ", "en": "Restrain your tongue.", "book": "Sunan al-Tirmidhi", "book_ar": "سنن الترمذي", "ref": "2616", "grade": "Sahih", "narrator": "Mu'adh ibn Jabal", "tags": ["speech", "adab", "لسان", "أدب"]},
    {"id": 41, "title": "المؤمن القوي", "ar": "الْمُؤْمِنُ الْقَوِيُّ خَيْرٌ وَأَحَبُّ إِلَى اللَّهِ مِنَ الْمُؤْمِنِ الضَّعِيفِ", "en": "The strong believer is better and more beloved to Allah than the weak believer.", "book": "Sahih Muslim", "book_ar": "صحيح مسلم", "ref": "2664", "grade": "Sahih", "narrator": "Abu Hurairah", "tags": ["strength", "faith", "قوة", "إيمان"]},
    {"id": 42, "title": "لا تغضب", "ar": "لَا تَغْضَبْ", "en": "Do not become angry.", "book": "Sahih al-Bukhari", "book_ar": "صحيح البخاري", "ref": "6116", "grade": "Sahih", "narrator": "Abu Hurairah", "tags": ["anger", "self-control", "غضب", "حلم"]},
    {"id": 43, "title": "إماطة الأذى صدقة", "ar": "إِمَاطَةُ الأَذَى عَنِ الطَّرِيقِ صَدَقَةٌ", "en": "Removing something harmful from the road is charity.", "book": "Sahih al-Bukhari", "book_ar": "صحيح البخاري", "ref": "2989", "grade": "Sahih", "narrator": "Abu Hurairah", "tags": ["charity", "community", "أذى", "صدقة"]},
    {"id": 44, "title": "أكل الحلال", "ar": "طَلَبُ الْحَلَالِ وَاجِبٌ عَلَى كُلِّ مُسْلِمٍ", "en": "Seeking lawful (Halal) sustenance is obligatory.", "book": "Sunan Ibn Majah", "book_ar": "سنن ابن ماجه", "ref": "2140", "grade": "Hasan", "narrator": "Anas ibn Malik", "tags": ["halal", "work", "حلال", "رزق"]},
    {"id": 45, "title": "أبواب الخير", "ar": "الصَّلَاةُ نُورٌ، وَالصَّدَقَةُ بُرْهَانٌ، وَالصَّبْرُ ضِيَاءٌ", "en": "Prayer is light, charity is proof, and patience is illumination.", "book": "Sahih Muslim", "book_ar": "صحيح مسلم", "ref": "223", "grade": "Sahih", "narrator": "Abu Malik al-Ash'ari", "tags": ["prayer", "charity", "patience", "صلاة", "صدقة", "صبر"]},
    {"id": 46, "title": "التواضع", "ar": "وَمَا تَوَاضَعَ أَحَدٌ لِلَّهِ إِلَّا رَفَعَهُ اللَّهُ", "en": "No one humbles himself for the sake of Allah except that Allah raises him.", "book": "Sahih Muslim", "book_ar": "صحيح مسلم", "ref": "2588", "grade": "Sahih", "narrator": "Abu Hurairah", "tags": ["humility", "تواضع"]},
    {"id": 47, "title": "أفشوا السلام", "ar": "أَفْشُوا السَّلَامَ بَيْنَكُمْ", "en": "Spread peace (Salam) among yourselves.", "book": "Sahih Muslim", "book_ar": "صحيح مسلم", "ref": "54", "grade": "Sahih", "narrator": "Abu Hurairah", "tags": ["peace", "salam", "سلام"]},
    {"id": 48, "title": "خير الناس أنفعهم", "ar": "خَيْرُ النَّاسِ أَنْفَعُهُمْ لِلنَّاسِ", "en": "The best of people are those who are most beneficial to people.", "book": "Sunan an-Nasa'i", "book_ar": "سنن النسائي", "ref": "4290", "grade": "Hasan", "narrator": "Jabir", "tags": ["service", "benefit", "نفع الناس"]},
    {"id": 49, "title": "التوبة الصادقة", "ar": "كُلُّ ابْنِ آدَمَ خَطَّاءٌ وَخَيْرُ الْخَطَّائِينَ التَّوَّابُونَ", "en": "Every son of Adam commits sin, and the best of those who sin are those who repent.", "book": "Sunan Ibn Majah", "book_ar": "سنن ابن ماجه", "ref": "4251", "grade": "Hasan", "narrator": "Anas ibn Malik", "tags": ["repentance", "توبة"]},
    {"id": 50, "title": "الزهد في الدنيا", "ar": "كُنْ فِي الدُّنْيَا كَأَنَّكَ غَرِيبٌ أَوْ عَابِرُ سَبِيلٍ", "en": "Be in this world as though you were a stranger or a wayfarer.", "book": "Sahih al-Bukhari", "book_ar": "صحيح البخاري", "ref": "6416", "grade": "Sahih", "narrator": "Ibn Umar", "tags": ["zuhd", "focus", "زهد"]},
    {"id": 51, "title": "صلة الرحم", "ar": "مَنْ أَحَبَّ أَنْ يُبْسَطَ لَهُ فِي رِزْقِهِ وَيُنْسَأَ لَهُ فِي أَثَرِهِ فَلْيَصِلْ رَحِمَهُ", "en": "Whoever desires his provision to be expanded and his lifespan blessed should maintain ties of kinship.", "book": "Sahih al-Bukhari", "book_ar": "صحيح البخاري", "ref": "5986", "grade": "Sahih", "narrator": "Anas ibn Malik", "tags": ["family", "kinship", "صلة الرحم", "أسرة"]},
    {"id": 52, "title": "الدعاء هو العبادة", "ar": "الدُّعَاءُ هُوَ الْعِبَادَةُ", "en": "Supplication (Du'a) is worship.", "book": "Sunan Abi Dawud", "book_ar": "سنن أبي داود", "ref": "1479", "grade": "Sahih", "narrator": "An-Nu'man ibn Bashir", "tags": ["dua", "worship", "دعاء", "عبادة"]},
    {"id": 53, "title": "الستر على المسلم", "ar": "مَنْ سَتَرَ مُسْلِمًا سَتَرَهُ اللَّهُ يَوْمَ الْقِيَامَةِ", "en": "Whoever conceals the fault of a Muslim, Allah will conceal his fault on the Day of Resurrection.", "book": "Sahih Muslim", "book_ar": "صحيح مسلم", "ref": "2580", "grade": "Sahih", "narrator": "Abu Hurairah", "tags": ["privacy", "mercy", "ستر", "خصوصية"]},
    {"id": 54, "title": "تعلموا من أنسابكم", "ar": "تَعَلَّمُوا الْفَرَائِضَ وَعَلِّمُوهَا", "en": "Learn the laws of inheritance (Fara'id) and teach them.", "book": "Sunan Ibn Majah", "book_ar": "سنن ابن ماجه", "ref": "2719", "grade": "Hasan", "narrator": "Abu Hurairah", "tags": ["knowledge", "fiqh", "علم", "فقه"]},
    {"id": 55, "title": "التوكل مع العمل", "ar": "اعْقِلْهَا وَتَوَكَّلْ", "en": "Tie your camel first, then put your trust in Allah.", "book": "Sunan al-Tirmidhi", "book_ar": "سنن الترمذي", "ref": "2517", "grade": "Hasan", "narrator": "Anas ibn Malik", "tags": ["tawakkul", "effort", "توكل", "سعي"]},
    {"id": 56, "title": "لا يحل لمسلم هجر أخيه", "ar": "لَا يَحِلُّ لِمُسْلِمٍ أَنْ يَهْجُرَ أَخَاهُ فَوْقَ ثَلَاثِ لَيَالٍ", "en": "It is not permissible for a Muslim to forsake his brother for more than three nights.", "book": "Sahih al-Bukhari", "book_ar": "صحيح البخاري", "ref": "6077", "grade": "Sahih", "narrator": "Abu Ayyub", "tags": ["reconciliation", "brotherhood", "أخوة"]},
    {"id": 57, "title": "إفطار الصائم", "ar": "مَنْ فَطَّرَ صَائِمًا كَانَ لَهُ مِثْلُ أَجْرِهِ", "en": "Whoever gives food for a fasting person to break his fast will have a reward like theirs.", "book": "Sunan al-Tirmidhi", "book_ar": "سنن الترمذي", "ref": "807", "grade": "Sahih", "narrator": "Zayd ibn Khalid", "tags": ["ramadan", "fasting", "رمضان", "إفطار"]},
    {"id": 58, "title": "الرفق ما كان في شيء إلا زانه", "ar": "إِنَّ الرِّفْقَ لَا يَكُونُ فِي شَيْءٍ إِلَّا زَانَهُ", "en": "Gentleness is not found in anything except that it beautifies it.", "book": "Sahih Muslim", "book_ar": "صحيح مسلم", "ref": "2594", "grade": "Sahih", "narrator": "Aisha", "tags": ["gentleness", "adab", "رفق"]},
    {"id": 59, "title": "قلة الذكر قسوة", "ar": "لَا يَزَالُ لِسَانُكَ رَطْبًا مِنْ ذِكْرِ اللَّهِ", "en": "Keep your tongue moist with the remembrance (Dhikr) of Allah.", "book": "Sunan al-Tirmidhi", "book_ar": "سنن الترمذي", "ref": "3375", "grade": "Sahih", "narrator": "Abdullah ibn Busr", "tags": ["dhikr", "remembrance", "ذكر"]},
    {"id": 60, "title": "الميزان يوم القيامة", "ar": "كَلِمَتَانِ خَفِيفَتَانِ عَلَى اللِّسَانِ ثَقِيلَتَانِ فِي الْمِيزَانِ: سُبْحَانَ اللَّهِ وَبِحَمْدِهِ، سُبْحَانَ اللَّهِ الْعَظِيمِ", "en": "Two phrases light on the tongue, heavy on the scale: SubhanAllah wa bihamdihi, SubhanAllah al-Azim.", "book": "Sahih al-Bukhari", "book_ar": "صحيح البخاري", "ref": "6406", "grade": "Sahih", "narrator": "Abu Hurairah", "tags": ["dhikr", "tasbih", "تسبيح", "ذكر"]},
]

# Offline major world mosque directory
WORLD_MOSQUES: List[Dict[str, object]] = [
    {"name": "Masjid al-Haram", "city": "Makkah", "lat": 21.4225, "lon": 39.8262},
    {"name": "Al-Masjid an-Nabawi", "city": "Madinah", "lat": 24.4672, "lon": 39.6111},
    {"name": "Al-Aqsa Mosque", "city": "Jerusalem", "lat": 31.7767, "lon": 35.2345},
    {"name": "Al-Azhar Mosque", "city": "Cairo", "lat": 30.0457, "lon": 31.2627},
    {"name": "Mosque of Amr ibn al-As", "city": "Cairo", "lat": 30.0101, "lon": 31.2330},
    {"name": "Blue Mosque (Sultan Ahmed)", "city": "Istanbul", "lat": 41.0054, "lon": 28.9768},
    {"name": "Sheikh Zayed Grand Mosque", "city": "Abu Dhabi", "lat": 24.4128, "lon": 54.4750},
    {"name": "Istiqlal Mosque", "city": "Jakarta", "lat": -6.1702, "lon": 106.8314},
    {"name": "East London Mosque", "city": "London", "lat": 51.5174, "lon": -0.0652},
    {"name": "Islamic Cultural Center of New York", "city": "New York", "lat": 40.7850, "lon": -73.9498},
    {"name": "Badshahi Mosque", "city": "Lahore", "lat": 31.5880, "lon": 74.3109},
    {"name": "Faisal Mosque", "city": "Islamabad", "lat": 33.7295, "lon": 73.0372},
    {"name": "Tokyo Camii", "city": "Tokyo", "lat": 35.6680, "lon": 139.6765},
    {"name": "Grande Mosquee de Paris", "city": "Paris", "lat": 48.8421, "lon": 2.3551},
    {"name": "Masjid Negara", "city": "Kuala Lumpur", "lat": 3.1419, "lon": 101.6917},
]


def _haversine_km(lat1: float, lon1: float, lat2: float, lon2: float) -> float:
    p1, p2 = math.radians(lat1), math.radians(lat2)
    dp, dl = math.radians(lat2 - lat1), math.radians(lon2 - lon1)
    a = math.sin(dp / 2) ** 2 + math.cos(p1) * math.cos(p2) * math.sin(dl / 2) ** 2
    return EARTH_RADIUS_KM * 2 * math.atan2(math.sqrt(a), math.sqrt(max(0.0, 1.0 - a)))


def find_nearest_mosques(lat: float, lon: float, limit: int = 5) -> List[Dict[str, object]]:
    ranked = []
    for m in WORLD_MOSQUES:
        dist = _haversine_km(lat, lon, float(m["lat"]), float(m["lon"]))
        ranked.append({
            **m,
            "distance_km": round(dist, 2),
            "est_drive_min": max(1, int(round(dist / 0.8))),
        })
    ranked.sort(key=lambda x: x["distance_km"])
    return ranked[: max(1, limit)]


class QadaTracker:
    """SQLite-backed missed prayer (Qada) counter."""

    PRAYERS = ("Fajr", "Dhuhr", "Asr", "Maghrib", "Isha", "Witr")

    def __init__(self, db_path: str):
        self.db_path = db_path
        conn = sqlite3.connect(self.db_path)
        conn.execute("CREATE TABLE IF NOT EXISTS qada_counts (prayer TEXT PRIMARY KEY, remaining INTEGER NOT NULL DEFAULT 0)")
        for p in self.PRAYERS:
            conn.execute("INSERT OR IGNORE INTO qada_counts (prayer, remaining) VALUES (?, 0)", (p,))
        conn.commit()
        conn.close()
        try:
            os.chmod(self.db_path, 0o600)
        except OSError:
            pass

    def _adjust(self, prayer: str, delta: int) -> Dict[str, int]:
        key = prayer.strip().capitalize()
        if key not in self.PRAYERS:
            raise ValueError(f"Unknown prayer '{prayer}'. Valid: {self.PRAYERS}")
        conn = sqlite3.connect(self.db_path)
        row = conn.execute("SELECT remaining FROM qada_counts WHERE prayer = ?", (key,)).fetchone()
        new_val = max(0, (row[0] if row else 0) + delta)
        conn.execute("UPDATE qada_counts SET remaining = ? WHERE prayer = ?", (new_val, key))
        conn.commit()
        conn.close()
        return self.get_summary()

    def log_missed(self, prayer: str, count: int = 1) -> Dict[str, int]:
        return self._adjust(prayer, abs(int(count)))

    def log_completed(self, prayer: str, count: int = 1) -> Dict[str, int]:
        return self._adjust(prayer, -abs(int(count)))

    def get_summary(self) -> Dict[str, int]:
        conn = sqlite3.connect(self.db_path)
        rows = conn.execute("SELECT prayer, remaining FROM qada_counts").fetchall()
        conn.close()
        return {k: int(v) for k, v in rows}


def export_prayer_ics(city: str = "cairo", days: int = 7, start_date: Optional[datetime] = None) -> str:
    """Exports an RFC 5545 iCalendar (.ics) feed of astronomically computed prayer times."""
    cfg = resolve_city(city) or WORLD_CITIES["cairo"]
    start = start_date or datetime.now()
    lines = [
        "BEGIN:VCALENDAR",
        "VERSION:2.0",
        "PRODID:-//Halal OS//Islamic Prayer Engine//EN",
        "CALSCALE:GREGORIAN",
    ]
    for d in range(max(1, min(31, days))):
        dt = start + timedelta(days=d)
        offset = utc_offset(cfg.get("zone"), dt.date(), float(cfg["tz"]))
        calc = PrayerCalculationEngine(cfg["lat"], cfg["lon"], offset, method=str(cfg["method"]), quiet=True)
        times = calc.get_prayer_times(dt)
        date_str = dt.strftime("%Y%m%d")
        for pname in ("Fajr", "Dhuhr", "Asr", "Maghrib", "Isha"):
            hh, mm = times[pname].split(":")
            lines.extend([
                "BEGIN:VEVENT",
                f"UID:{date_str}-{pname.lower()}@halalos.org",
                f"DTSTART:{date_str}T{hh}{mm}00",
                f"SUMMARY:{pname} Prayer ({cfg['name']})",
                "BEGIN:VALARM",
                "ACTION:DISPLAY",
                "TRIGGER:-PT5M",
                f"DESCRIPTION:5 minutes until {pname} Adhan",
                "END:VALARM",
                "END:VEVENT",
            ])
    lines.append("END:VCALENDAR")
    return "\r\n".join(lines) + "\r\n"
