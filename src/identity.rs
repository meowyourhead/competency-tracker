//! Identity of the current user and machine.

/// Include the domain (or computer for local users) to distinguish namesakes.
#[cfg(windows)]
pub(crate) fn windows_account() -> Option<String> {
    use windows_sys::Win32::Security::Authentication::Identity::{
        GetUserNameExW, NameSamCompatible,
    };
    let mut buf = [0u16; 512];
    let mut len = buf.len() as u32;
    // SAFETY: len is the writable capacity of buf in UTF-16 units.
    if !unsafe { GetUserNameExW(NameSamCompatible, buf.as_mut_ptr(), &mut len) } {
        return None;
    }
    let account = String::from_utf16(&buf[..len as usize]).ok()?;
    let (domain, name) = account.split_once('\\')?;
    (!domain.is_empty() && !name.is_empty()).then_some(account)
}
#[cfg(not(windows))]
pub(crate) fn windows_account() -> Option<String> {
    None
}

/// Use the Windows account token, independent of environment overrides.
pub fn windows_username() -> String {
    #[cfg(windows)]
    {
        get_user_name_w().unwrap_or_else(|| "unknown".into())
    }
    #[cfg(not(windows))]
    {
        std::env::var("USER").unwrap_or_else(|_| "unknown".into())
    }
}

/// `COMPUTERNAME`, falling back to `"unknown-pc"`.
pub fn machine_name() -> String {
    match std::env::var("COMPUTERNAME") {
        Ok(m) if !m.trim().is_empty() => m.trim().to_string(),
        _ => "unknown-pc".to_string(),
    }
}

#[cfg(windows)]
fn get_user_name_w() -> Option<String> {
    use windows_sys::Win32::System::WindowsProgramming::GetUserNameW;
    let mut buf = [0u16; 257];
    let mut len = buf.len() as u32;
    // SAFETY: buf is valid for `len` u16s; len is updated to include the NUL.
    let ok = unsafe { GetUserNameW(buf.as_mut_ptr(), &mut len) };
    if ok == 0 || len < 2 {
        return None;
    }
    let s = String::from_utf16_lossy(&buf[..(len as usize - 1)]);
    let s = s.trim().to_string();
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

#[cfg(windows)]
pub(crate) fn admin_password_matches(password: &str) -> bool {
    use windows_sys::Win32::Security::Cryptography::{
        BCryptDeriveKeyPBKDF2, BCRYPT_HMAC_SHA256_ALG_HANDLE,
    };
    const SALT: &[u8] = b"competency-tracker-admin-v1";
    const EXPECTED: [u8; 32] = [
        61, 96, 67, 222, 122, 134, 132, 234, 27, 18, 37, 69, 184, 37, 107, 64, 37, 102, 51, 70,
        232, 232, 148, 187, 7, 91, 69, 10, 186, 94, 235, 133,
    ];
    let mut result = [0u8; 32];
    // SAFETY: the input slices and output buffer remain valid for the supplied lengths.
    let status = unsafe {
        BCryptDeriveKeyPBKDF2(
            BCRYPT_HMAC_SHA256_ALG_HANDLE,
            password.as_ptr(),
            password.len() as u32,
            SALT.as_ptr(),
            SALT.len() as u32,
            600_000,
            result.as_mut_ptr(),
            32,
            0,
        )
    };
    status == 0 && result == EXPECTED
}

#[cfg(not(windows))]
pub(crate) fn admin_password_matches(_: &str) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn username_non_empty() {
        assert!(!windows_username().is_empty());
    }

    #[test]
    fn machine_non_empty() {
        assert!(!machine_name().is_empty());
    }
}
