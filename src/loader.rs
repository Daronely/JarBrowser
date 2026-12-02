//! Embedded WebView2Loader.dll bootstrapper.
//!
//! The exe statically imports five symbols from WebView2Loader.dll, but those
//! symbols are actually served by the trampolines defined in `main.rs`
//! (global_asm). At startup we extract the real 160 KB loader DLL from the exe
//! itself, LoadLibrary it from our data directory and fill the trampoline
//! pointer table. This keeps the whole browser in ONE portable .exe file.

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

    let need_write = match fs::metadata(&dll_path) {
        Ok(m) => m.len() != EMBEDDED_LOADER.len() as u64,
        Err(_) => true,
    };
    if need_write {
        fs::write(&dll_path, EMBEDDED_LOADER)
            .map_err(|e| format!("cannot write {}: {}", dll_path.display(), e))?;
    }

    unsafe {
        let mut module =
            LoadLibraryW(PCWSTR(wide(dll_path.to_string_lossy().as_ref()).as_ptr()));

        if module.is_err() {
            // Maybe a stale/corrupt file: rewrite and retry once.
            let _ = fs::write(&dll_path, EMBEDDED_LOADER);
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
