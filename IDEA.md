<div align="center">

<img src="favicon.svg" alt="Halal OS Logo" width="140" />

<h1>☪️ Halal OS — هلال</h1>

<h3><em>بِسْمِ اللَّهِ الرَّحْمَنِ الرَّحِيمِ</em></h3>
<p><em>"In the name of Allah, the Most Gracious, the Most Merciful"</em></p>

<p>
  <strong>The world's first open-source, privacy-first, faith-integrated operating system<br/>designed by and for the global Muslim community.</strong>
</p>

<br/>

[![License: MIT](https://img.shields.io/badge/License-MIT-gold.svg?style=for-the-badge)](LICENSE)
[![Stars](https://img.shields.io/github/stars/ahmedfawzyjr/Halal-OS?style=for-the-badge&color=brightgreen)](https://github.com/ahmedfawzyjr/Halal-OS/stargazers)
[![Forks](https://img.shields.io/github/forks/ahmedfawzyjr/Halal-OS?style=for-the-badge&color=blue)](https://github.com/ahmedfawzyjr/Halal-OS/network/members)
[![Issues](https://img.shields.io/github/issues/ahmedfawzyjr/Halal-OS?style=for-the-badge&color=red)](https://github.com/ahmedfawzyjr/Halal-OS/issues)
[![PRs Welcome](https://img.shields.io/badge/PRs-welcome-brightgreen?style=for-the-badge)](CONTRIBUTING.md)
[![Hacktoberfest](https://img.shields.io/badge/Hacktoberfest-participating-orange?style=for-the-badge)](https://hacktoberfest.com)
[![Good First Issues](https://img.shields.io/github/issues/ahmedfawzyjr/Halal-OS/good%20first%20issue?style=for-the-badge&color=7057ff)](https://github.com/ahmedfawzyjr/Halal-OS/issues?q=is%3Aopen+label%3A%22good+first+issue%22)

<br/>

[![Website](https://img.shields.io/badge/🌐_Live_Demo-halalos.vercel.app-emerald?style=for-the-badge)](https://halal-os.vercel.app)
[![Discord](https://img.shields.io/badge/💬_Community-Discord-5865F2?style=for-the-badge)](https://discord.gg/halalos)
[![Discussions](https://img.shields.io/badge/🗣_Discussions-GitHub-181717?style=for-the-badge)](https://github.com/ahmedfawzyjr/Halal-OS/discussions)
[![Documentation](https://img.shields.io/badge/📚_Docs-Updated-blueviolet?style=for-the-badge)](docs/)

</div>

---

## 📖 Table of Contents

- [Vision](#-vision)
- [Mission](#-mission)
- [Why Halal OS?](#-why-halal-os)
- [Features](#-features)
- [Architecture](#-architecture)
- [Security Model](#-security-model)
- [Privacy Model](#-privacy-model)
- [AI Integration](#-ai-integration)
- [Browser Strategy](#-browser-strategy)
  - [Halal Browser](#-halal-browser)
- [Halal Player](#-halal-player)
- [Halal Store](#-halal-store)
- [Halal Cloud](#-halal-cloud)
- [Screenshots](#-screenshots)
- [Getting Started](#-getting-started)
- [Roadmap](#-roadmap)
- [Community](#-community)
- [Contributing](#-contributing)
- [Governance](#-governance)
- [FAQ](#-frequently-asked-questions)
- [License](#-license)

---

## 🌟 Vision

> *"Technology is a trust (أمانة). We build it to serve humanity, guided by the highest values."*

**Halal OS** envisions a world where the 1.8 billion Muslims on this planet have access to a computing environment that reflects their values — one that is not just *tolerated* by mainstream software, but *designed from the ground up* with Islamic principles baked into every layer of the stack.

We believe that privacy is not a feature — it is a right. That freedom from surveillance is not a luxury — it is a necessity. And that technology, when aligned with faith and ethics, can become a source of barakah (blessing) for its creators and its users alike.

Halal OS is our answer to a world saturated with data-harvesting operating systems, algorithmically addictive browsers, and platforms that profit from human attention at the expense of human dignity.

---

## 🎯 Mission

Our mission is threefold:

1. **Build** — Develop a production-grade, Debian-based Linux operating system with a native Islamic suite, privacy-hardened kernel, and locally-run AI assistant — all open source, forever.
2. **Unite** — Forge a global community of Muslim developers, designers, translators, and scholars who collaborate to maintain and evolve this platform.
3. **Serve** — Make Halal OS accessible to every Muslim on Earth, regardless of technical skill, language, or economic background.

---

## ❓ Why Halal OS?

| Problem | Halal OS Solution |
|---|---|
| 🕵️ Mainstream OS phones home to corporations | 🔒 Zero telemetry, verified by audit |
| 🎰 Browsers built for engagement, not users | 🛡️ Halal Browser blocks trackers, ads, and haram content at DNS level |
| 🤖 AI assistants depend on cloud servers | 🧠 Fully local AI (Whisper + Gemma/Qwen), no data leaves your device |
| 📵 No native prayer time, Quran, or Qibla | 🕌 Islamic Suite built into the OS core |
| 🌐 Arabic/RTL is an afterthought | ✍️ First-class Arabic, RTL, and multi-language support |
| 💸 Privacy tools cost money | 🆓 100% free, open source, community-driven |
| 🔗 Locked-in to ecosystem vendors | 🔓 Built on open standards: Flatpak, Wayland, systemd |

---

## ✨ Features

### 🖥️ Desktop Environment (Halal Desktop Kit — HDK)

- **Glassmorphic Design System** — Forest Green & Gold accent palette, custom typography (Inter + Amiri + Noto Sans Arabic)
- **Adaptive Prayer-Time Wallpapers** — Desktop background auto-switches based on Fajr, Dhuhr, Asr, Maghrib, Isha
- **Maqam Workspace Switcher** — 6 dedicated virtual desktops, inspired by Islamic maqam (stations)
- **Bismillah Launcher** — Keyboard-first app launcher with full Arabic search
- **Spring Cursor Engine** — Premium gold-and-emerald floating cursor with physics-based spring animation
- **Web Audio Engine** — Synthesized click sounds, window sweep chimes, dual-tone chord notifications
- **RTL & LTR Layout** — Pixel-perfect bidirectional layout for all UI components
- **Keyboard Shortcuts Panel** — Press `?` for the interactive help overlay

### 🕌 Islamic Native Suite

| App | Description |
|---|---|
| **Athan** | Real-time prayer times, 6 calculation methods, Azan audio trigger, auto-location |
| **Quran Reader** | Full Arabic Mushaf, multi-Qari audio, waveform visualizer, bookmarks, search |
| **Qibla Finder** | Interactive compass dial with GPS coordinates |
| **Zakat Calculator** | Gold, Silver, cash, and business assets against live Nisab |
| **Hijri Calendar** | Full Islamic calendar with major dates highlighted |
| **Dhikr Counter** | Digital tasbeeh with 33/99 preset dhikr phrases |

### 🔒 Amanah Privacy Shield

- **Real-time Privacy Score** — Dynamic score reacting to active privacy settings
- **Flatpak Sandboxing (halalbox)** — Application-level isolation with permission management
- **Tor Mode & VPN Toggles** — One-click encrypted routing
- **halalfire** — Rust-based firewall daemon with Islamic ethical filters
- **halalguard** — Rust-based antivirus with YARA behavioral rules
- **DNS-over-HTTPS (DoH)** — Encrypted DNS queries by default
- **LSM Custom Kernel Module** — Linux Security Module built in C for kernel-level access control

### 📁 Hafiz File Manager

- macOS-style column view with dynamic side-by-side pane rendering
- AI-powered natural language file search
- Color-coded Islamic category tags
- Spacebar quick preview (no external app needed)
- Full Arabic filename support

### 💻 Kalam Terminal

- Dark-mode tabbed terminal
- Horizontal/vertical split panes
- Custom themes (Green Night, Desert Sand, Ocean Blue)
- Built-in Islamic widgets: Ramadan Countdown, Prayer banner

---

## 🏗️ Architecture

Halal OS follows a layered architecture modeled after best-in-class Linux distributions, with Islamic-ethical considerations at every tier:

```
┌─────────────────────────────────────────────────────────┐
│                   USER APPLICATIONS                      │
│   Quran Reader │ Athan │ Halal Browser │ Hafiz FM       │
├─────────────────────────────────────────────────────────┤
│                 HALAL DESKTOP KIT (HDK)                  │
│   Wayland Compositor │ Maqam WM │ Bismillah Launcher    │
├────────────────┬────────────────┬───────────────────────┤
│  HALAL STORE   │  HALAL CLOUD   │    HALAL AI ENGINE    │
│  (Go Backend)  │  (Go + Docker) │  (Python/Whisper/LLM) │
├────────────────┴────────────────┴───────────────────────┤
│               AMANAH SECURITY LAYER                      │
│  halalfire │ halalguard │ halalbox │ DoH DNS            │
├─────────────────────────────────────────────────────────┤
│            HALAL KERNEL (Debian-based Linux)             │
│   LSM Module (C) │ halaldm (Rust) │ halalpkg (Rust)    │
└─────────────────────────────────────────────────────────┘
```

### Repository Structure

```
Halal-OS/
├── kernel/                  # C — Custom Linux Security Module (LSM)
├── display-manager/         # Rust — halaldm display manager daemon
├── package-manager/         # Rust — halalpkg package manager
├── security/                # Rust — halalfire + halalguard + YARA rules
├── browser/                 # Rust — Secure DoH + ad/tracker blocker engine
├── cloud/                   # Go — Cloud sync API + Docker Compose
├── app-store/               # Go — Halal Store backend API
├── filesystems/             # Rust — Secure partition & mount utility
├── ai/                      # Python — Local voice engine (Whisper + Gemma)
├── islamic/                 # Python — Offline astronomical prayer calculations
├── infrastructure/          # Terraform + Kubernetes configs
├── desktop/                 # HDK desktop environment components
├── docs/                    # Documentation
├── index.html               # Web Simulator entry point
├── index.css                # HDK design system (99KB of custom properties)
└── app.js                   # Web Simulator logic (190KB)
```

---

## 🛡️ Security Model

Halal OS implements a **defense-in-depth** security model with multiple independent layers:

### Kernel Level
- **Custom LSM Module** (`kernel/lsm_halal.c`) — A Linux Security Module that enforces mandatory access control policies at the kernel level, preventing privilege escalation and unauthorized resource access.
- **Secure Boot Support** — Verified boot chain from UEFI to kernel.

### System Level
- **halalfire** (Rust) — Stateful packet inspection firewall with allowlist-based outbound rules. Blocks all telemetry endpoints by default.
- **halalguard** (Rust + YARA) — Behavioral antivirus engine scanning for malware patterns, ransomware indicators, and suspicious process spawning.
- **halalbox** (Flatpak) — Every application runs in a sandboxed Flatpak container with explicit permission declarations. No app accesses camera, microphone, or location without user consent.

### Network Level
- **DNS-over-HTTPS (DoH)** — All DNS queries encrypted via the Halal Browser's Rust DoH engine, preventing ISP-level snooping.
- **Haram Content Filtering** — Optional DNS-level filtering of adult content and gambling sites (powered by community-maintained blocklist).
- **Tor Integration** — One-click Tor routing for anonymous browsing.

### Application Level
- **Wayland-only** — No legacy X11 support, preventing screen capture and keylogging attacks possible on X.
- **Reproducible Builds** — All packages are built reproducibly, enabling community verification.
- **Signed Packages** — halalpkg verifies GPG signatures on all package installations.

---

## 🔐 Privacy Model

Halal OS treats privacy as an Islamic obligation — protecting the `awrah` (private matters) of its users.

### Core Principles
1. **Zero Telemetry** — No usage data, crash reports, or analytics are collected or transmitted. Ever.
2. **Local-First** — AI, prayer calculations, and Islamic utilities run 100% offline.
3. **Open Auditable** — All privacy claims are verifiable by reading the source code.
4. **Minimal Data Collection** — The OS does not require an account, email, or phone number to function.
5. **User Sovereignty** — You own your data. We have no servers that hold your personal information.

### Privacy Score Dashboard
The **Amanah Privacy Shield** provides a real-time privacy score (0–100) that dynamically updates as you configure:
- Firewall rules active/inactive
- VPN/Tor enabled/disabled
- Microphone/Camera permissions
- DNS-over-HTTPS status
- Sandboxing profile level

---

## 🧠 AI Integration

Halal OS features a fully **local, offline AI engine** — your data never leaves your device.

### Halal Voice Assistant (Sama — سماع)
- **STT Engine**: OpenAI Whisper (running locally via `ai/voice_assistant.py`)
- **LLM Brain**: Gemma 2B or Qwen 1.5B (user-selectable, runs on CPU/GPU)
- **Islamic Knowledge Base**: Pre-trained fine-tuning layer with Quran, Hadith, and Fiqh context
- **Privacy Guarantee**: Zero cloud dependency. No API keys. No subscriptions.

### AI-Powered Features
| Feature | Description |
|---|---|
| **Natural Language File Search** | Ask Hafiz "find my Quran notes from last Ramadan" |
| **Smart Athan Scheduling** | AI adjusts prayer reminders based on user routine |
| **Quran Recitation Feedback** | Tajweed correction assistance (planned) |
| **Arabic OCR** | Scan Arabic text from images locally |
| **Sama Chat** | Ask Islamic questions — answers sourced from verified databases |

---

## 🌐 Browser Strategy

The Halal Browser strategy is built on three pillars:
1. **Privacy by Default** — Block all third-party trackers and ads without user configuration.
2. **Ethical Filtering** — Optional content filtering for haram material.
3. **Performance** — Faster browsing through reduced ad payload and cached DoH responses.

### 🔵 Halal Browser

The **Halal Browser** is a privacy-centric browser built on a Chromium/Firefox engine base with a hardened Rust backend.

**Key Features:**
- **Visual Tab Management** — Tab cards with site previews and security scores
- **Tracker & Ad Counter** — Real-time gauge showing blocked trackers per page
- **Split-Page View** — Two websites side by side (great for Arabic/English Quran comparisons)
- **Secure DoH Engine** (`browser/src/`) — Rust-based encrypted DNS resolver
- **Adblock Engine** — Rust-based high-performance blocklist parser
- **Privacy Score per Site** — Color-coded trust rating for each visited domain
- **Haram Site Alert** — Gentle warning overlay for sites flagged by the community blocklist
- **No Search Telemetry** — Default search engine: DuckDuckGo / SearXNG (self-hostable)

---

## 🎵 Halal Player

**Halal Player** is the media center of Halal OS, curated for Muslim-appropriate content consumption.

**Features:**
- Full Quran audio player with 15+ Qari voices (offline)
- Nasheed (Islamic music) library support
- NO music recommendations algorithm — you choose what you play
- Lyrics/translation display for Quran audio
- Sleep timer with Ayat Al-Kursi as the default shutdown sound
- Podcast support for Islamic lectures and khutbahs

---

## 🏪 Halal Store

**Halal Store** is the curated app marketplace for Halal OS, ensuring every listed application meets Islamic ethical standards.

### Backend (`app-store/`)
- Go-based REST API with Docker support
- App review pipeline requiring community vetting
- Categories: Productivity, Islamic Tools, Privacy, Education, Communication

### Curation Standards
| Criterion | Requirement |
|---|---|
| Privacy | No third-party SDKs that transmit user data |
| Content | No gambling, adult content, or interest (riba) features |
| Open Source | Preference for FOSS applications |
| Arabic Support | Arabic UI strongly encouraged |
| Halal Certification | Community vote + maintainer approval |

---

## ☁️ Halal Cloud

**Halal Cloud** is a self-hostable, end-to-end encrypted cloud sync service for Halal OS users.

### Architecture (`cloud/`)
- **Go-based sync API** — RESTful endpoints for file sync, settings backup
- **Docker Compose** — Easy self-hosting on any VPS or home server
- **E2E Encryption** — All data encrypted with user-controlled keys before upload
- **Islamic Calendar Sync** — Sync prayer times, Islamic dates across devices
- **Quran Progress Sync** — Bookmark your reading position across all your devices
- **Terraform + Kubernetes** (`infrastructure/`) — Production deployment configs for scalable hosting

### Self-Hosting
```bash
git clone https://github.com/ahmedfawzyjr/Halal-OS.git
cd cloud
docker-compose up -d
```

---

## 📸 Screenshots

> **Live Demo:** [https://halal-os.vercel.app](https://halal-os.vercel.app)

The Halal OS Web Simulator provides a fully interactive preview of the desktop environment. Key UI highlights:

- Glassmorphic panels with Forest Green `#2D6A4F` and Gold `#B7950B` accent scale
- Spring-physics cursor with `requestAnimationFrame` smoothing
- Prayer-time adaptive wallpapers (6 time-of-day themes)
- Full RTL Arabic layout mode with Amiri typeface

---

## 🚀 Getting Started

### Running the Web Simulator

```bash
# Clone the repository
git clone https://github.com/ahmedfawzyjr/Halal-OS.git
cd Halal-OS

# Option 1: Python HTTP server (recommended)
python -m http.server 8888
# Open http://localhost:8888

# Option 2: Node.js
npx serve .
# Open http://localhost:3000
```

### Building Backend Modules

#### Prerequisites
- Rust 1.75+ (`rustup install stable`)
- Go 1.21+ (`go install`)
- Python 3.11+ (`python --version`)
- Docker & Docker Compose
- GCC (for kernel module compilation)

#### Kernel Module
```bash
cd kernel
make
sudo insmod lsm_halal.ko
```

#### Security Daemons (Rust)
```bash
cd security
cargo build --release
./target/release/halalfire
```

#### Browser Engine (Rust)
```bash
cd browser
cargo build --release
./target/release/halaladblock
```

#### Cloud Sync (Go)
```bash
cd cloud
go build -o halalcloud main.go
./halalcloud
# Or with Docker:
docker-compose up -d
```

#### AI Voice Assistant (Python)
```bash
cd ai
pip install openai-whisper torch transformers
python voice_assistant.py
```

---

## 🗺️ Roadmap

### Phase 1 — Foundation (Current) ✅
- [x] Web Simulator (Full UI/UX Desktop Experience)
- [x] Islamic Native Suite (Athan, Quran, Qibla, Zakat)
- [x] Kernel LSM Module (C)
- [x] Security Daemons (Rust — halalfire, halalguard)
- [x] Browser Engine Prototypes (Rust — DoH, adblock)
- [x] Cloud API (Go)
- [x] AI Voice Engine (Python — Whisper)
- [x] Halal Store API (Go)

### Phase 2 — Bootable Alpha (Q3 2026) 🔄
- [ ] Debian base image integration
- [ ] Bootable ISO v0.1 Alpha
- [ ] Wayland compositor (halaldm)
- [ ] GTK4 native app ports of Islamic Suite
- [ ] Halal Browser v0.1 (Chromium-based)
- [ ] halalpkg package manager integration
- [ ] Community blocklist infrastructure

### Phase 3 — Beta Release (Q1 2027) 📋
- [ ] ISO v0.5 Beta with installer wizard
- [ ] Halal Store public launch
- [ ] Halal Cloud self-hosting documentation
- [ ] Sama AI assistant v1.0 (offline Gemma 2B)
- [ ] Full Arabic localization (system-wide)
- [ ] 20+ languages supported

### Phase 4 — Stable Release v1.0 (Q4 2027) 🎯
- [ ] Stable LTS ISO release
- [ ] Security audit by third-party firm
- [ ] Linux Foundation membership application
- [ ] Community governance board established
- [ ] 50+ native Halal Store apps

### Long-Term Vision (2028+) 🌙
- [ ] Mobile port (Halal OS Mobile — ARM)
- [ ] Halal OS Embedded (IoT — Smart Speaker)
- [ ] Halal AI Cloud (privacy-certified managed hosting)
- [ ] University partnerships for Islamic tech curriculum
- [ ] Global Muslim community hubs in 50 countries

---

## 🌍 Community

We are building more than software — we are building an **Ummah of developers**.

| Platform | Link | Purpose |
|---|---|---|
| 💬 **Discord** | [discord.gg/halalos](https://discord.gg/halalos) | Real-time chat, help, collaboration |
| 🗣️ **Discussions** | [GitHub Discussions](https://github.com/ahmedfawzyjr/Halal-OS/discussions) | Ideas, announcements, Q&A |
| 🐛 **Issues** | [GitHub Issues](https://github.com/ahmedfawzyjr/Halal-OS/issues) | Bug reports, feature requests |
| 🐦 **Twitter/X** | [@HalalOS](https://twitter.com/HalalOS) | Updates and announcements |
| 📺 **YouTube** | [Halal OS Channel](https://youtube.com/@HalalOS) | Demos and tutorials |

### GitHub Discussions Categories
- 📣 **Announcements** — Official releases and news
- 💡 **Ideas** — Feature proposals and brainstorming
- 🙏 **Help & Support** — Get help from the community
- 🕌 **Islamic Guidance** — Scholarly input on features
- 🔐 **Security & Privacy** — Responsible disclosure discussions
- 🌐 **Translations** — Localization coordination
- 🎨 **Design** — UI/UX feedback and proposals
- 🏗️ **Architecture** — Deep technical design discussions

---

## 🤝 Contributing

**We warmly welcome every Muslim and friend of the Muslim community** to contribute to Halal OS.

Whether you write code, design interfaces, translate text, write documentation, or simply report bugs — **every contribution is an act of sadaqah jariyah** (ongoing charity).

### Quick Start for Contributors

```bash
# 1. Fork the repo on GitHub
# 2. Clone your fork
git clone https://github.com/YOUR_USERNAME/Halal-OS.git

# 3. Create a branch
git checkout -b feature/my-islamic-feature

# 4. Make your changes and commit
git commit -m "feat: add hijri date widget to taskbar"

# 5. Push and open a Pull Request
git push origin feature/my-islamic-feature
```

### Where to Start
- 🟣 [**Good First Issues**](https://github.com/ahmedfawzyjr/Halal-OS/issues?q=is%3Aopen+label%3A%22good+first+issue%22) — Perfect for new contributors
- 🔵 [**Help Wanted**](https://github.com/ahmedfawzyjr/Halal-OS/issues?q=is%3Aopen+label%3A%22help+wanted%22) — We actively need your help here
- 🎃 [**Hacktoberfest**](https://github.com/ahmedfawzyjr/Halal-OS/issues?q=is%3Aopen+label%3Ahacktoberfest) — Participating in October!

👉 Read the full guide: **[CONTRIBUTING.md](CONTRIBUTING.md)**

### 🦈 GitHub Pull Shark Badge Generator

This repository includes a GitHub Actions workflow to help you quickly earn the **GitHub Pull Shark** achievement badge!

To run it:
1. Navigate to the **Actions** tab of your repository on GitHub.
2. Select the **Pull Shark Badge Generator** workflow from the sidebar.
3. Click **Run workflow**, set the number of Pull Requests you want to create and merge (typically `2` for Level 1, `16` for Bronze, etc.), and click the run button.

> [!NOTE]
> Ensure that your repository's actions permissions allow workflows to create/approve pull requests (under **Settings > Actions > General > Workflow permissions**, select **Read and write permissions** and check **Allow GitHub Actions to create and approve pull requests**).

---

## 🏛️ Governance

Halal OS is governed as an **open, community-led project** with transparent decision-making.

- **Maintainers** handle day-to-day reviews and merges
- **Core Contributors** (3+ merged PRs) gain voting rights on significant decisions
- **Islamic Advisory Panel** — A board of scholars provides guidance on feature compliance with Islamic ethics
- **RFC Process** — Major architectural changes go through a public Request for Comments process

👉 Full governance model: **[GOVERNANCE.md](GOVERNANCE.md)**

---

## ❓ Frequently Asked Questions

<details>
<summary><strong>Is Halal OS a real operating system or just a demo?</strong></summary>

Halal OS currently exists as two layers:
1. **Web Simulator** — A fully interactive browser-based demo of the desktop experience (100% complete)
2. **Backend Blueprints** — Real production-grade Rust, Go, C, and Python modules that form the foundation of the actual OS

We are actively working on integrating these into a bootable ISO. See the [Roadmap](#-roadmap) for timeline.
</details>

<details>
<summary><strong>What Linux distribution is Halal OS based on?</strong></summary>

Halal OS is designed to be built atop **Debian Stable** (the same base as Ubuntu, Linux Mint, and many other popular distributions). This choice ensures maximum hardware compatibility, a massive software ecosystem, and long-term security support.
</details>

<details>
<summary><strong>Is Halal OS only for Muslims?</strong></summary>

No! While Halal OS is designed with Muslim values at its core, **anyone who values privacy, open-source software, and ethical computing** is welcome. The Islamic suite is optional. The privacy and security features benefit everyone.
</details>

<details>
<summary><strong>Can I contribute if I don't know Arabic?</strong></summary>

Absolutely. The majority of contributions — code, design, documentation, testing — are done in English. Arabic support is a feature we build together.
</details>

<details>
<summary><strong>Is the AI assistant halal? Does it access the internet?</strong></summary>

The AI assistant (Sama) runs **100% locally** using open-weight models (Gemma, Qwen). No data leaves your device. No internet connection is required. The Islamic knowledge base used for fine-tuning is sourced from verified, scholarly-approved sources.
</details>

<details>
<summary><strong>When will the bootable ISO be available?</strong></summary>

We are targeting an **Alpha ISO in Q3 2026**. Follow our [GitHub Discussions](https://github.com/ahmedfawzyjr/Halal-OS/discussions) and [Discord](https://discord.gg/halalos) for updates.
</details>

<details>
<summary><strong>How is this different from other Linux distributions?</strong></summary>

No other distribution has:
- A built-in Islamic Native Suite (Athan, Quran, Qibla, Zakat)
- A custom LSM kernel module for Islamic-ethical access control
- A privacy-first Halal Browser with Rust-based DoH
- A 100% local AI assistant with Islamic knowledge
- Full RTL Arabic layout support at the OS level
- A community governed by Islamic values of shura (consultation)
</details>

<details>
<summary><strong>How do I report a security vulnerability?</strong></summary>

Please do NOT report security vulnerabilities in public GitHub issues. Follow our responsible disclosure process described in [SECURITY.md](SECURITY.md).
</details>

---

## ⚖️ License

Halal OS is distributed under the **MIT License**. See [LICENSE](LICENSE) for full text.

---

## 🙏 Acknowledgments

- The global Muslim open-source developer community
- The Debian Project — for building the foundation we stand upon
- The Rust, Go, and Python communities — for the tools we use
- All contributors, translators, and issue reporters
- Every person who starred ⭐ this repository — you fuel our motivation

---

<div align="center">

**بارك الله فيكم**
*May Allah bless you all*

<br/>

*"And cooperate in righteousness and piety, but do not cooperate in sin and aggression."*
— **Surah Al-Ma'idah (5:2)**

<br/>

Made with ❤️ and إيمان (Iman — faith) by the Halal OS Community

[![Star this repo](https://img.shields.io/github/stars/ahmedfawzyjr/Halal-OS?style=social)](https://github.com/ahmedfawzyjr/Halal-OS)

</div>
