use argon2::{Algorithm, Argon2, Params, Version};
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use rand::RngCore;
use sha2::{Digest, Sha256};
use zeroize::{Zeroize, ZeroizeOnDrop};

pub const SALT_LEN: usize = 16;
pub const XNONCE_LEN: usize = 24;
pub const KEY_LEN: usize = 32;

#[derive(Clone, Zeroize, ZeroizeOnDrop)]
pub struct MasterKey(pub [u8; KEY_LEN]);

pub fn generate_random_salt_b64() -> String {
    let mut salt = [0u8; SALT_LEN];
    rand::thread_rng().fill_bytes(&mut salt);
    B64.encode(salt)
}

pub fn generate_master_key() -> MasterKey {
    let mut key = [0u8; KEY_LEN];
    rand::thread_rng().fill_bytes(&mut key);
    MasterKey(key)
}

pub fn format_recovery_key_hex(mk: &MasterKey) -> String {
    mk.0.iter().map(|b| format!("{:02x}", b)).collect()
}

pub fn parse_recovery_key_hex(hex_str: &str) -> Result<MasterKey, String> {
    let clean = hex_str.trim().replace('-', "").replace(' ', "");
    if clean.len() != KEY_LEN * 2 {
        return Err("Recovery key must be 64 hex characters (256-bit)".to_string());
    }
    let mut key = [0u8; KEY_LEN];
    for i in 0..KEY_LEN {
        key[i] = u8::from_str_radix(&clean[i * 2..i * 2 + 2], 16)
            .map_err(|_| "Invalid hex character in recovery key".to_string())?;
    }
    Ok(MasterKey(key))
}

pub fn recovery_key_fingerprint(mk: &MasterKey) -> String {
    let mut h = Sha256::new();
    h.update(&mk.0);
    format!("{:x}", h.finalize())[..16].to_string()
}

/// Derives a 256-bit Key-Encryption-Key (KEK) from user passphrase using Argon2id (64 MiB, 3 iters).
pub fn derive_kek_argon2id(passphrase: &str, salt_b64: &str) -> Result<MasterKey, String> {
    if passphrase.len() < 8 {
        return Err("Sync passphrase must be at least 8 characters".to_string());
    }
    let salt = B64
        .decode(salt_b64.trim())
        .map_err(|_| "Invalid Base64 KDF salt".to_string())?;
    if salt.len() < SALT_LEN {
        return Err("KDF salt too short".to_string());
    }
    let params = Params::new(65536, 3, 1, Some(KEY_LEN))
        .map_err(|e| format!("Argon2id params error: {e}"))?;
    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut out = [0u8; KEY_LEN];
    argon2
        .hash_password_into(passphrase.as_bytes(), &salt, &mut out)
        .map_err(|e| format!("Argon2id KDF failed: {e}"))?;
    Ok(MasterKey(out))
}

pub fn build_entity_aad(
    entity_type: &str,
    entity_id: &str,
    lamport_clock: i64,
    device_id: &str,
) -> Vec<u8> {
    format!(
        "orbynotes:v1:{}:{}:{}:{}",
        entity_type, entity_id, lamport_clock, device_id
    )
    .into_bytes()
}

/// Encrypts plaintext using XChaCha20-Poly1305 with a fresh random 24-byte nonce and AAD binding.
pub fn encrypt_payload(
    key: &MasterKey,
    plaintext: &[u8],
    aad: &[u8],
) -> Result<(String, String), String> {
    let cipher = XChaCha20Poly1305::new_from_slice(&key.0)
        .map_err(|_| "Cipher init failure".to_string())?;
    let mut nonce_bytes = [0u8; XNONCE_LEN];
    rand::thread_rng().fill_bytes(&mut nonce_bytes);
    let nonce = XNonce::from_slice(&nonce_bytes);
    let ct = cipher
        .encrypt(
            nonce,
            Payload {
                msg: plaintext,
                aad,
            },
        )
        .map_err(|_| "AEAD encryption failure".to_string())?;
    Ok((B64.encode(nonce_bytes), B64.encode(ct)))
}

/// Decrypts ciphertext using XChaCha20-Poly1305 and enforces strict Poly1305 MAC + AAD check.
pub fn decrypt_payload(
    key: &MasterKey,
    nonce_b64: &str,
    ciphertext_b64: &str,
    aad: &[u8],
) -> Result<Vec<u8>, String> {
    let nonce_bytes = B64
        .decode(nonce_b64.trim())
        .map_err(|_| "Invalid Base64 nonce".to_string())?;
    if nonce_bytes.len() != XNONCE_LEN {
        return Err("Invalid XChaCha20 nonce length".to_string());
    }
    let ct = B64
        .decode(ciphertext_b64.trim())
        .map_err(|_| "Invalid Base64 ciphertext".to_string())?;
    let cipher = XChaCha20Poly1305::new_from_slice(&key.0)
        .map_err(|_| "Cipher init failure".to_string())?;
    cipher
        .decrypt(
            XNonce::from_slice(&nonce_bytes),
            Payload { msg: &ct, aad },
        )
        .map_err(|_| "AEAD authentication failed (wrong key, tampered ciphertext, or mismatched AAD)".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_argon2id_xchacha20_roundtrip_and_tamper_rejection() {
        let salt = generate_random_salt_b64();
        let kek = derive_kek_argon2id("OrbyStrongPassphrase!2026", &salt).unwrap();
        let mk = generate_master_key();

        let (wrap_nonce, wrapped_mk) = encrypt_payload(&kek, &mk.0, b"orbynotes:mk_wrap:v1").unwrap();
        let unwrapped_bytes = decrypt_payload(&kek, &wrap_nonce, &wrapped_mk, b"orbynotes:mk_wrap:v1").unwrap();
        assert_eq!(unwrapped_bytes.as_slice(), &mk.0);

        let aad = build_entity_aad("note", "note_123", 42, "win_dev_1");
        let (nonce_b64, ct_b64) = encrypt_payload(&mk, br#"{"title":"Secret Note"}"#, &aad).unwrap();

        // Wrong key must fail
        let wrong_key = generate_master_key();
        assert!(decrypt_payload(&wrong_key, &nonce_b64, &ct_b64, &aad).is_err());

        // Mismatched AAD must fail
        let bad_aad = build_entity_aad("note", "note_999", 42, "win_dev_1");
        assert!(decrypt_payload(&mk, &nonce_b64, &ct_b64, &bad_aad).is_err());

        // Tampered ciphertext must fail
        let mut raw_ct = B64.decode(&ct_b64).unwrap();
        raw_ct[0] ^= 0xff;
        let tampered_b64 = B64.encode(raw_ct);
        assert!(decrypt_payload(&mk, &nonce_b64, &tampered_b64, &aad).is_err());

        // Recovery key hex parse & fingerprint
        let rec_hex = format_recovery_key_hex(&mk);
        let parsed = parse_recovery_key_hex(&rec_hex).unwrap();
        assert_eq!(recovery_key_fingerprint(&parsed), recovery_key_fingerprint(&mk));
    }
}
