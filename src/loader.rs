//! Embedded WebView2Loader.dll bootstrapper.
//!
//! The exe statically imports five symbols from WebView2Loader.dll, served by
//! the trampolines in main.rs (global_asm). At startup we extract the real
//! 160 KB loader DLL from the exe itself into the data root, LoadLibrary it
//! and fill the trampoline pointer table — one portable .exe, no DLL beside it.

use std::fs;
use std::path::Path;

use windows::core::{s, PCWSTR};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

/// The x64 WebView2Loader.dll, embedded at build time.
const EMBEDDED_LOADER: &[u8] = include_bytes!("../assets/WebView2Loader.dll");

extern "C" {
    static mut JARB_PTR_CompareBrowserVersions: *mut core::ffi::c_void;
    static mut JARB_PTR_CreateCoreWebView2Environment: *mut core::ffi::c_void;
    static mut JARB_PTR_CreateCoreWebView2EnvironmentWithOptions: *mut core::ffi::c_void;
    static mut JARB_PTR_GetAvailableCoreWebView2BrowserVersionString: *mut core::ffi::c_void;
    static mut JARB_PTR_GetAvailableCoreWebView2BrowserVersionStringWithOptions: *mut core::ffi::c_void;
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Prepare `bin_dir`, write the loader DLL there if needed, load it and point
/// the trampolines at the real functions.
pub fn init(bin_dir: &Path) -> Result<(), String> {
    fs::create_dir_all(bin_dir)
        .map_err(|e| format!("cannot create {}: {}", bin_dir.display(), e))?;
    let dll_path = bin_dir.join("WebView2Loader.dll");

    // Validate by CONTENT, not just length, and replace ATOMICALLY: two jars
    // starting at once used to race on a truncate-then-write of the same path
    // and one of them LoadLibrary'd a half-written DLL (fatal at startup).
    let need_write = match fs::read(&dll_path) {
        Ok(bytes) => bytes.as_slice() != EMBEDDED_LOADER,
        Err(_) => true,
    };
    if need_write {
        let tmp = bin_dir.join(format!("WebView2Loader.{}.tmp", std::process::id()));
        fs::write(&tmp, EMBEDDED_LOADER)
            .map_err(|e| format!("cannot write {}: {}", tmp.display(), e))?;
        // rename over a DLL another process already image-mapped fails on
        // Windows; that process is fine (it holds the old, valid image), so
        // tolerate the error instead of dying
        if let Err(e) = fs::rename(&tmp, &dll_path) {
            if !dll_path.exists() {
                let _ = fs::remove_file(&tmp);
                return Err(format!("cannot install {}: {}", dll_path.display(), e));
            }
            let _ = fs::remove_file(&tmp);
        }
    }

    unsafe {
        let mut module =
            LoadLibraryW(PCWSTR(wide(dll_path.to_string_lossy().as_ref()).as_ptr()));

        if module.is_err() {
            // Maybe a stale/corrupt file: rewrite and retry once — ATOMICALLY,
            // like above. `fs::write` truncates in place, so another jar
            // starting at the same moment could LoadLibrary a half-written DLL
            // (fatal at startup).
            let tmp = bin_dir.join(format!("WebView2Loader.{}.retry.tmp", std::process::id()));
            if fs::write(&tmp, EMBEDDED_LOADER).is_ok() && fs::rename(&tmp, &dll_path).is_err() {
                let _ = fs::remove_file(&tmp);
            }
            module = LoadLibraryW(PCWSTR(wide(dll_path.to_string_lossy().as_ref()).as_ptr()));
        }

        let h = module.map_err(|e| format!("LoadLibrary WebView2Loader.dll failed: {}", e))?;

        macro_rules! resolve {
            ($ptr:expr, $name:literal) => {{
                let proc = GetProcAddress(h, s!($name));
                match proc {
                    Some(f) => {
                        $ptr = f as *mut core::ffi::c_void;
                    }
                    None => return Err(format!("GetProcAddress({}) failed", $name)),
                }
            }};
        }

        resolve!(JARB_PTR_CompareBrowserVersions, "CompareBrowserVersions");
        resolve!(JARB_PTR_CreateCoreWebView2Environment, "CreateCoreWebView2Environment");
        resolve!(
            JARB_PTR_CreateCoreWebView2EnvironmentWithOptions,
            "CreateCoreWebView2EnvironmentWithOptions"
        );
        resolve!(
            JARB_PTR_GetAvailableCoreWebView2BrowserVersionString,
            "GetAvailableCoreWebView2BrowserVersionString"
        );
        resolve!(
            JARB_PTR_GetAvailableCoreWebView2BrowserVersionStringWithOptions,
            "GetAvailableCoreWebView2BrowserVersionStringWithOptions"
        );
    }

    Ok(())
}
