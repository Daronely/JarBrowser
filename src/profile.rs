//! Profile & data management. All browser data lives in `C:\JarBrowser`
//! (fallback: %LOCALAPPDATA%\JarBrowser). Each browser instance (exe name)
//! gets its own folder under `profiles\<name>`.
//!
//! v2: passwords are DPAPI-encrypted per entry (like Chrome: a DPAPI blob +
//! AES-GCM key sealed by CryptProtectData), a per-URL "never save" list, and
//! per-site visit stats for the Site Data page.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

/// 16 logo colors. Index 0 (amber) is the JarBrowser default.
pub const PALETTE: [&str; 16] = [
    "#FFB020", "#4F8EF7", "#FF5A5F", "#28C76F", "#9B59D0", "#17A2B8", "#E84393", "#F39C12",
    "#5C6BC0", "#8D6E63", "#546E7A", "#9CCC65", "#26C6DA", "#D81B60", "#3B5998", "#757575",
];

/// 32x32 RGBA icon data per color, used for the window / taskbar icon.
const RGBA32: [&[u8]; 16] = [
    include_bytes!("../assets/icons/rgba32/jar_0.rgba"),
    include_bytes!("../assets/icons/rgba32/jar_1.rgba"),
    include_bytes!("../assets/icons/rgba32/jar_2.rgba"),
    include_bytes!("../assets/icons/rgba32/jar_3.rgba"),
    include_bytes!("../assets/icons/rgba32/jar_4.rgba"),
    include_bytes!("../assets/icons/rgba32/jar_5.rgba"),
    include_bytes!("../assets/icons/rgba32/jar_6.rgba"),
    include_bytes!("../assets/icons/rgba32/jar_7.rgba"),
    include_bytes!("../assets/icons/rgba32/jar_8.rgba"),
    include_bytes!("../assets/icons/rgba32/jar_9.rgba"),
    include_bytes!("../assets/icons/rgba32/jar_10.rgba"),
    include_bytes!("../assets/icons/rgba32/jar_11.rgba"),
    include_bytes!("../assets/icons/rgba32/jar_12.rgba"),
    include_bytes!("../assets/icons/rgba32/jar_13.rgba"),
    include_bytes!("../assets/icons/rgba32/jar_14.rgba"),
    include_bytes!("../assets/icons/rgba32/jar_15.rgba"),
];

/// Search engines.
pub const ENGINES: [(&str, &str, &str); 5] = [
    ("google", "Google", "https://www.google.com/search?q="),
    ("bing", "Bing", "https://www.bing.com/search?q="),
    ("duckduckgo", "DuckDuckGo", "https://duckduckgo.com/?q="),
    ("youtube", "YouTube", "https://www.youtube.com/results?search_query="),
    ("wikipedia", "Wikipedia", "https://en.wikipedia.org/w/index.php?search="),
];

#[derive(Serialize, Deserialize, Clone)]
pub struct Config {
    pub engine: String,
    pub created: u64,
    #[serde(default)]
    pub color: usize,
    #[serde(default)]
    pub homepage: String,
}

/// One saved login. `pass` holds a DPAPI blob (base64), never plaintext.
#[derive(Serialize, Deserialize, Clone)]
pub struct VaultEntry {
    pub host: String,
    pub url: String,
    pub user: String,
    /// base64(DPAPI(plaintext password)) — see vault.rs.
    pub enc: String,
    pub title: String,
    pub created: u64,
    #[serde(default)]
    pub used: u64,
}

/// One visited site (for the Site Data page: cookies/sessions/stats).
#[derive(Serialize, Deserialize, Clone)]
pub struct SiteEntry {
    pub host: String,
    pub visits: u64,
    pub first: u64,
    pub last: u64,
}

/// One browser instance discovered on disk.
#[derive(Clone)]
pub struct InstanceInfo {
    pub name: String,
    pub color: usize,
    pub exe_path: PathBuf,
    pub data_dir: PathBuf,
    pub is_self: bool,
}

pub struct Profile {
    pub exe_path: PathBuf,
    pub exe_dir: PathBuf,
    /// Instance name = exe file stem.
    pub name: String,
    /// Root of all data, normally C:\JarBrowser
    pub base_dir: PathBuf,
    /// profiles\<name>
    pub data_dir: PathBuf,
    /// WebView2 user-data folder (cookies, sessions, storage)
    pub wv2_dir: PathBuf,
    pub color: usize,
    pub base_fallback: bool,
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn sanitize_name(stem: &str) -> String {
    let cleaned: String = stem
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.is_empty() {
        "JarBrowser".into()
    } else {
        cleaned
    }
}

impl Profile {
    /// Determine own identity, create the data tree on C:, load/assign color.
    pub fn init() -> Profile {
        let exe_path = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("JarBrowser.exe"));
        let exe_dir = exe_path
            .parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| PathBuf::from("."));
        let stem = exe_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("JarBrowser");
        let name = sanitize_name(stem);

        // Prefer C:\JarBrowser, fall back to %LOCALAPPDATA%\JarBrowser.
        let c_dir = PathBuf::from(r"C:\JarBrowser");
        let (base_dir, base_fallback) = match fs::create_dir_all(&c_dir) {
            Ok(()) => {
                // double check writability
                let probe = c_dir.join(".write-test");
                let writable =
                    fs::write(&probe, b"t").and_then(|_| fs::remove_file(&probe)).is_ok();
                if writable {
                    (c_dir, false)
                } else {
                    (Profile::fallback_dir(), true)
                }
            }
            Err(_) => (Profile::fallback_dir(), true),
        };

        let _ = fs::create_dir_all(base_dir.join("profiles"));
        let _ = fs::create_dir_all(base_dir.join("bin"));

        let data_dir = base_dir.join("profiles").join(&name);
        let _ = fs::create_dir_all(&data_dir);
        let wv2_dir = data_dir.join("wv2");
        let _ = fs::create_dir_all(&wv2_dir);

        let mut p = Profile {
            exe_path,
            exe_dir,
            name,
            base_dir: base_dir.clone(),
            data_dir,
            wv2_dir,
            color: 0,
            base_fallback,
        };

        // ensure config
        if p.config_file().exists() {
            if let Ok(cfg) = p.load_config() {
                p.color = cfg.color;
            }
        } else {
            let cfg = Config {
                engine: "google".into(),
                created: now(),
                color: rand_color(),
                homepage: String::new(),
            };
            let _ = p.save_config(&cfg);
            p.color = cfg.color;
        }

        p.log(&format!(
            "init name={} color={} base={}",
            p.name,
            p.color,
            p.base_dir.display()
        ));
        p
    }

    #[allow(dead_code)]
    fn fallback_dir() -> PathBuf {
        let la = std::env::var("LOCALAPPDATA").unwrap_or_else(|_| {
            std::env::var("USERPROFILE")
                .map(|h| format!("{}\\AppData\\Local", h))
                .unwrap_or_else(|_| ".".into())
        });
        PathBuf::from(la).join("JarBrowser")
    }

    // ---- config ----

    pub fn config_file(&self) -> PathBuf {
        self.data_dir.join("config.json")
    }

    pub fn load_config(&self) -> Result<Config, String> {
        let raw = fs::read_to_string(self.config_file()).map_err(|e| e.to_string())?;
        serde_json::from_str(&raw).map_err(|e| e.to_string())
    }

    pub fn save_config(&self, cfg: &Config) -> Result<(), String> {
        let j = serde_json::to_string_pretty(cfg).map_err(|e| e.to_string())?;
        atomic_write(&self.config_file(), j)
    }

    /// Default search engine, "google" if unset.
    pub fn engine(&self) -> String {
        self.load_config()
            .map(|c| c.engine)
            .unwrap_or_else(|_| "google".into())
    }

    pub fn set_engine(&self, engine: &str) {
        if let Ok(mut cfg) = self.load_config() {
            cfg.engine = engine.into();
            let _ = self.save_config(&cfg);
        }
    }

    // ---- registry (per base dir) ----

    fn registry_file(&self) -> PathBuf {
        self.base_dir.join("instances.json")
    }

    pub fn registry(&self) -> serde_json::Map<String, serde_json::Value> {
        match fs::read_to_string(self.registry_file()) {
            Ok(raw) => serde_json::from_str::<serde_json::Value>(&raw)
                .ok()
                .and_then(|v| v.as_object().cloned())
                .unwrap_or_default(),
            Err(_) => serde_json::Map::new(),
        }
    }

    pub fn save_registry(&self, reg: &serde_json::Map<String, serde_json::Value>) {
        if let Ok(j) = serde_json::to_string_pretty(reg) {
            let _ = atomic_write(&self.registry_file(), j);
        }
    }

    /// Get assigned color for a name, or assign a random one and persist.
    pub fn color_for(&self, name: &str) -> usize {
        let mut reg = self.registry();
        if let Some(v) = reg.get(name) {
            if let Some(c) = v.get("color").and_then(|c| c.as_u64()) {
                return (c % 16) as usize;
            }
        }
        let color = rand_color();
        reg.insert(
            name.into(),
            serde_json::json!({ "color": color, "created": now() }),
        );
        self.save_registry(&reg);
        color
    }

    pub fn remove_registry(&self, name: &str) {
        let mut reg = self.registry();
        reg.remove(name);
        self.save_registry(&reg);
    }

    // ---- vault ----

    fn vault_file(&self) -> PathBuf {
        self.data_dir.join("passwords.json")
    }

    pub fn vault(&self) -> Vec<VaultEntry> {
        match fs::read_to_string(self.vault_file()) {
            Ok(raw) => serde_json::from_str(&raw).unwrap_or_default(),
            Err(_) => Vec::new(),
        }
    }

    pub fn vault_add(&self, entry: VaultEntry) {
        let mut v = self.vault();
        // replace entry with same host+user
        v.retain(|e| !(e.host == entry.host && e.user == entry.user));
        v.push(entry);
        let _ = self.vault_save(&v);
    }

    pub fn vault_del(&self, idx: usize) {
        let mut v = self.vault();
        if idx < v.len() {
            v.remove(idx);
            let _ = self.vault_save(&v);
        }
    }

    fn vault_save(&self, v: &[VaultEntry]) -> Result<(), String> {
        let j = serde_json::to_string_pretty(v).map_err(|e| e.to_string())?;
        atomic_write(&self.vault_file(), j)
    }

    /// Find a saved login for a URL host.
    pub fn vault_match(&self, url: &str) -> Option<VaultEntry> {
        let host = host_of(url);
        let v = self.vault();
        v.into_iter().find(|e| e.host == host)
    }

    // ---- never-save list ----

    fn neversave_file(&self) -> PathBuf {
        self.data_dir.join("neversave.json")
    }

    pub fn never_save(&self) -> Vec<String> {
        match fs::read_to_string(self.neversave_file()) {
            Ok(raw) => serde_json::from_str(&raw).unwrap_or_default(),
            Err(_) => Vec::new(),
        }
    }

    pub fn never_save_add(&self, host: &str) {
        if host.is_empty() {
            return;
        }
        let mut v = self.never_save();
        if !v.iter().any(|h| h == host) {
            v.push(host.into());
            let j = serde_json::to_string_pretty(&v).unwrap_or_default();
            let _ = atomic_write(&self.neversave_file(), j);
        }
    }

    pub fn never_save_clear(&self) {
        let _ = atomic_write(&self.neversave_file(), "[]".into());
    }

    pub fn is_never_save(&self, url: &str) -> bool {
        let host = host_of(url);
        let v = self.never_save();
        v.iter().any(|h| *h == host)
    }

    // ---- site stats ----

    fn sites_file(&self) -> PathBuf {
        self.data_dir.join("sites.json")
    }

    pub fn sites(&self) -> Vec<SiteEntry> {
        match fs::read_to_string(self.sites_file()) {
            Ok(raw) => serde_json::from_str(&raw).unwrap_or_default(),
            Err(_) => Vec::new(),
        }
    }

    pub fn site_touch(&self, url: &str) {
        let host = host_of(url);
        if host.is_empty() || host == "jarbrowser.internal" {
            return;
        }
        let mut v = self.sites();
        match v.iter_mut().find(|s| s.host == host) {
            Some(s) => {
                s.visits += 1;
                s.last = now();
            }
            None => v.push(SiteEntry {
                host,
                visits: 1,
                first: now(),
                last: now(),
            }),
        }
        // keep the file bounded
        v.sort_by(|a, b| b.last.cmp(&a.last));
        v.truncate(400);
        let j = serde_json::to_string_pretty(&v).unwrap_or_default();
        let _ = atomic_write(&self.sites_file(), j);
    }

    pub fn site_remove(&self, host: &str) {
        let mut v = self.sites();
        v.retain(|s| s.host != host);
        let j = serde_json::to_string_pretty(&v).unwrap_or_default();
        let _ = atomic_write(&self.sites_file(), j);
    }

    // ---- misc ----

    /// 32x32 RGBA for the current color, for the taskbar/window icon.
    pub fn window_icon_rgba(&self) -> Vec<u8> {
        RGBA32[self.color % 16].to_vec()
    }

    pub fn identity_json(&self) -> String {
        serde_json::json!({
            "name": self.name,
            "colorIdx": self.color,
            "colorHex": PALETTE[self.color % 16],
            "baseDir": self.base_dir.to_string_lossy(),
            "dataDir": self.data_dir.to_string_lossy(),
            "fallback": self.base_fallback,
        })
        .to_string()
    }

    pub fn log(&self, msg: &str) {
        let logs = self.base_dir.join("logs");
        if fs::create_dir_all(&logs).is_ok() {
            let f = logs.join(format!("{}.log", self.name));
            // keep it small
            if let Ok(m) = fs::metadata(&f) {
                if m.len() > 64 * 1024 {
                    let _ = fs::remove_file(&f);
                }
            }
            let line = format!(
                "[{}] {}\n",
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or(0),
                msg
            );
            use std::io::Write;
            if let Ok(mut fh) = fs::OpenOptions::new().create(true).append(true).open(&f) {
                let _ = fh.write_all(line.as_bytes());
            }
        }
    }
}

pub fn rand_color() -> usize {
    use rand::Rng;
    rand::thread_rng().gen_range(0..16)
}

/// Extract the host from a URL-ish string.
pub fn host_of(url: &str) -> String {
    let u = url.trim();
    let u = u
        .strip_prefix("https://")
        .or_else(|| u.strip_prefix("http://"))
        .or_else(|| u.strip_prefix("https:"))
        .or_else(|| u.strip_prefix("http:"))
        .unwrap_or(u);
    let host = u.split(['/', ':', '?', '#']).next().unwrap_or("");
    host.trim_start_matches("www.").to_lowercase()
}

/// Like every browser's omnibox: detect URL vs search query.
pub enum Target {
    Url(String),
    Search(String),
}

pub fn classify_input(s: &str) -> Target {
    let t = s.trim();
    if t.is_empty() {
        return Target::Search(t.into());
    }
    if t.starts_with("https://") || t.starts_with("http://") {
        return Target::Url(t.into());
    }
    if t == "localhost" || t.starts_with("localhost:") {
        return Target::Url(format!("http://{}", t));
    }
    let looks_domain = {
        let no_space = !t.contains(char::is_whitespace);
        let has_dot = t.contains('.');
        let ascii = t
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._-:%/?=&#".contains(c));
        no_space && has_dot && ascii
    };
    if looks_domain {
        Target::Url(format!("https://{}", t))
    } else {
        Target::Search(t.into())
    }
}

pub fn search_url(engine: &str, q: &str) -> String {
    let base = ENGINES
        .iter()
        .find(|(k, _, _)| *k == engine)
        .map(|(_, _, u)| *u)
        .unwrap_or(ENGINES[0].2);
    format!("{}{}", base, url_encode(q))
}

/// Percent-encode for a query string (spaces -> '+').
pub fn url_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

/// Write via temp file + rename so a crash can't leave a half-written file.
pub fn atomic_write(path: &Path, content: String) -> Result<(), String> {
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, content).map_err(|e| e.to_string())?;
    fs::rename(&tmp, path).map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hosts() {
        assert_eq!(host_of("https://www.example.com/x?y=1"), "example.com");
        assert_eq!(host_of("http://Example.org:8080/"), "example.org");
        assert_eq!(host_of("about:blank"), "about");
    }

    #[test]
    fn classify() {
        assert!(matches!(classify_input("google.com"), Target::Url(_)));
        assert!(matches!(classify_input("hello world"), Target::Search(_)));
        assert!(matches!(
            classify_input("how do cats purr"),
            Target::Search(_)
        ));
        assert!(matches!(classify_input("localhost:3000"), Target::Url(_)));
    }
}
