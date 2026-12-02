//! Self-replication: "Create new browser" copies the running exe into a new
//! randomly-named exe in the same folder, swaps its embedded icon to a random
//! color and tags the file with a marker so the control panel can recognise
//! family members. Each new exe automatically gets a fully isolated profile
//! (cookies / sessions / storage) because profiles are keyed by exe name.

use std::fs;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::profile::{InstanceInfo, Profile, PALETTE};

/// Appended to the end of every JarBrowser family exe.
pub const MARKER: &[u8] = b"JARBROWSER-INSTANCE-MARKER-v1";

/// Jar icons per palette color (multi-size ico: 16, 32, 48, 256).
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

const WORDS: [&str; 40] = [
    "Aurora", "Basalt", "Cedar", "Comet", "Cobalt", "Crater", "Cygnus", "Dune", "Eclipse",
    "Ember", "Falcon", "Flint", "Fusion", "Garnet", "Harbor", "Ion", "Juniper", "Kestrel",
    "Lagoon", "Magma", "Nebula", "Nova", "Obsidian", "Onyx", "Orbit", "Osprey", "Peony",
    "Quartz", "Quasar", "Raven", "Sable", "Sequoia", "Solstice", "Summit", "Teal", "Thistle",
    "Umber", "Vega", "Vertex", "Zephyr",
];

fn has_marker(path: &Path) -> bool {
    match fs::read(path) {
        Ok(data) => data.len() >= MARKER.len() && &data[data.len() - MARKER.len()..] == MARKER,
        Err(_) => false,
    }
}

fn strip_marker(path: &PathBuf) {
    if let Ok(md) = fs::metadata(path) {
        let len = md.len();
        if len >= MARKER.len() as u64 {
            let file = fs::OpenOptions::new().read(true).open(path);
            if let Ok(mut f) = file {
                use std::io::Seek;
                if f.seek(std::io::SeekFrom::End(-(MARKER.len() as i64))).is_ok() {
                    let mut buf = vec![0u8; MARKER.len()];
                    if std::io::Read::read_exact(&mut f, &mut buf).is_ok() && buf == MARKER {
                        // truncate
                        if let Ok(fw) = OpenOptions::new().write(true).open(path) {
                            let _ = fw.set_len(len - MARKER.len() as u64);
                        }
                    }
                }
            }
        }
    }
}

fn append_marker(path: &PathBuf) -> std::io::Result<()> {
    let mut f = OpenOptions::new().append(true).create(false).open(path)?;
    f.write_all(MARKER)
}

/// List every family exe in the exe's own directory.
pub fn list_instances(p: &Profile) -> Vec<InstanceInfo> {
    let mut out: Vec<InstanceInfo> = Vec::new();
    let rd = match fs::read_dir(&p.exe_dir) {
        Ok(rd) => rd,
        Err(_) => {
            out.push(InstanceInfo {
                name: p.name.clone(),
                color: p.color,
                exe_path: p.exe_path.clone(),
                data_dir: p.data_dir.clone(),
                is_self: true,
            });
            return out;
        }
    };
    for e in rd.flatten() {
        let path = e.path();
        if path.extension().and_then(|x| x.to_str()) != Some("exe") {
            continue;
        }
        if !has_marker(&path) {
            continue;
        }
        let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        if stem.is_empty() {
            continue;
        }
        let name = stem.to_string();
        let color = p.color_for(&name);
        out.push(InstanceInfo {
            exe_path: path,
            data_dir: p.base_dir.join("profiles").join(&name),
            color,
            name,
            is_self: false,
        });
    }
    for inst in out.iter_mut() {
        if inst.name == p.name {
            inst.is_self = true;
            inst.color = p.color;
            inst.data_dir = p.data_dir.clone();
            inst.exe_path = p.exe_path.clone();
        }
    }
    // make sure self is listed even if its marker was not found (first run)
    if !out.iter().any(|i| i.is_self) {
        out.push(InstanceInfo {
            name: p.name.clone(),
            color: p.color,
            exe_path: p.exe_path.clone(),
            data_dir: p.data_dir.clone(),
            is_self: true,
        });
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

fn random_candidate(existing: &dyn Fn(&str) -> bool) -> String {
    use rand::Rng;
    let mut rng = rand::thread_rng();
    for _ in 0..50 {
        let w = WORDS[rng.gen_range(0..WORDS.len())];
        if !existing(w) {
            return w.into();
        }
    }
    // fall back to word + digits
    for _ in 0..200 {
        let w = WORDS[rng.gen_range(0..WORDS.len())];
        let c = format!("{}{}", w, rng.gen_range(100..1000));
        if !existing(&c) {
            return c;
        }
    }
    format!("Jar{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(0))
}

/// Create a brand new browser exe next to the current one.
pub fn create_new(p: &Profile) -> Result<InstanceInfo, String> {
    let instances = list_instances(p);
    let taken: Vec<String> = instances.iter().map(|i| i.name.clone()).collect();
    let name = random_candidate(&|s| taken.iter().any(|t| t.eq_ignore_ascii_case(s)));

    // pick a color different from the current one when possible
    let mut color = crate::profile::rand_color();
    if color == p.color {
        color = (color + 1) % 16;
    }

    let target = p.exe_dir.join(format!("{}.exe", name));
    fs::copy(&p.exe_path, &target).map_err(|e| format!("کپی کردن فایل ناموفق بود: {}", e))?;

    // normalize: strip inherited marker, then swap icon, then re-tag
    strip_marker(&target);
    if let Err(e) = swap_icon(&target, color) {
        p.log(&format!("icon swap failed for {}: {}", name, e));
    }
    append_marker(&target).map_err(|e| format!("نشان‌گذاری فایل ناموفق بود: {}", e))?;

    // data dir for the new instance
    let data_dir = p.base_dir.join("profiles").join(&name);
    let _ = fs::create_dir_all(data_dir.join("wv2"));

    // register color
    let mut reg = p.registry();
    reg.insert(
        name.clone(),
        serde_json::json!({ "color": color, "created": std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) }),
    );
    p.save_registry(&reg);

    p.log(&format!("created instance {} color {}", name, color));

    Ok(InstanceInfo {
        name,
        color,
        exe_path: target,
        data_dir,
        is_self: false,
    })
}

/// Delete an instance: its exe and its whole data folder.
pub fn delete_instance(p: &Profile, name: &str) -> Result<(), String> {
    if name == p.name {
        return Err("این خودِ همین مرورگر است! حذفش کنی همین فایل اجرایی پاک می‌شود.".into());
    }
    let exe = p.exe_dir.join(format!("{}.exe", name));
    let mut had_errors = Vec::new();
    if exe.exists() {
        if let Err(e) = fs::remove_file(&exe) {
            had_errors.push(format!("حذف فایل exe: {}", e));
        }
    }
    let data = p.base_dir.join("profiles").join(name);
    if data.exists() {
        if let Err(e) = fs::remove_dir_all(&data) {
            had_errors.push(format!("حذف پوشه داده: {}", e));
        }
    }
    p.remove_registry(name);
    p.log(&format!("deleted instance {}", name));
    if had_errors.is_empty() {
        Ok(())
    } else {
        Err(had_errors.join(" | "))
    }
}

/// Open a data folder in Windows Explorer.
pub fn open_folder(path: &PathBuf) {
    let _ = Command::new("explorer").arg(path).spawn();
}

// ---------------------------------------------------------------- icon swap

/// Replace the exe's icon resources with the colored jar icon.
fn swap_icon(path: &Path, color: usize) -> Result<(), String> {
    use windows::core::PCWSTR;
    use windows::Win32::System::LibraryLoader::{
        BeginUpdateResourceW, EndUpdateResourceW, UpdateResourceW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{RT_GROUP_ICON, RT_ICON};

    let ico = ICONS[color % 16];
    let images = parse_ico(ico)?;

    unsafe {
        let wide_path: Vec<u16> = path
            .to_string_lossy()
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let handle = BeginUpdateResourceW(PCWSTR(wide_path.as_ptr()), true)
            .map_err(|e| format!("BeginUpdateResource: {}", e))?;

        let lang: u16 = 0x0409; // en-US

        // write each RT_ICON with ids 1..n
        for (i, img) in images.iter().enumerate() {
            let id = PCWSTR((i + 1) as usize as *const u16);
            UpdateResourceW(
                handle,
                RT_ICON,
                id,
                lang,
                Some(img.data.as_ptr() as *const core::ffi::c_void),
                img.data.len() as u32,
            )
            .map_err(|e| format!("UpdateResourceW RT_ICON: {}", e))?;
        }

        // write RT_GROUP_ICON id 1
        let group = build_group(&images)?;
        UpdateResourceW(
            handle,
            RT_GROUP_ICON,
            PCWSTR(1usize as *const u16),
            lang,
            Some(group.as_ptr() as *const core::ffi::c_void),
            group.len() as u32,
        )
        .map_err(|e| format!("UpdateResourceW RT_GROUP_ICON: {}", e))?;

        EndUpdateResourceW(handle, false).map_err(|e| format!("EndUpdateResource: {}", e))?;
    }
    Ok(())
}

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

/// ICONDIR + ICONDIRENTRY entries referencing ids 1..n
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
        g.extend_from_slice(&0u16.to_le_bytes()); // planes
        g.extend_from_slice(&32u16.to_le_bytes()); // bit count
        g.extend_from_slice(&size.to_le_bytes());
        g.extend_from_slice(&((i + 1) as u16).to_le_bytes()); // resource id
    }
    Ok(g)
}

/// Persian-friendly helper used by the panel: color dot hex.
pub fn color_hex(color: usize) -> &'static str {
    PALETTE[color % 16]
}
