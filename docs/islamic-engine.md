# Islamic Calculation Engine

Implemented in pure math across **Python** (`islamic/prayer_calc.py`), **Rust** (`display-manager/src/prayer.rs`, `src-tauri/src/prayer.rs`, `desktop/hdk/src/prayer.rs`), and **JavaScript** (`app.js`).

## Supported Calculation Methods (12)
`egyptian`, `mwl`, `isna`, `umm_al_qura`, `karachi`, `tehran`, `jafari`, `gulf`, `kuwait`, `qatar`, `singapore`, `turkey`.

## Astronomical & Calendar Guarantees
- Iterative NOAA/PrayTimes solar declination & equation-of-time calculation.
- Shafi (`shadow = 1x`) and Hanafi (`shadow = 2x`) Asr.
- High-latitude fallback when `|cos(H)| > 1` (e.g., Oslo summer solstice).
- Spherical Qibla bearing & Haversine distance to the Kaaba (`21.422487°N, 39.826206°E`).
- Exact round-trip Fliegel–Van Flandern Gregorian↔Hijri tabular conversion.
- Complete 114-Surah metadata table + 30 curated authentic Hadiths with diacritic-insensitive Arabic search.
