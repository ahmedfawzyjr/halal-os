#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
Halal OS Offline Quran & Hadith Knowledge Corpus (halal-islamic)
Provides:
  - Complete metadata for all 114 Surahs of the Holy Quran
  - Key Surah full texts with English translation
  - Curated authentic Hadith corpus (30 authentic Hadiths)
  - Arabic diacritic-insensitive normalization and offline search
"""

import re
from typing import Dict, List

_ARABIC_DIACRITICS = re.compile(r"[\u0610-\u061A\u064B-\u065F\u0670\u06D6-\u06ED]")


def normalize_arabic(text: str) -> str:
    """Normalize Arabic text for reliable diacritic- and hamza-insensitive matching."""
    if not text:
        return ""
    s = _ARABIC_DIACRITICS.sub("", text)
    s = s.replace("\u0640", "")
    s = re.sub(r"[إأآٱ]", "ا", s)
    s = s.replace("ة", "ه")
    s = s.replace("ى", "ي")
    s = s.replace("ؤ", "و").replace("ئ", "ي")
    return s.lower().strip()


_RAW_SURAHS = [
    (1, "الفاتحة", "Al-Fatiha", "The Opening", 7, "Makki"),
    (2, "البقرة", "Al-Baqarah", "The Cow", 286, "Madani"),
    (3, "آل عمران", "Aal-Imran", "Family of Imran", 200, "Madani"),
    (4, "النساء", "An-Nisa", "The Women", 176, "Madani"),
    (5, "المائدة", "Al-Ma'idah", "The Table Spread", 120, "Madani"),
    (6, "الأنعام", "Al-An'am", "The Cattle", 165, "Makki"),
    (7, "الأعراف", "Al-A'raf", "The Heights", 206, "Makki"),
    (8, "الأنفال", "Al-Anfal", "The Spoils of War", 75, "Madani"),
    (9, "التوبة", "At-Tawbah", "The Repentance", 129, "Madani"),
    (10, "يونس", "Yunus", "Jonah", 109, "Makki"),
    (11, "هود", "Hud", "Hud", 123, "Makki"),
    (12, "يوسف", "Yusuf", "Joseph", 111, "Makki"),
    (13, "الرعد", "Ar-Ra'd", "The Thunder", 43, "Madani"),
    (14, "إبراهيم", "Ibrahim", "Abraham", 52, "Makki"),
    (15, "الحجر", "Al-Hijr", "The Rocky Tract", 99, "Makki"),
    (16, "النحل", "An-Nahl", "The Bee", 128, "Makki"),
    (17, "الإسراء", "Al-Isra", "The Night Journey", 111, "Makki"),
    (18, "الكهف", "Al-Kahf", "The Cave", 110, "Makki"),
    (19, "مريم", "Maryam", "Mary", 98, "Makki"),
    (20, "طه", "Ta-Ha", "Ta-Ha", 135, "Makki"),
    (21, "الأنبياء", "Al-Anbiya", "The Prophets", 112, "Makki"),
    (22, "الحج", "Al-Hajj", "The Pilgrimage", 78, "Madani"),
    (23, "المؤمنون", "Al-Mu'minun", "The Believers", 118, "Makki"),
    (24, "النور", "An-Nur", "The Light", 64, "Madani"),
    (25, "الفرقان", "Al-Furqan", "The Criterion", 77, "Makki"),
    (26, "الشعراء", "Ash-Shu'ara", "The Poets", 227, "Makki"),
    (27, "النمل", "An-Naml", "The Ant", 93, "Makki"),
    (28, "القصص", "Al-Qasas", "The Stories", 88, "Makki"),
    (29, "العنكبوت", "Al-Ankabut", "The Spider", 69, "Makki"),
    (30, "الروم", "Ar-Rum", "The Romans", 60, "Makki"),
    (31, "لقمان", "Luqman", "Luqman", 34, "Makki"),
    (32, "السجدة", "As-Sajdah", "The Prostration", 30, "Makki"),
    (33, "الأحزاب", "Al-Ahzab", "The Combined Forces", 73, "Madani"),
    (34, "سبأ", "Saba", "Sheba", 54, "Makki"),
    (35, "فاطر", "Fatir", "Originator", 45, "Makki"),
    (36, "يس", "Ya-Sin", "Ya Sin", 83, "Makki"),
    (37, "الصافات", "As-Saffat", "Those Drawn Up in Ranks", 182, "Makki"),
    (38, "ص", "Sad", "The Letter Sad", 88, "Makki"),
    (39, "الزمر", "Az-Zumar", "The Troops", 75, "Makki"),
    (40, "غافر", "Ghafir", "The Forgiver", 85, "Makki"),
    (41, "فصلت", "Fussilat", "Explained in Detail", 54, "Makki"),
    (42, "الشورى", "Ash-Shura", "The Consultation", 53, "Makki"),
    (43, "الزخرف", "Az-Zukhruf", "The Ornaments of Gold", 89, "Makki"),
    (44, "الدخان", "Ad-Dukhan", "The Smoke", 59, "Makki"),
    (45, "الجاثية", "Al-Jathiyah", "The Crouching", 37, "Makki"),
    (46, "الأحقاف", "Al-Ahqaf", "The Wind-Curved Sandhills", 35, "Makki"),
    (47, "محمد", "Muhammad", "Muhammad", 38, "Madani"),
    (48, "الفتح", "Al-Fath", "The Victory", 29, "Madani"),
    (49, "الحجرات", "Al-Hujurat", "The Rooms", 18, "Madani"),
    (50, "ق", "Qaf", "The Letter Qaf", 45, "Makki"),
    (51, "الذاريات", "Adh-Dhariyat", "The Winnowing Winds", 60, "Makki"),
    (52, "الطور", "At-Tur", "The Mount", 49, "Makki"),
    (53, "النجم", "An-Najm", "The Star", 62, "Makki"),
    (54, "القمر", "Al-Qamar", "The Moon", 55, "Makki"),
    (55, "الرحمن", "Ar-Rahman", "The Beneficent", 78, "Madani"),
    (56, "الواقعة", "Al-Waqi'ah", "The Inevitable", 96, "Makki"),
    (57, "الحديد", "Al-Hadid", "The Iron", 29, "Madani"),
    (58, "المجادلة", "Al-Mujadila", "The Pleading Woman", 22, "Madani"),
    (59, "الحشر", "Al-Hashr", "The Exile", 24, "Madani"),
    (60, "الممتحنة", "Al-Mumtahanah", "She That Is to Be Examined", 13, "Madani"),
    (61, "الصف", "As-Saff", "The Ranks", 14, "Madani"),
    (62, "الجمعة", "Al-Jumu'ah", "The Congregation", 11, "Madani"),
    (63, "المنافقون", "Al-Munafiqun", "The Hypocrites", 11, "Madani"),
    (64, "التغابن", "At-Taghabun", "The Mutual Disillusion", 18, "Madani"),
    (65, "الطلاق", "At-Talaq", "The Divorce", 12, "Madani"),
    (66, "التحريم", "At-Tahrim", "The Prohibition", 12, "Madani"),
    (67, "الملك", "Al-Mulk", "The Sovereignty", 30, "Makki"),
    (68, "القلم", "Al-Qalam", "The Pen", 52, "Makki"),
    (69, "الحاقة", "Al-Haqqah", "The Reality", 52, "Makki"),
    (70, "المعارج", "Al-Ma'arij", "The Ascending Stairways", 44, "Makki"),
    (71, "نوح", "Nuh", "Noah", 28, "Makki"),
    (72, "الجن", "Al-Jinn", "The Jinn", 28, "Makki"),
    (73, "المزمل", "Al-Muzzammil", "The Enshrouded One", 20, "Makki"),
    (74, "المدثر", "Al-Muddaththir", "The Cloaked One", 56, "Makki"),
    (75, "القيامة", "Al-Qiyamah", "The Resurrection", 40, "Makki"),
    (76, "الإنسان", "Al-Insan", "The Man", 31, "Madani"),
    (77, "المرسلات", "Al-Mursalat", "The Emissaries", 50, "Makki"),
    (78, "النبأ", "An-Naba", "The Tidings", 40, "Makki"),
    (79, "النازعات", "An-Nazi'at", "Those Who Drag Forth", 46, "Makki"),
    (80, "عبس", "Abasa", "He Frowned", 42, "Makki"),
    (81, "التكوير", "At-Takwir", "The Overthrowing", 29, "Makki"),
    (82, "الانفطار", "Al-Infitar", "The Cleaving", 19, "Makki"),
    (83, "المطففين", "Al-Mutaffifin", "The Defrauding", 36, "Makki"),
    (84, "الانشقاق", "Al-Inshiqaq", "The Sundering", 25, "Makki"),
    (85, "البروج", "Al-Buruj", "The Mansions of the Stars", 22, "Makki"),
    (86, "الطارق", "At-Tariq", "The Nightcommer", 17, "Makki"),
    (87, "الأعلى", "Al-A'la", "The Most High", 19, "Makki"),
    (88, "الغاشية", "Al-Ghashiyah", "The Overwhelming", 26, "Makki"),
    (89, "الفجر", "Al-Fajr", "The Dawn", 30, "Makki"),
    (90, "البلد", "Al-Balad", "The City", 20, "Makki"),
    (91, "الشمس", "Ash-Shams", "The Sun", 15, "Makki"),
    (92, "الليل", "Al-Layl", "The Night", 21, "Makki"),
    (93, "الضحى", "Ad-Duha", "The Morning Hours", 11, "Makki"),
    (94, "الشرح", "Ash-Sharh", "The Relief", 8, "Makki"),
    (95, "التين", "At-Tin", "The Fig", 8, "Makki"),
    (96, "العلق", "Al-Alaq", "The Clot", 19, "Makki"),
    (97, "القدر", "Al-Qadr", "The Power", 5, "Makki"),
    (98, "البينة", "Al-Bayyinah", "The Clear Proof", 8, "Madani"),
    (99, "الزلزلة", "Az-Zalzalah", "The Earthquake", 8, "Madani"),
    (100, "العاديات", "Al-Adiyat", "The Courser", 11, "Makki"),
    (101, "القارعة", "Al-Qari'ah", "The Calamity", 11, "Makki"),
    (102, "التكاثر", "At-Takathur", "The Rivalry in World Increase", 8, "Makki"),
    (103, "العصر", "Al-Asr", "The Declining Day", 3, "Makki"),
    (104, "الهمزة", "Al-Humazah", "The Traducer", 9, "Makki"),
    (105, "الفيل", "Al-Fil", "The Elephant", 5, "Makki"),
    (106, "قريش", "Quraysh", "Quraysh", 4, "Makki"),
    (107, "الماعون", "Al-Ma'un", "The Small Kindnesses", 7, "Makki"),
    (108, "الكوثر", "Al-Kawthar", "The Abundance", 3, "Makki"),
    (109, "الكافرون", "Al-Kafirun", "The Disbelievers", 6, "Makki"),
    (110, "النصر", "An-Nasr", "The Divine Support", 3, "Madani"),
    (111, "المسد", "Al-Masad", "The Palm Fiber", 5, "Makki"),
    (112, "الإخلاص", "Al-Ikhlas", "The Sincerity", 4, "Makki"),
    (113, "الفلق", "Al-Falaq", "The Daybreak", 5, "Makki"),
    (114, "الناس", "An-Nas", "Mankind", 6, "Makki"),
]

QURAN_SURAHS: List[Dict[str, object]] = [
    {
        "id": sid,
        "name_ar": ar,
        "name_en": en,
        "meaning_en": meaning,
        "verses": verses,
        "type": rev,
        "type_ar": "مكية" if rev == "Makki" else "مدنية",
    }
    for sid, ar, en, meaning, verses, rev in _RAW_SURAHS
]

SURAH_VERSES: Dict[int, List[Dict[str, object]]] = {
    1: [
        {"ayah": 1, "ar": "بِسْمِ اللَّهِ الرَّحْمَٰنِ الرَّحِيمِ", "en": "In the name of Allah, the Entirely Merciful, the Especially Merciful."},
        {"ayah": 2, "ar": "الْحَمْدُ لِلَّهِ رَبِّ الْعَالَمِينَ", "en": "All praise is due to Allah, Lord of the worlds."},
        {"ayah": 3, "ar": "الرَّحْمَٰنِ الرَّحِيمِ", "en": "The Entirely Merciful, the Especially Merciful."},
        {"ayah": 4, "ar": "مَالِكِ يَوْمِ الدِّينِ", "en": "Sovereign of the Day of Recompense."},
        {"ayah": 5, "ar": "إِيَّاكَ نَعْبُدُ وَإِيَّاكَ نَسْتَعِينُ", "en": "It is You we worship and You we ask for help."},
        {"ayah": 6, "ar": "اهْدِنَا الصِّرَاطَ الْمُسْتَقِيمَ", "en": "Guide us to the straight path."},
        {"ayah": 7, "ar": "صِرَاطَ الَّذِينَ أَنْعَمْتَ عَلَيْهِمْ غَيْرِ الْمَغْضُوبِ عَلَيْهِمْ وَلَا الضَّالِّينَ", "en": "The path of those upon whom You have bestowed favor, not of those who have evoked anger or of those who are astray."},
    ],
    2: [
        {"ayah": 255, "ar": "اللَّهُ لَا إِلَٰهَ إِلَّا هُوَ الْحَيُّ الْقَيُّومُ ۚ لَا تَأْخُذُهُ سِنَةٌ وَلَا نَوْمٌ", "en": "Allah - there is no deity except Him, the Ever-Living, the Sustainer of all existence. Neither drowsiness overtakes Him nor sleep. (Ayat al-Kursi)"},
    ],
    103: [
        {"ayah": 1, "ar": "وَالْعَصْرِ", "en": "By time,"},
        {"ayah": 2, "ar": "إِنَّ الْإِنسَانَ لَفِي خُسْرٍ", "en": "Indeed, mankind is in loss,"},
        {"ayah": 3, "ar": "إِلَّا الَّذِينَ آمَنُوا وَعَمِلُوا الصَّالِحَاتِ وَتَوَاصَوْا بِالْحَقِّ وَتَوَاصَوْا بِالصَّبْرِ", "en": "Except for those who have believed and done righteous deeds and advised each other to truth and advised each other to patience."},
    ],
    108: [
        {"ayah": 1, "ar": "إِنَّا أَعْطَيْنَاكَ الْكَوْثَرَ", "en": "Indeed, We have granted you Al-Kawthar."},
        {"ayah": 2, "ar": "فَصَلِّ لِرَبِّكَ وَانْحَرْ", "en": "So pray to your Lord and sacrifice."},
        {"ayah": 3, "ar": "إِنَّ شَانِئَكَ هُوَ الْأَبْتَرُ", "en": "Indeed, your enemy is the one cut off."},
    ],
    112: [
        {"ayah": 1, "ar": "قُلْ هُوَ اللَّهُ أَحَدٌ", "en": "Say, He is Allah, the One."},
        {"ayah": 2, "ar": "اللَّهُ الصَّمَدُ", "en": "Allah, the Eternal Refuge."},
        {"ayah": 3, "ar": "لَمْ يَلِدْ وَلَمْ يُولَدْ", "en": "He neither begets nor is born,"},
        {"ayah": 4, "ar": "وَلَمْ يَكُن لَّهُ كُفُوًا أَحَدٌ", "en": "Nor is there to Him any equivalent."},
    ],
    113: [
        {"ayah": 1, "ar": "قُلْ أَعُوذُ بِرَبِّ الْفَلَقِ", "en": "Say, I seek refuge in the Lord of daybreak"},
        {"ayah": 2, "ar": "مِن شَرِّ مَا خَلَقَ", "en": "From the evil of that which He created"},
        {"ayah": 3, "ar": "وَمِن شَرِّ غَاسِقٍ إِذَا وَقَبَ", "en": "And from the evil of darkness when it settles"},
        {"ayah": 4, "ar": "وَمِن شَرِّ النَّفَّاثَاتِ فِي الْعُقَدِ", "en": "And from the evil of the blowers in knots"},
        {"ayah": 5, "ar": "وَمِن شَرِّ حَاسِدٍ إِذَا حَسَدَ", "en": "And from the evil of an envier when he envies."},
    ],
    114: [
        {"ayah": 1, "ar": "قُلْ أَعُوذُ بِرَبِّ النَّاسِ", "en": "Say, I seek refuge in the Lord of mankind,"},
        {"ayah": 2, "ar": "مَلِكِ النَّاسِ", "en": "The Sovereign of mankind,"},
        {"ayah": 3, "ar": "إِلَٰهِ النَّاسِ", "en": "The God of mankind,"},
        {"ayah": 4, "ar": "مِن شَرِّ الْوَسْوَاسِ الْخَنَّاسِ", "en": "From the evil of the retreating whisperer"},
        {"ayah": 5, "ar": "الَّذِي يُوَسْوِسُ فِي صُدُورِ النَّاسِ", "en": "Who whispers into the breasts of mankind"},
        {"ayah": 6, "ar": "مِنَ الْجِنَّةِ وَالنَّاسِ", "en": "From among the jinn and mankind."},
    ],
}

HADITH_CORPUS: List[Dict[str, object]] = [
    {"id": 1, "title": "النية والإخلاص", "ar": "إِنَّمَا الأَعْمَالُ بِالنِّيَّاتِ، وَإِنَّمَا لِكُلِّ امْرِئٍ مَا نَوَى", "en": "Actions are judged only by intentions, and every person shall have only what they intended.", "book": "Sahih al-Bukhari", "book_ar": "صحيح البخاري", "ref": "1", "grade": "Sahih", "narrator": "Umar ibn al-Khattab", "tags": ["intention", "sincerity", "نية", "إخلاص", "أعمال"]},
    {"id": 2, "title": "أركان الإسلام", "ar": "بُنِيَ الإِسْلَامُ عَلَى خَمْسٍ: شَهَادَةِ أَنْ لَا إِلَهَ إِلَّا اللَّهُ وَأَنَّ مُحَمَّدًا رَسُولُ اللَّهِ، وَإِقَامِ الصَّلَاةِ، وَإِيتَاءِ الزَّكَاةِ، وَالحَجِّ، وَصَوْمِ رَمَضَانَ", "en": "Islam is built upon five pillars: testifying that none has the right to be worshipped but Allah and Muhammad is His Messenger, establishing prayer, paying Zakat, Hajj, and fasting Ramadan.", "book": "Sahih al-Bukhari", "book_ar": "صحيح البخاري", "ref": "8", "grade": "Sahih", "narrator": "Ibn Umar", "tags": ["pillars", "islam", "prayer", "zakat", "ramadan", "أركان", "صلاة", "زكاة", "صيام"]},
    {"id": 3, "title": "الدين النصيحة", "ar": "الدِّينُ النَّصِيحَةُ. قُلْنَا: لِمَنْ؟ قَالَ: لِلَّهِ وَلِكِتَابِهِ وَلِرَسُولِهِ وَلِأَئِمَّةِ الْمُسْلِمِينَ وَعَامَّتِهِمْ", "en": "Religion is sincere advice. We asked: To whom? He said: To Allah, His Book, His Messenger, the leaders of the Muslims, and their common folk.", "book": "Sahih Muslim", "book_ar": "صحيح مسلم", "ref": "55", "grade": "Sahih", "narrator": "Tamim al-Dari", "tags": ["advice", "sincerity", "نصيحة", "دين"]},
    {"id": 4, "title": "الطهور شطر الإيمان", "ar": "الطُّهُورُ شَطْرُ الإِيمَانِ، وَالْحَمْدُ لِلَّهِ تَمْلَأُ الْمِيزَانَ", "en": "Purity is half of faith, and Alhamdulillah fills the scale.", "book": "Sahih Muslim", "book_ar": "صحيح مسلم", "ref": "223", "grade": "Sahih", "narrator": "Abu Malik al-Ash'ari", "tags": ["purity", "wudu", "faith", "طهارة", "وضوء", "إيمان"]},
    {"id": 5, "title": "لا تقبل صلاة بغير طهور", "ar": "لَا تُقْبَلُ صَلَاةٌ بِغَيْرِ طُهُورٍ وَلَا صَدَقَةٌ مِنْ غُلُولٍ", "en": "No prayer is accepted without purification, nor charity from unlawful gain.", "book": "Sahih Muslim", "book_ar": "صحيح مسلم", "ref": "224", "grade": "Sahih", "narrator": "Ibn Umar", "tags": ["prayer", "purity", "charity", "صلاة", "طهور", "صدقة"]},
    {"id": 6, "title": "الراحمون يرحمهم الرحمن", "ar": "الرَّاحِمُونَ يَرْحَمُهُمُ الرَّحْمَنُ، ارْحَمُوا مَنْ فِي الأَرْضِ يَرْحَمْكُمْ مَنْ فِي السَّمَاءِ", "en": "The merciful are shown mercy by the Most Merciful. Be merciful to those on earth and the One above the heavens will have mercy upon you.", "book": "Sunan al-Tirmidhi", "book_ar": "سنن الترمذي", "ref": "1924", "grade": "Sahih", "narrator": "Abdullah ibn Amr", "tags": ["mercy", "compassion", "رحمة", "عطف", "إحسان"]},
    {"id": 7, "title": "حب الخير للآخرين", "ar": "لَا يُؤْمِنُ أَحَدُكُمْ حَتَّى يُحِبَّ لِأَخِيهِ مَا يُحِبُّ لِنَفْسِهِ", "en": "None of you truly believes until he loves for his brother what he loves for himself.", "book": "Sahih al-Bukhari", "book_ar": "صحيح البخاري", "ref": "13", "grade": "Sahih", "narrator": "Anas ibn Malik", "tags": ["brotherhood", "love", "faith", "أخوة", "محبة", "إيمان"]},
    {"id": 8, "title": "القول الطيب وإكرام الضيف", "ar": "مَنْ كَانَ يُؤْمِنُ بِاللَّهِ وَالْيَوْمِ الآخِرِ فَلْيَقُلْ خَيْرًا أَوْ لِيَصْمُتْ", "en": "Whoever believes in Allah and the Last Day should speak good or remain silent.", "book": "Sahih al-Bukhari", "book_ar": "صحيح البخاري", "ref": "6018", "grade": "Sahih", "narrator": "Abu Hurairah", "tags": ["speech", "adab", "ethics", "كلام", "أدب", "صمت"]},
    {"id": 9, "title": "حسن إسلام المرء", "ar": "مِنْ حُسْنِ إِسْلَامِ الْمَرْءِ تَرْكُهُ مَا لَا يَعْنِيهِ", "en": "Part of the perfection of one's Islam is leaving that which does not concern him.", "book": "Sunan al-Tirmidhi", "book_ar": "سنن الترمذي", "ref": "2317", "grade": "Hasan", "narrator": "Abu Hurairah", "tags": ["privacy", "focus", "khushu", "خصوصية", "ترك ما لا يعني"]},
    {"id": 10, "title": "لا ضرر ولا ضرار", "ar": "لَا ضَرَرَ وَلَا ضِرَارَ", "en": "There should be neither harming nor reciprocating harm.", "book": "Sunan Ibn Majah", "book_ar": "سنن ابن ماجه", "ref": "2341", "grade": "Sahih", "narrator": "Abu Sa'id al-Khudri", "tags": ["safety", "ethics", "fiqh", "ضرر", "أمان", "حماية"]},
    {"id": 11, "title": "الإتقان في العمل", "ar": "إِنَّ اللَّهَ تَعَالَى يُحِبُّ إِذَا عَمِلَ أَحَدُكُمْ عَمَلًا أَنْ يُتْقِنَهُ", "en": "Indeed, Allah loves that when one of you does a job, he performs it with excellence (Itqan).", "book": "Shu'ab al-Iman (al-Bayhaqi)", "book_ar": "شعب الإيمان للبيهقي", "ref": "5312", "grade": "Hasan", "narrator": "Aisha", "tags": ["excellence", "work", "craftsmanship", "إتقان", "عمل", "أمانة"]},
    {"id": 12, "title": "أداء الأمانة", "ar": "أَدِّ الأَمَانَةَ إِلَى مَنِ ائْتَمَنَكَ، وَلَا تَخُنْ مَنْ خَانَكَ", "en": "Return the trust (Amanah) to the one who entrusted you, and do not betray the one who betrayed you.", "book": "Sunan Abi Dawud", "book_ar": "سنن أبي داود", "ref": "3535", "grade": "Sahih", "narrator": "Abu Hurairah", "tags": ["trust", "amanah", "security", "أمانة", "ثقة", "خصوصية"]},
    {"id": 13, "title": "خيركم من تعلم القرآن وعلمه", "ar": "خَيْرُكُمْ مَنْ تَعَلَّمَ الْقُرْآنَ وَعَلَّمَهُ", "en": "The best among you are those who learn the Quran and teach it.", "book": "Sahih al-Bukhari", "book_ar": "صحيح البخاري", "ref": "5027", "grade": "Sahih", "narrator": "Uthman ibn Affan", "tags": ["quran", "learning", "قرآن", "تعلم", "تعليم"]},
    {"id": 14, "title": "طلب العلم وتيسير الطريق إلى الجنة", "ar": "مَنْ سَلَكَ طَرِيقًا يَلْتَمِسُ فِيهِ عِلْمًا سَهَّلَ اللَّهُ لَهُ بِهِ طَرِيقًا إِلَى الْجَنَّةِ", "en": "Whoever follows a path in pursuit of knowledge, Allah will make easy for him a path to Paradise.", "book": "Sahih Muslim", "book_ar": "صحيح مسلم", "ref": "2699", "grade": "Sahih", "narrator": "Abu Hurairah", "tags": ["knowledge", "education", "علم", "تعلم"]},
    {"id": 15, "title": "الصدقة لا تنقص المال", "ar": "مَا نَقَصَتْ صَدَقَةٌ مِنْ مَالٍ، وَمَا زَادَ اللَّهُ عَبْدًا بِعَفْوٍ إِلَّا عِزًّا", "en": "Charity never decreases wealth, and Allah only increases a servant in honor for forgiving.", "book": "Sahih Muslim", "book_ar": "صحيح مسلم", "ref": "2588", "grade": "Sahih", "narrator": "Abu Hurairah", "tags": ["charity", "zakat", "wealth", "صدقة", "زكاة", "مال"]},
    {"id": 16, "title": "اليسر في الدين", "ar": "يَسِّرُوا وَلَا تُعَسِّرُوا، وَبَشِّرُوا وَلَا تُنَفِّرُوا", "en": "Make things easy and do not make them difficult; give glad tidings and do not repel people.", "book": "Sahih al-Bukhari", "book_ar": "صحيح البخاري", "ref": "69", "grade": "Sahih", "narrator": "Anas ibn Malik", "tags": ["ease", "mercy", "يسر", "تيسير"]},
    {"id": 17, "title": "المسلم من سلم المسلمون من لسانه ويده", "ar": "الْمُسْلِمُ مَنْ سَلِمَ الْمُسْلِمُونَ مِنْ لِسَانِهِ وَيَدِهِ", "en": "A Muslim is the one from whose tongue and hand the Muslims are safe.", "book": "Sahih al-Bukhari", "book_ar": "صحيح البخاري", "ref": "10", "grade": "Sahih", "narrator": "Abdullah ibn Amr", "tags": ["peace", "ethics", "مسلم", "سلام", "أخلاق"]},
    {"id": 18, "title": "اغتنام الوقت والصحة", "ar": "نِعْمَتَانِ مَغْبُونٌ فِيهِمَا كَثِيرٌ مِنَ النَّاسِ: الصِّحَّةُ وَالْفَرَاغُ", "en": "There are two blessings which many people lose: health and free time.", "book": "Sahih al-Bukhari", "book_ar": "صحيح البخاري", "ref": "6412", "grade": "Sahih", "narrator": "Ibn Abbas", "tags": ["time", "productivity", "health", "وقت", "صحة", "فراغ"]},
    {"id": 19, "title": "الحلال بين والحرام بين", "ar": "إِنَّ الْحَلَالَ بَيِّنٌ وَإِنَّ الْحَرَامَ بَيِّنٌ وَبَيْنَهُمَا مُشْتَبِهَاتٌ", "en": "That which is lawful (Halal) is clear and that which is unlawful (Haram) is clear, and between them are doubtful matters.", "book": "Sahih al-Bukhari", "book_ar": "صحيح البخاري", "ref": "52", "grade": "Sahih", "narrator": "An-Nu'man ibn Bashir", "tags": ["halal", "haram", "fiqh", "حلال", "حرام", "فقه"]},
    {"id": 20, "title": "الإحسان في كل شيء", "ar": "إِنَّ اللَّهَ كَتَبَ الإِحْسَانَ عَلَى كُلِّ شَيْءٍ", "en": "Indeed, Allah has prescribed excellence (Ihsan) in all things.", "book": "Sahih Muslim", "book_ar": "صحيح مسلم", "ref": "1955", "grade": "Sahih", "narrator": "Shaddad ibn Aws", "tags": ["ihsan", "excellence", "إحسان"]},
    {"id": 21, "title": "أحب الأعمال إلى الله أدومها", "ar": "أَحَبُّ الأَعْمَالِ إِلَى اللَّهِ أَدْوَمُهَا وَإِنْ قَلَّ", "en": "The most beloved deeds to Allah are those that are most consistent, even if they are small.", "book": "Sahih al-Bukhari", "book_ar": "صحيح البخاري", "ref": "6464", "grade": "Sahih", "narrator": "Aisha", "tags": ["consistency", "habits", "أعمال", "مداومة"]},
    {"id": 22, "title": "الحياء من الإيمان", "ar": "الْحَيَاءُ شُعْبَةٌ مِنَ الإِيمَانِ", "en": "Modesty (Haya) is a branch of faith.", "book": "Sahih al-Bukhari", "book_ar": "صحيح البخاري", "ref": "9", "grade": "Sahih", "narrator": "Abu Hurairah", "tags": ["modesty", "haya", "حياء", "إيمان"]},
    {"id": 23, "title": "التقوى وحسن الخلق", "ar": "اتَّقِ اللَّهَ حَيْثُمَا كُنْتَ، وَأَتْبِعِ السَّيِّئَةَ الْحَسَنَةَ تَمْحُهَا، وَخَالِقِ النَّاسَ بِخُلُقٍ حَسَنٍ", "en": "Fear Allah wherever you are, follow a bad deed with a good deed and it will erase it, and treat people with good character.", "book": "Sunan al-Tirmidhi", "book_ar": "سنن الترمذي", "ref": "1987", "grade": "Hasan", "narrator": "Abu Dharr", "tags": ["taqwa", "character", "تقوى", "خلق", "أخلاق"]},
    {"id": 24, "title": "من صام رمضان إيماناً واحتساباً", "ar": "مَنْ صَامَ رَمَضَانَ إِيمَانًا وَاحْتِسَابًا غُفِرَ لَهُ مَا تَقَدَّمَ مِنْ ذَنْبِهِ", "en": "Whoever fasts Ramadan out of faith and seeking reward, his previous sins will be forgiven.", "book": "Sahih al-Bukhari", "book_ar": "صحيح البخاري", "ref": "38", "grade": "Sahih", "narrator": "Abu Hurairah", "tags": ["ramadan", "fasting", "رمضان", "صيام"]},
    {"id": 25, "title": "الصلوات الخمس كفارة", "ar": "الصَّلَوَاتُ الْخَمْسُ وَالْجُمُعَةُ إِلَى الْجُمُعَةِ كَفَّارَةٌ لِمَا بَيْنَهُنَّ مَا لَمْ تُغْشَ الْكَبَائِرُ", "en": "The five daily prayers and from one Friday prayer to the next are expiation for whatever sins occur between them, so long as major sins are avoided.", "book": "Sahih Muslim", "book_ar": "صحيح مسلم", "ref": "233", "grade": "Sahih", "narrator": "Abu Hurairah", "tags": ["prayer", "friday", "صلاة", "الجمعة"]},
    {"id": 26, "title": "دعاء الاستخارة والبركة", "ar": "إِذَا هَمَّ أَحَدُكُمْ بِالأَمْرِ فَلْيَرْكَعْ رَكْعَتَيْنِ مِنْ غَيْرِ الْفَرِيضَةِ", "en": "When any one of you intends to undertake a matter, let him pray two non-obligatory rak'ahs (Istikharah).", "book": "Sahih al-Bukhari", "book_ar": "صحيح البخاري", "ref": "1162", "grade": "Sahih", "narrator": "Jabir ibn Abdullah", "tags": ["istikharah", "guidance", "استخارة", "دعاء"]},
    {"id": 27, "title": "الكلمة الطيبة صدقة", "ar": "وَالْكَلِمَةُ الطَّيِّبَةُ صَدَقَةٌ", "en": "And a good word is charity.", "book": "Sahih al-Bukhari", "book_ar": "صحيح البخاري", "ref": "2989", "grade": "Sahih", "narrator": "Abu Hurairah", "tags": ["kindness", "charity", "كلمة طيبة", "صدقة"]},
    {"id": 28, "title": "الصدقة الجارية والعلم النافع", "ar": "إِذَا مَاتَ الإِنْسَانُ انْقَطَعَ عَمَلُهُ إِلَّا مِنْ ثَلَاثٍ: صَدَقَةٍ جَارِيَةٍ، أَوْ عِلْمٍ يُنْتَفَعُ بِهِ، أَوْ وَلَدٍ صَالِحٍ يَدْعُو لَهُ", "en": "When a person dies, their deeds end except for three: ongoing charity, beneficial knowledge, or a righteous child who prays for them.", "book": "Sahih Muslim", "book_ar": "صحيح مسلم", "ref": "1631", "grade": "Sahih", "narrator": "Abu Hurairah", "tags": ["charity", "knowledge", "legacy", "صدقة جارية", "علم نافع"]},
    {"id": 29, "title": "آية المنافق ثلاث", "ar": "آيَةُ الْمُنَافِقِ ثَلَاثٌ: إِذَا حَدَّثَ كَذَبَ، وَإِذَا وَعَدَ أَخْلَفَ، وَإِذَا اؤْتُمِنَ خَانَ", "en": "The signs of a hypocrite are three: when he speaks he lies, when he makes a promise he breaks it, and when he is trusted he betrays.", "book": "Sahih al-Bukhari", "book_ar": "صحيح البخاري", "ref": "33", "grade": "Sahih", "narrator": "Abu Hurairah", "tags": ["honesty", "trust", "صدق", "أمانة"]},
    {"id": 30, "title": "شكر الناس شكر الله", "ar": "لَا يَشْكُرُ اللَّهَ مَنْ لَا يَشْكُرُ النَّاسَ", "en": "He who does not thank people does not thank Allah.", "book": "Sunan Abi Dawud", "book_ar": "سنن أبي داود", "ref": "4811", "grade": "Sahih", "narrator": "Abu Hurairah", "tags": ["gratitude", "شكر", "امتنان"]},
]


def get_surah(surah_id: int) -> Dict[str, object]:
    for s in QURAN_SURAHS:
        if s["id"] == surah_id:
            entry = dict(s)
            if surah_id in SURAH_VERSES:
                entry["sample_verses"] = SURAH_VERSES[surah_id]
            return entry
    raise KeyError(f"Surah {surah_id} not found (valid range 1..114)")


def search_quran(query: str, limit: int = 10) -> List[Dict[str, object]]:
    """Diacritic-insensitive search across all 114 Surah metadata and stored verses."""
    q_norm = normalize_arabic(query)
    if not q_norm:
        return []
    matches: List[Dict[str, object]] = []
    for s in QURAN_SURAHS:
        haystack = " ".join(
            [
                str(s["id"]),
                normalize_arabic(str(s["name_ar"])),
                str(s["name_en"]).lower(),
                str(s["meaning_en"]).lower(),
                str(s["type"]).lower(),
                normalize_arabic(str(s["type_ar"])),
            ]
        )
        score = 0
        if q_norm == normalize_arabic(str(s["name_ar"])) or q_norm == str(s["name_en"]).lower() or q_norm == str(s["id"]):
            score = 100
        elif q_norm in haystack:
            score = 60

        matched_verses = []
        if s["id"] in SURAH_VERSES:
            for v in SURAH_VERSES[s["id"]]:
                if q_norm in normalize_arabic(str(v["ar"])) or q_norm in str(v["en"]).lower():
                    matched_verses.append(v)
                    score = max(score, 80)

        if score > 0:
            item = dict(s)
            item["score"] = score
            if matched_verses:
                item["matched_verses"] = matched_verses
            matches.append(item)

    matches.sort(key=lambda x: (-int(x["score"]), int(x["id"])))
    return matches[:limit]


def search_hadith(query: str, limit: int = 10) -> List[Dict[str, object]]:
    """Diacritic-insensitive search across the authentic Hadith corpus."""
    q_norm = normalize_arabic(query)
    if not q_norm:
        return []
    tokens = [t for t in q_norm.split() if len(t) >= 2] or [q_norm]
    scored = []
    for h in HADITH_CORPUS:
        haystack = " ".join(
            [
                normalize_arabic(str(h["title"])),
                normalize_arabic(str(h["ar"])),
                str(h["en"]).lower(),
                str(h["book"]).lower(),
                normalize_arabic(str(h["book_ar"])),
                str(h["narrator"]).lower(),
                " ".join(normalize_arabic(t) for t in h["tags"]),
            ]
        )
        score = 0
        if q_norm in haystack:
            score += 50
        for tok in tokens:
            if tok in haystack:
                score += 15
        if score > 0:
            item = dict(h)
            item["score"] = score
            scored.append(item)

    scored.sort(key=lambda x: (-int(x["score"]), int(x["id"])))
    return scored[:limit]


# Merge expanded 30 Hadiths completing all 6 Kutub al-Sittah (60 authentic Hadiths total)
try:
    from services import EXTRA_HADITHS, QURAN_AJZAA  # noqa: E402, F401
    if len(HADITH_CORPUS) < 60:
        HADITH_CORPUS.extend(EXTRA_HADITHS)
except Exception:
    pass

