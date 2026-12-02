use crate::storage::{atomic_write, Result, Store};
use serde::{Deserialize, Serialize};
use std::{fs, path::Path, time::Duration};
use uuid::Uuid;
use windows::{
    core::{Interface, PCWSTR},
    Win32::{
        Foundation::{GlobalFree, LocalFree, HANDLE, HLOCAL, HWND},
        Security::Cryptography::{
            CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
        },
        System::{
            DataExchange::{
                CloseClipboard, EmptyClipboard, GetClipboardSequenceNumber, OpenClipboard,
                SetClipboardData,
            },
            Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE},
        },
    },
};
use wry::{WebView, WebViewExtWindows};

pub fn protect(data: &[u8]) -> Result<Vec<u8>> {
    unsafe {
        let input = CRYPT_INTEGER_BLOB {
            cbData: data.len().try_into()?,
            pbData: data.as_ptr() as *mut u8,
        };
        let mut out = CRYPT_INTEGER_BLOB::default();
        CryptProtectData(
            &input,
            PCWSTR::null(),
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out,
        )?;
        let result = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        LocalFree(HLOCAL(out.pbData as *mut _));
        Ok(result)
    }
}

pub fn unprotect(data: &[u8]) -> Result<Vec<u8>> {
    unsafe {
        let input = CRYPT_INTEGER_BLOB {
            cbData: data.len().try_into()?,
            pbData: data.as_ptr() as *mut u8,
        };
        let mut out = CRYPT_INTEGER_BLOB::default();
        CryptUnprotectData(
            &input,
            None,
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out,
        )?;
        let result = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        LocalFree(HLOCAL(out.pbData as *mut _));
        Ok(result)
    }
}

#[derive(Serialize, Deserialize)]
pub struct Entry {
    pub id: Uuid,
    pub site: String,
    pub username: String,
    pub password: String,
}

pub fn read(store: &Store, id: Uuid) -> Result<Vec<Entry>> {
    store.profile(id)?;
    let p = store.profile_dir(id).join("vault.bin");
    if !p.exists() {
        return Ok(vec![]);
    }
    Ok(serde_json::from_slice(&unprotect(&fs::read(p)?)?)?)
}

pub fn save(
    store: &Store,
    id: Uuid,
    site: String,
    username: String,
    password: String,
) -> Result<()> {
    if site.trim().is_empty() || username.trim().is_empty() || password.is_empty() {
        return Err("Site, username and password are required".into());
    }
    if site.len() > 2048 || username.len() > 4096 || password.len() > 16384 {
        return Err("Entry exceeds allowed size".into());
    }
    let _lock = store.registry_lock()?;
    let mut entries = read(store, id)?;
    if let Some(e) = entries
        .iter_mut()
        .find(|e| e.site == site && e.username == username)
    {
        e.password = password;
    } else {
        entries.push(Entry {
            id: Uuid::new_v4(),
            site,
            username,
            password,
        });
    }
    atomic_write(
        &store.profile_dir(id).join("vault.bin"),
        &protect(&serde_json::to_vec(&entries)?)?,
    )
}

pub fn delete(store: &Store, id: Uuid, entry_id: Uuid) -> Result<()> {
    let _lock = store.registry_lock()?;
    let mut entries = read(store, id)?;
    entries.retain(|e| e.id != entry_id);
    atomic_write(
        &store.profile_dir(id).join("vault.bin"),
        &protect(&serde_json::to_vec(&entries)?)?,
    )
}

pub fn copy_password(store: &Store, id: Uuid, entry_id: Uuid) -> Result<()> {
    let entries = read(store, id)?;
    let entry = entries
        .iter()
        .find(|e| e.id == entry_id)
        .ok_or("Password entry not found")?;
    let mut wide: Vec<u16> = entry.password.encode_utf16().chain(Some(0)).collect();
    unsafe {
        OpenClipboard(HWND::default())?;
        let result = (|| -> Result<u32> {
            EmptyClipboard()?;
            let mem = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2)?;
            let dst = GlobalLock(mem);
            if dst.is_null() {
                let _ = GlobalFree(mem);
                return Err("Unable to lock clipboard memory".into());
            }
            std::ptr::copy_nonoverlapping(wide.as_ptr(), dst as *mut u16, wide.len());
            let _ = GlobalUnlock(mem);
            if let Err(e) = SetClipboardData(13, HANDLE(mem.0)) {
                let _ = GlobalFree(mem);
                return Err(e.into());
            }
            Ok(GetClipboardSequenceNumber())
        })();
        let _ = CloseClipboard();
        wide.fill(0);
        let sequence = result?;
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(30));
            if GetClipboardSequenceNumber() == sequence && OpenClipboard(HWND::default()).is_ok() {
                if GetClipboardSequenceNumber() == sequence {
                    let _ = EmptyClipboard();
                }
                let _ = CloseClipboard();
            }
        });
    }
    Ok(())
}

#[derive(Serialize, Deserialize)]
struct SessionCookie {
    name: String,
    value: String,
    domain: String,
    path: String,
    secure: bool,
    http_only: bool,
    same_site: u8,
}

pub fn save_sessions(view: &WebView, path: &Path) -> Result<()> {
    let mut session = Vec::new();
    for c in view.cookies()? {
        if c.expires_datetime().is_none() {
            session.push(SessionCookie {
                name: c.name().into(),
                value: c.value().into(),
                domain: c.domain().unwrap_or_default().into(),
                path: c.path().unwrap_or("/").into(),
                secure: c.secure().unwrap_or(false),
                http_only: c.http_only().unwrap_or(false),
                same_site: match c.same_site() {
                    Some(wry::cookie::SameSite::Strict) => 2,
                    Some(wry::cookie::SameSite::Lax) => 1,
                    _ => 0,
                },
            });
        }
    }
    atomic_write(path, &protect(&serde_json::to_vec(&session)?)?)
}

pub fn restore_sessions(view: &WebView, path: &Path) -> Result<()> {
    if !path.exists() {
        return Ok(());
    }
    let session: Vec<SessionCookie> = serde_json::from_slice(&unprotect(&fs::read(path)?)?)?;
    unsafe {
        let core: webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_2 =
            view.controller().CoreWebView2()?.cast()?;
        let manager = core.CookieManager()?;
        for c in session {
            if c.domain.is_empty() {
                continue;
            }
            let cookie = manager.CreateCookie(
                &windows::core::HSTRING::from(c.name),
                &windows::core::HSTRING::from(c.value),
                &windows::core::HSTRING::from(c.domain),
                &windows::core::HSTRING::from(c.path),
            )?;
            cookie.SetIsSecure(c.secure)?;
            cookie.SetIsHttpOnly(c.http_only)?;
            cookie.SetSameSite(
                webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_COOKIE_SAME_SITE_KIND(
                    c.same_site as i32,
                ),
            )?;
            manager.AddOrUpdateCookie(&cookie)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dpapi_roundtrip() {
        let original = b"test-password-cookie";
        let blob = protect(original).unwrap();
        assert_ne!(&blob, original);
        assert_eq!(unprotect(&blob).unwrap(), original);
    }
}
