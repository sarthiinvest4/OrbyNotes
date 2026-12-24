# OrbyNotes Cryptographic Specification v1

## Primitives (Maintained Libraries Only)
- **Key Derivation:** Argon2id (`m = 65536 KiB`, `t = 3`, `p = 1`, `32-byte` output) with CSPRNG 16-byte salt.
- **Authenticated Encryption (AEAD):** `XChaCha20-Poly1305` (256-bit key, 24-byte random CSPRNG nonce per encryption, 16-byte Poly1305 tag).
- **Associated Authenticated Data (AAD):** Bound to `orbynotes:v1:{entity_type}:{entity_id}:{lamport_clock}:{device_id}` to prevent cross-entity ciphertext substitution or replay.
- **Attachment Chunking:** Large vault files and recordings split into fixed encrypted chunks (`<= 1 MiB`), each encrypted with a unique random 24-byte nonce and verified with SHA-256.

## Key Separation
1. **Sync Account Auth Token (`Bearer` / `Refresh`)** — authenticates transport requests to the sync server; stored in OS secure storage (`Windows Credential Manager` / `Android Keystore via flutter_secure_storage`).
2. **Master Encryption Key (`MK`, 256-bit)** — protects all synced notes, tasks, finance records, and vault files; **never sent to the sync server**.
3. **Recovery Key (`256-bit` Base32/Hex phrase)** — wraps `MK` locally into an encrypted recovery envelope so users can restore access after device loss.
