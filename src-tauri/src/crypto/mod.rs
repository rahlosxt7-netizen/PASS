use argon2::{Algorithm, Argon2, Params, Version};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use chacha20poly1305::{aead::{Aead, KeyInit, Payload}, XChaCha20Poly1305, XNonce};
use rand::rngs::OsRng;
use rand::RngCore;
use zeroize::Zeroizing;

use crate::errors::{AppError, AppResult};

pub const KEY_LEN: usize = 32;
pub const SALT_LEN: usize = 32;
pub const NONCE_LEN: usize = 24; // XChaCha20-Poly1305

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct KdfParams {
    pub m_cost_kib: u32,
    pub t_cost: u32,
    pub p_cost: u32,
    pub output_len: u32,
}

impl Default for KdfParams {
    fn default() -> Self {
        // Reasonable interactive defaults; strong enough for local vault while keeping unlock responsive.
        Self { m_cost_kib: 19 * 1024, t_cost: 2, p_cost: 1, output_len: KEY_LEN as u32 }
    }
}

pub fn random_bytes(len: usize) -> Vec<u8> {
    let mut buf = vec![0u8; len];
    OsRng.fill_bytes(&mut buf);
    buf
}

pub fn random_key() -> Zeroizing<[u8; KEY_LEN]> {
    let mut key = Zeroizing::new([0u8; KEY_LEN]);
    OsRng.fill_bytes(key.as_mut());
    key
}

pub fn derive_kek(password: &str, salt: &[u8], params: &KdfParams) -> AppResult<Zeroizing<[u8; KEY_LEN]>> {
    if salt.len() < 16 {
        return Err(AppError::Crypto("salt too short".into()));
    }
    // Bound imported backup parameters before Argon2 allocates memory. This prevents
    // a crafted backup from requesting unbounded RAM/CPU during restore.
    if !(8 * 1024..=128 * 1024).contains(&params.m_cost_kib)
        || !(1..=10).contains(&params.t_cost)
        || !(1..=4).contains(&params.p_cost)
        || params.output_len as usize != KEY_LEN
        || params.m_cost_kib < 8 * params.p_cost
    {
        return Err(AppError::Crypto("KDF parameters are outside supported safety limits".into()));
    }
    let argon_params = Params::new(params.m_cost_kib, params.t_cost, params.p_cost, Some(KEY_LEN))
        .map_err(|e| AppError::Crypto(format!("invalid KDF params: {e}")))?;
    let argon = Argon2::new(Algorithm::Argon2id, Version::V0x13, argon_params);
    let mut out = Zeroizing::new([0u8; KEY_LEN]);
    argon
        .hash_password_into(password.as_bytes(), salt, out.as_mut())
        .map_err(|e| AppError::Crypto(format!("KDF failed: {e}")))?;
    Ok(out)
}

pub fn encrypt(key: &[u8; KEY_LEN], plaintext: &[u8], aad: &[u8]) -> AppResult<(Vec<u8>, [u8; NONCE_LEN])> {
    let cipher = XChaCha20Poly1305::new(key.into());
    let mut nonce_bytes = [0u8; NONCE_LEN];
    OsRng.fill_bytes(&mut nonce_bytes);
    let nonce = XNonce::from_slice(&nonce_bytes);
    let ct = cipher
        .encrypt(nonce, Payload { msg: plaintext, aad })
        .map_err(|_| AppError::Crypto("encryption failed".into()))?;
    Ok((ct, nonce_bytes))
}

pub fn decrypt(key: &[u8; KEY_LEN], nonce: &[u8], ciphertext: &[u8], aad: &[u8]) -> AppResult<Zeroizing<Vec<u8>>> {
    if nonce.len() != NONCE_LEN {
        return Err(AppError::Crypto("invalid nonce length".into()));
    }
    let cipher = XChaCha20Poly1305::new(key.into());
    let nonce = XNonce::from_slice(nonce);
    let pt = cipher
        .decrypt(nonce, Payload { msg: ciphertext, aad })
        .map_err(|_| AppError::Crypto("decryption failed (wrong key or corrupted data)".into()))?;
    Ok(Zeroizing::new(pt))
}

pub fn b64_encode(bytes: &[u8]) -> String {
    B64.encode(bytes)
}

pub fn b64_decode(s: &str) -> AppResult<Vec<u8>> {
    B64.decode(s).map_err(|e| AppError::Crypto(format!("invalid base64: {e}")))
}

pub fn wrap_vault_key(kek: &[u8; KEY_LEN], vault_key: &[u8; KEY_LEN]) -> AppResult<(String, String)> {
    let (ct, nonce) = encrypt(kek, vault_key.as_slice(), b"pass:vault-key:v1")?;
    Ok((b64_encode(&ct), b64_encode(&nonce)))
}

pub fn unwrap_vault_key(kek: &[u8; KEY_LEN], wrapped_b64: &str, nonce_b64: &str) -> AppResult<Zeroizing<[u8; KEY_LEN]>> {
    let ct = b64_decode(wrapped_b64)?;
    let nonce = b64_decode(nonce_b64)?;
    let pt = decrypt(kek, &nonce, &ct, b"pass:vault-key:v1")?;
    if pt.len() != KEY_LEN {
        return Err(AppError::Crypto("invalid wrapped vault key length".into()));
    }
    let mut key = Zeroizing::new([0u8; KEY_LEN]);
    key.copy_from_slice(&pt);
    Ok(key)
}

pub fn encrypt_secret(vault_key: &[u8; KEY_LEN], plaintext: &str, aad: &[u8]) -> AppResult<(String, String)> {
    let (ct, nonce) = encrypt(vault_key, plaintext.as_bytes(), aad)?;
    Ok((b64_encode(&ct), b64_encode(&nonce)))
}

pub fn decrypt_secret(vault_key: &[u8; KEY_LEN], ciphertext_b64: &str, nonce_b64: &str, aad: &[u8]) -> AppResult<String> {
    let ct = b64_decode(ciphertext_b64)?;
    let nonce = b64_decode(nonce_b64)?;
    let pt = decrypt(vault_key, &nonce, &ct, aad)?;
    String::from_utf8(pt.to_vec()).map_err(|_| AppError::Crypto("decrypted secret is not valid UTF-8".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_encrypt_decrypt() {
        let key = random_key();
        let (ct, nonce) = encrypt(&key, b"hello", b"aad").unwrap();
        let pt = decrypt(&key, &nonce, &ct, b"aad").unwrap();
        assert_eq!(&pt[..], b"hello");
    }

    #[test]
    fn wrong_key_fails() {
        let key = random_key();
        let key2 = random_key();
        let (ct, nonce) = encrypt(&key, b"hello", b"aad").unwrap();
        assert!(decrypt(&key2, &nonce, &ct, b"aad").is_err());
    }

    #[test]
    fn tampered_ciphertext_fails() {
        let key = random_key();
        let (mut ct, nonce) = encrypt(&key, b"hello", b"aad").unwrap();
        ct[0] ^= 1;
        assert!(decrypt(&key, &nonce, &ct, b"aad").is_err());
    }

    #[test]
    fn kdf_and_wrap_round_trip() {
        let salt = random_bytes(SALT_LEN);
        let params = KdfParams { m_cost_kib: 8192, t_cost: 1, p_cost: 1, output_len: 32 };
        let kek = derive_kek("master-pass", &salt, &params).unwrap();
        let vk = random_key();
        let (wrapped, nonce) = wrap_vault_key(&kek, &vk).unwrap();
        let unwrapped = unwrap_vault_key(&kek, &wrapped, &nonce).unwrap();
        assert_eq!(&*unwrapped, &*vk);
    }

    #[test]
    fn unsafe_kdf_parameters_are_rejected_before_derivation() {
        let salt = random_bytes(SALT_LEN);
        let too_little_memory = KdfParams {
            m_cost_kib: 1024, t_cost: 1, p_cost: 1, output_len: KEY_LEN as u32,
        };
        let too_much_memory = KdfParams {
            m_cost_kib: 512 * 1024, t_cost: 1, p_cost: 1, output_len: KEY_LEN as u32,
        };
        let wrong_output = KdfParams {
            m_cost_kib: 19 * 1024, t_cost: 2, p_cost: 1, output_len: 16,
        };
        assert!(derive_kek("password", &salt, &too_little_memory).is_err());
        assert!(derive_kek("password", &salt, &too_much_memory).is_err());
        assert!(derive_kek("password", &salt, &wrong_output).is_err());
    }

    #[test]
    fn wrong_password_fails_unwrap() {
        let salt = random_bytes(SALT_LEN);
        let params = KdfParams { m_cost_kib: 8192, t_cost: 1, p_cost: 1, output_len: 32 };
        let kek = derive_kek("master-pass", &salt, &params).unwrap();
        let wrong = derive_kek("wrong-pass", &salt, &params).unwrap();
        let vk = random_key();
        let (wrapped, nonce) = wrap_vault_key(&kek, &vk).unwrap();
        assert!(unwrap_vault_key(&wrong, &wrapped, &nonce).is_err());
    }
}
