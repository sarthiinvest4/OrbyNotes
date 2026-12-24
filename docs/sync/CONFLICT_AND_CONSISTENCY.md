# Conflict Resolution & Consistency Model

## Lamport Clocks & Outbox Queue
Every local create/update/delete writes the SQLite row first and appends a pending entry to `sync_outbox` inside the same local transaction boundary where possible, carrying an incrementing `lamport_clock`.

## Deterministic Per-Entity Policies
- **Notes & Vault Documents (`version_vector_preserve_conflict_copy`):** Concurrent edits from two offline devices never silently overwrite each other. Both revisions are preserved locally (`sync_conflicts` entry + optional conflict copy) for explicit user review.
- **Tasks & Calendar (`field_lww_hlc`):** Non-overlapping field edits reconcile cleanly via timestamp ordering; same-field conflicts are surfaced in Sync Center.
- **Financial Accounts (`manual_review_on_divergence`):** Never silently overwrite balances or delete historical transactions. Concurrent edits flag manual conflict resolution.
- **Spaced Repetition (`srs_monotonic_merge`):** Preserves highest `reps` and latest `last_reviewed_at` so study progress is never rolled back.
- **Deletions (`tombstones`):** Deletions emit `is_tombstone = true` records so offline replicas propagate deletions consistently.
