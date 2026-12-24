# OrbyNotes Multi-Platform Architecture

## Monorepo Layout
- `src/` + `src-tauri/` — Preserved Windows Desktop flagship application (Phases 0–9, SQLite, FTS5, Ollama, Tesseract, Whisper).
- `apps/mobile/` — Standalone Android Flutter application (offline-first SQLite, 14 MVP workspaces, EN/HI localization, dark/light Material 3 themes, E2EE sync).
- `services/sync-server/` — Self-hosted Rust Axum E2EE zero-knowledge relay server + PostgreSQL persistence.
- `packages/shared-contracts/` — Canonical schema & entity conflict policies across Desktop & Mobile.
- `packages/sync-protocol/` — Delta protocol, cursor semantics, chunk transfer, and tombstone handling.
- `packages/crypto-spec/` — Argon2id + XChaCha20-Poly1305 specification.
- `infrastructure/` — PostgreSQL DDL and `docker-compose.yml`.

## Local-First Principle
Both Windows Desktop and Android Mobile operate **100% offline** with full CRUD against local SQLite databases. Sync runs asynchronously via durable local outbox queues when connectivity is available and enabled by the user.
