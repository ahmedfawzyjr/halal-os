# Halal Cloud API

Base URL `http://127.0.0.1:8082`. Send `Authorization: Bearer <token>` except where marked *public*. Answers are `{"status","message","data"}`. An item you may not see answers 404. `?wait=S` (up to 30) keeps a request open until something changes.

## Account and sign-in
| Endpoint | Purpose |
|---|---|
| `POST /api/v1/auth/register`, `/login` *public* | `username`, `password`, `totp_code`. 10 wrong tries per address or 50 in total lock an account for 15 minutes (429) |
| `GET /api/v1/auth/validate`, `POST /api/v1/auth/logout` | Check or end a session |
| `POST /api/v1/auth/mfa/setup`, `/mfa/verify` | TOTP |
| `POST /api/v1/auth/password` | `password`, `new_password`; ends every other session |
| `POST /api/v1/auth/recovery/codes` | 10 single-use codes, shown once |
| `POST /api/v1/auth/recovery` *public* | `username`, `code`, `new_password`; `disable_mfa` needs a `second_code`. Removes sessions and device keys |
| `GET, POST /api/v1/auth/devices`, `DELETE /devices/{id}` | Ed25519 device keys (`name`, `public_key`, `password`) |
| `POST /api/v1/auth/passwordless/challenge`, `/login` *public* | Sign `sign_payload`, then send `username`, `challenge_id`, `device_id`, `signature`. 2 minutes, one attempt |
| `GET, PATCH /api/v1/profile`; `GET /api/v1/users/{name}` | Own profile; someone else's if their settings allow |
| `POST /api/v1/auth/email/request`, `/email/verify` | 503 with `delivered:false` when no mail server is configured |

## Family and organization accounts
`POST, GET /api/v1/accounts` (`kind`: `family` or `organization`), `GET, DELETE /accounts/{id}`, `POST /accounts/{id}/invitations`, `DELETE /accounts/{id}/invitations/{invite}`, `PUT, DELETE /accounts/{id}/members/{name}` (roles `owner`, `admin`, `member`), `GET /api/v1/invitations`, `POST /invitations/{id}/accept`, `/decline`.

## Single sign-on (OpenID Connect provider)
Discovery: `GET /.well-known/openid-configuration` *public*. Authorization code with PKCE S256, exact redirect URI, RS256 ID tokens. `POST, GET /api/v1/oidc/clients`, `DELETE /oidc/clients/{id}`, `GET /oidc/grants`, `DELETE /oidc/grants/{id}`, `POST /oidc/logout`. There are no refresh tokens, and a restart signs users out of SSO.

## Files
| Endpoint | Purpose |
|---|---|
| `PUT /api/v1/files?path=a/b.txt` | Raw body. `If-Match: "<sha256>"` or `If-None-Match: *` answers 412 instead of overwriting |
| `GET /api/v1/files?prefix=&shared=true` | List own files, or those shared with you |
| `GET /api/v1/files/changes?since=N&wait=S` | Change feed for sync clients |
| `GET, PATCH, DELETE /api/v1/files/{id}` | Details, rename (`path`), delete |
| `GET, PUT /api/v1/files/{id}/content` | Download with Range support, or replace |
| `POST, DELETE /api/v1/files/{id}/shares` | `username` or `account_id`, `permission`: `read` or `write` |
| `POST, GET /api/v1/files/{id}/links`, `DELETE /links/{link}` | Share links: `expires_in` seconds (default 7 days), `password` |
| `GET /api/v1/share/{token}` *public* | Open a link; password in `X-Share-Password` |
| `GET /api/v1/storage/usage` | Use and quota |

Files are stored as 1 MiB chunks, deduplicated within an account and encrypted with a key the server holds. Use `halal-sync` (below) when the server must not be able to read them.

## Documents, bookmarks, vault
- `POST, GET /api/v1/documents`; `GET, PUT, DELETE /documents/{id}`. `PUT` takes `base_revision` with `content` or `edits` (`at`, `delete`, `insert`); an old base answers 409 with the current document. `GET /documents/{id}?after=N&wait=S`, `/revisions`, `/revisions/{n}`; `POST, DELETE /documents/{id}/shares`. The last 200 revisions are kept.
- `GET /api/v1/bookmarks?since=N`, `POST /api/v1/bookmarks/sync` (`changes` with `base_version`; refused ones return under `conflicts`).
- `GET, PUT, DELETE /api/v1/vault` (`base_version`, `blob`, `kdf`), `GET /vault/versions`, `/vault/versions/{n}`. The blob is encrypted by the client; the last 10 versions are kept.

## Sync ledger
`POST /api/v1/sync/push`, `GET /sync/pull`, `GET /sync/versions`, `POST /sync/selective`, `POST /sync/mesh`, `GET /api/v1/search`. `POST /api/v1/storage/backup` and `/restore` cover the caller's own ledger.

## Backups
`POST, GET /api/v1/backups` (`target`: `server`, `local` or `s3`), `GET, DELETE /backups/{id}`, `POST /backups/{id}/restore` (`sections`, `paths`, `delete_extra`), `GET, PUT /backups/schedule` (`enabled`, `interval_minutes`, `target`, `keep`).
A backup holds files, ledger, documents, bookmarks, vault, profile and privacy settings; not messages, chats or credentials. Only content the target lacks is copied. After losing a server: set the same `HALAL_CLOUD_SECRET` and target on a new one, then `POST /backups/import` with the key from `POST /backups/restore-key`.

## Messages and calls
- `POST /api/v1/messages/send`, `GET /messages/inbox`, `GET /messages/{id}/attachments/{file}`. Attachments are ids of your own files.
- `PUT /api/v1/keys`, `GET /api/v1/users/{name}/keys`: public keys for end-to-end encryption.
- `POST, GET /api/v1/chats`, `GET, DELETE /chats/{id}`, `POST /chats/{id}/members`, `DELETE /chats/{id}/members/{name}`, `POST, GET /chats/{id}/messages`, `GET /chats/{id}/attachments/{file}`. A message names the current `key_epoch`; it changes with the membership, and an old one answers 409.
- `POST, GET /api/v1/calls` (`kind`: `voice`, `video`, `screen`; `participants` or `chat_id`), `POST /calls/{id}/join`, `/leave`, `POST, GET /calls/{id}/signals` (`offer`, `answer`, `ice`; `?after=N` acknowledges), `GET /calls/ice-servers`. This is WebRTC signalling only; clients carry the media.
- `GET, POST /api/v1/channels`, `POST /channels/post`: public community channels.
- `GET, POST /api/v1/p2p/peers`, `/p2p/signal`: between one account's own devices.

## Privacy
`GET, PATCH /api/v1/privacy/settings` (`discoverable`, `show_email`, `allow_messages_from`, `allow_shares_from`, `allow_invites_from`: `everyone`, `accounts` or `nobody`; `message_retention_days`; `require_encrypted_sync`), `GET /privacy/data` (what is held and why), `GET /privacy/activity`, `GET /privacy/export` (zip), `POST /privacy/delete-account` (`password`, `confirm`: the username). Deletion also clears external backups, and answers 502 without deleting anything locally if a target cannot be reached.

## Other
`GET /health`, `/metrics`, `/api/v1/status` *public*; `POST /api/v1/pqc/keygen`, `/sign`, `/verify`.

## Settings
| Variable | Meaning |
|---|---|
| `HALAL_CLOUD_SECRET` | At least 16 characters; otherwise generated in the data directory. Losing or changing it makes stored files and backups unreadable |
| `HALAL_CLOUD_ISSUER` | Public URL, needed for SSO from other machines |
| `HALAL_CLOUD_QUOTA_BYTES`, `HALAL_CLOUD_MAX_FILE_BYTES` | Default 5 GiB per user, 10 GiB per file |
| `HALAL_BACKUP_DIR` | Enables target `local` |
| `HALAL_S3_ENDPOINT`, `_REGION`, `_BUCKET`, `_ACCESS_KEY`, `_SECRET_KEY` | Enables target `s3` |
| `HALAL_SMTP_ADDR`, `_FROM`, `_USER`, `_PASSWORD` | Mail; TLS is required unless the server is on this machine |
| `HALAL_STUN_URLS`, `HALAL_TURN_URLS`, `HALAL_TURN_SECRET` | For calls across networks (coturn `use-auth-secret`) |

## `halal-sync`
`go build ./cmd/halal-sync` in `cloud/`. It encrypts file names and contents on the device (`sync DIR`, `watch DIR`) and sends and reads end-to-end encrypted direct messages (`publish-keys`, `send USER TEXT`, `read`, `fingerprint`). Run it without arguments for help.
