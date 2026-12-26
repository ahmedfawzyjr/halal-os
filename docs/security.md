# Security Model

## Implemented Cryptographic Controls
- **Passwords (`cloud/`, `display-manager/`)**: Salted PBKDF2-HMAC-SHA256 (`100,000` iterations, 16-byte CSPRNG salt, constant-time comparison). No hardcoded passwords remain.
- **Sessions (`cloud/`)**: HS256 JWT with CSPRNG server secret, expiration check, and JTI revocation map. Previous `halal_dev_master_key` backdoor is completely removed.
- **Encrypted Storage (`cloud/`, `filesystems/`)**: AES-256-GCM authenticated encryption with fresh 96-bit random nonces per object and SHA-256 Merkle integrity root (`halalfs`).
- **Software Supply Chain (`app-store/`, `package-manager/`)**: Ed25519 digital signatures + SHA-256 digest checks on manifests and `.hpkg` archives.
- **Fail-Closed Biometrics (`display-manager/`)**: Cosine similarity (`>= 0.90`) against enrolled 128-d embedding; rejects unenrolled or low-similarity probes.
- **Scanning & Filtering (`security/`, `browser/`)**: Real YARA rule parsing, SHA-256 integrity manifests, and loopback HTTP filtering proxy returning HTTP `403`.

## Honest Operational Limits
- Live `nftables` kernel rule application requires Linux + root + `nft`.
- `kernel/lsm_halal.c` requires a Linux kernel build tree to compile `.ko`.
- Production deployments should still undergo an independent external security audit and terminate TLS via a reverse proxy.
