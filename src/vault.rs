//! Password vault crypto. The plaintext password is sealed with Windows
//! DPAPI (`CryptProtectData`) and stored as base64 in `passwords.json` — the
//! same primitive Chrome uses for its local encryption key. DPAPI ties the
//! blob to the current Windows user, so another user on the machine cannot
//! decrypt it; malware running *as* the same user could, which is the same
//! threat model Chrome has. On any failure, entries are kept but marked
//! undecryptable rather than being silently dropped.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as B64;

/// Encrypt a password with DPAPI. Returns base64 blob.
#[cfg(target_os = "windows")]
pub fn encrypt(plain: &str) -> Result<String, String> {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::LocalFree;
    use windows::Win32::Security::Cryptography::{
        CryptProtectData, CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN,
    };

    let mut in_data = plain.as_bytes().to_vec();
    let input = CRYPT_INTEGER_BLOB {
        cbData: in_data.len() as u32,
        pbData: in_data.as_mut_ptr(),
    };
    let mut output = CRYPT_INTEGER_BLOB::default();

    unsafe {
        CryptProtectData(
            &input,
            PCWSTR::null(),
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
        .map_err(|e| format!("CryptProtectData failed: {}", e))?;
    }

    // copy out then free
    let bytes =
        unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec() };
    unsafe {
        let _ = LocalFree(Some(windows::Win32::Foundation::HLOCAL(output.pbData as _)));
    }

    Ok(B64.encode(bytes))
}

/// Decrypt a base64 DPAPI blob back to plaintext.
#[cfg(target_os = "windows")]
pub fn decrypt(b64: &str) -> Result<String, String> {
    use windows::Win32::Foundation::LocalFree;
    use windows::Win32::Security::Cryptography::{
        CryptUnprotectData, CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN,
    };

    // make the buffer owned so the pointer stays valid through the call
    let mut in_data = B64
        .decode(b64.trim())
        .map_err(|e| format!("bad base64: {}", e))?;
    let input = CRYPT_INTEGER_BLOB {
        cbData: in_data.len() as u32,
        pbData: in_data.as_mut_ptr(),
    };
    let mut output = CRYPT_INTEGER_BLOB::default();

    unsafe {
        CryptUnprotectData(
            &input,
            None,
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
        .map_err(|e| format!("CryptUnprotectData failed: {}", e))?;
    }

    let bytes =
        unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec() };
    unsafe {
        let _ = LocalFree(Some(windows::Win32::Foundation::HLOCAL(output.pbData as _)));
    }

    String::from_utf8(bytes).map_err(|_| "password is not valid UTF-8".into())
}

/// Non-Windows stubs (dev builds on the CI's Linux test job).
#[cfg(not(target_os = "windows"))]
pub fn encrypt(plain: &str) -> Result<String, String> {
    // plain obfuscation only — never used on real Windows builds
    Ok(B64.encode(plain.as_bytes()))
}

#[cfg(not(target_os = "windows"))]
pub fn decrypt(b64: &str) -> Result<String, String> {
    let bytes = B64
        .decode(b64.trim())
        .map_err(|e| format!("bad base64: {}", e))?;
    String::from_utf8(bytes).map_err(|_| "password is not valid UTF-8".into())
}

#[cfg(test)]
mod tests {
    #[test]
    fn roundtrip_stub() {
        // works on both windows and linux; on windows it roundtrips DPAPI
        let e = super::encrypt("hunter2!").unwrap();
        assert_ne!(e, "hunter2!");
        assert_eq!(super::decrypt(&e).unwrap(), "hunter2!");
    }
}
