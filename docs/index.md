# Halal OS Documentation

Welcome to **Halal OS (نظام حلال)** — an open-source, privacy-first, faith-integrated operating system stack combining:

- **Real Astronomical Islamic Services** (`islamic/`): 12-method NOAA/PrayTimes prayer calculator, Shafi/Hanafi Asr, high-latitude safe fallback, spherical Qibla bearing & Haversine distance, Gregorian↔Hijri conversion, Zakat calculator, complete 114-Surah metadata, and 30 curated authentic Hadiths.
- **Offline Amina AI Engine** (`ai/`): SQLite FTS5 RAG search, diacritic-insensitive Arabic matching, real prayer/Qibla/Hijri/Zakat endpoints, content moderation, and optional local Ollama bridge.
- **Hardened Go Microservices** (`cloud/`, `app-store/`): PBKDF2-HMAC-SHA256 + HS256 JWT authentication with revocation, AES-256-GCM encrypted backup/restore, Ed25519-signed app registry & manifest verification.
- **Rust System Daemons** (`browser/`, `display-manager/`, `security/`, `filesystems/`, `package-manager/`): Safa HTTP filtering proxy, `halaldm` PBKDF2/lockout/biometric greeter, `halal-security` YARA parser & integrity verifier, `halalfs` AES-256-GCM Merkle vault with CoW snapshots, and `halalpkg` Ed25519 `.hpkg` atomic package manager.
- **Web Desktop Demo & Tauri Shell** (`index.html`, `app.js`, `src-tauri/`): Interactive browser desktop with live astronomical prayer calculation and 5 full locale packs (`ar`, `en`, `fr`, `id`, `ur`).
