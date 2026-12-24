use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
pub struct RegisterDeviceRequest {
    pub account_id: String,
    pub account_label: String,
    pub device_id: String,
    pub device_name: String,
    pub platform: String,
}

#[derive(Debug, Serialize)]
pub struct AuthTokenResponse {
    pub account_id: String,
    pub device_id: String,
    pub bearer_token: String,
    pub refresh_token: String,
}

#[derive(Debug, Deserialize)]
pub struct RotateTokenRequest {
    pub device_id: String,
    pub refresh_token: String,
}

#[derive(Debug, Deserialize)]
pub struct RevokeDeviceRequest {
    pub target_device_id: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct EncryptedChangeEnvelope {
    pub change_id: String,
    pub entity_type: String,
    pub entity_id: String,
    pub lamport_clock: i64,
    pub is_tombstone: bool,
    pub nonce_b64: String,
    pub ciphertext_b64: String,
}

#[derive(Debug, Deserialize)]
pub struct PushChangesRequest {
    pub changes: Vec<EncryptedChangeEnvelope>,
}

#[derive(Debug, Serialize)]
pub struct PushChangesResponse {
    pub accepted_count: usize,
    pub deduplicated_count: usize,
    pub latest_seq: i64,
}

#[derive(Debug, Deserialize)]
pub struct PullQuery {
    pub since_seq: Option<i64>,
    pub limit: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct PullChangeItem {
    pub server_seq: i64,
    pub device_id: String,
    pub change_id: String,
    pub entity_type: String,
    pub entity_id: String,
    pub lamport_clock: i64,
    pub is_tombstone: bool,
    pub nonce_b64: String,
    pub ciphertext_b64: String,
}

#[derive(Debug, Serialize)]
pub struct PullChangesResponse {
    pub changes: Vec<PullChangeItem>,
    pub next_seq: i64,
}

#[derive(Debug, Deserialize)]
pub struct UploadChunkRequest {
    pub file_sha256: String,
    pub chunk_index: i32,
    pub total_chunks: i32,
    pub nonce_b64: String,
    pub ciphertext_b64: String,
    pub cipher_sha256: String,
}

#[derive(Debug, Serialize)]
pub struct AttachmentChunkDto {
    pub file_sha256: String,
    pub chunk_index: i32,
    pub total_chunks: i32,
    pub nonce_b64: String,
    pub ciphertext_b64: String,
    pub cipher_sha256: String,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct RecoveryEnvelopePayload {
    pub recovery_envelope_b64: String,
}

#[derive(Debug, Serialize)]
pub struct DeviceSummary {
    pub device_id: String,
    pub device_name: String,
    pub platform: String,
    pub revoked: bool,
    pub last_seen_at: String,
}
