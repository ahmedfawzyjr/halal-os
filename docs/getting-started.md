# Getting Started

## Prerequisites
- Node.js 18+
- Python 3.11+
- Go 1.22+ (for `cloud/` and `app-store/`)
- Rust stable toolchain (for `browser/`, `display-manager/`, `security/`, `filesystems/`, `package-manager/`)

## Run Services Locally

```bash
# Web desktop shell (http://127.0.0.1:3000)
node desktop-shell.js --port 3000

# Amina AI Engine (http://127.0.0.1:8088)
python ai/local_engine.py --serve --port 8088

# Halal Cloud E2EE (http://127.0.0.1:8082)
cd cloud && go run .

# Halal App Store (http://127.0.0.1:8080)
cd app-store && go run .
```

## Run Verification Suites

```bash
node tests/integration.test.js
node tests/iso_pipeline.test.js
node tests/tauri_and_ui.test.js
node tests/e2e_live.test.js
python -m unittest discover -s islamic -v
python -m unittest discover -s ai -v
python -m unittest discover -s security -v
```
