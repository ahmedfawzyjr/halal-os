# Halal OS (نظام حلال)

*Privacy first, faith forward: a Debian-based desktop system with Islamic tools built in.*

[![CI](https://github.com/ahmedfawzyjr/halal-os/actions/workflows/ci.yml/badge.svg)](https://github.com/ahmedfawzyjr/halal-os/actions/workflows/ci.yml)
[![CI — Rust](https://github.com/ahmedfawzyjr/halal-os/actions/workflows/ci-rust.yml/badge.svg)](https://github.com/ahmedfawzyjr/halal-os/actions/workflows/ci-rust.yml)
[![CI — Go](https://github.com/ahmedfawzyjr/halal-os/actions/workflows/ci-go.yml/badge.svg)](https://github.com/ahmedfawzyjr/halal-os/actions/workflows/ci-go.yml)
[![CI — Python](https://github.com/ahmedfawzyjr/halal-os/actions/workflows/ci-python.yml/badge.svg)](https://github.com/ahmedfawzyjr/halal-os/actions/workflows/ci-python.yml)
[![ISO](https://github.com/ahmedfawzyjr/halal-os/actions/workflows/build-iso.yml/badge.svg)](https://github.com/ahmedfawzyjr/halal-os/actions/workflows/build-iso.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)

Halal OS is Debian 12 with KDE Plasma, a set of local services and a desktop window that brings them together. It is under development and has not had an independent security audit or tests on a range of real computers: do not trust it with your only copy of anything. What is done and what is missing is counted in [`docs/status/features.json`](docs/status/features.json).

## Try it

**In a browser**, without installing anything:

```bash
node desktop-shell.js --open
```

Add `--with-daemons` to start Amina's service too. The other services are ordinary Go programs in `app-store/`, `cloud/` and `microservices/`.

**As a live system.** The [ISO workflow](https://github.com/ahmedfawzyjr/halal-os/actions/workflows/build-iso.yml) builds an image, starts it in QEMU and keeps it as a download. To build it yourself (Docker, about 15 GB of free disk):

```bash
docker build -f infrastructure/Dockerfile.builder -t halal-os-builder .
```

```bash
docker run --rm --privileged -v "$PWD/dist:/build/infrastructure/dist" halal-os-builder
```

**As an app** on Windows, macOS or Linux (Tauri): `npm run tauri:dev`.

## What is in it

| Folder | What it does |
|---|---|
| `index.html`, `*.js` | The desktop window: worship, Amina, files and cloud, store, browser, settings, accessibility with control by voice |
| `islamic/` | Prayer times (12 methods), qibla, Hijri dates, the whole Quran with translations and tafsir, hadith collections, memorisation, zakat, reminders |
| `ai/` | Amina: search in Islamic texts with sources, system control, translation, documents, speech. Larger answers need a local model through Ollama; none is shipped |
| `browser/` | Safa: a filtering proxy with domain lists, a signed Chromium extension, parental controls, screen time, Tor on request |
| `app-store/` | The store service: installs Debian and Flathub packages, test versions, family rules, optional private statistics |
| `cloud/` | A server you host: files, sharing, documents, accounts, sign-on, backups, calls and encrypted messages ([API](docs/api-cloud.md)) |
| `microservices/` | Signed system updates with rollback, notifications, opt-in telemetry with noise, a gateway to the AI service |
| `security/` | On-access and scheduled scanning, quarantine, ransomware guard, permissions, firewall rules, camera and microphone control |
| `runtime/` | Runs programs isolated with namespaces, seccomp, Landlock and cgroups |
| `filesystems/` | `halalfs`: encrypted vaults that mount as a folder, versions, and Btrfs snapshots, RAID and repair |
| `package-manager/` | `halalpkg`: signed packages, repositories, mirrors, scheduled updates |
| `display-manager/` | `halaldm`: PAM helpers, FIDO2 keys, fingerprint, session tools. The login screen itself is LightDM with our greeter |
| `editions/` | Management server for schools and companies, classroom tools, a mosque prayer screen |
| `kernel/` | A netfilter module, kernel settings and boot hardening for Debian's kernel. The module is unsigned, so it does not load while Secure Boot is on |
| `desktop/plasma/` | The Today widget, the lock screen with prayer times, colours |
| `infrastructure/` | The ISO, its tests, and optional Docker, Kubernetes and Terraform files |
| `sdk/`, `app-store/registry/` | Describing an app and sending it in by pull request |

## Limits

- Chromium, Plasma and the kernel are Debian's, configured and extended. They are not forks.
- Isolation applies to programs started through `halal-runtime` or `halal-security --launch`, and to Flatpak apps.
- "Halal" here names the project. No scholar or certification body has reviewed the content or the store list; the sources of religious texts are shown next to them.
- There are no payments, subscriptions or gift cards.
- Face login compares stored feature vectors and is not a login method.

## Tests

```bash
npm test
```

```bash
npm run test:browser
```

```bash
for d in runtime desktop/hdk browser display-manager security filesystems package-manager; do (cd "$d" && cargo test); done
```

```bash
for d in cloud app-store microservices; do (cd "$d" && go test ./...); done
```

```bash
for d in islamic ai security editions sdk app-store/registry; do python3 -m unittest discover -s "$d"; done
```

`infrastructure/qemu_desktop_test.py` starts the finished ISO, uses it, installs it to an empty disk and starts the result, with BIOS and with UEFI and Secure Boot.

## More

[Getting started](docs/getting-started.md) · [Architecture](docs/architecture.md) · [Security](docs/security.md) · [Releasing](docs/releasing.md) · [Contributing](docs/contributing_guide.md) · [Changelog](CHANGELOG.md) · [MIT License](LICENSE)
