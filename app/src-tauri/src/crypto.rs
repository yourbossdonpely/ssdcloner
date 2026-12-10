//! Small self-contained crypto helpers for the image format:
//! HMAC-SHA256 + PBKDF2-HMAC-SHA256 (password → AES-256-GCM key) built on
//! the `sha2` crate we already depend on, plus AES-256-GCM blob encryption.

use aes_gcm::{aead::Aead, Aes256Gcm, KeyInit, Nonce};
use sha2::{Digest, Sha256};

fn sha256(data: &[u8]) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(data);
    h.finalize().into()
}

/// HMAC-SHA256 per RFC 2104 (block size 64).
pub fn hmac_sha256(key: &[u8], message: &[u8]) -> [u8; 32] {
    let mut key_block = [0u8; 64];
    if key.len() > 64 {
        let hashed = sha256(key);
        key_block[..32].copy_from_slice(&hashed);
    } else {
        key_block[..key.len()].copy_from_slice(key);
    }
    let mut inner_pad = [0u8; 64];
    let mut outer_pad = [0u8; 64];
    for i in 0..64 {
        inner_pad[i] = key_block[i] ^ 0x36;
        outer_pad[i] = key_block[i] ^ 0x5c;
    }
    let mut h = Sha256::new();
    h.update(inner_pad);
    h.update(message);
    let inner_hash: [u8; 32] = h.finalize().into();
    let mut h2 = Sha256::new();
    h2.update(outer_pad);
    h2.update(inner_hash);
    h2.finalize().into()
}

/// PBKDF2-HMAC-SHA256 (RFC 2898). Output length is fixed at 32 bytes (one block).
pub fn pbkdf2_hmac_sha256(password: &[u8], salt: &[u8], iterations: u32) -> [u8; 32] {
    let mut u_input = Vec::with_capacity(salt.len() + 4);
    u_input.extend_from_slice(salt);
    u_input.extend_from_slice(&1u32.to_be_bytes()); // block index INT(1)
    let mut u = hmac_sha256(password, &u_input);
    let mut result = u;
    for _ in 1..iterations {
        u = hmac_sha256(password, &u);
        for i in 0..32 {
            result[i] ^= u[i];
        }
    }
    result
}

pub const PBKDF2_ITERATIONS: u32 = 210_000;

pub fn derive_key(password: &str, salt: &[u8]) -> [u8; 32] {
    pbkdf2_hmac_sha256(password.as_bytes(), salt, PBKDF2_ITERATIONS)
}

/// Encrypt one chunk: returns nonce (12 bytes) || ciphertext+tag.
pub fn encrypt_blob(key: &[u8; 32], nonce: &[u8; 12], plaintext: &[u8]) -> Result<Vec<u8>, String> {
    let cipher = Aes256Gcm::new_from_slice(key).map_err(|e| e.to_string())?;
    let ct = cipher
        .encrypt(Nonce::from_slice(nonce), plaintext)
        .map_err(|e| format!("Encryption failed: {e}"))?;
    let mut out = Vec::with_capacity(12 + ct.len());
    out.extend_from_slice(nonce);
    out.extend_from_slice(&ct);
    Ok(out)
}

/// Decrypt one chunk produced by `encrypt_blob`. Wrong password → Err.
pub fn decrypt_blob(key: &[u8; 32], blob: &[u8]) -> Result<Vec<u8>, String> {
    if blob.len() < 12 {
        return Err("Encrypted chunk is too short (corrupt image?)".to_string());
    }
    let (nonce, ct) = blob.split_at(12);
    let cipher = Aes256Gcm::new_from_slice(key).map_err(|e| e.to_string())?;
    cipher
        .decrypt(Nonce::from_slice(nonce), ct)
        .map_err(|_| "Decryption failed — wrong password or corrupt image.".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn pbkdf2_matches_known_vector() {
        // PBKDF2-HMAC-SHA256("password", "salt", 1, dkLen=32) — RFC 7914 §12 vector.
        let dk = pbkdf2_hmac_sha256(b"password", b"salt", 1);
        assert_eq!(
            hex(&dk),
            "120fb6cffcf8b32c43e7225256c4f837a86548c92ccc35480805987cb70be17b"
        );
    }

    #[test]
    fn aes_gcm_roundtrip_and_wrong_key_fails() {
        let key = derive_key("correct horse", b"0123456789abcdef");
        let wrong = derive_key("wrong horse", b"0123456789abcdef");
        let blob = encrypt_blob(&key, &[7u8; 12], b"hello image").unwrap();
        assert_eq!(decrypt_blob(&key, &blob).unwrap(), b"hello image");
        assert!(decrypt_blob(&wrong, &blob).is_err());
    }
}
