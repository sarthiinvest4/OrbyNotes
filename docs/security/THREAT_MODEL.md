# OrbyNotes Security & E2EE Threat Model

## Protected Assets
- Personal notes, study decks, tasks, calendar schedules
- Financial accounts, balances, transaction descriptions, budgets
- Digital Vault identity/insurance/medical files and extracted PII fields

## Threats & Mitigations
1. **Compromised Sync Server or Cloud Storage:** All payloads (`ciphertext_b64`, `nonce_b64`) are encrypted client-side with `XChaCha20-Poly1305` before leaving the device. The sync server sees only opaque bytes and metadata (`entity_type`, `lamport_clock`, `server_seq`) without plaintext titles, amounts, or contents.
2. **Ciphertext Tampering or Cross-Entity Replay:** 16-byte Poly1305 MAC + domain-separated `AAD` binds ciphertext to `entity_type`, `entity_id`, `lamport_clock`, and `device_id`. Any bit flip fails AEAD verification immediately.
3. **Lost or Stolen Device:** Devices can be revoked via `/api/v1/devices/revoke`, blocking future pushes/pulls using that device's auth token.
4. **Metadata & Audit Leakage:** Server logs, audit records, and crash diagnostics strictly forbid plaintext notes, financial amounts, PII, or decryption keys.
5. **Transport Security:** Self-hosted deployment expects HTTPS/TLS termination via reverse proxy (Caddy/Nginx) and enforces bearer token authentication + per-IP rate limiting hooks.
