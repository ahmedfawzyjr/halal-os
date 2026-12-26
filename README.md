# Halal OS (نظام حلال)

*Privacy First, Faith Forward — Sovereign Open-Source Islamic Operating System Stack (v2.5.0)*

[![CI](https://github.com/ahmedfawzyjr/halal-os/actions/workflows/ci.yml/badge.svg)](https://github.com/ahmedfawzyjr/halal-os/actions/workflows/ci.yml)
[![CI — Rust](https://github.com/ahmedfawzyjr/halal-os/actions/workflows/ci-rust.yml/badge.svg)](https://github.com/ahmedfawzyjr/halal-os/actions/workflows/ci-rust.yml)
[![CI — Go](https://github.com/ahmedfawzyjr/halal-os/actions/workflows/ci-go.yml/badge.svg)](https://github.com/ahmedfawzyjr/halal-os/actions/workflows/ci-go.yml)
[![CI — Python](https://github.com/ahmedfawzyjr/halal-os/actions/workflows/ci-python.yml/badge.svg)](https://github.com/ahmedfawzyjr/halal-os/actions/workflows/ci-python.yml)
[![Build Sovereign ISO](https://github.com/ahmedfawzyjr/halal-os/actions/workflows/build-iso.yml/badge.svg)](https://github.com/ahmedfawzyjr/halal-os/actions/workflows/build-iso.yml)
[![Tauri Desktop](https://github.com/ahmedfawzyjr/halal-os/actions/workflows/build-desktop.yml/badge.svg)](https://github.com/ahmedfawzyjr/halal-os/actions/workflows/build-desktop.yml)
[![Security Scanning](https://github.com/ahmedfawzyjr/halal-os/actions/workflows/security-scan.yml/badge.svg)](https://github.com/ahmedfawzyjr/halal-os/actions/workflows/security-scan.yml)
[![App Submission Gate](https://github.com/ahmedfawzyjr/halal-os/actions/workflows/app-submission.yml/badge.svg)](https://github.com/ahmedfawzyjr/halal-os/actions/workflows/app-submission.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)

An open-source, zero-telemetry, faith-integrated operating system stack comprising **7 Rust crates** (including the Layer 2 `halal-runtime` sandbox), **3 Go 1.22 microservice modules** (covering all 9 planned cloud services), **6 Python suites**, a **minimal-dependency Tauri desktop shell**, the **Halal OS v3 Dark/Light GUI**, a **24-app verified FOSS Store + Community Registry PR gate**, **WOTS+ Post-Quantum Cryptography**, Debian OS overlays with **`lsm_halal.ko` + Live ISO + QEMU boot CI**, and **301 / 301 automated tests passing (0 warnings, 0 failures)**.

---

## Quick Start

### Desktop Shell & Web Simulator

```bash
# Launch the zero-dependency local shell and open in your browser
node desktop-shell.js --open

# Or bind explicitly and start the local Amina AI daemon (:8088)
node desktop-shell.js --port 3000 --with-daemons
```

Useful local routes served by `desktop-shell.js`:
- `/` — Halal OS v3 Desktop Shell & interactive simulator
- `/editions/mosque/` — Mosque Edition fullscreen RTL Adhan & Iqama kiosk
- `/mobile/` — Installable Mobile Companion PWA
- `/player/` — Zero-tracker Quran Audio Player
- `/api/system-bridge` — Live health aggregator for `amina_ai` (`:8088`), `halal_store` (`:8080`), `amanah_cloud` (`:8082`), and `halal_microservices` (`:8084`)
- `/metrics` — Prometheus exposition endpoint

### Static Distribution Packaging

```bash
# Builds dist/ including index, locales, assets, mobile/, player/, and editions/mosque/
node build-dist.js
```

### Native Desktop App (Tauri)

```bash
npm run tauri:dev
npm run tauri:build
```

---

## Halal OS v3 GUI & UX Highlights (Waves 6–7)

- **Complete Dark & Light Themes:** Deep Emerald / Luminous Gold / Obsidian glassmorphism with full `[data-theme="light"]` overrides and a 1-click top-bar toggle (`#theme-quick-btn`) persisted in `localStorage`.
- **Adaptive Prayer-Time Wallpapers:** Multi-layer mesh gradients for `Fajr`, `Dhuhr`, `Asr`, `Maghrib`, `Isha`, and `Qiyam` layered under a subtle 8-point Islamic geometric star pattern.
- **Window Ergonomics & Shortcuts:** Half-screen tiling via `Alt+ArrowLeft` / `Alt+ArrowRight`, Bismillah Launcher toggle via `Ctrl+K` (`Cmd+K`), and native pointer ergonomics (`#custom-cursor` overlay disabled).
- **WCAG Accessibility:** High-Contrast toggle, `A+` UI font scaling, focus-visible rings, and `prefers-reduced-motion` support.
- **In-OS Halal Store & Companion Suites:** Built-in `#window-store` (catalog search, category pills, `Ed25519 Verified` badges, Developer Portal tab) plus a **Companion Suites** quick-launch card inside `#ilm-panel` linking to Mosque Kiosk, Mobile PWA, and Quran Player.

---

## Subsystem Matrix

| Module | Real Implemented Functionality |
|---|---|
| **`runtime/`** (`halal-runtime`, Rust) | Layer 2 capability-based sandbox manifest validator, OCI seccomp-BPF & Linux namespace/cgroup v2 spec builder, topic-scoped IPC broker, isolated subprocess runner (`env_clear()`) |
| **`desktop/hdk/`** (Rust) | Cross-platform design system (`ThemeTokens`, RTL/LTR CSS exporter, widgets, SVG icons, prayer & Hijri engines), HTML specimen storybook, optional `--features gtk-ui` |
| **`src-tauri/`** (Rust, Tauri 1.5) | Minimal-dependency native desktop shell (**removed `chrono` & `reqwest`** and untracked stale `Cargo.lock`): pure-stdlib `civil_from_unix()` date conversion, `TcpStream` HTTP/1.1 AI client (`:8088`), Linux-safe system tray (`icons/32x32.png`), and 11 registered IPC commands |
| **`browser/`** (`safa-browser`, Rust) | Exact domain/subdomain filter, token-boundary rules, RFC 1035 DNS wire codec, PIN parental controls, bookmarks, HTML tracker stripper, loopback proxy, AES-256-GCM password vault, screen-time tracker, reader mode |
| **`display-manager/`** (`halaldm`, Rust) | Salted PBKDF2-HMAC-SHA256 + 5-failure lockout, fail-closed 128-d face & 64-d fingerprint biometrics, FIDO2 Ed25519 challenge-response, RFC 6238 TOTP 2FA, multi-user session registry & switching, Secure Boot efivars check, JSONL audit log, 12-method prayer scheduler |
| **`security/`** (`halal-security`, Rust + Python) | YARA parser (text + hex), recursive SHA-256/ELF/PE scanner, watcher, granular permissions w/ TTL & clipboard, quarantine manager (XOR-neuter + SHA-256 verify + shred purge), Geo-IP `nftables`, Tor/WireGuard configs, phishing detector, scheduled scan unit, self-audit runner |
| **`filesystems/`** (`halalfs`, Rust + Btrfs/LUKS) | Triple cipher (`AES-256-GCM`, `ChaCha20-Poly1305`, `hybrid-pqc`), pure-Rust **WOTS+ SHA-256 post-quantum signatures**, gzip compression, 64 KB deduplication, SHA-256 Merkle root, CoW snapshots/rollback, shred delete, auto-tagging, 16 MB benchmark, plus safe `--dry-run` `btrfs/setup_btrfs_luks.sh` (LUKS2 Argon2id + `@`, `@home`, `@snapshots`, `@var_log`) |
| **`package-manager/`** (`halalpkg`, Rust) | `.hpkg` (tar.gz) packer, Ed25519 signing/verify, atomic install/rollback/remove, topological dependency resolver, delta updates, signed repo index, `.flatpakref`/`.deb`/`.appimage` inspector, HTTPS mirror selector, bandwidth-throttled copy |
| **`cloud/`** (Go 1.22) | PBKDF2 + HS256 JWT + JTI revocation, RFC 6238 TOTP MFA, sync/versions/selective/mesh, AES-256-GCM backup/restore w/ **WOTS+ PQC signature**, `/api/v1/pqc/*`, E2E messaging, community channels, search, P2P signaling, Prometheus `/metrics` |
| **`app-store/`** & **`app-store/registry/`** (Go 1.22 + Python) | **24 verified FOSS & Islamic apps** in the default catalog, persistent Ed25519 root-signed manifests, install/uninstall/search, developer submit, reviews/ratings, semver update check, family policy, Flatpak/HTTPS checks, `/metrics`, plus JSON Schema registry (`schema.json`), `validate_registry.py`, and `.github/workflows/app-submission.yml` PR gate |
| **`microservices/`** (Go 1.22) | Unified hub (`:8084`) for `halal-update` (Ed25519 atomic OS updates & rollback), `halal-notification` (persisted queue + SSE stream), `halal-telemetry` (opt-out by default + ε-differential privacy Laplace noise), `halal-ai-gateway` (token-bucket rate-limited proxy to Amina/Ollama), `/metrics` |
| **`islamic/`** (Python) | 12-method NOAA/PrayTimes solar engine, Shafi/Hanafi Asr, high-latitude fallback, Qibla/Haversine, exact round-trip Hijri conversion, Zakat, 114 Surahs, 30-Juz index, **60 authentic Hadiths** (all 6 Kutub al-Sittah), mosque finder, SQLite Qada tracker, RFC 5545 `.ics` export |
| **`ai/`** (Python) | SQLite FTS5 RAG engine, REST API (`:8088`), Ollama bridge, voice assistant w/ wake-word & WAV VAD, code assistant, email smart replies, document analyzer, Fiqh reference router (with non-Mufti disclaimer), local model catalog & GGUF quantization calculator, **FedAvg + DP federated learning** (`federated.py`), **dHash/EXIF/GPS/YCbCr ImageGuard** (`image_guard.py`) |
| **`editions/`**, **`mobile/`**, **`player/`** | Enterprise MDM/RBAC/Compliance policy engine, Education Classroom & Exam Lock policy engine, Mosque Edition fullscreen RTL Adhan/Iqama kiosk, installable Mobile Companion PWA (offline SW + prayer/Qibla/Zakat/Qada/Cloud), zero-tracker Quran Audio Player (A-B loop, speed, Tajweed legend, ARIA) |
| **OS Overlays, Builders & SDK** | Dual-mode `kernel/lsm_halal.c` (built-in LSM & loadable `.ko` w/ Netfilter + `securityfs`) + `kernel/patches/` + `kernel/build_halal_kernel.sh`, `desktop/plasma/` (Emerald Look-and-Feel, `kwinrc`, `kdeglobals`, QML Prayer Plasmoid, `build_plasma_deb.sh`), `browser/chromium-build/` (`args.gn` + builder) + `browser/chromium-policy/` (managed policy + Safa native messaging), `sdk/halal_sdk.py` |
| **Web Shell, Observability & Infra** | `index.html`/`index.css`/`app.js` (v3 Dark/Light), `desktop-shell.js` (`halal_microservices:8084` bridge + `/metrics` + `--with-daemons`), `build-dist.js`, 5 locales (`ar`, `en`, `fr`, `id`, `ur`), `infrastructure/services/halal-microservices.service`, `infrastructure/build_iso.sh`, `build-iso.yml` (`.ko` + ISO + QEMU boot-smoke), `argocd-app.yaml`, Prometheus/Alerts/Grafana, Hetzner Terraform |

---

## Community App Submission (Developer SDK & Registry Gate)

```bash
# 1. Scaffold and validate a new app manifest using the Halal SDK
python sdk/halal_sdk.py init ./my-app --name "My App" --slug my-app
python sdk/halal_sdk.py validate ./my-app
python sdk/halal_sdk.py submission ./my-app

# 2. Validate community registry manifests before opening a PR
python app-store/registry/validate_registry.py app-store/registry/apps
```

Pull requests touching `app-store/registry/` are automatically validated by `.github/workflows/app-submission.yml`.

---

## Verification & CI/CD Coverage

### Local Verified Suite (**301 / 301** Repo Tests + Self-Audit **7 / 7**)

| Layer | Suite / Checks | Passed |
|---|---|---:|
| **Rust** | 7 crates (`runtime`, `desktop/hdk`, `browser`, `display-manager`, `security`, `filesystems`, `package-manager`: `fmt`, `clippy -D warnings`, `test`) + `src-tauri` (`prayer.rs`, `hijri.rs`) | **41 / 41** |
| **Go 1.22** | `cloud` (3), `app-store` (4), `microservices` (2) — `go vet`, `go build`, `go test` (`-race` on CI) | **9 / 9** |
| **Python** | `islamic` (12), `ai` (10), `security` (1), `editions` (4), `sdk` (2), `app-store/registry` (2) | **31 / 31** |
| **Node.js & Live E2E** | `integration` (68), `iso_pipeline` (66), `tauri_and_ui` (57), `editions_and_mobile` (6), `os_overlays_and_sdk` (9), `e2e_live` (14) | **220 / 220** |
| **Security Self-Audit** | `halal-security --self-audit .` (no dev bypass, PBKDF2, TOTP, Ed25519, dual AEAD, `.gitignore` hygiene) | **7 / 7** |

*(Wave 7 additionally passed `civil_from_unix()` leap-day unit checks, 8/8 `node --check` syntax checks, 10/10 live HTTP shell checks, and `validate_registry.py` on all 3 shipped registry manifests.)*

### Linux GitHub Actions Pipelines

- **`build-iso.yml`:** Compiles `kernel/lsm_halal.c` into real `lsm_halal.ko`, builds the Debian Live ISO in Docker, verifies SHA-256 checksums, runs a headless `qemu-system-x86_64` boot smoke test, and uploads ISO artifacts.
- **`security-scan.yml`:** 13/13 checks covering `cargo-audit` across all 7 Rust crates, CodeQL (JavaScript & Python), `govulncheck`, Python safety check, secret detection, and `halal-security --self-audit`.
- **`build-desktop.yml`:** Multi-OS Tauri desktop build matrix (`windows-latest`, `ubuntu-22.04`, `macos-latest`).
- **`docs-deploy.yml`:** Builds and deploys documentation to GitHub Pages.

---

## Run All Tests Locally

```bash
# Node.js & Live E2E
node tests/integration.test.js
node tests/iso_pipeline.test.js
node tests/tauri_and_ui.test.js
node tests/editions_and_mobile.test.js
node tests/os_overlays_and_sdk.test.js
node tests/e2e_live.test.js

# Python suites + App Registry validator
python -m unittest discover -s islamic -v
python -m unittest discover -s ai -v
python -m unittest discover -s security -v
python -m unittest discover -s editions -v
python -m unittest discover -s sdk -v
python -m unittest discover -s app-store/registry -v
python app-store/registry/validate_registry.py app-store/registry/apps

# Go modules
(cd cloud && go vet ./... && go test -v ./...)
(cd app-store && go vet ./... && go test -v ./...)
(cd microservices && go vet ./... && go test -v ./...)

# Rust crates (7/7)
for d in runtime desktop/hdk browser display-manager security filesystems package-manager; do
  (cd "$d" && cargo fmt -- --check && cargo clippy --all-targets -- -D warnings && cargo test)
done

# Automated Security Self-Audit
./security/target/debug/halal-security --self-audit .
```

---

## Honest External Boundaries

Linux kernel module compilation (`lsm_halal.ko`), Debian Live ISO building, QEMU boot smoke tests, and multi-OS Tauri packaging run directly on **GitHub Actions** (`ubuntu-22.04`, `windows-latest`, `macos-latest`). The items below remain genuinely outside the scope of a single automated repository:

- **Independent 3rd-party human security audit** and formal compliance certification.
- **Production multi-GB quantized LLM weights** (local Ollama/GGUF integration is implemented; model weights are downloaded or hosted separately).
- **External developer ecosystem growth** expanding the curated **24-app FOSS Store** toward 1,000+ community packages via `app-submission.yml`.
- **Full multi-year C++ upstream forks** of Chromium, KDE Plasma, and Linux kernel are intentionally replaced by maintainable Debian OS overlays and automated build pipelines (`kernel/`, `desktop/plasma/`, `browser/chromium-build/`).

---

See [CHANGELOG.md](CHANGELOG.md) for wave-by-wave release notes. Licensed under the [MIT License](LICENSE).
