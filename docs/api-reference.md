# API Reference (v2.1)

## Amina AI Engine (`http://127.0.0.1:8088`)
- `GET /health` — Service health & FTS5 status
- `GET /api/v1/status` — Engine metrics & Khushu mode state
- `POST /api/v1/chat` — NLU + real prayer/Qibla/Zakat/Hijri/RAG
- `POST /api/v1/actions` — `ENABLE_KHUSHU` / `DISABLE_KHUSHU` / `SECURITY_SCAN`
- `GET /api/v1/prayer?city=cairo&method=egyptian&asr=shafi&date=2026-12-26`
- `GET /api/v1/prayer/ics?city=cairo&days=7` — RFC 5545 iCalendar feed
- `GET /api/v1/qibla?city=london`
- `GET /api/v1/hijri?date=2026-12-26`
- `POST /api/v1/zakat` — Shariah Zakat calculator
- `GET /api/v1/quran/search?q=Fatiha`, `GET /api/v1/quran/juz` (30 Juz)
- `GET /api/v1/hadith/search?q=intention` (60 authentic Hadiths across Kutub al-Sittah)
- `GET /api/v1/mosques?lat=30.0444&lon=31.2357&limit=5`
- `GET/POST /api/v1/qada` — SQLite missed-prayer tracker
- `POST /api/v1/summarize` — Extractive TF summarizer (Arabic/English)
- `POST /api/v1/translate` — Offline bilingual glossary translator
- `POST /api/v1/moderate` — Faith-safety & privacy moderation
- `POST /api/v1/code/assist` — Offline security & convention static code analyzer
- `POST /api/v1/email/reply` — Arabic/English smart-reply generator (3 suggestions)
- `POST /api/v1/document/analyze` — Language, keywords, summary & moderation analyzer
- `POST /api/v1/fatwa/guidance` — Classical Fiqh reference router (with mandatory non-Mufti disclaimer)
- `GET /api/v1/models`, `POST /api/v1/models/quantize` — Local model catalog & GGUF RAM calculator
- `GET /api/v1/federated/demo` — Privacy-preserving FedAvg + DP convergence demo
- `POST /api/v1/image/analyze` — Offline dHash, EXIF/GPS leak detection & YCbCr heuristic
- `POST /api/v1/proxy/ollama` — Local Ollama bridge

## Halal Cloud (`http://127.0.0.1:8082`)
- `GET /health`, `GET /metrics` (Prometheus), `GET /api/v1/status`
- `POST /api/v1/auth/register`, `POST /api/v1/auth/login` (enforces TOTP MFA when enabled)
- `POST /api/v1/auth/mfa/setup`, `POST /api/v1/auth/mfa/verify` (RFC 6238 TOTP)
- `GET /api/v1/auth/validate`, `POST /api/v1/auth/logout` (JTI revocation)
- `POST /api/v1/sync/push`, `GET /api/v1/sync/pull`, `GET /api/v1/sync/versions`, `POST /api/v1/sync/selective`, `POST /api/v1/sync/mesh`
- `POST /api/v1/storage/backup`, `POST /api/v1/storage/restore` (gzip + AES-256-GCM + WOTS+ PQC signature)
- `POST /api/v1/pqc/keygen`, `POST /api/v1/pqc/sign`, `POST /api/v1/pqc/verify` (WOTS+ SHA-256 w=16)
- `POST /api/v1/messages/send`, `GET /api/v1/messages/inbox` (E2E encrypted)
- `GET/POST /api/v1/channels`, `POST /api/v1/channels/post` (community channels)
- `GET /api/v1/search?q=...`, `POST/GET /api/v1/p2p/signal`, `POST/GET /api/v1/p2p/peers`

## Halal App Store (`http://127.0.0.1:8080`)
- `GET /health`, `GET /metrics` (Prometheus), `GET /api/v1/categories`
- `GET /api/v1/catalog?category=...&q=...`, `GET /api/v1/search?q=...`
- `GET /api/v1/apps/manifest` (Ed25519-signed + `public_key`)
- `GET /api/v1/apps/{id}`, `GET/POST /api/v1/apps/{id}/reviews`
- `POST /api/v1/install`, `POST /api/v1/uninstall`: answer 202 with a job; poll `GET /api/v1/jobs/{id}` until `state` is `done` or `failed`. Apps come from Debian (apt) or Flathub; 409 when the app is built in or has no source.
- `POST /api/v1/updates/check`
- `POST /api/v1/repos/sync` `{repo_url, public_key}`: reads `<repo_url>/manifest.json` signed with that Ed25519 key
- `POST /api/v1/developer/submit`, `POST /api/v1/packages/parse`, `POST /api/v1/repos/sync`
- `GET/POST /api/v1/family/policy`

## Halal Microservices Hub (`http://127.0.0.1:8084`)
- `GET /health`, `GET /metrics` (Prometheus)
- **`halal-update`**: `GET /api/v1/updates/check` (fetches and verifies the signed release file), `POST /api/v1/updates/apply`, `POST /api/v1/updates/rollback`, `GET /api/v1/updates/status`. Releases are signed offline: see [releasing.md](releasing.md).
  - `apply` and `rollback` need `Authorization: Bearer <token>` (401 otherwise). The token is `HALAL_UPDATE_ADMIN_TOKEN` (at least 32 characters) or, when unset, the one generated in `<data-dir>/updater/admin.token` on first start (mode 0600).
- **`halal-notification`**: `POST /api/v1/notifications/send`, `GET /api/v1/notifications/list?user=...`, `POST /api/v1/notifications/ack`, `GET /api/v1/notifications/stream?user=...` (SSE; `?once=1` snapshot)
- **`halal-telemetry`**: `POST /api/v1/telemetry/consent`, `POST /api/v1/telemetry/event` (403 unless opted in; PII discarded), `GET /api/v1/telemetry/aggregate?epsilon=1.0` (Laplace ε-DP)
- **`halal-ai-gateway`**: `GET /api/v1/ai/models`, `POST /api/v1/ai/route` (token-bucket rate-limited proxy to Amina / Ollama)

## Network exposure of the Go services (store, cloud, microservices)
- They listen on `127.0.0.1` only. Set `HALAL_BIND_ADDR` (for example `0.0.0.0`) to accept other machines; the Docker images set it, and `cloud/docker-compose.yml` publishes the ports on the host's loopback.
- Browser requests are accepted only from pages on `localhost`/`127.0.0.1` and the Tauri shell; any other `Origin` gets 403. Add origins, comma separated, with `HALAL_ALLOWED_ORIGINS=https://shell.example.org`.
- `cloud/docker-compose.yml` also keeps PostgreSQL and Keycloak on loopback, and does not start until `HALAL_DB_PASSWORD` and `KEYCLOAK_ADMIN_PASSWORD` are set in `cloud/.env` (template: `cloud/.env.example`). PostgreSQL reads its password only when the `pgdata` volume is first created: if you already ran it with the old default, change it with `ALTER USER halalos_admin PASSWORD '...'`.
