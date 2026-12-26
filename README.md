# Halal OS (نظام حلال)

[![CI](https://github.com/ahmedfawzyjr/halal-os/actions/workflows/ci.yml/badge.svg)](https://github.com/ahmedfawzyjr/halal-os/actions/workflows/ci.yml) [![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)

An open-source, privacy-first, faith-integrated operating system stack with **7 compiled Rust crates** (including Layer 2 `halal-runtime`), **3 Go 1.22 microservice modules** (covering all 9 planned cloud services), **WOTS+ Post-Quantum Cryptography**, complete astronomical & Islamic services, offline AI + federated learning + image guard, Enterprise/Education/Mosque Editions, Mobile Companion PWA, Media Player, Prometheus/Grafana/ArgoCD observability configs, and an interactive PWA desktop shell.

**Every locally buildable software deliverable from the 3.5-year project plan is implemented and tested (0 warnings, 0 failures).**

## Subsystem Matrix

| Module | Real Implemented Functionality |
|---|---|
| **`runtime/`** (`halal-runtime`, Rust) | Layer 2 capability-based sandbox manifest validator, OCI seccomp-BPF & Linux namespace/cgroup v2 spec builder, topic-scoped IPC broker, isolated subprocess runner (`env_clear()`) |
| **`desktop/hdk/`** (Rust) | Cross-platform design system (`ThemeTokens`, RTL/LTR CSS exporter, widgets, SVG icons, prayer & Hijri engines), HTML specimen storybook, optional `--features gtk-ui` |
| **`browser/`** (`safa-browser`, Rust) | Exact domain/subdomain filter, token-boundary rules, RFC 1035 DNS wire codec, PIN parental controls, bookmarks, HTML tracker stripper, loopback proxy, AES-256-GCM password vault, screen-time tracker, reader mode |
| **`display-manager/`** (`halaldm`, Rust) | Salted PBKDF2-HMAC-SHA256 + 5-failure lockout, fail-closed 128-d face & 64-d fingerprint biometrics, FIDO2 Ed25519 challenge-response, RFC 6238 TOTP 2FA, multi-user session registry & switching, Secure Boot efivars check, JSONL audit log, 12-method prayer scheduler |
| **`security/`** (`halal-security`, Rust + Python) | YARA parser (text + hex), recursive SHA-256/ELF/PE scanner, watcher, granular permissions w/ TTL & clipboard, quarantine manager (XOR-neuter + SHA-256 verify + shred purge), Geo-IP `nftables`, Tor/WireGuard configs, phishing detector, scheduled scan unit, self-audit runner |
| **`filesystems/`** (`halalfs`, Rust) | Triple cipher (`AES-256-GCM`, `ChaCha20-Poly1305`, `hybrid-pqc`), pure-Rust **WOTS+ SHA-256 post-quantum signatures**, gzip compression, 64 KB deduplication, SHA-256 Merkle root, CoW snapshots/rollback, shred delete, auto-tagging, real 16 MB benchmark |
| **`package-manager/`** (`halalpkg`, Rust) | `.hpkg` (tar.gz) packer, Ed25519 signing/verify, atomic install/rollback/remove, topological dependency resolver, delta updates, signed repo index, `.flatpakref`/`.deb`/`.appimage` inspector, HTTPS mirror selector, bandwidth-throttled copy |
| **`cloud/`** (Go 1.22) | PBKDF2 + HS256 JWT + JTI revocation, RFC 6238 TOTP MFA, sync/versions/selective/mesh, AES-256-GCM backup/restore w/ **WOTS+ PQC signature**, `/api/v1/pqc/*`, E2E messaging, community channels, search, P2P signaling, Prometheus `/metrics` |
| **`app-store/`** (Go 1.22) | Persistent Ed25519 root-signed catalog & manifest, install/uninstall/search, developer submit, reviews/ratings, semver update check, family policy, Flatpak checker, HTTPS repo check, Prometheus `/metrics` |
| **`microservices/`** (Go 1.22) | Unified hub for `halal-update` (Ed25519 signed atomic OS updates & rollback), `halal-notification` (persisted queue + SSE stream), `halal-telemetry` (opt-out by default + ε-differential privacy Laplace noise), `halal-ai-gateway` (token-bucket rate-limited proxy to Amina/Ollama), `/metrics` |
| **`islamic/`** (Python) | 12-method NOAA/PrayTimes solar engine, Shafi/Hanafi Asr, high-latitude fallback, Qibla/Haversine, exact round-trip Hijri conversion, Zakat, 114 Surahs, 30-Juz index, **60 authentic Hadiths** (all 6 Kutub al-Sittah), mosque finder, SQLite Qada tracker, RFC 5545 `.ics` export |
| **`ai/`** (Python) | SQLite FTS5 RAG engine, REST API (`:8088`), Ollama bridge, voice assistant w/ wake-word & WAV VAD, code assistant, email smart replies, document analyzer, Fiqh reference router (with non-Mufti disclaimer), local model catalog & GGUF quantization calculator, **FedAvg + DP federated learning** (`federated.py`), **dHash/EXIF/GPS/YCbCr ImageGuard** (`image_guard.py`) |
| **`editions/`**, **`mobile/`**, **`player/`** | Enterprise MDM/RBAC/Compliance policy engine, Education Classroom & Exam Lock policy engine, Mosque Edition fullscreen RTL Adhan/Iqama kiosk, installable Mobile Companion PWA (offline SW + prayer/Qibla/Zakat/Qada/Cloud), zero-tracker Quran Media Player (A-B loop, speed, Tajweed legend, ARIA) |
| **OS Overlays, Builders & SDK** | Dual-mode `kernel/lsm_halal.c` + `patches/` + `build_halal_kernel.sh`, `filesystems/btrfs/setup_btrfs_luks.sh`, `desktop/plasma/` (Look-and-Feel, `kwinrc`, QML Prayer Plasmoid, `build_plasma_deb.sh`), `browser/chromium-build/` (`args.gn` + builder) + `chromium-policy/` (managed + Safa native messaging), `sdk/halal_sdk.py` |
| **Web Shell & Infra** | Live astronomical `app.js`, `desktop-shell.js` w/ `/metrics` & `--with-daemons`, 5 locales (`ar`, `en`, `fr`, `id`, `ur`), `halal-microservices.service`, real `build_iso.sh` + `compile-kernel-lsm` + QEMU boot-smoke CI, `argocd-app.yaml`, Prometheus/Alerts/Grafana, Hetzner Terraform |

## Honest External Boundaries

Even with every locally buildable software component completed, the following remain physically outside a single Windows development workstation:
- Booting a **Debian Live ISO**, compiling `kernel/lsm_halal.c` into `.ko`, applying live `nftables`, and reading real UEFI Secure Boot efivars require **Linux / Docker / QEMU** hosts.
- Multi-year upstream **Chromium browser**, **KDE Plasma / Wayland compositor**, and **Linux kernel** forks are separate multi-team repositories.
- Production **multi-GB quantized LLM weights**, an **independent 3rd-party human security audit**, and a **1,000+ third-party developer ecosystem** require external compute/orgs/community.

## Run Tests

```bash
node tests/integration.test.js
node tests/iso_pipeline.test.js
node tests/tauri_and_ui.test.js
node tests/editions_and_mobile.test.js
node tests/e2e_live.test.js
python -m unittest discover -s islamic -v
python -m unittest discover -s ai -v
python -m unittest discover -s security -v
python -m unittest discover -s editions -v
```

Licensed under the [MIT License](LICENSE).
