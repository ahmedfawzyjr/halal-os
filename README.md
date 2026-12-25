# Halal OS

[![CI](https://github.com/ahmedfawzyjr/halal-os/actions/workflows/ci.yml/badge.svg)](https://github.com/ahmedfawzyjr/halal-os/actions/workflows/ci.yml) [![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)

An **early-stage prototype** of a privacy-focused, ethically filtered desktop environment and Linux distribution. Most system components are currently **simulations or scaffolding**: they show the intended behaviour but do not perform it.

> [!WARNING]
> Do not rely on this project for security, privacy or content filtering, and do not expose its services to a network.
> The cloud service issues a session token for any username without checking the password, and its token validation accepts unknown tokens.
> The display manager accepts hard-coded passwords, and its "face login" always succeeds.

## What works today

| Part | What it does |
|---|---|
| Web desktop demo (`index.html`, `app.js`) | Browser UI that simulates the desktop. [Live demo](https://halalosdemo.vercel.app) |
| Local server (`desktop-shell.js`) | Serves the demo and a status endpoint |
| Amina assistant (`ai/local_engine.py`) | Keyword-based replies in Arabic and English over a very small SQLite knowledge base. Forwards other questions to a local Ollama instance if you run one |
| URL filter (`browser/`) | Command-line check of a URL against a short hard-coded list of keywords and domains. It is not a browser |
| File scanner (`security/yara_scanner.py`) | Pattern-based scan with a few built-in rules, or YARA if installed |
| App store and sync APIs (`app-store/`, `cloud/`) | Demo HTTP APIs with sample data |

## Simulated or not implemented

- **Real-time AI content filtering:** not implemented.
- **Firewall and security daemon (`security/src`):** can print nftables rules for a few IP addresses. It does not apply them, and the scan and status output is simulated.
- **Encrypted filesystem (`filesystems/`):** prints messages only. No FUSE mount or encryption.
- **Package manager (`package-manager/`):** fixed catalogue; installation and signature checks are simulated.
- **Display manager (`display-manager/`):** console mock-up with fixed prayer times. No PAM integration.
- **Voice assistant (`ai/voice_assistant.py`):** no speech recognition or synthesis.
- **Prayer times (`islamic/prayer_calc.py`):** returns fixed sample times.
- **Kernel module (`kernel/`):** sample hook that blocks one placeholder address.

## Experimental

The Debian live ISO pipeline (`infrastructure/`) and the Tauri desktop build (`src-tauri/`) have not been verified to produce a working release.

## Run the demo

```bash
git clone https://github.com/ahmedfawzyjr/halal-os.git
cd halal-os
npm install
npm start        # opens the web demo
npm test         # structure and logic checks
```

Tests mostly check that files and expected code are present. The Rust and Go modules have no unit tests yet.

## Roadmap

1. Replace the mock authentication in `cloud/` and `display-manager/`.
2. Build a first real local content filter.
3. Add unit tests for each module.
4. Produce a bootable ISO and verify it in a virtual machine.

## Security and license

Report vulnerabilities as described in [.github/SECURITY.md](.github/SECURITY.md). Licensed under the [MIT License](LICENSE).
