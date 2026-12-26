# Architecture Overview

Halal OS uses a modular monorepo organized into five cooperating layers:

1. **Kernel Layer (`kernel/`)**: Out-of-tree Linux Security Module (`lsm_halal.c` + `Kconfig`) with RCU-protected IPv4/IPv6 blocklists and `securityfs` controls.
2. **Halal Runtime Layer (`runtime/`)**: Pure-Rust capability-based sandbox manifest validator, OCI seccomp-BPF & namespace/cgroup v2 spec builder, topic-scoped IPC broker, and isolated subprocess runner (`env_clear()`).
3. **System Daemons (Rust)**:
   - `browser/` (`safa-browser`): Domain/subdomain blocker, word-boundary rules, RFC 1035 DNS codec, parental controls, tracker stripper, loopback proxy, AES-256-GCM password vault, screen-time tracker, reader mode.
   - `display-manager/` (`halaldm`): PBKDF2-HMAC-SHA256 auth, brute-force lockout, face & fingerprint biometrics, FIDO2 Ed25519, RFC 6238 TOTP, multi-user session registry, Secure Boot check, astronomical prayer scheduler.
   - `security/` (`halal-security`): YARA parser/scanner (text + hex), watcher, permissions w/ TTL, quarantine manager, Geo-IP `nftables`, Tor/WireGuard configs, phishing detector, self-audit runner.
   - `filesystems/` (`halalfs`): Triple cipher (`AES-256-GCM`, `ChaCha20-Poly1305`, `hybrid-pqc`), WOTS+ PQC signatures, gzip compression, 64 KB dedup, Merkle tree, CoW snapshots, shred delete, real benchmark.
   - `package-manager/` (`halalpkg`): `.hpkg` packer, Ed25519 signing/verify, atomic install/rollback/remove, dependency resolver, delta updates, signed repo index, `.deb`/`.flatpakref`/`.appimage` inspector, mirror selector, throttled copy.
4. **Microservices (Go 1.22 stdlib — all 9 planned services)**:
   - `cloud/`: Auth/MFA/JWT, E2EE sync/versions/selective/mesh, AES-256-GCM backup/restore w/ WOTS+ PQC signature, E2E messaging, community channels, search, P2P signaling, `/metrics`.
   - `app-store/`: Ed25519-signed catalog & manifest, dev submit, reviews, semver updates, family policy, Flatpak checker, HTTPS repo check, `/metrics`.
   - `microservices/`: `halal-update` (Ed25519 OS updates & rollback), `halal-notification` (queue + SSE), `halal-telemetry` (opt-out by default + ε-DP Laplace noise), `halal-ai-gateway` (rate-limited proxy), `/metrics`.
5. **Islamic & AI Layer (Python)**:
   - `islamic/`: 12-method prayer engine, Qibla/Haversine, Hijri calendar, Zakat, 114 Surahs, 30 Juz, 60 authentic Hadiths, mosque finder, SQLite Qada tracker, `.ics` export.
   - `ai/`: SQLite FTS5 RAG engine, REST API (`:8088`), Ollama bridge, voice assistant, code/email/doc/fatwa/models/quantize endpoints, `federated.py` (FedAvg + DP), `image_guard.py` (dHash/EXIF/GPS/YCbCr).
6. **Editions, Mobile, Media & Presentation Layer**:
   - `editions/`: Enterprise MDM/RBAC/Compliance & Education Classroom/Exam Lock policy engine + Mosque Edition fullscreen RTL Adhan/Iqama kiosk.
   - `mobile/`: Installable offline-first Mobile Companion PWA.
   - `player/`: Zero-tracker Quran recitation & local media player.
   - Web PWA desktop (`index.html`, `app.js`, `index.css`, `locales/*.json`), Tauri wrapper (`src-tauri/`), and HDK Rust UI kit (`desktop/hdk/`).
