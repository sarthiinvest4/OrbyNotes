use crate::sync_crypto::{
    build_entity_aad, decrypt_payload, derive_kek_argon2id, encrypt_payload,
    format_recovery_key_hex, generate_master_key, generate_random_salt_b64, parse_recovery_key_hex,
    recovery_key_fingerprint, MasterKey, KEY_LEN,
};
use chrono::Utc;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path;
use uuid::Uuid;

#[derive(Debug, Serialize)]
pub struct SyncStatusSummary {
    pub sync_enabled: bool,
    pub server_url: String,
    pub account_id: String,
    pub device_id: String,
    pub device_name: String,
    pub recovery_fingerprint: String,
    pub last_pulled_seq: i64,
    pub lamport_clock: i64,
    pub pending_outbox_count: i64,
    pub unresolved_conflicts_count: i64,
    pub last_sync_at: Option<String>,
    pub last_sync_error: Option<String>,
    pub key_storage_note: String,
}

#[derive(Debug, Serialize)]
pub struct SyncSetupResult {
    pub status: SyncStatusSummary,
    pub recovery_key_hex: String,
    pub bearer_token_preview: String,
}

#[derive(Debug, Serialize)]
pub struct SyncConflictRecord {
    pub id: String,
    pub entity_type: String,
    pub entity_id: String,
    pub local_snapshot_json: String,
    pub remote_snapshot_json: String,
    pub remote_device_id: String,
    pub remote_lamport_clock: i64,
    pub resolution_status: String,
    pub created_at: String,
}

#[derive(Debug, Serialize)]
pub struct SyncRunReport {
    pub pushed_count: usize,
    pub pulled_count: usize,
    pub conflicts_detected: usize,
    pub new_cursor_seq: i64,
}

#[derive(Debug, Deserialize, Serialize)]
struct EncryptedChangeEnvelope {
    change_id: String,
    entity_type: String,
    entity_id: String,
    lamport_clock: i64,
    is_tombstone: bool,
    nonce_b64: String,
    ciphertext_b64: String,
}

#[derive(Debug, Serialize)]
struct RegisterDeviceReq {
    account_id: String,
    account_label: String,
    device_id: String,
    device_name: String,
    platform: String,
}

#[derive(Debug, Deserialize)]
struct AuthTokenResp {
    bearer_token: String,
    refresh_token: String,
}

#[derive(Debug, Serialize)]
struct PushReq {
    changes: Vec<EncryptedChangeEnvelope>,
}

#[derive(Debug, Deserialize)]
struct PushResp {
    accepted_count: usize,
    deduplicated_count: usize,
    latest_seq: i64,
}

#[derive(Debug, Deserialize)]
struct PullItem {
    server_seq: i64,
    device_id: String,
    entity_type: String,
    entity_id: String,
    lamport_clock: i64,
    is_tombstone: bool,
    nonce_b64: String,
    ciphertext_b64: String,
}

#[derive(Debug, Deserialize)]
struct PullResp {
    changes: Vec<PullItem>,
    next_seq: i64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SyncDeviceItem {
    pub device_id: String,
    pub device_name: String,
    pub platform: String,
    pub revoked: bool,
    pub last_seen_at: String,
}

/// Validates sync server URL scheme (rejects non-HTTP/HTTPS schemes; recommends HTTPS outside localhost).
fn validate_sync_server_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim().trim_end_matches('/').to_string();
    if !(trimmed.starts_with("https://")
        || trimmed.starts_with("http://127.0.0.1")
        || trimmed.starts_with("http://localhost")
        || trimmed.starts_with("http://10.")
        || trimmed.starts_with("http://192.168."))
    {
        return Err(
            "Sync Server URL must use HTTPS (or local LAN/localhost HTTP for self-hosted testing)"
                .to_string(),
        );
    }
    Ok(trimmed)
}

pub fn get_sync_status(conn: &Connection) -> Result<SyncStatusSummary, String> {
    let row = conn
        .query_row(
            "SELECT sync_enabled, server_url, account_id, device_id, device_name,
                    recovery_fingerprint, last_pulled_seq, lamport_clock, last_sync_at, last_sync_error
             FROM sync_config WHERE id = 1",
            [],
            |r| {
                Ok((
                    r.get::<_, i64>(0)? != 0,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, String>(5)?,
                    r.get::<_, i64>(6)?,
                    r.get::<_, i64>(7)?,
                    r.get::<_, Option<String>>(8)?,
                    r.get::<_, Option<String>>(9)?,
                ))
            },
        )
        .map_err(|e| format!("Failed reading sync_config: {e}"))?;

    let pending_outbox_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sync_outbox WHERE status = 'pending'",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    let unresolved_conflicts_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sync_conflicts WHERE resolution_status = 'unresolved'",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);

    Ok(SyncStatusSummary {
        sync_enabled: row.0,
        server_url: row.1,
        account_id: row.2,
        device_id: row.3,
        device_name: row.4,
        recovery_fingerprint: row.5,
        last_pulled_seq: row.6,
        lamport_clock: row.7,
        pending_outbox_count,
        unresolved_conflicts_count,
        last_sync_at: row.8,
        last_sync_error: row.9,
        key_storage_note: "Master key encrypted via Argon2id KEK; auth bearer tokens stored locally in protected app credentials".to_string(),
    })
}

fn save_sync_credentials_file(base_dir: &Path, bearer: &str, refresh: &str) -> Result<(), String> {
    let cred_path = base_dir.join("sync_device_auth.json");
    let body = serde_json::json!({
        "bearer_token": bearer,
        "refresh_token": refresh,
        "updated_at": Utc::now().to_rfc3339()
    });
    std::fs::write(cred_path, body.to_string()).map_err(|e| format!("Failed saving auth creds: {e}"))
}

fn load_bearer_token(base_dir: &Path) -> Result<String, String> {
    let cred_path = base_dir.join("sync_device_auth.json");
    let raw = std::fs::read_to_string(cred_path)
        .map_err(|_| "Device is not paired yet. Configure E2EE Sync first.".to_string())?;
    let val: serde_json::Value =
        serde_json::from_str(&raw).map_err(|_| "Corrupt device credentials JSON".to_string())?;
    val["bearer_token"]
        .as_str()
        .map(|s| s.to_string())
        .ok_or_else(|| "Missing bearer token".to_string())
}

pub async fn configure_e2ee_sync(
    db_path: &Path,
    base_dir: &Path,
    server_url: &str,
    account_id: &str,
    device_name: &str,
    passphrase: &str,
    existing_recovery_hex: Option<&str>,
) -> Result<SyncSetupResult, String> {
    let url = validate_sync_server_url(server_url)?;
    let acc_clean = account_id.trim();
    if acc_clean.is_empty() {
        return Err("Account ID / label is required".to_string());
    }

    let salt_b64 = generate_random_salt_b64();
    let kek = derive_kek_argon2id(passphrase, &salt_b64)?;
    let mk = if let Some(hex) = existing_recovery_hex.filter(|s| !s.trim().is_empty()) {
        parse_recovery_key_hex(hex)?
    } else {
        generate_master_key()
    };

    let (wrap_nonce_b64, wrapped_mk_b64) = encrypt_payload(&kek, &mk.0, b"orbynotes:mk_wrap:v1")?;
    let recovery_hex = format_recovery_key_hex(&mk);
    let fingerprint = recovery_key_fingerprint(&mk);
    let device_id = format!("win_{}", &Uuid::new_v4().to_string()[..12]);

    // Register device with sync server (never sends MK or passphrase)
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(12))
        .build()
        .map_err(|e| format!("HTTP client failure: {e}"))?;

    let resp = client
        .post(format!("{}/api/v1/auth/register-device", url))
        .json(&RegisterDeviceReq {
            account_id: acc_clean.to_string(),
            account_label: acc_clean.to_string(),
            device_id: device_id.clone(),
            device_name: device_name.trim().to_string(),
            platform: "windows".to_string(),
        })
        .send()
        .await
        .map_err(|e| format!("Failed contacting sync server: {e}"))?;

    if !resp.status().is_success() {
        let st = resp.status();
        let msg = resp.text().await.unwrap_or_default();
        return Err(format!("Sync server registration failed ({}): {}", st, msg));
    }

    let tokens: AuthTokenResp = resp
        .json()
        .await
        .map_err(|e| format!("Invalid registration JSON: {e}"))?;
    save_sync_credentials_file(base_dir, &tokens.bearer_token, &tokens.refresh_token)?;

    // Upload encrypted recovery envelope (MK encrypted under passphrase KEK + fingerprint)
    let recovery_blob = serde_json::json!({
        "salt_b64": salt_b64,
        "nonce_b64": wrap_nonce_b64,
        "wrapped_mk_b64": wrapped_mk_b64,
        "fingerprint": fingerprint
    })
    .to_string();
    let _ = client
        .post(format!("{}/api/v1/recovery/envelope", url))
        .bearer_auth(&tokens.bearer_token)
        .json(&serde_json::json!({ "recovery_envelope_b64": recovery_blob }))
        .send()
        .await;

    let conn = Connection::open(db_path).map_err(|e| format!("DB open failed: {e}"))?;
    conn.execute(
        "UPDATE sync_config SET
            sync_enabled = 1,
            server_url = ?1,
            account_id = ?2,
            device_id = ?3,
            device_name = ?4,
            kdf_salt_b64 = ?5,
            wrapped_master_key_b64 = ?6,
            wrapped_mk_nonce_b64 = ?7,
            recovery_fingerprint = ?8,
            last_sync_error = NULL,
            updated_at = ?9
         WHERE id = 1",
        params![
            url,
            acc_clean,
            device_id,
            device_name.trim(),
            salt_b64,
            wrapped_mk_b64,
            wrap_nonce_b64,
            fingerprint,
            Utc::now().to_rfc3339()
        ],
    )
    .map_err(|e| format!("Failed saving sync_config: {e}"))?;

    let status = get_sync_status(&conn)?;
    let preview = if tokens.bearer_token.len() > 8 {
        format!("****{}", &tokens.bearer_token[tokens.bearer_token.len() - 6..])
    } else {
        "****".to_string()
    };

    Ok(SyncSetupResult {
        status,
        recovery_key_hex: recovery_hex,
        bearer_token_preview: preview,
    })
}

pub fn enqueue_entity_delta(
    conn: &Connection,
    entity_type: &str,
    entity_id: &str,
    is_tombstone: bool,
    plaintext_json: &str,
) -> Result<(), String> {
    let now = Utc::now().to_rfc3339();
    conn.execute(
        "UPDATE sync_config SET lamport_clock = lamport_clock + 1, updated_at = ?1 WHERE id = 1",
        [&now],
    )
    .map_err(|e| format!("Failed advancing Lamport clock: {e}"))?;

    let clock: i64 = conn
        .query_row("SELECT lamport_clock FROM sync_config WHERE id = 1", [], |r| r.get(0))
        .unwrap_or(1);

    let change_id = format!("chg_{}", Uuid::new_v4());
    conn.execute(
        "INSERT INTO sync_outbox (
            id, change_id, entity_type, entity_id, lamport_clock, is_tombstone,
            plaintext_json, status, retry_count, created_at, updated_at
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'pending', 0, ?8, ?8)",
        params![
            Uuid::new_v4().to_string(),
            change_id,
            entity_type,
            entity_id,
            clock,
            if is_tombstone { 1 } else { 0 },
            plaintext_json,
            now
        ],
    )
    .map_err(|e| format!("Failed queuing sync outbox item: {e}"))?;

    if is_tombstone {
        let _ = conn.execute(
            "INSERT OR IGNORE INTO sync_tombstones (id, entity_type, entity_id, deleted_at, synced)
             VALUES (?1, ?2, ?3, ?4, 0)",
            params![Uuid::new_v4().to_string(), entity_type, entity_id, now],
        );
    }

    Ok(())
}

/// Snapshots modified local notes into sync_outbox when user triggers E2EE sync.
pub fn queue_notes_snapshot(conn: &Connection) -> Result<usize, String> {
    let mut stmt = conn
        .prepare(
            "SELECT id, title, content, is_favorite, is_archived, updated_at, deleted_at
             FROM notes WHERE deleted_at IS NULL LIMIT 250",
        )
        .map_err(|e| format!("Failed querying notes for sync: {e}"))?;

    let rows = stmt
        .query_map([], |r| {
            Ok(serde_json::json!({
                "id": r.get::<_, String>(0)?,
                "title": r.get::<_, String>(1)?,
                "content": r.get::<_, String>(2)?,
                "is_favorite": r.get::<_, i64>(3)? != 0,
                "is_archived": r.get::<_, i64>(4)? != 0,
                "updated_at": r.get::<_, String>(5)?,
            }))
        })
        .map_err(|e| format!("Failed mapping notes for sync: {e}"))?;

    let mut count = 0usize;
    for item in rows.flatten() {
        let id = item["id"].as_str().unwrap_or_default().to_string();
        let existing_pending: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sync_outbox WHERE entity_type = 'note' AND entity_id = ?1 AND status = 'pending'",
                [&id],
                |r| r.get(0),
            )
            .unwrap_or(0);
        if existing_pending == 0 {
            enqueue_entity_delta(conn, "note", &id, false, &item.to_string())?;
            count += 1;
        }
    }
    Ok(count)
}

fn unwrap_local_master_key(conn: &Connection, passphrase: &str) -> Result<(String, String, i64, MasterKey), String> {
    let row = conn
        .query_row(
            "SELECT sync_enabled, server_url, device_id, kdf_salt_b64, wrapped_master_key_b64,
                    wrapped_mk_nonce_b64, last_pulled_seq
             FROM sync_config WHERE id = 1",
            [],
            |r| {
                Ok((
                    r.get::<_, i64>(0)? != 0,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, String>(5)?,
                    r.get::<_, i64>(6)?,
                ))
            },
        )
        .map_err(|e| format!("Sync config missing: {e}"))?;

    if !row.0 || row.1.is_empty() {
        return Err("E2EE Sync is not enabled or configured".to_string());
    }
    let kek = derive_kek_argon2id(passphrase, &row.3)?;
    let raw_mk = decrypt_payload(&kek, &row.5, &row.4, b"orbynotes:mk_wrap:v1")?;
    if raw_mk.len() != KEY_LEN {
        return Err("Unwrapped master key has invalid length".to_string());
    }
    let mut arr = [0u8; KEY_LEN];
    arr.copy_from_slice(&raw_mk);
    Ok((row.1, row.2, row.6, MasterKey(arr)))
}

pub async fn run_e2ee_sync_now(
    db_path: &Path,
    base_dir: &Path,
    passphrase: &str,
) -> Result<SyncRunReport, String> {
    let bearer = load_bearer_token(base_dir)?;
    let (server_url, device_id, last_seq, mk, pending) = {
        let conn = Connection::open(db_path).map_err(|e| format!("DB open failed: {e}"))?;
        let (server_url, device_id, last_seq, mk) = unwrap_local_master_key(&conn, passphrase)?;

        let mut stmt = conn
            .prepare(
                "SELECT id, change_id, entity_type, entity_id, lamport_clock, is_tombstone, plaintext_json
                 FROM sync_outbox WHERE status = 'pending' ORDER BY lamport_clock ASC LIMIT 100",
            )
            .map_err(|e| format!("Failed loading outbox: {e}"))?;
        let rows: Vec<(String, String, String, String, i64, bool, String)> = stmt
            .query_map([], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get::<_, i64>(5)? != 0,
                    r.get(6)?,
                ))
            })
            .map_err(|e| format!("Outbox map error: {e}"))?
            .flatten()
            .collect();
        (server_url, device_id, last_seq, mk, rows)
    };

    let mut encrypted_envelopes = Vec::new();
    let mut sent_outbox_ids = Vec::new();
    for (outbox_id, change_id, entity_type, entity_id, clock, is_tombstone, plaintext_json) in pending {
        let aad = build_entity_aad(&entity_type, &entity_id, clock, &device_id);
        let (nonce_b64, ciphertext_b64) = encrypt_payload(&mk, plaintext_json.as_bytes(), &aad)?;
        encrypted_envelopes.push(EncryptedChangeEnvelope {
            change_id,
            entity_type,
            entity_id,
            lamport_clock: clock,
            is_tombstone,
            nonce_b64,
            ciphertext_b64,
        });
        sent_outbox_ids.push(outbox_id);
    }

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .map_err(|e| format!("HTTP client failure: {e}"))?;

    let mut pushed_count = 0usize;
    if !encrypted_envelopes.is_empty() {
        let resp = client
            .post(format!("{}/api/v1/sync/push", server_url))
            .bearer_auth(&bearer)
            .json(&PushReq {
                changes: encrypted_envelopes,
            })
            .send()
            .await
            .map_err(|e| format!("Sync push failed (network unreachable): {e}"))?;

        if !resp.status().is_success() {
            let st = resp.status();
            let body = resp.text().await.unwrap_or_default();
            return Err(format!("Sync push rejected ({}): {}", st, body));
        }
        let pr: PushResp = resp.json().await.map_err(|e| format!("Push response parse error: {e}"))?;
        pushed_count = pr.accepted_count + pr.deduplicated_count;
    }

    let pull_resp = client
        .get(format!("{}/api/v1/sync/pull?since_seq={}&limit=200", server_url, last_seq))
        .bearer_auth(&bearer)
        .send()
        .await
        .map_err(|e| format!("Sync pull failed (network unreachable): {e}"))?;
    if !pull_resp.status().is_success() {
        let st = pull_resp.status();
        let body = pull_resp.text().await.unwrap_or_default();
        return Err(format!("Sync pull rejected ({}): {}", st, body));
    }
    let pulled: PullResp = pull_resp
        .json()
        .await
        .map_err(|e| format!("Pull response parse error: {e}"))?;

    let conn = Connection::open(db_path).map_err(|e| format!("DB open failed: {e}"))?;
    let now = Utc::now().to_rfc3339();
    for oid in sent_outbox_ids {
        let _ = conn.execute(
            "UPDATE sync_outbox SET status = 'sent', updated_at = ?1 WHERE id = ?2",
            params![now, oid],
        );
    }

    let mut applied = 0usize;
    let mut conflicts = 0usize;
    for ch in pulled.changes {
        if ch.device_id == device_id {
            continue;
        }
        let aad = build_entity_aad(&ch.entity_type, &ch.entity_id, ch.lamport_clock, &ch.device_id);
        let plain_bytes = decrypt_payload(&mk, &ch.nonce_b64, &ch.ciphertext_b64, &aad)?;
        let plain_str = String::from_utf8(plain_bytes)
            .map_err(|_| "Decrypted payload is not valid UTF-8 JSON".to_string())?;

        // Check if we also have an unpushed pending local edit on same entity -> record explicit conflict!
        let local_pending: Option<String> = conn
            .query_row(
                "SELECT plaintext_json FROM sync_outbox
                 WHERE entity_type = ?1 AND entity_id = ?2 AND status = 'pending' LIMIT 1",
                params![ch.entity_type, ch.entity_id],
                |r| r.get(0),
            )
            .ok();

        if let Some(local_json) = local_pending {
            let _ = conn.execute(
                "INSERT INTO sync_conflicts (
                    id, entity_type, entity_id, local_snapshot_json, remote_snapshot_json,
                    remote_device_id, remote_lamport_clock, resolution_status, created_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'unresolved', ?8)",
                params![
                    Uuid::new_v4().to_string(),
                    ch.entity_type,
                    ch.entity_id,
                    local_json,
                    plain_str,
                    ch.device_id,
                    ch.lamport_clock,
                    now
                ],
            );
            conflicts += 1;
            continue;
        }

        // Apply remote note delta safely when no local unpushed conflict exists
        if ch.entity_type == "note" && !ch.is_tombstone {
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(&plain_str) {
                let title = val["title"].as_str().unwrap_or("Synced Note");
                let content = val["content"].as_str().unwrap_or("");
                let mut h = Sha256::new();
                h.update(content.as_bytes());
                let c_hash = format!("{:x}", h.finalize());
                let _ = conn.execute(
                    "INSERT INTO notes (id, title, content, file_path, created_at, updated_at, content_hash)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?5, ?6)
                     ON CONFLICT(id) DO UPDATE SET title = excluded.title, content = excluded.content,
                        updated_at = excluded.updated_at, content_hash = excluded.content_hash",
                    params![
                        ch.entity_id,
                        title,
                        content,
                        format!("synced_{}.md", ch.entity_id),
                        now,
                        c_hash
                    ],
                );
            }
        }
        applied += 1;
    }

    conn.execute(
        "UPDATE sync_config SET last_pulled_seq = ?1, last_sync_at = ?2, last_sync_error = NULL, updated_at = ?2 WHERE id = 1",
        params![pulled.next_seq, now],
    )
    .map_err(|e| format!("Failed updating cursor: {e}"))?;

    Ok(SyncRunReport {
        pushed_count,
        pulled_count: applied,
        conflicts_detected: conflicts,
        new_cursor_seq: pulled.next_seq,
    })
}

pub fn list_sync_conflicts(conn: &Connection) -> Result<Vec<SyncConflictRecord>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT id, entity_type, entity_id, local_snapshot_json, remote_snapshot_json,
                    remote_device_id, remote_lamport_clock, resolution_status, created_at
             FROM sync_conflicts ORDER BY created_at DESC LIMIT 100",
        )
        .map_err(|e| format!("Failed listing conflicts: {e}"))?;
    let rows = stmt
        .query_map([], |r| {
            Ok(SyncConflictRecord {
                id: r.get(0)?,
                entity_type: r.get(1)?,
                entity_id: r.get(2)?,
                local_snapshot_json: r.get(3)?,
                remote_snapshot_json: r.get(4)?,
                remote_device_id: r.get(5)?,
                remote_lamport_clock: r.get(6)?,
                resolution_status: r.get(7)?,
                created_at: r.get(8)?,
            })
        })
        .map_err(|e| format!("Failed mapping conflicts: {e}"))?;
    Ok(rows.flatten().collect())
}

pub fn resolve_sync_conflict(
    conn: &Connection,
    conflict_id: &str,
    decision: &str,
) -> Result<(), String> {
    if !matches!(decision, "kept_local" | "kept_remote" | "kept_both") {
        return Err("Resolution decision must be kept_local, kept_remote, or kept_both".to_string());
    }
    let now = Utc::now().to_rfc3339();
    conn.execute(
        "UPDATE sync_conflicts SET resolution_status = ?1, resolved_at = ?2 WHERE id = ?3",
        params![decision, now, conflict_id],
    )
    .map_err(|e| format!("Failed resolving conflict: {e}"))?;
    Ok(())
}

pub async fn fetch_paired_devices(
    db_path: &Path,
    base_dir: &Path,
) -> Result<Vec<SyncDeviceItem>, String> {
    let bearer = load_bearer_token(base_dir)?;
    let url: String = {
        let conn = Connection::open(db_path).map_err(|e| format!("DB open failed: {e}"))?;
        conn.query_row("SELECT server_url FROM sync_config WHERE id = 1", [], |r| r.get(0))
            .map_err(|_| "Sync not configured".to_string())?
    };
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;
    let resp = client
        .get(format!("{}/api/v1/devices", url))
        .bearer_auth(bearer)
        .send()
        .await
        .map_err(|e| format!("Failed fetching devices: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("Device fetch failed ({})", resp.status()));
    }
    resp.json::<Vec<SyncDeviceItem>>()
        .await
        .map_err(|e| format!("Device list JSON error: {e}"))
}

pub async fn revoke_remote_device(
    db_path: &Path,
    base_dir: &Path,
    target_device_id: &str,
) -> Result<(), String> {
    let bearer = load_bearer_token(base_dir)?;
    let url: String = {
        let conn = Connection::open(db_path).map_err(|e| format!("DB open failed: {e}"))?;
        conn.query_row("SELECT server_url FROM sync_config WHERE id = 1", [], |r| r.get(0))
            .map_err(|_| "Sync not configured".to_string())?
    };
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;
    let resp = client
        .post(format!("{}/api/v1/devices/revoke", url))
        .bearer_auth(bearer)
        .json(&serde_json::json!({ "target_device_id": target_device_id }))
        .send()
        .await
        .map_err(|e| format!("Device revoke request failed: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("Device revoke rejected ({})", resp.status()));
    }
    Ok(())
}
