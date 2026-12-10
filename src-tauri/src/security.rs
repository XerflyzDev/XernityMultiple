use aes_gcm::{
    aead::{Aead, KeyInit, Payload},
    Aes256Gcm, Nonce,
};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use hmac::Hmac;
use pbkdf2::pbkdf2;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use subtle::ConstantTimeEq;
use zeroize::{Zeroize, Zeroizing};

pub const MIN_PASSWORD_LEN: usize = 8;
pub const PBKDF2_ITERS: u32 = 300_000;
pub const LEGACY_PBKDF2_ITERS: u32 = 120_000;

const MIN_VAULT_ITERS: u32 = 100_000;
const MAX_VAULT_ITERS: u32 = 2_000_000;
const VAULT_FORMAT: &str = "xernity-vault-v1";

pub fn hash_password(password: &str) -> Result<(String, String), String> {
    if password.chars().count() < MIN_PASSWORD_LEN {
        return Err(format!(
            "Password must be at least {} characters.",
            MIN_PASSWORD_LEN
        ));
    }

    let mut salt = [0u8; 16];
    rand::thread_rng().fill_bytes(&mut salt);

    let mut derived = Zeroizing::new([0u8; 32]);
    pbkdf2::<Hmac<Sha256>>(password.as_bytes(), &salt, PBKDF2_ITERS, derived.as_mut())
        .map_err(|e| format!("Password hashing failed: {}", e))?;

    let salt_b64 = BASE64.encode(salt);
    let hash_b64 = BASE64.encode(&*derived);
    salt.zeroize();
    Ok((salt_b64, hash_b64))
}

pub fn verify_password(
    password: &str,
    salt_b64: &str,
    expected_hash_b64: &str,
    iterations: Option<u32>,
) -> bool {
    let Ok(mut salt) = BASE64.decode(salt_b64) else {
        return false;
    };
    let Ok(mut expected) = BASE64.decode(expected_hash_b64) else {
        salt.zeroize();
        return false;
    };
    if expected.len() != 32 {
        salt.zeroize();
        expected.zeroize();
        return false;
    }

    let iters = iterations.unwrap_or(LEGACY_PBKDF2_ITERS);
    if !(MIN_VAULT_ITERS..=MAX_VAULT_ITERS).contains(&iters) {
        salt.zeroize();
        expected.zeroize();
        return false;
    }

    let mut derived = Zeroizing::new([0u8; 32]);
    let ok = pbkdf2::<Hmac<Sha256>>(password.as_bytes(), &salt, iters, derived.as_mut()).is_ok()
        && bool::from(derived.as_slice().ct_eq(expected.as_slice()));

    salt.zeroize();
    expected.zeroize();
    ok
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct VaultEnvelope {
    format: String,
    iterations: u32,
    salt: String,
    nonce: String,
    ciphertext: String,
}

fn vault_aad(format: &str, iterations: u32) -> String {
    format!("{}|{}", format, iterations)
}

pub fn encrypt_vault(plaintext_json: &str, password: &str) -> Result<String, String> {
    if password.chars().count() < MIN_PASSWORD_LEN {
        return Err(format!(
            "Backup password must be at least {} characters.",
            MIN_PASSWORD_LEN
        ));
    }

    let mut salt = [0u8; 16];
    let mut nonce_bytes = [0u8; 12];
    rand::thread_rng().fill_bytes(&mut salt);
    rand::thread_rng().fill_bytes(&mut nonce_bytes);

    let mut key = Zeroizing::new([0u8; 32]);
    pbkdf2::<Hmac<Sha256>>(password.as_bytes(), &salt, PBKDF2_ITERS, key.as_mut())
        .map_err(|e| format!("Key derivation failed: {}", e))?;

    let cipher = Aes256Gcm::new_from_slice(key.as_slice())
        .map_err(|e| format!("Cipher initialization failed: {}", e))?;
    let nonce = Nonce::from_slice(&nonce_bytes);
    let aad = vault_aad(VAULT_FORMAT, PBKDF2_ITERS);

    let ciphertext = cipher
        .encrypt(
            nonce,
            Payload {
                msg: plaintext_json.as_bytes(),
                aad: aad.as_bytes(),
            },
        )
        .map_err(|_| "Encryption failed".to_string())?;

    let env = VaultEnvelope {
        format: VAULT_FORMAT.to_string(),
        iterations: PBKDF2_ITERS,
        salt: BASE64.encode(salt),
        nonce: BASE64.encode(nonce_bytes),
        ciphertext: BASE64.encode(ciphertext),
    };

    salt.zeroize();
    nonce_bytes.zeroize();

    serde_json::to_string_pretty(&env).map_err(|e| format!("Serialize vault error: {}", e))
}

pub fn decrypt_vault(envelope_json: &str, password: &str) -> Result<String, String> {
    let env: VaultEnvelope = serde_json::from_str(envelope_json)
        .map_err(|_| "Invalid backup file format (expected xernity-vault-v1 JSON).".to_string())?;

    if env.format != VAULT_FORMAT {
        return Err(format!("Unsupported backup format: {}", env.format));
    }

    if !(MIN_VAULT_ITERS..=MAX_VAULT_ITERS).contains(&env.iterations) {
        return Err(format!(
            "Unsupported PBKDF2 iteration count in backup ({}; allowed {}..={}).",
            env.iterations, MIN_VAULT_ITERS, MAX_VAULT_ITERS
        ));
    }

    let salt = BASE64
        .decode(&env.salt)
        .map_err(|_| "Corrupted salt in backup file.".to_string())?;
    let nonce_bytes = BASE64
        .decode(&env.nonce)
        .map_err(|_| "Corrupted nonce in backup file.".to_string())?;
    let ciphertext = BASE64
        .decode(&env.ciphertext)
        .map_err(|_| "Corrupted ciphertext in backup file.".to_string())?;

    if nonce_bytes.len() != 12 {
        return Err("Corrupted nonce length in backup file.".to_string());
    }

    let mut key = Zeroizing::new([0u8; 32]);
    pbkdf2::<Hmac<Sha256>>(password.as_bytes(), &salt, env.iterations, key.as_mut())
        .map_err(|e| format!("Key derivation failed: {}", e))?;

    let cipher = Aes256Gcm::new_from_slice(key.as_slice())
        .map_err(|e| format!("Cipher initialization failed: {}", e))?;
    let nonce = Nonce::from_slice(&nonce_bytes);
    let aad = vault_aad(&env.format, env.iterations);

    // Try authenticated AAD (v1.4+) first; fall back to empty AAD for legacy v1.1–v1.3 .xvault files
    let plaintext = cipher
        .decrypt(
            nonce,
            Payload {
                msg: ciphertext.as_ref(),
                aad: aad.as_bytes(),
            },
        )
        .or_else(|_| cipher.decrypt(nonce, ciphertext.as_ref()))
        .map_err(|_| "Incorrect password or corrupted backup file.".to_string())?;

    match String::from_utf8(plaintext) {
        Ok(s) => Ok(s),
        Err(e) => {
            let mut invalid = e.into_bytes();
            invalid.zeroize();
            Err("Backup decoded to invalid UTF-8.".to_string())
        }
    }
}
