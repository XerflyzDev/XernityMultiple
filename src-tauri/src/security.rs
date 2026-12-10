use aes_gcm::{
    aead::{Aead, KeyInit},
    Aes256Gcm, Nonce,
};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use hmac::Hmac;
use pbkdf2::pbkdf2;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::Sha256;

const PBKDF2_ITERS: u32 = 120_000;

pub fn hash_password(password: &str) -> (String, String) {
    let mut salt = [0u8; 16];
    rand::thread_rng().fill_bytes(&mut salt);

    let mut derived = [0u8; 32];
    let _ = pbkdf2::<Hmac<Sha256>>(password.as_bytes(), &salt, PBKDF2_ITERS, &mut derived);

    (BASE64.encode(salt), BASE64.encode(derived))
}

pub fn verify_password(password: &str, salt_b64: &str, expected_hash_b64: &str) -> bool {
    let Ok(salt) = BASE64.decode(salt_b64) else {
        return false;
    };
    let Ok(expected) = BASE64.decode(expected_hash_b64) else {
        return false;
    };
    if expected.len() != 32 {
        return false;
    }

    let mut derived = [0u8; 32];
    let _ = pbkdf2::<Hmac<Sha256>>(password.as_bytes(), &salt, PBKDF2_ITERS, &mut derived);

    // Constant-time comparison
    let mut diff = 0u8;
    for (a, b) in derived.iter().zip(expected.iter()) {
        diff |= a ^ b;
    }
    diff == 0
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

pub fn encrypt_vault(plaintext_json: &str, password: &str) -> Result<String, String> {
    if password.len() < 4 {
        return Err("Backup password must be at least 4 characters.".to_string());
    }

    let mut salt = [0u8; 16];
    let mut nonce_bytes = [0u8; 12];
    rand::thread_rng().fill_bytes(&mut salt);
    rand::thread_rng().fill_bytes(&mut nonce_bytes);

    let mut key = [0u8; 32];
    pbkdf2::<Hmac<Sha256>>(password.as_bytes(), &salt, PBKDF2_ITERS, &mut key)
        .map_err(|e| format!("Key derivation failed: {}", e))?;

    let cipher = Aes256Gcm::new_from_slice(&key)
        .map_err(|e| format!("Cipher initialization failed: {}", e))?;
    let nonce = Nonce::from_slice(&nonce_bytes);

    let ciphertext = cipher
        .encrypt(nonce, plaintext_json.as_bytes())
        .map_err(|_| "Encryption failed".to_string())?;

    let env = VaultEnvelope {
        format: "xernity-vault-v1".to_string(),
        iterations: PBKDF2_ITERS,
        salt: BASE64.encode(salt),
        nonce: BASE64.encode(nonce_bytes),
        ciphertext: BASE64.encode(ciphertext),
    };

    serde_json::to_string_pretty(&env).map_err(|e| format!("Serialize vault error: {}", e))
}

pub fn decrypt_vault(envelope_json: &str, password: &str) -> Result<String, String> {
    let env: VaultEnvelope = serde_json::from_str(envelope_json)
        .map_err(|_| "Invalid backup file format (expected xernity-vault-v1 JSON).".to_string())?;

    if env.format != "xernity-vault-v1" {
        return Err(format!("Unsupported backup format: {}", env.format));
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

    let mut key = [0u8; 32];
    pbkdf2::<Hmac<Sha256>>(
        password.as_bytes(),
        &salt,
        env.iterations.max(10_000),
        &mut key,
    )
    .map_err(|e| format!("Key derivation failed: {}", e))?;

    let cipher = Aes256Gcm::new_from_slice(&key)
        .map_err(|e| format!("Cipher initialization failed: {}", e))?;
    let nonce = Nonce::from_slice(&nonce_bytes);

    let plaintext = cipher
        .decrypt(nonce, ciphertext.as_ref())
        .map_err(|_| "Incorrect password or corrupted backup file.".to_string())?;

    String::from_utf8(plaintext).map_err(|_| "Backup decoded to invalid UTF-8.".to_string())
}
