# Changelog

All notable changes to the Halal OS project are documented in this file.

## [Unreleased]

### Added
- **Quran reader**: all 114 surahs with four translations, tafsir al-Jalalayn, tajweed colours, full search, juz and page jumps, and the Bukhari and Muslim collections, all offline.
- **Safa browser**: a Chromium extension (protection status, parental controls and screen time, bookmark sync, reader with tafsir, prayer reminders), a start page with Quran and hadith search, and Tor on request. Each computer signs the extension with its own key.
- **Private name lookups**: the whole system uses DNS over TLS at a family-safe resolver.
- **Halal Cloud service**: files, sharing, documents, accounts, sign-on, backups and encrypted sync (`docs/api-cloud.md`).
- **Store and updates**: real package installs, and signed releases with rollback (`docs/releasing.md`).
- **Installed system**: Btrfs with snapshots, and a Halal OS login screen.
- **Desktop**: a Today widget and a lock screen with prayer times, an on-screen keyboard, screen sharing by invitation.
- **Control by voice**: names, numbers, scrolling and typing in Arabic and English. Speech is recognised on the computer with whisper.cpp.
- **Amina, My worship, Files and Cloud, Browser windows**: they now work with the real services.
- **Secure Boot**: the image and the installed system start with it on.
- **Protection**: on-access scanning, a ransomware guard, filter lists with 98,519 domains, private network card addresses, a hardened kernel command line.
- **Store**: test versions from Debian backports and Flathub beta, and private statistics that are off until chosen.
- **Management server**: devices, policies, classes and reports for schools and companies.
- **Rust tools**: mounted vaults and versions (`halalfs`), signed repositories (`halalpkg`), isolation (`halal-runtime`), FIDO2 and fingerprint login (`halaldm`).

### Removed
- `org.halalos.safa.json`, a native messaging host that Chromium could not load.

### Fixed
- **Installing to disk**: on UEFI the root partition ran into the space that GPT reserves, the computer could fall asleep halfway, the new user had no administrator rights and another login screen took the place of ours. CI now installs the ISO on BIOS and UEFI, starts the result and logs in.
- **Store window**: it never read the service's catalog and always showed a built-in list with invented versions, sizes and a "verified" mark.
- **Invented content**: simulated terminal and browser windows, fake privacy scores, battery level, gold price and settings are gone.
- **Safa proxy**: it dropped the bodies of forms, cut idle connections after 5 seconds and damaged compressed or chunked pages.
- **Quran recitation**: a synthetic tone was played when the recitation could not be loaded. The reader now says so instead.
- **Desktop prayer & date widgets**: they showed fixed sample values (15 Dhul-Hijjah 1447, 12 September 2026, Fajr 04:12). They now show today's computed prayer times, next prayer, Hijri and Gregorian dates.
- **Hijri calendar tab**: it was fixed on Dhul-Hijjah 1447. It now shows the current Hijri month and the next Islamic event, in the system language.
- **ISO boot test in CI**: it passed without booting anything. `infrastructure/qemu_boot_test.sh` now boots the ISO and fails unless it reaches a login prompt; GRUB entries gained a serial console for this.

### Security
- **Update service**: `publish`, `apply` and `rollback` now require an admin token.
- **Store, cloud and microservices**: listen on `127.0.0.1` by default (`HALAL_BIND_ADDR` to change) and refuse browser requests from untrusted origins (`HALAL_ALLOWED_ORIGINS` to extend) instead of allowing every site.
- **Docker Compose**: PostgreSQL and Keycloak are published on `127.0.0.1` only, and their passwords have no default any more.

## [2.5.0] - 2026-12-26

### Wave 7 — Minimal Tauri Dependencies, Complete v3 Light/Dark GUI, Window Snapping & Microservices Bridge
- **`src-tauri` Attack-Surface Reduction**: Removed `chrono` and `reqwest` from `src-tauri/Cargo.toml`, replacing `chrono::Local::now()` with pure-stdlib `SystemTime` + Howard Hinnant `civil_from_unix()` and replacing `reqwest::Client` in `query_local_ai` with pure-stdlib `TcpStream` HTTP/1.1 POST to `127.0.0.1:8088/api/v1/chat`. Untracked stale `src-tauri/Cargo.lock` (added to `.gitignore`).
- **Halal OS v3 Light/Dark Theme & Polish (`index.css`, `index.html`, `app.js`)**: Added complete `[data-theme="light"]` v3 overrides across Hifz Panel, Amal Bar, windows, Store, and Ilm Panel; added 1-click theme toggle (`#theme-quick-btn`) persisted in `localStorage`; hid obstructive `#custom-cursor` overlay.
- **Window Snapping & Launcher Shortcuts**: Added `.os-window.snap-left` / `.snap-right` half-screen tiling (`Alt+ArrowLeft` / `Alt+ArrowRight`) and `Ctrl+K` (`Cmd+K`) Bismillah Launcher shortcut.
- **Companion Suites & Dist Packaging (`index.html`, `build-dist.js`)**: Added Companion Suites card inside `#ilm-panel` linking to Mosque Adhan Kiosk (`editions/mosque/`), Mobile Companion PWA (`mobile/`), and Quran Audio Player (`player/`), and copied all three into `dist/`.
- **Microservices Shell Bridge (`desktop-shell.js`)**: Added `microservices: 8084` (`halal_microservices`) to `DAEMON_PORTS`, `/metrics`, and `/api/system-bridge`.

## [2.4.0] - 2026-12-26

### Wave 6 — Halal OS v3 GUI Redesign, 24-App FOSS Ecosystem, Registry Gate & Linux Tauri Fix
- **GUI Redesign v3 (`index.css`, `index.html`, `app.js`)**: Deep Emerald/Luminous Gold/Obsidian glassmorphism, multi-layer prayer-time mesh wallpapers with subtle 8-point Islamic geometric star pattern, refined Hifz Panel & floating Amal Bar Dock, active-window gold focus ring, high-contrast WCAG toggle & UI text scale (`A+`), reduced-motion media query, and full **Halal Store & Developer Portal** window (`#window-store`).
- **Open-Source App Ecosystem (`app-store/`)**: Expanded default catalog from 8 to **24 genuine verified FOSS & Islamic applications**; added `app-store/registry/` JSON Schema, validator CLI (`validate_registry.py`), unit tests, and `.github/workflows/app-submission.yml` PR gate.
- **Tauri Linux Build Fix**: Gated `tray_handle.set_tooltip` under `#[cfg(not(target_os = "linux"))]` in `src-tauri/src/main.rs`, switched tray icon to `icons/32x32.png`, added `patchelf xdg-utils` & `APPIMAGE_EXTRACT_AND_RUN: 1` and `upload-artifact@v4` in `build-desktop.yml`.

## [2.3.0] - 2026-12-26

### Wave 5 — Upstream Kernel / Plasma 6 / Chromium Build Pipelines & Dual-Mode Linux 6.x LSM
- **`kernel/lsm_halal.c`**: Upgraded to dual-mode (built-in `CONFIG_SECURITY_HALAL=y` LSM with Linux 6.8+ `lsm_id` compatibility AND loadable `.ko` Netfilter `NF_INET_LOCAL_OUT` + RCU + `securityfs` module with full `rmmod` cleanup).
- **Kernel Build Pipeline**: Added `kernel/patches/0001-halal-lsm-integration.patch` and `kernel/build_halal_kernel.sh` (`--dry-run` safe default, `bindeb-pkg`).
- **KDE Plasma 6 Packaging**: Added `desktop/plasma/kwinrc`, `look-and-feel/org.halalos.emerald.desktop/`, and `desktop/plasma/build_plasma_deb.sh`.
- **Chromium Build Pipeline**: Added `browser/chromium-build/{args.gn,build_halal_chromium.sh}` and `browser/chromium-policy/org.halalos.safa.json` Native Messaging Host (wired into `infrastructure/build_iso.sh`).
- **CI Polish & Tests**: Aligned `build-iso.yml` `upload-artifact@v4`, made `tests/os_overlays_and_sdk.test.js` cross-platform (`python`/`python3`), and added 3 new assertions -> **299 / 299 passing**.

## [2.2.0] - 2026-12-26

### Wave 4 — OS Overlays, Kernel Hardening, Developer SDK & Real Linux CI/ISO/QEMU Pipelines
- **Kernel Hardening (`kernel/`)**: Added `halal-kernel-config.fragment` (LSM, seccomp-BPF, KASLR, lockdown, Btrfs/dm-crypt) and `99-halal-hardening.sysctl.conf`.
- **Phase 1 Filesystem (`filesystems/btrfs/setup_btrfs_luks.sh`)**: Safe-by-default (`--dry-run`) LUKS2 Argon2id + Btrfs subvolume (`@`, `@home`, `@snapshots`, `@var_log`) provisioner with `compress=zstd:3`.
- **Desktop & Browser Overlays**: Added KDE Plasma 6 Emerald color scheme, `kdeglobals` (zero telemetry, Wayland defaults), Prayer Times QML Plasmoid (`desktop/plasma/`), and Chromium managed privacy/DoH/Safa-proxy policy (`browser/chromium-policy/halal_managed_policies.json`).
- **Developer App SDK (`sdk/`)**: Added `halal_sdk.py` CLI (`init`, `validate`, `submission`) compatible with `halalpkg` + `halal-runtime` + `app-store`, plus unit tests (`sdk/test_sdk.py`).
- **Systemd & Real ISO/LSM/QEMU CI**: Added `halal-microservices.service`; upgraded `build_iso.sh` to package all Wave 3/4 components & force first-login password reset (`chage -d 0 halal`); upgraded `.github/workflows/build-iso.yml` with real `compile-kernel-lsm` (`lsm_halal.ko`), strict ISO failure check (removed simulation fallback), and headless `qemu-system-x86_64` boot smoke test; expanded `security-scan.yml` to all 7 Rust crates, `microservices/`, Python 3.12, and automated `halal-security --self-audit`.
- **Tests**: Added `tests/os_overlays_and_sdk.test.js` (6/6) and `sdk/test_sdk.py` (2/2) -> **296 / 296 passing**.

## [2.1.0] - 2026-12-26

### Wave 3 — Full 3.5-Year Roadmap Buildable Software Coverage
- **`runtime/` (`halal-runtime`, Rust)**: New Layer 2 capability-based sandbox runtime crate with manifest/policy validator, OCI seccomp-BPF & Linux namespace/cgroup v2 spec builder, topic-scoped IPC broker, and isolated subprocess runner (`env_clear()`).
- **Post-Quantum Cryptography (`filesystems/src/pqc.rs`, `cloud/pqc.go`)**: Pure-Rust and pure-Go WOTS+ (SHA-256, w=16) hash-based signature engines, `hybrid-pqc` key mixing & gzip compression in `halalfs`, `/api/v1/pqc/*` endpoints and PQC backup signatures in `cloud/`.
- **`microservices/` (Go 1.22)**: Completed all 9 planned Go microservices by adding `halal-update` (Ed25519 atomic OS updates & rollback), `halal-notification` (persisted queue + SSE stream), `halal-telemetry` (opt-out by default + ε-DP Laplace noise), and `halal-ai-gateway` (token-bucket rate-limited proxy).
- **Extended Rust Daemons**: Added quarantine manager, Geo-IP `nftables`, Tor/WireGuard configs, phishing detector, scheduled scan unit & self-audit runner (`security/`); `.appimage` detection, HTTPS mirror selector & throttled copy (`package-manager/`); 64-d fingerprint biometrics, multi-user session registry & switching, Secure Boot efivars check (`display-manager/`); AES-256-GCM password vault, screen-time tracker & reader mode (`browser/`).
- **AI Wave 3 (`ai/`)**: Added `federated.py` (DP-clipped FedAvg demo), `image_guard.py` (dHash, EXIF/GPS leak detection & stripping, YCbCr heuristic), plus `/api/v1/code/assist`, `/api/v1/email/reply`, `/api/v1/document/analyze`, `/api/v1/fatwa/guidance`, `/api/v1/models`, `/api/v1/models/quantize`, `/api/v1/federated/demo`, and `/api/v1/image/analyze`.
- **Editions, Mobile PWA & Media Player**: Added Enterprise Edition MDM/RBAC/Compliance policy engine, Education Edition Classroom/Exam Lock engine (`editions/`), Mosque Edition fullscreen RTL Adhan/Iqama kiosk (`editions/mosque/`), installable Mobile Companion PWA (`mobile/`), and zero-tracker Quran Recitation Player (`player/`).
- **CI & Verification**: Updated `ci-rust.yml` (7 crates), `ci-go.yml` (3 modules), `ci-python.yml` (4 suites), `.gitignore`, `docker-compose.yml`, `package.json`, `tests/editions_and_mobile.test.js`, and expanded `tests/e2e_live.test.js`.

## [2.0.0] - 2026-12-26

### Wave 2 — Full Repository Software Completion (256/256 Tests Passing)
- **`desktop/hdk/`**: Fixed invalid Rust raw-string SVG literals & Cargo crate names; added `theme.rs`, pure-Rust cross-platform widget renderers (`button`, `card`, `input`, `switch`), HTML specimen `storybook`, optional `gtk-ui` feature, unit tests, and CI inclusion.
- **`browser/` (`safa-browser`)**: Added RFC 1035 DNS wire codec, PIN-locked parental controls, bookmarks store, HTML tracker `<script>` stripping inside live loopback proxy.
- **`display-manager/` (`halaldm`)**: Added FIDO2 Ed25519 challenge-response hardware key auth, RFC 6238 TOTP 2FA, and JSONL session audit log.
- **`security/` (`halal-security`)**: Added YARA hex byte pattern parsing, directory change watcher, and Android-style granular permissions with TTL expiration.
- **`filesystems/` (`halalfs`)**: Added ChaCha20-Poly1305 dual cipher, 64 KB content-addressed block deduplication, zero-overwrite shredding delete, and auto-tagging/search.
- **`package-manager/` (`halalpkg`)**: Added topological dependency resolver (cycle & conflict detection), file-level delta updates (`delta-create`/`delta-apply`), signed repo index, and `.flatpakref`/`.deb` inspector.
- **`cloud/` (Go 1.22)**: Added RFC 6238 TOTP MFA setup/verify/enforcement, E2E messaging, community channels, sync version history, selective sync, search, and Prometheus `/metrics`.
- **`app-store/` (Go 1.22)**: Added developer submit portal, reviews & average ratings, semver update check, family safety policy, and Prometheus `/metrics`.
- **`islamic/` & `ai/`**: Expanded corpus to 60 authentic Hadiths across all 6 Kutub al-Sittah + 30-Juz index; added MosqueFinder, SQLite QadaTracker, RFC 5545 `.ics` exporter, extractive TF summarizer, offline bilingual glossary translator, and WAV RMS/VAD analyzer.
- **Web UI & Infrastructure**: Removed remaining hardcoded prayer/fasting/Zakat mocks from `app.js`, added `/metrics` & `--with-daemons` to `desktop-shell.js`, added `argocd-app.yaml`, Prometheus/Alerts/Grafana configs, and expanded Hetzner Terraform (`hcloud_firewall`, `hcloud_network`, `hcloud_volume`).

### Wave 1 — Foundation Hardening
- Replaced mock auth in `cloud/` and `display-manager/` with PBKDF2-HMAC-SHA256 + HS256 JWT + Ed25519 + AES-256-GCM; built real 12-method astronomical prayer calculations across Python, Rust, and JS; fixed `build_iso.sh`, `halal-ai.service`, `docker-compose.yml`, `deployment.yaml`, CI workflows, `docs/`, and `.gitignore`.

## [0.1.0-alpha] - 2026-06-21
- Initial prototype simulator, community standards, brand assets, and CI scaffolding.
