# OrbyNotes Sync Protocol v1

## Overview
OrbyNotes uses an **offline-first, idempotent, delta-based End-to-End Encrypted (E2EE) sync protocol** linking:
- Windows Desktop (`Tauri 2 + Rust + SQLite`)
- Android Mobile (`Flutter + Dart + SQLite`)
- Self-hosted Sync Server (`Rust Axum + PostgreSQL`)

## Endpoints
- `POST /api/v1/auth/register-device` — registers device identity and issues rotating bearer/refresh credentials.
- `POST /api/v1/auth/rotate-token` — exchanges valid refresh token for a rotated access/refresh pair.
- `POST /api/v1/devices/revoke` — permanently revokes a compromised or retired device.
- `POST /api/v1/sync/push` — uploads ordered encrypted `EncryptedChangeEnvelope` records using `change_id` idempotency keys.
- `GET /api/v1/sync/pull?since_seq=<n>&limit=<k>` — fetches encrypted deltas strictly after cursor `since_seq`.
- `POST /api/v1/attachments/chunk` & `GET /api/v1/attachments/chunk/:hash/:idx` — encrypted chunked binary upload/download (verified via SHA-256 of ciphertext).
- `POST /api/v1/recovery/envelope` & `GET /api/v1/recovery/envelope` — stores/retrieves user-encrypted recovery blob (zero plaintext key leakage).

## Guarantees
1. **Idempotent Retries:** Re-sending the same `(account_id, change_id)` returns the existing server sequence without duplicating data.
2. **Causal Ordering & Tombstones:** Soft deletes emit `is_tombstone = true` records so offline devices remove stale items safely without resurrecting deleted rows.
3. **Conflict Safety:** Server never merges plaintext fields; conflicting concurrent writes are flagged locally in `sync_conflicts` so users inspect and resolve them without data loss.
