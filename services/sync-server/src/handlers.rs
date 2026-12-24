use crate::models::{
    AttachmentChunkDto, AuthTokenResponse, DeviceSummary, PullChangeItem, PullChangesResponse,
    PullQuery, PushChangesRequest, PushChangesResponse, RecoveryEnvelopePayload,
    RegisterDeviceRequest, RevokeDeviceRequest, RotateTokenRequest, UploadChunkRequest,
};
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use rand::RngCore;
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Instant;

pub struct AppState {
    pub pool: PgPool,
    pub rate_limit_per_min: u32,
    pub rate_buckets: Mutex<HashMap<String, (Instant, u32)>>,
}

pub fn sha256_hex(input: &str) -> String {
    let mut h = Sha256::new();
    h.update(input.as_bytes());
    format!("{:x}", h.finalize())
}

fn generate_secret_token() -> String {
    let mut bytes = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut bytes);
    bytes.iter().map(|b| format!("{:02x}", b)).collect()
}

fn check_rate_limit(state: &AppState, key: &str) -> Result<(), (StatusCode, String)> {
    let mut guard = state
        .rate_buckets
        .lock()
        .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Rate limiter mutex failure".to_string()))?;
    let now = Instant::now();
    let entry = guard.entry(key.to_string()).or_insert((now, 0));
    if now.duration_since(entry.0).as_secs() >= 60 {
        *entry = (now, 1);
        return Ok(());
    }
    entry.1 += 1;
    if entry.1 > state.rate_limit_per_min {
        return Err((StatusCode::TOO_MANY_REQUESTS, "Rate limit exceeded".to_string()));
    }
    Ok(())
}

async fn authenticate_device(
    state: &AppState,
    headers: &HeaderMap,
) -> Result<(String, String), (StatusCode, String)> {
    let raw = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .ok_or((StatusCode::UNAUTHORIZED, "Missing Bearer token".to_string()))?;

    let token_hash = sha256_hex(raw);
    check_rate_limit(state, &token_hash)?;

    let row: Option<(String, String, bool)> = sqlx::query_as(
        "SELECT account_id, device_id, (revoked_at IS NOT NULL) FROM sync_devices WHERE bearer_token_hash = $1",
    )
    .bind(&token_hash)
    .fetch_optional(&state.pool)
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    match row {
        Some((account_id, device_id, revoked)) => {
            if revoked {
                return Err((StatusCode::FORBIDDEN, "Device has been revoked".to_string()));
            }
            let _ = sqlx::query("UPDATE sync_devices SET last_seen_at = NOW() WHERE device_id = $1")
                .bind(&device_id)
                .execute(&state.pool)
                .await;
            Ok((account_id, device_id))
        }
        None => Err((StatusCode::UNAUTHORIZED, "Invalid token".to_string())),
    }
}

pub async fn health() -> &'static str {
    "orbynotes-sync-server ok"
}

pub async fn register_device(
    State(state): State<std::sync::Arc<AppState>>,
    Json(req): Json<RegisterDeviceRequest>,
) -> Result<Json<AuthTokenResponse>, (StatusCode, String)> {
    check_rate_limit(&state, &req.account_id)?;
    if !matches!(req.platform.as_str(), "windows" | "android" | "linux" | "macos") {
        return Err((StatusCode::BAD_REQUEST, "Unsupported platform".to_string()));
    }

    let bearer = generate_secret_token();
    let refresh = generate_secret_token();
    let bearer_hash = sha256_hex(&bearer);
    let refresh_hash = sha256_hex(&refresh);

    sqlx::query(
        "INSERT INTO sync_accounts (account_id, account_label) VALUES ($1, $2) ON CONFLICT (account_id) DO NOTHING",
    )
    .bind(&req.account_id)
    .bind(&req.account_label)
    .execute(&state.pool)
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    sqlx::query(
        "INSERT INTO sync_devices (device_id, account_id, device_name, platform, bearer_token_hash, refresh_token_hash)
         VALUES ($1, $2, $3, $4, $5, $6)
         ON CONFLICT (device_id) DO UPDATE SET
            device_name = EXCLUDED.device_name,
            bearer_token_hash = EXCLUDED.bearer_token_hash,
            refresh_token_hash = EXCLUDED.refresh_token_hash,
            revoked_at = NULL",
    )
    .bind(&req.device_id)
    .bind(&req.account_id)
    .bind(&req.device_name)
    .bind(&req.platform)
    .bind(&bearer_hash)
    .bind(&refresh_hash)
    .execute(&state.pool)
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let _ = sqlx::query(
        "INSERT INTO sync_audit_log (account_id, device_id, event_type) VALUES ($1, $2, 'device_registered')",
    )
    .bind(&req.account_id)
    .bind(&req.device_id)
    .execute(&state.pool)
    .await;

    Ok(Json(AuthTokenResponse {
        account_id: req.account_id,
        device_id: req.device_id,
        bearer_token: bearer,
        refresh_token: refresh,
    }))
}

pub async fn rotate_token(
    State(state): State<std::sync::Arc<AppState>>,
    Json(req): Json<RotateTokenRequest>,
) -> Result<Json<AuthTokenResponse>, (StatusCode, String)> {
    let refresh_hash = sha256_hex(&req.refresh_token);
    let row: Option<(String, bool)> = sqlx::query_as(
        "SELECT account_id, (revoked_at IS NOT NULL) FROM sync_devices WHERE device_id = $1 AND refresh_token_hash = $2",
    )
    .bind(&req.device_id)
    .bind(&refresh_hash)
    .fetch_optional(&state.pool)
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let (account_id, revoked) = row.ok_or((StatusCode::UNAUTHORIZED, "Invalid refresh token".to_string()))?;
    if revoked {
        return Err((StatusCode::FORBIDDEN, "Device is revoked".to_string()));
    }

    let new_bearer = generate_secret_token();
    let new_refresh = generate_secret_token();
    sqlx::query("UPDATE sync_devices SET bearer_token_hash = $1, refresh_token_hash = $2 WHERE device_id = $3")
        .bind(sha256_hex(&new_bearer))
        .bind(sha256_hex(&new_refresh))
        .bind(&req.device_id)
        .execute(&state.pool)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    Ok(Json(AuthTokenResponse {
        account_id,
        device_id: req.device_id,
        bearer_token: new_bearer,
        refresh_token: new_refresh,
    }))
}

pub async fn list_devices(
    State(state): State<std::sync::Arc<AppState>>,
    headers: HeaderMap,
) -> Result<Json<Vec<DeviceSummary>>, (StatusCode, String)> {
    let (account_id, _) = authenticate_device(&state, &headers).await?;
    let rows: Vec<(String, String, String, bool, String)> = sqlx::query_as(
        "SELECT device_id, device_name, platform, (revoked_at IS NOT NULL), last_seen_at::text
         FROM sync_devices WHERE account_id = $1 ORDER BY last_seen_at DESC",
    )
    .bind(&account_id)
    .fetch_all(&state.pool)
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    Ok(Json(
        rows.into_iter()
            .map(|(device_id, device_name, platform, revoked, last_seen_at)| DeviceSummary {
                device_id,
                device_name,
                platform,
                revoked,
                last_seen_at,
            })
            .collect(),
    ))
}

pub async fn revoke_device(
    State(state): State<std::sync::Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<RevokeDeviceRequest>,
) -> Result<StatusCode, (StatusCode, String)> {
    let (account_id, acting_device) = authenticate_device(&state, &headers).await?;
    sqlx::query("UPDATE sync_devices SET revoked_at = NOW() WHERE account_id = $1 AND device_id = $2")
        .bind(&account_id)
        .bind(&req.target_device_id)
        .execute(&state.pool)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let _ = sqlx::query(
        "INSERT INTO sync_audit_log (account_id, device_id, event_type) VALUES ($1, $2, 'device_revoked')",
    )
    .bind(&account_id)
    .bind(&acting_device)
    .execute(&state.pool)
    .await;

    Ok(StatusCode::NO_CONTENT)
}

pub async fn push_changes(
    State(state): State<std::sync::Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<PushChangesRequest>,
) -> Result<Json<PushChangesResponse>, (StatusCode, String)> {
    let (account_id, device_id) = authenticate_device(&state, &headers).await?;
    let mut accepted = 0usize;
    let mut deduplicated = 0usize;

    for ch in req.changes {
        let res = sqlx::query(
            "INSERT INTO encrypted_changes (
                account_id, device_id, change_id, entity_type, entity_id,
                lamport_clock, is_tombstone, nonce_b64, ciphertext_b64
             ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
             ON CONFLICT (account_id, change_id) DO NOTHING",
        )
        .bind(&account_id)
        .bind(&device_id)
        .bind(&ch.change_id)
        .bind(&ch.entity_type)
        .bind(&ch.entity_id)
        .bind(ch.lamport_clock)
        .bind(ch.is_tombstone)
        .bind(&ch.nonce_b64)
        .bind(&ch.ciphertext_b64)
        .execute(&state.pool)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

        if res.rows_affected() > 0 {
            accepted += 1;
        } else {
            deduplicated += 1;
        }
    }

    let latest_seq: (i64,) = sqlx::query_as(
        "SELECT COALESCE(MAX(server_seq), 0) FROM encrypted_changes WHERE account_id = $1",
    )
    .bind(&account_id)
    .fetch_one(&state.pool)
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    Ok(Json(PushChangesResponse {
        accepted_count: accepted,
        deduplicated_count: deduplicated,
        latest_seq: latest_seq.0,
    }))
}

pub async fn pull_changes(
    State(state): State<std::sync::Arc<AppState>>,
    headers: HeaderMap,
    Query(q): Query<PullQuery>,
) -> Result<Json<PullChangesResponse>, (StatusCode, String)> {
    let (account_id, _) = authenticate_device(&state, &headers).await?;
    let since = q.since_seq.unwrap_or(0);
    let limit = q.limit.unwrap_or(200).clamp(1, 500);

    let rows: Vec<(i64, String, String, String, String, i64, bool, String, String)> = sqlx::query_as(
        "SELECT server_seq, device_id, change_id, entity_type, entity_id,
                lamport_clock, is_tombstone, nonce_b64, ciphertext_b64
         FROM encrypted_changes
         WHERE account_id = $1 AND server_seq > $2
         ORDER BY server_seq ASC
         LIMIT $3",
    )
    .bind(&account_id)
    .bind(since)
    .bind(limit)
    .fetch_all(&state.pool)
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let next_seq = rows.last().map(|r| r.0).unwrap_or(since);
    let changes = rows
        .into_iter()
        .map(
            |(
                server_seq,
                device_id,
                change_id,
                entity_type,
                entity_id,
                lamport_clock,
                is_tombstone,
                nonce_b64,
                ciphertext_b64,
            )| PullChangeItem {
                server_seq,
                device_id,
                change_id,
                entity_type,
                entity_id,
                lamport_clock,
                is_tombstone,
                nonce_b64,
                ciphertext_b64,
            },
        )
        .collect();

    Ok(Json(PullChangesResponse { changes, next_seq }))
}

pub async fn upload_chunk(
    State(state): State<std::sync::Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<UploadChunkRequest>,
) -> Result<StatusCode, (StatusCode, String)> {
    let (account_id, _) = authenticate_device(&state, &headers).await?;
    if sha256_hex(&req.ciphertext_b64) != req.cipher_sha256 {
        return Err((StatusCode::BAD_REQUEST, "Ciphertext SHA-256 verification failed".to_string()));
    }

    sqlx::query(
        "INSERT INTO encrypted_attachment_chunks (
            account_id, file_sha256, chunk_index, total_chunks, nonce_b64, ciphertext_b64, cipher_sha256
         ) VALUES ($1, $2, $3, $4, $5, $6, $7)
         ON CONFLICT (account_id, file_sha256, chunk_index) DO NOTHING",
    )
    .bind(&account_id)
    .bind(&req.file_sha256)
    .bind(req.chunk_index)
    .bind(req.total_chunks)
    .bind(&req.nonce_b64)
    .bind(&req.ciphertext_b64)
    .bind(&req.cipher_sha256)
    .execute(&state.pool)
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    Ok(StatusCode::CREATED)
}

pub async fn get_chunk(
    State(state): State<std::sync::Arc<AppState>>,
    headers: HeaderMap,
    Path((file_sha256, chunk_index)): Path<(String, i32)>,
) -> Result<Json<AttachmentChunkDto>, (StatusCode, String)> {
    let (account_id, _) = authenticate_device(&state, &headers).await?;
    let row: Option<(String, i32, i32, String, String, String)> = sqlx::query_as(
        "SELECT file_sha256, chunk_index, total_chunks, nonce_b64, ciphertext_b64, cipher_sha256
         FROM encrypted_attachment_chunks
         WHERE account_id = $1 AND file_sha256 = $2 AND chunk_index = $3",
    )
    .bind(&account_id)
    .bind(&file_sha256)
    .bind(chunk_index)
    .fetch_optional(&state.pool)
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    match row {
        Some((file_sha256, chunk_index, total_chunks, nonce_b64, ciphertext_b64, cipher_sha256)) => {
            Ok(Json(AttachmentChunkDto {
                file_sha256,
                chunk_index,
                total_chunks,
                nonce_b64,
                ciphertext_b64,
                cipher_sha256,
            }))
        }
        None => Err((StatusCode::NOT_FOUND, "Encrypted chunk not found".to_string())),
    }
}

pub async fn save_recovery_envelope(
    State(state): State<std::sync::Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<RecoveryEnvelopePayload>,
) -> Result<StatusCode, (StatusCode, String)> {
    let (account_id, _) = authenticate_device(&state, &headers).await?;
    sqlx::query(
        "UPDATE sync_accounts SET recovery_envelope_b64 = $1, updated_at = NOW() WHERE account_id = $2",
    )
    .bind(&req.recovery_envelope_b64)
    .bind(&account_id)
    .execute(&state.pool)
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn get_recovery_envelope(
    State(state): State<std::sync::Arc<AppState>>,
    headers: HeaderMap,
) -> Result<Json<RecoveryEnvelopePayload>, (StatusCode, String)> {
    let (account_id, _) = authenticate_device(&state, &headers).await?;
    let row: Option<(Option<String>,)> =
        sqlx::query_as("SELECT recovery_envelope_b64 FROM sync_accounts WHERE account_id = $1")
            .bind(&account_id)
            .fetch_optional(&state.pool)
            .await
            .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    match row.and_then(|r| r.0) {
        Some(recovery_envelope_b64) => Ok(Json(RecoveryEnvelopePayload { recovery_envelope_b64 })),
        None => Err((StatusCode::NOT_FOUND, "Recovery envelope not configured".to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_token_hash_and_uniqueness() {
        let a = generate_secret_token();
        let b = generate_secret_token();
        assert_ne!(a, b);
        assert_eq!(sha256_hex("test"), "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08");
    }
}
