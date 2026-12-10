#[cfg(not(windows))]
compile_error!("XernityMultiple requires Windows DPAPI");

use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use windows::Win32::Foundation::{LocalFree, HLOCAL};
use windows::Win32::Security::Cryptography::{
    CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
};
use zeroize::{Zeroize, Zeroizing};

/// RAII guard for Win32 `LocalAlloc`-allocated DPAPI buffers (`CRYPT_INTEGER_BLOB.pbData`).
/// Zeroes the buffer contents before calling `LocalFree` so sensitive data never leaks on drop
/// or early error returns.
struct LocalFreeGuard {
    ptr: *mut u8,
    len: usize,
}

impl LocalFreeGuard {
    fn from_blob(blob: &CRYPT_INTEGER_BLOB) -> Self {
        Self {
            ptr: blob.pbData,
            len: blob.cbData as usize,
        }
    }

    fn as_slice(&self) -> &[u8] {
        if self.ptr.is_null() || self.len == 0 {
            &[]
        } else {
            unsafe { std::slice::from_raw_parts(self.ptr, self.len) }
        }
    }
}

impl Drop for LocalFreeGuard {
    fn drop(&mut self) {
        if !self.ptr.is_null() {
            unsafe {
                if self.len > 0 {
                    std::slice::from_raw_parts_mut(self.ptr, self.len).zeroize();
                }
                let _ = LocalFree(HLOCAL(self.ptr as *mut _));
            }
            self.ptr = std::ptr::null_mut();
            self.len = 0;
        }
    }
}

pub fn encrypt_string(plaintext: &str) -> Result<String, String> {
    if plaintext.is_empty() {
        return Ok(String::new());
    }

    let mut input_bytes = Zeroizing::new(plaintext.as_bytes().to_vec());
    let cb_data = u32::try_from(input_bytes.len())
        .map_err(|_| "Input exceeds DPAPI maximum size".to_string())?;
    let in_blob = CRYPT_INTEGER_BLOB {
        cbData: cb_data,
        pbData: input_bytes.as_mut_ptr(),
    };
    let mut out_blob = CRYPT_INTEGER_BLOB::default();

    unsafe {
        CryptProtectData(
            &in_blob,
            windows::core::PCWSTR::null(),
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
        .map_err(|e| format!("DPAPI encrypt failed: {}", e))?;
    }

    let guard = LocalFreeGuard::from_blob(&out_blob);
    Ok(BASE64.encode(guard.as_slice()))
}

pub fn decrypt_string(encoded: &str) -> Result<String, String> {
    if encoded.is_empty() {
        return Ok(String::new());
    }

    let mut encrypted = Zeroizing::new(
        BASE64
            .decode(encoded)
            .map_err(|e| format!("Base64 decode failed: {}", e))?,
    );
    let cb_data = u32::try_from(encrypted.len())
        .map_err(|_| "Encrypted payload exceeds DPAPI maximum size".to_string())?;
    let in_blob = CRYPT_INTEGER_BLOB {
        cbData: cb_data,
        pbData: encrypted.as_mut_ptr(),
    };
    let mut out_blob = CRYPT_INTEGER_BLOB::default();

    unsafe {
        CryptUnprotectData(
            &in_blob,
            None,
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
        .map_err(|e| format!("DPAPI decrypt failed: {}", e))?;
    }

    let guard = LocalFreeGuard::from_blob(&out_blob);
    let raw = guard.as_slice().to_vec();
    match String::from_utf8(raw) {
        Ok(plaintext) => Ok(plaintext),
        Err(e) => {
            let mut invalid = e.into_bytes();
            invalid.zeroize();
            Err("UTF-8 decode failed".to_string())
        }
    }
}
