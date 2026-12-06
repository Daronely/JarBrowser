//! Windows-only: swap the exe's icon resource (RT_ICON / RT_GROUP_ICON)
//! with one of the 16 embedded jar icons, keeping the JARB marker intact.
//! Ported from v2 (proven code) and used by the launcher's rename/recolor.

use std::path::Path;

const ICONS: [&[u8]; 16] = [
    include_bytes!("../assets/icons/jar_0.ico"),
    include_bytes!("../assets/icons/jar_1.ico"),
    include_bytes!("../assets/icons/jar_2.ico"),
    include_bytes!("../assets/icons/jar_3.ico"),
    include_bytes!("../assets/icons/jar_4.ico"),
    include_bytes!("../assets/icons/jar_5.ico"),
    include_bytes!("../assets/icons/jar_6.ico"),
    include_bytes!("../assets/icons/jar_7.ico"),
    include_bytes!("../assets/icons/jar_8.ico"),
    include_bytes!("../assets/icons/jar_9.ico"),
    include_bytes!("../assets/icons/jar_10.ico"),
    include_bytes!("../assets/icons/jar_11.ico"),
    include_bytes!("../assets/icons/jar_12.ico"),
    include_bytes!("../assets/icons/jar_13.ico"),
    include_bytes!("../assets/icons/jar_14.ico"),
    include_bytes!("../assets/icons/jar_15.ico"),
];

/// marker appended to every family exe (must match jarbrowser_lib::MARKER)
const MARKER: &[u8] = b"JARBROWSER-INSTANCE-MARKER-v1";

struct IcoImage {
    width: u8,  // 0 means 256
    height: u8, // 0 means 256
    data: Vec<u8>,
}

fn parse_ico(ico: &[u8]) -> Result<Vec<IcoImage>, String> {
    if ico.len() < 6 {
        return Err("ico too short".into());
    }
    let count = u16::from_le_bytes([ico[4], ico[5]]) as usize;
    let mut out = Vec::new();
    let mut off = 6;
    for _ in 0..count {
        if off + 16 > ico.len() {
            return Err("ico truncated".into());
        }
        let w = ico[off];
        let h = ico[off + 1];
        let size = u32::from_le_bytes([ico[off + 8], ico[off + 9], ico[off + 10], ico[off + 11]]);
        let img_off = u32::from_le_bytes([
            ico[off + 12],
            ico[off + 13],
            ico[off + 14],
            ico[off + 15],
        ]) as usize;
        if img_off + size as usize > ico.len() {
            return Err("ico entry out of range".into());
        }
        out.push(IcoImage {
            width: w,
            height: h,
            data: ico[img_off..img_off + size as usize].to_vec(),
        });
        off += 16;
    }
    Ok(out)
}

/// ICONDIR + ICONDIRENTRY entries referencing resource ids 1..n
fn build_group(images: &[IcoImage]) -> Result<Vec<u8>, String> {
    let mut g: Vec<u8> = Vec::new();
    g.extend_from_slice(&0u16.to_le_bytes()); // reserved
    g.extend_from_slice(&1u16.to_le_bytes()); // type = icon
    g.extend_from_slice(&(images.len() as u16).to_le_bytes());
    for (i, im) in images.iter().enumerate() {
        let size = im.data.len() as u32;
        g.push(im.width);
        g.push(im.height);
        g.push(0); // color count
        g.push(0); // reserved
        g.extend_from_slice(&1u16.to_le_bytes()); // planes (1 — 0 makes some icon consumers reject the group)
        g.extend_from_slice(&32u16.to_le_bytes()); // bit count
        g.extend_from_slice(&size.to_le_bytes());
        g.extend_from_slice(&((i + 1) as u16).to_le_bytes()); // resource id
    }
    Ok(g)
}

fn strip_marker(path: &Path) {
    use std::io::{Read, Seek, SeekFrom};
    if let Ok(md) = std::fs::metadata(path) {
        let len = md.len();
        if len >= MARKER.len() as u64 {
            if let Ok(mut f) = std::fs::OpenOptions::new().read(true).open(path) {
                if f.seek(SeekFrom::End(-(MARKER.len() as i64))).is_ok() {
                    let mut buf = vec![0u8; MARKER.len()];
                    if f.read_exact(&mut buf).is_ok() && buf == MARKER {
                        if let Ok(fw) = std::fs::OpenOptions::new().write(true).open(path) {
                            let _ = fw.set_len(len - MARKER.len() as u64);
                        }
                    }
                }
            }
        }
    }
}

fn append_marker(path: &Path) -> std::io::Result<()> {
    use std::io::Write;
    let mut f = std::fs::OpenOptions::new()
        .append(true)
        .create(false)
        .open(path)?;
    f.write_all(MARKER)
}

/// Replace the exe's icon with jar icon #`color` (0..16), preserving the
/// trailing family marker. Called by the launcher on create/rename/recolor.
pub fn swap_icon(path: &Path, color: usize) -> Result<(), String> {
    use windows::core::PCWSTR;
    use windows::Win32::System::LibraryLoader::{
        BeginUpdateResourceW, EndUpdateResourceW, UpdateResourceW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{RT_GROUP_ICON, RT_ICON};

    let ico = ICONS[color % 16];
    let images = parse_ico(ico)?;

    // resource updates write at file offsets and can clobber the trailing
    // marker: strip it first, re-append after — and if ANYTHING goes wrong
    // below, the marker is still restored before we return. A lost marker
    // means the jar vanishes from the launcher forever (has_marker is the
    // family membership check), so that failure mode is unacceptable.
    strip_marker(path);

    // marker comes back no matter which branch we take
    let guard = MarkerGuard(path);

    let wide_path: Vec<u16> = path
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        // bDeleteExistingResources = FALSE (merge, not wipe): TRUE deleted
        // EVERY resource in the exe — the version block (ProductVersion etc.)
        // and the manifest went with it, so every restamped jar shipped as
        // a "metadata-less" exe. Merge mode still overwrites our icon ids
        // and the group; unrelated resources survive. Orphaned icon ids
        // (when the new set is smaller than the old) stay unreferenced —
        // harmless bytes.
        let handle = BeginUpdateResourceW(PCWSTR(wide_path.as_ptr()), false)
            .map_err(|e| format!("BeginUpdateResource: {}", e))?;
        // from here on the handle MUST be closed on every path: an early `?`
        // used to leave the exe open (and locked) for the life of the
        // process, so the MarkerGuard below could not re-append the family
        // marker — the jar silently disappeared from the launcher.
        let mut update = UpdateGuard { handle, closed: false };

        let lang: u16 = 0x0409; // en-US

        for (i, img) in images.iter().enumerate() {
            // MAKEINTRESOURCE: the "name" is the numeric id in the low word
            let id = PCWSTR((i + 1) as *const u16);
            UpdateResourceW(
                update.handle,
                RT_ICON,
                id,
                lang,
                Some(img.data.as_ptr() as *const core::ffi::c_void),
                img.data.len() as u32,
            )
            .map_err(|e| format!("UpdateResourceW RT_ICON: {}", e))?;
        }

        let group = build_group(&images)?;
        UpdateResourceW(
            update.handle,
            RT_GROUP_ICON,
            // MAKEINTRESOURCE(1) — resource id 1, not a string pointer
            #[allow(clippy::manual_dangling_ptr)]
            PCWSTR(1usize as *const u16),
            lang,
            Some(group.as_ptr() as *const core::ffi::c_void),
            group.len() as u32,
        )
        .map_err(|e| format!("UpdateResourceW RT_GROUP_ICON: {}", e))?;

        // commit the update. EndUpdateResourceW's second parameter is
        // fDiscard: TRUE throws the update away, FALSE writes it — the old
        // `true` silently discarded EVERY icon swap (recolor never landed).
        let commit = EndUpdateResourceW(update.handle, false);
        // the handle is consumed either way — never let Drop close it again
        update.closed = true;
        commit.map_err(|e| format!("EndUpdateResource: {}", e))?;
    }

    // the marker is the jar's family membership: without it the jar is in the
    // folder but never listed. Surface a failure instead of returning Ok(()).
    guard.result()
}

/// Closes the resource-update handle on every exit path. `fDiscard = true`
/// throws the half-written update away, which is exactly what we want when
/// anything failed mid-way.
struct UpdateGuard {
    handle: windows::Win32::Foundation::HANDLE,
    /// set once EndUpdateResourceW has been called: the handle is consumed by
    /// that call, and calling it again on a stale handle is undefined — it
    /// used to be the second close on every failed commit
    closed: bool,
}

impl Drop for UpdateGuard {
    fn drop(&mut self) {
        if self.closed {
            return;
        }
        use windows::Win32::System::LibraryLoader::EndUpdateResourceW;
        unsafe {
            // fDiscard = true: throw the half-written update away
            let _ = EndUpdateResourceW(self.handle, true);
        }
        self.closed = true;
    }
}

/// Restores the family marker on drop — even on the `?`-early-return paths
/// and even on a panic unwind — so a jar can never end up unlisted. The
/// caller learns about a failure through `MarkerGuard::result()`; a jar with
/// no marker is invisible in the launcher, which is the one outcome we must
/// never ship silently.
struct MarkerGuard<'a>(&'a Path);

impl Drop for MarkerGuard<'_> {
    fn drop(&mut self) {
        if !jarbrowser_lib::marker_present(self.0) {
            let _ = append_marker(self.0);
        }
    }
}

impl MarkerGuard<'_> {
    /// Verify the marker landed; retries because Windows can hold a just
    /// rewritten exe for a few milliseconds.
    fn result(&self) -> Result<(), String> {
        if jarbrowser_lib::marker_present(self.0) {
            return Ok(());
        }
        let mut last = String::new();
        for _ in 0..12 {
            match append_marker(self.0) {
                Ok(()) => {
                    if jarbrowser_lib::marker_present(self.0) {
                        return Ok(());
                    }
                    last = "marker not readable after append".into();
                }
                Err(e) => last = e.to_string(),
            }
            std::thread::sleep(std::time::Duration::from_millis(40));
        }
        Err(format!("family marker could not be restored: {}", last))
    }
}
