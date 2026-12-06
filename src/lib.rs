//! JarBrowser 3.0 — pure core logic (no GUI deps).
//!
//! One exe, two modes:
//! - **Launcher** (exe named `JarBrowser`): manage browsers — list / create /
//!   delete / launch. This is the ONLY window it opens.
//! - **Browser** (any other exe name): a tabbed browser whose cookies,
//!   sessions, saved passwords and settings live in
//!   `C:\JarBrowser\profiles\<name>` — fully isolated from every sibling.
//!
//! The exe copies itself to create a new browser; the copy gets a random
//! name and a distinct jar color. It never expires and works from any
//! folder, because data is always read from the fixed root on C:.

pub mod favicon;
pub mod names;
pub mod ui;
pub mod vpn;
pub mod launcher_settings;
pub mod launcher_vpn;
pub mod vpn_page;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// Marker appended to every JarBrowser family exe so the launcher can find
/// them even in a folder full of other exes.
pub const MARKER: &[u8] = b"JARBROWSER-INSTANCE-MARKER-v1";

/// Executable extension per platform ("" on Linux).
pub fn exe_ext() -> String {
    if cfg!(windows) { ".exe".into() } else { String::new() }
}

/// A family executable path: dir + name + platform extension.
pub fn exe_file(dir: &std::path::Path, name: &str) -> std::path::PathBuf {
    dir.join(format!("{}{}", name, exe_ext()))
}

/// Root data directory on C: (fallback %LOCALAPPDATA% if C: is unwritable).
/// Data root. Windows: C:\JarBrowser. Linux: ~/.local/share/jarbrowser.
#[cfg(windows)]
pub const ROOT_DIR: &str = "C:\\JarBrowser";
/// Linux data root (overridable with $JARBROWSER_HOME).
#[cfg(not(windows))]
pub const ROOT_DIR: &str = "";

/// 16 jar colors (hex, RRGGBB). Index 0 = default launcher amber.
pub const PALETTE: [&str; 16] = [
    "#FFB020", "#4F8EF7", "#FF5A5F", "#28C76F", "#9B59D0", "#17A2B8", "#E84393", "#F39C12",
    "#5C6BC0", "#8D6E63", "#546E7A", "#9CCC65", "#26C6DA", "#D81B60", "#3B5998", "#757575",
];

pub fn color_hex(i: usize) -> &'static str {
    PALETTE[i % PALETTE.len()]
}

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

// ---------------------------------------------------------------- global settings

/// Launcher-wide settings stored at <root>/settings.json — shared by every
/// jar of this installation (each jar's *engine* stays per-profile).
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default)]
pub struct Settings {
    /// folder where jars live (display + reveal; the exe dir of this launcher)
    #[serde(default)]
    pub browsers_dir: String,
    /// where the webviews save downloads ("" = the OS default Downloads dir)
    #[serde(default)]
    pub downloads_dir: String,
    /// connect the last-used VPN config automatically when a jar starts
    #[serde(default)]
    pub vpn_auto_connect: bool,
    /// last imported VPN subscription URL (kept for one-click re-import)
    #[serde(default)]
    pub vpn_sub_url: String,
    /// How this installation reaches the internet: "system" (the OS decides —
    /// system VPN / system proxy, chained through the OS proxy when there is
    /// one), "direct" (no VPN at all: the app's local proxy dials out directly
    /// and the webviews ignore the OS proxy) or "tunnel" (the app's own VPN
    /// config routes this browser). Unknown values fall back to "direct"
    /// (what the app always did).
    #[serde(default = "default_net_mode")]
    pub net_mode: String,
    /// jar color the LAUNCHER's own exe icon should get on the next start.
    /// Windows cannot rewrite the resources of a running exe (sharing
    /// violation), so a self-recolor records it here and main.rs stamps it
    /// before the window opens.
    #[serde(default)]
    pub launcher_icon_color: Option<usize>,
}



fn default_net_mode() -> String {
    "direct".to_string()
}

/// The three ways this installation can reach the internet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetMode {
    /// The OS decides: a system VPN (TUN), a system proxy, PAC/WPAD — all of
    /// it is honoured, because the webviews get no proxy of our own.
    System,
    /// No VPN at all: our local proxy dials out directly and the webviews
    /// ignore the OS proxy settings (what the app did before this setting).
    Direct,
    /// The app's own VPN config routes this browser's traffic — and nothing
    /// else on the machine.
    Tunnel,
}

impl NetMode {
    pub fn as_str(self) -> &'static str {
        match self {
            NetMode::System => "system",
            NetMode::Direct => "direct",
            NetMode::Tunnel => "tunnel",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "system" => Some(NetMode::System),
            "direct" => Some(NetMode::Direct),
            "tunnel" => Some(NetMode::Tunnel),
            _ => None,
        }
    }
}

impl Settings {
    /// The network mode, normalized (an unknown/empty value is `direct`).
    pub fn net_mode(&self) -> NetMode {
        NetMode::parse(self.net_mode.trim()).unwrap_or(NetMode::Direct)
    }
}

impl App {
    /// the launcher's global settings (read from root/settings.json)
    pub fn settings(&self) -> Settings {
        read_json(&self.root.join("settings.json")).unwrap_or_default()
    }

    pub fn settings_save(&self, s: &Settings) {
        let _ = write_json_atomic(&self.root.join("settings.json"), s);
    }

    /// Persist the network mode. Callers decide what else has to happen
    /// (restart, disconnecting a tunnel, …) — see main.rs.
    pub fn set_net_mode(&self, mode: NetMode) {
        let mut s = self.settings();
        s.net_mode = mode.as_str().to_string();
        self.settings_save(&s);
    }

    /// effective downloads dir: the setting if set, else the OS default
    pub fn downloads_dir(&self) -> std::path::PathBuf {
        let s = self.settings();
        if !s.downloads_dir.trim().is_empty() {
            let p = std::path::PathBuf::from(s.downloads_dir.trim());
            let _ = fs::create_dir_all(&p);
            return p;
        }
        default_downloads_dir()
    }
}

/// OS default downloads dir (~/Downloads, created on first use).
pub fn default_downloads_dir() -> std::path::PathBuf {
    let home = std::env::var("USERPROFILE")
        .or_else(|_| std::env::var("HOME"))
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| std::path::PathBuf::from("."));
    let d = home.join("Downloads");
    let _ = fs::create_dir_all(&d);
    d
}

// ---------------------------------------------------------------- config

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default)]
pub struct Config {
    pub engine: String,
    #[serde(default)]
    pub color: usize,
    #[serde(default)]
    pub created: u64,
    /// UI theme for this jar's internal pages: "light", "dark" or "sync"
    /// (follow the operating system — the default, and what an empty value
    /// means). See `App::theme_pref` / `App::theme`.
    #[serde(default)]
    pub theme: String,
}

pub const ENGINES: [(&str, &str, &str); 5] = [
    ("google", "Google", "https://www.google.com/search?q="),
    ("bing", "Bing", "https://www.bing.com/search?q="),
    ("duckduckgo", "DuckDuckGo", "https://duckduckgo.com/?q="),
    ("youtube", "YouTube", "https://www.youtube.com/results?search_query="),
    ("wikipedia", "Wikipedia", "https://en.wikipedia.org/w/index.php?search="),
];

// ---------------------------------------------------------------- vault

/// One saved login. `enc` = base64(DPAPI(password)) on Windows.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct VaultEntry {
    pub host: String,
    pub url: String,
    pub user: String,
    pub enc: String,
    pub title: String,
    pub created: u64,
    #[serde(default)]
    pub used: u64,
}

// ---------------------------------------------------------------- site stats

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct SiteEntry {
    pub host: String,
    pub visits: u64,
    #[serde(default)]
    pub first: u64,
    #[serde(default)]
    pub last: u64,
}

// ---------------------------------------------------------------- history

/// One visited page, newest first. Kept per jar in profile/history.json.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct HistoryEntry {
    pub url: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub host: String,
    pub ts: u64,
}

/// Cap for history.json — keeps the file small and the page fast.
pub const HISTORY_CAP: usize = 2000;

// ---------------------------------------------------------------- favorites

/// One starred page, kept per jar in profile/favorites.json.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
pub struct Favorite {
    pub url: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub host: String,
    #[serde(default)]
    pub added: u64,
}

/// Cap for favorites.json.
pub const FAVORITES_CAP: usize = 500;

// ---------------------------------------------------------------- instance

/// A browser instance shown in the launcher.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct InstanceInfo {
    pub name: String,
    pub color: usize,
    pub exe_path: PathBuf,
    pub data_dir: PathBuf,
    #[serde(default)]
    pub created: u64,
}

// ---------------------------------------------------------------- app (I/O)

/// All disk I/O for one exe's identity. Constructed from the exe path.
#[derive(Clone)]
pub struct App {
    pub exe_path: PathBuf,
    pub exe_dir: PathBuf,
    /// Where jars live (created / scanned / renamed / deleted). Normally the
    /// launcher's own folder; when that folder is read-only (the .deb installs
    /// into /usr/bin, or a locked-down Windows dir) it falls back to
    /// `<root>/browsers` so the shelf still works without admin rights.
    pub jars_dir: PathBuf,
    /// true when `jars_dir` is NOT the launcher's own folder
    pub jars_is_fallback: bool,
    pub name: String,
    pub root: PathBuf,
    pub profile: PathBuf,
    pub wv2: PathBuf,
    pub color: usize,
    pub is_launcher: bool,
    pub root_is_fallback: bool,
}

impl App {
    /// Resolve identity + ensure directories. `exe` is injectable for tests.
    pub fn init(exe: PathBuf) -> App {
        let exe_dir = exe
            .parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| PathBuf::from("."));
        let raw_stem = exe
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("JarBrowser")
            .to_string();
        let name = sanitize(&raw_stem);

        // Windows prefers C:\JarBrowser, falls back to %LOCALAPPDATA%.
        // Linux always uses the XDG data home.
        #[cfg(windows)]
        let (root, root_is_fallback) = {
            let c_root = PathBuf::from(ROOT_DIR);
            match ensure_writable_dir(&c_root) {
                true => (c_root, false),
                false => (fallback_root(), true),
            }
        };
        #[cfg(not(windows))]
        let (root, root_is_fallback) = (fallback_root(), false);
        let _ = fs::create_dir_all(root.join("profiles"));
        let _ = fs::create_dir_all(root.join("bin"));
        let _ = fs::create_dir_all(root.join("logs"));

        let profile = root.join("profiles").join(&name);
        let _ = fs::create_dir_all(&profile);
        let wv2 = profile.join("wv2");
        let _ = fs::create_dir_all(&wv2);

        // jar shelf folder: the launcher's own folder when it is writable,
        // else <root>/browsers (read-only installs: .deb in /usr/bin, a
        // locked-down C:\ folder). An explicit settings.browsers_dir wins.
        let (jars_dir, jars_is_fallback) = resolve_jars_dir(&exe_dir, &root);

        // a jar whose profile config was wiped must keep its registry color
        // (a fresh random one made the card and the jar window disagree)
        let color = load_config(&root, &name)
            .map(|c| c.color % 16)
            .unwrap_or_else(|| registry_color_or_new(&root, &name));

        // seed config on first run so colors stay stable
        if !config_path(&root, &name).exists() {
            let _ = save_config(
                &root,
                &name,
                &Config { color, created: now(), engine: "google".into(), theme: String::new() },
                false,
            );
        }

        App {
            exe_path: exe,
            exe_dir,
            jars_dir,
            jars_is_fallback,
            is_launcher: name.eq_ignore_ascii_case("JarBrowser"),
            name,
            root,
            profile,
            wv2,
            color,
            root_is_fallback,
        }
    }

    // ---- config ----

    pub fn config(&self) -> Config {
        load_config(&self.root, &self.name).unwrap_or_default()
    }

    pub fn set_engine(&self, engine: &str) {
        let mut c = self.config();
        c.engine = engine.to_string();
        let _ = save_config(&self.root, &self.name, &c, true);
    }

    pub fn engine(&self) -> String {
        self.config().engine
    }

    // ---- theme ----

    /// What the user picked for this jar: "light", "dark" or "sync" (follow
    /// the OS). An empty / unknown config value means "sync" — that is the
    /// default for a fresh install AND for every jar created before themes
    /// existed, so a new jar looks like the rest of the desktop.
    pub fn theme_pref(&self) -> &'static str {
        match self.config().theme.as_str() {
            "dark" => "dark",
            "light" => "light",
            _ => "sync",
        }
    }

    /// The theme this jar's pages are actually rendered with: the preference,
    /// with "sync" resolved against the operating system.
    pub fn theme(&self) -> &'static str {
        match self.theme_pref() {
            "dark" => "dark",
            "light" => "light",
            _ => os_theme(),
        }
    }

    /// Persist a theme choice. Anything that is not "dark"/"light" is "sync".
    pub fn set_theme(&self, theme: &str) {
        let mut c = self.config();
        c.theme = match theme {
            "dark" => "dark".into(),
            "light" => "light".into(),
            _ => "sync".into(),
        };
        let _ = save_config(&self.root, &self.name, &c, true);
    }

    // ---- registry (colors per instance, shared at the root) ----

    pub fn registry(&self) -> serde_json::Map<String, serde_json::Value> {
        let p = self.root.join("instances.json");
        fs::read_to_string(&p)
            .ok()
            .and_then(|s: String| serde_json::from_str::<serde_json::Value>(&s).ok())
            .and_then(|v: serde_json::Value| v.as_object().cloned())
            .unwrap_or_default()
    }

    /// color for `name`, assigning + persisting a fresh random one if missing
    pub fn color_for(&self, name: &str) -> usize {
        registry_color_or_new(&self.root, name)
    }

    pub fn remove_registry(&self, name: &str) {
        registry_update(&self.root, |reg| {
            reg.remove(name);
        });
    }

    // ---- vault ----

    pub fn vault(&self) -> Vec<VaultEntry> {
        read_json(&self.profile.join("passwords.json")).unwrap_or_default()
    }

    pub fn vault_save_all(&self, v: &Vec<VaultEntry>) {
        let _ = write_json_atomic(&self.profile.join("passwords.json"), v);
    }

    /// add or update (same host+user) — returns the entry count
    pub fn vault_upsert(&self, e: VaultEntry) -> usize {
        let mut v = self.vault();
        v.retain(|x| !(x.host == e.host && x.user == e.user));
        v.push(e);
        let n = v.len();
        self.vault_save_all(&v);
        n
    }

    pub fn vault_remove(&self, idx: usize) -> bool {
        let mut v = self.vault();
        if idx < v.len() {
            v.remove(idx);
            self.vault_save_all(&v);
            true
        } else {
            false
        }
    }

    pub fn vault_match_host(&self, host: &str) -> Option<VaultEntry> {
        self.vault().into_iter().find(|e| e.host == host)
    }

    // ---- never-save list ----

    pub fn never_save(&self) -> Vec<String> {
        read_json(&self.profile.join("neversave.json")).unwrap_or_default()
    }

    pub fn never_save_add(&self, host: &str) {
        if host.is_empty() {
            return;
        }
        let mut v = self.never_save();
        if !v.iter().any(|h| h.eq_ignore_ascii_case(host)) {
            v.push(host.to_string());
            let _ = write_json_atomic(&self.profile.join("neversave.json"), &v);
        }
    }

    pub fn never_save_clear(&self) {
        let _ = write_json_atomic(&self.profile.join("neversave.json"), &Vec::<String>::new());
    }

    pub fn is_never_save(&self, host: &str) -> bool {
        self.never_save().iter().any(|h| h.eq_ignore_ascii_case(host))
    }

    // ---- site stats ----

    pub fn sites(&self) -> Vec<SiteEntry> {
        read_json(&self.profile.join("sites.json")).unwrap_or_default()
    }

    pub fn site_touch(&self, url: &str) {
        let host = host_of(url);
        if host.is_empty() || host == "about" {
            return;
        }
        let mut v = self.sites();
        match v.iter_mut().find(|s| s.host == host) {
            Some(s) => {
                s.visits += 1;
                s.last = now();
            }
            None => v.push(SiteEntry { host, visits: 1, first: now(), last: now() }),
        }
        v.sort_by_key(|a| std::cmp::Reverse(a.last));
        v.truncate(500);
        let _ = write_json_atomic(&self.profile.join("sites.json"), &v);
    }

    pub fn site_remove(&self, host: &str) {
        let mut v = self.sites();
        v.retain(|s| !s.host.eq_ignore_ascii_case(host));
        let _ = write_json_atomic(&self.profile.join("sites.json"), &v);
    }

    // ---- history ----

    pub fn history(&self) -> Vec<HistoryEntry> {
        read_json(&self.profile.join("history.json")).unwrap_or_default()
    }

    /// Record a page visit. Re-visiting the same URL moves it to the top with
    /// a fresh timestamp instead of piling up duplicates; consecutive repeats
    /// (reload, hash jumps) collapse to one entry.
    pub fn history_push(&self, url: &str, title: &str) {
        let url = url.trim();
        if url.is_empty() || !url.starts_with("http") {
            return; // internal pages and blanks never enter history
        }
        let host = host_of(url);
        if host.is_empty() || host == "about" {
            return;
        }
        let mut v = self.history();
        let title = if title.trim().is_empty() { host.clone() } else { title.trim().to_string() };
        v.retain(|h| h.url != url);
        v.insert(
            0,
            HistoryEntry { url: url.to_string(), title, host, ts: now() },
        );
        v.truncate(HISTORY_CAP);
        let _ = write_json_atomic(&self.profile.join("history.json"), &v);
    }

    pub fn history_clear(&self) {
        let _ = write_json_atomic(&self.profile.join("history.json"), &Vec::<HistoryEntry>::new());
    }

    // ---- favorites (starred pages) ----

    pub fn favorites(&self) -> Vec<Favorite> {
        read_json(&self.profile.join("favorites.json")).unwrap_or_default()
    }

    pub fn favorites_save(&self, v: &Vec<Favorite>) {
        let _ = write_json_atomic(&self.profile.join("favorites.json"), v);
    }

    /// Is `url` starred? Compared on the trimmed URL — the omnibox, the tab
    /// and the favorites page must all agree on what "the same page" is.
    pub fn is_favorite(&self, url: &str) -> bool {
        let u = url.trim();
        !u.is_empty() && self.favorites().iter().any(|f| f.url == u)
    }

    /// Star / unstar `url`. Returns the NEW state (true = starred). Only
    /// http(s) pages can be starred — an internal page has no URL to reopen.
    pub fn favorite_toggle(&self, url: &str, title: &str) -> bool {
        let url = url.trim();
        if !(url.starts_with("http://") || url.starts_with("https://")) {
            return false;
        }
        let mut v = self.favorites();
        if let Some(i) = v.iter().position(|f| f.url == url) {
            v.remove(i);
            self.favorites_save(&v);
            return false;
        }
        let host = host_of(url);
        let title = if title.trim().is_empty() { host.clone() } else { title.trim().to_string() };
        v.insert(0, Favorite { url: url.to_string(), title, host, added: now() });
        v.truncate(FAVORITES_CAP);
        self.favorites_save(&v);
        true
    }

    pub fn favorite_remove(&self, url: &str) -> bool {
        let url = url.trim();
        let mut v = self.favorites();
        let before = v.len();
        v.retain(|f| f.url != url);
        if v.len() == before {
            return false;
        }
        self.favorites_save(&v);
        true
    }

    // ---- logs ----

    pub fn log(&self, msg: &str) {
        use std::io::Write;
        let dir = self.root.join("logs");
        if fs::create_dir_all(&dir).is_err() {
            return;
        }
        let f = dir.join(format!("{}.log", self.name));
        if let Ok(m) = fs::metadata(&f) {
            if m.len() > 64 * 1024 {
                let _ = fs::remove_file(&f);
            }
        }
        if let Ok(mut fh) = fs::OpenOptions::new().create(true).append(true).open(&f) {
            let _ = writeln!(fh, "[{}] {}", now(), msg);
        }
    }
}

// ---------------------------------------------------------------- OS theme

/// What the operating system asks applications to use: "dark" or "light".
///
/// Read at most every couple of seconds (a page render asks for it, and a
/// theme switch in the OS should be picked up on the next navigation without
/// a restart), and cached so a render never pays for a registry / gsettings
/// round trip. `JARB_OS_THEME=dark|light` overrides it (handy for tests and
/// for a desktop that lies about its theme).
pub fn os_theme() -> &'static str {
    use std::sync::Mutex;
    use std::time::{Duration, Instant};
    // the override is read on EVERY call (it is cheap, and a test — or a
    // user — must be able to flip it without waiting out the cache)
    if let Ok(v) = std::env::var("JARB_OS_THEME") {
        return if v.eq_ignore_ascii_case("dark") { "dark" } else { "light" };
    }
    static CACHE: Mutex<Option<(&'static str, Instant)>> = Mutex::new(None);
    if let Ok(g) = CACHE.lock() {
        if let Some((v, at)) = *g {
            if at.elapsed() < Duration::from_secs(3) {
                return v;
            }
        }
    }
    let v = detect_os_theme();
    if let Ok(mut g) = CACHE.lock() {
        *g = Some((v, Instant::now()));
    }
    v
}

fn detect_os_theme() -> &'static str {
    if let Ok(v) = std::env::var("JARB_OS_THEME") {
        return if v.eq_ignore_ascii_case("dark") { "dark" } else { "light" };
    }
    #[cfg(windows)]
    {
        // HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize
        //   AppsUseLightTheme (DWORD): 0 = dark, 1 = light
        use windows::core::PCWSTR;
        use windows::Win32::System::Registry::{
            RegCloseKey, RegGetValueW, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, KEY_READ,
            REG_VALUE_TYPE, RRF_RT_REG_DWORD,
        };
        let sub: Vec<u16> = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let name: Vec<u16> = "AppsUseLightTheme".encode_utf16().chain(std::iter::once(0)).collect();
        let mut key = HKEY::default();
        let opened = unsafe {
            RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(sub.as_ptr()), None, KEY_READ, &mut key).is_ok()
        };
        if opened {
            let mut value = 1u32;
            let mut cb = std::mem::size_of::<u32>() as u32;
            let mut ty = REG_VALUE_TYPE(0);
            let ok = unsafe {
                RegGetValueW(
                    key,
                    PCWSTR(std::ptr::null()),
                    PCWSTR(name.as_ptr()),
                    RRF_RT_REG_DWORD,
                    Some(&mut ty),
                    Some(&mut value as *mut u32 as *mut std::ffi::c_void),
                    Some(&mut cb),
                )
                .is_ok()
            };
            unsafe {
                let _ = RegCloseKey(key);
            }
            if ok {
                return if value == 0 { "dark" } else { "light" };
            }
        }
    }
    #[cfg(not(windows))]
    {
        // 1. an explicit GTK theme override (GTK_THEME=Adwaita:dark)
        if let Ok(t) = std::env::var("GTK_THEME") {
            if t.to_ascii_lowercase().contains("dark") {
                return "dark";
            }
        }
        // 2. GNOME / Cinnamon / Budgie: the freedesktop color-scheme key
        let gsettings = |key: &str| -> Option<String> {
            let out = std::process::Command::new("gsettings")
                .args(["get", "org.gnome.desktop.interface", key])
                .output()
                .ok()?;
            if !out.status.success() {
                return None;
            }
            Some(String::from_utf8_lossy(&out.stdout).trim().to_ascii_lowercase())
        };
        if let Some(scheme) = gsettings("color-scheme") {
            if scheme.contains("dark") {
                return "dark";
            }
            if scheme.contains("light") {
                return "light";
            }
        }
        // 3. the GTK theme name itself (Xfce / KDE with a GTK theme, …)
        if let Some(theme) = gsettings("gtk-theme") {
            if theme.contains("dark") {
                return "dark";
            }
        }
    }
    "light"
}

// ---------------------------------------------------------------- instances (exe scanning / creation)

/// Is `path` a candidate family exe (what `list_instances` scans)?
/// Windows: any `.exe`; Linux: an extension-less file.
fn is_family_candidate(path: &Path) -> bool {
    if !path.is_file() {
        return false;
    }
    path.extension().and_then(|x| x.to_str()).map(|x| x.eq_ignore_ascii_case("exe")) == Some(true)
        || (cfg!(not(windows)) && path.extension().is_none())
}

/// The exe of the jar called `name`, wherever it sits in `jars_dir`.
/// A jar copied in by hand can have a file name whose stem is not the
/// sanitized jar name ("My Jar.exe" -> jar "My_Jar"): the profile, the
/// registry entry and the jar's own identity all use the sanitized name, so
/// resolving the exe by scanning is what keeps delete / rename / recolor
/// pointed at the right file.
pub fn resolve_jar_exe(app: &App, name: &str) -> Option<PathBuf> {
    let direct = exe_file(&app.jars_dir, name);
    if direct.exists() {
        return Some(direct);
    }
    let rd = fs::read_dir(&app.jars_dir).ok()?;
    for e in rd.flatten() {
        let p = e.path();
        if !is_family_candidate(&p) {
            continue;
        }
        let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        if stem == name || sanitize(stem) == name {
            return Some(p);
        }
    }
    None
}

/// A jar name that can never be a path: no separators, no `..`, no drive.
fn valid_jar_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && !name.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|'])
        && name != "."
        && name != ".."
        && !name.starts_with('.')
}

/// Every family exe in `app.jars_dir`, self included, sorted by name.
pub fn list_instances(app: &App) -> Vec<InstanceInfo> {
    let mut out: Vec<InstanceInfo> = Vec::new();
    // self first (even if its own marker check fails, e.g. first run)
    out.push(InstanceInfo {
        name: app.name.clone(),
        color: app.color,
        exe_path: app.exe_path.clone(),
        data_dir: app.profile.clone(),
        created: 0,
    });
    // one registry read for the whole scan (was per-entry: n re-reads of
    // instances.json per launcher refresh)
    let reg = app.registry();
    if let Ok(rd) = fs::read_dir(&app.jars_dir) {
        for e in rd.flatten() {
            let path = e.path();
            if !is_family_candidate(&path) {
                continue;
            }
            let stem = match path.file_stem().and_then(|s| s.to_str()) {
                Some(s) if !s.is_empty() => s.to_string(),
                _ => continue,
            };
            // the jar's identity is the SANITIZED stem: that is the profile
            // folder it reads, the registry key it uses and the name it shows
            // in its own window. Listing the raw stem made a hand-copied
            // "My Jar.exe" look like a jar whose profile was empty (and made
            // Delete remove the wrong folder).
            let name = sanitize(&stem);
            if name.eq_ignore_ascii_case(&app.name) {
                continue; // self already listed
            }
            if !marker_present(&path) {
                // No marker: either a foreign exe, or one of OUR jars whose
                // marker was lost / whose file is momentarily locked (Windows
                // keeps a just-restamped exe locked for a moment). The
                // registry only ever contains jars we created, so a registry
                // hit means "ours" — list it and repair it instead of hiding
                // it, which is what made a fresh jar look like it never
                // appeared in the launcher.
                // the launcher exe is unmarked BY DESIGN (that is how a jar
                // tells itself apart from the launcher), and the registry has
                // a color entry for it too — never treat it as a damaged jar
                if stem.eq_ignore_ascii_case("JarBrowser")
                    || !(reg.contains_key(&name) || reg.contains_key(&stem))
                {
                    continue;
                }
                app.log(&format!(
                    "instance {} has no family marker — listed from the registry, repairing",
                    name
                ));
                if let Err(e) = ensure_marker(&path) {
                    app.log(&format!("could not repair {}: {}", name, e));
                }
            }
            let entry = reg.get(&name).or_else(|| reg.get(&stem));
            let created = entry
                .and_then(|v| v.get("created"))
                .and_then(|c| c.as_u64())
                .unwrap_or(0);
            // READ-ONLY color lookup. `color_for` takes the registry lock and
            // rewrites instances.json on every call, and this function runs on
            // the UI thread twice a second (focus + the shelf watcher) — the
            // write also changed instances.json's mtime, which the shelf
            // fingerprint hashes, so the launcher reloaded (and ate clicks)
            // forever. A jar with no entry anywhere still gets one minted, so
            // its card and its window agree on the color.
            let color = match entry
                .and_then(|v| v.get("color"))
                .and_then(|c| c.as_u64())
                .map(|c| (c % 16) as usize)
            {
                Some(c) => c,
                None => app.color_for(&name),
            };
            out.push(InstanceInfo {
                color,
                name,
                data_dir: app.root.join("profiles").join(sanitize(&stem)),
                exe_path: path,
                created,
            });
        }
    }
    out.sort_by_key(|a| a.name.to_lowercase());
    out
}

/// A cheap fingerprint of the jar shelf (names + colors + mtime of the jars
/// dir + each jar's profile badge files), so the launcher only reloads when
/// something actually changed — focusing an unchanged window must NOT wipe
/// the DOM (first-click-eaten bug) for nothing. The profile files are part
/// of the fingerprint because the card badges (logins / sites) come from
/// them: saving a password in a jar must refresh its card.
pub fn shelf_signature(app: &App) -> u64 {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let mut h = DefaultHasher::new();
    for i in list_instances(app) {
        i.name.hash(&mut h);
        i.color.hash(&mut h);
        i.created.hash(&mut h);
        // NOTE: the badge files (passwords.json / sites.json) are deliberately
        // NOT part of this fingerprint — every finished page load rewrites
        // sites.json, so hashing it made the launcher reload (and eat clicks)
        // every two seconds while any jar was browsing. Badges are refreshed
        // in place instead: see `shelf_badges` + UserEvent::BadgesChanged.
    }
    if let Ok(rd) = fs::read_dir(&app.jars_dir) {
        for e in rd.flatten() {
            // ONLY family candidates: the registry (instances.json), its lock
            // file and the atomic-write temp files live in this same folder
            // when jars_dir == root, and hashing THEIR mtimes made the
            // fingerprint change on every registry write — which happens on
            // every list_instances call — so the launcher reloaded itself
            // every two seconds and ate the user's clicks.
            if !is_family_candidate(&e.path()) {
                continue;
            }
            if let Ok(m) = e.metadata() {
                if let Ok(t) = m.modified() {
                    if let Ok(d) = t.duration_since(std::time::UNIX_EPOCH) {
                        d.as_secs().hash(&mut h);
                    }
                }
            }
        }
    }
    h.finish()
}

/// (name, saved logins, tracked sites) per jar — what the launcher cards show
/// as badges. Refreshed in place by the poll thread (no page reload).
pub fn shelf_badges(app: &App) -> Vec<(String, usize, usize)> {
    list_instances(app)
        .into_iter()
        .filter(|i| !i.name.eq_ignore_ascii_case(&app.name))
        .map(|i| {
            let count = |file: &str| -> usize {
                fs::read_to_string(i.data_dir.join(file))
                    .ok()
                    .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
                    .and_then(|v| v.as_array().map(|a| a.len()))
                    .unwrap_or(0)
            };
            (i.name, count("passwords.json"), count("sites.json"))
        })
        .collect()
}

/// Create a new browser exe next to the launcher. Returns its InstanceInfo.
/// Fails with a human-readable message on any IO error.
pub fn create_instance(app: &App, name: Option<&str>, color: Option<usize>) -> Result<InstanceInfo, String> {
    let existing = list_instances(app);
    let taken: Vec<String> = existing.iter().map(|i| i.name.clone()).collect();
    let name = match name {
        Some(n) if !n.trim().is_empty() => sanitize(n),
        _ => names::random_name(&|c| taken.iter().any(|t| t.eq_ignore_ascii_case(c))),
    };

    let color = match color {
        Some(c) => c % 16,
        None => pick_shelf_color(app),
    };

    let target = exe_file(&app.jars_dir, &name);
    if target.exists() {
        return Err(format!("An exe named \"{}\" already exists here.", name));
    }
    if let Err(e) = copy_self(app, &target) {
        // a half-written exe would make every later attempt with this name
        // fail with "already exists" — clean it up
        let _ = fs::remove_file(&target);
        return Err(format!("Could not write {}: {}", name, e));
    }
    // the marker IS the family membership check: without it the jar is in the
    // folder but never listed (and the icon swap below rewrites the file, so
    // this is the moment we know the copy itself is sound)
    if let Err(e) = ensure_marker(&target) {
        let _ = fs::remove_file(&target);
        return Err(format!("Could not finish {}: {}", name, e));
    }

    // data dir + registry
    let data_dir = app.root.join("profiles").join(&name);
    if let Err(e) = fs::create_dir_all(data_dir.join("wv2")) {
        let _ = fs::remove_file(&target);
        return Err(format!("Could not create data folder: {}", e));
    }
    registry_update(&app.root, |reg| {
        reg.insert(
            name.clone(),
            serde_json::json!({ "color": color, "created": now() }),
        );
    });
    let _ = save_config(
        &app.root,
        &name,
        &Config { color, created: now(), engine: "google".into(), theme: String::new() },
        false,
    );

    app.log(&format!("created instance {} (color {})", name, color));

    Ok(InstanceInfo { name, color, exe_path: target, data_dir, created: now() })
}

/// Delete an instance: exe + its data folder. The launcher itself cannot be
/// deleted from its own UI.
pub fn delete_instance(app: &App, name: &str) -> Result<(), String> {
    if name.eq_ignore_ascii_case(&app.name) {
        return Err("The launcher cannot delete itself.".into());
    }
    // the name arrives from IPC: never let it walk out of the jars folder
    if !valid_jar_name(name) {
        return Err(format!("\"{}\" is not a jar name.", name));
    }
    let exe = resolve_jar_exe(app, name).ok_or_else(|| format!("\"{}\" not found.", name))?;
    fs::remove_file(&exe).map_err(|e| format!("Could not delete the exe: {}", e))?;
    // drop the registry entry FIRST: a failing data-folder wipe used to leave
    // a ghost entry behind (the jar stayed listed, recolorable but missing)
    app.remove_registry(name);
    let data = app.root.join("profiles").join(name);
    if data.exists() {
        fs::remove_dir_all(&data).map_err(|e| format!("Exe deleted, but data folder failed: {}", e))?;
    }
    app.log(&format!("deleted instance {}", name));
    Ok(())
}

/// Rename an instance: exe file + data folder + registry + config all move.
/// `icon_swapper` runs after the rename (Windows side re-stamps the exe's
/// icon so the new name/color stays visually distinct).
pub fn rename_instance(
    app: &App,
    old: &str,
    new: &str,
    _icon_swapper: &dyn Fn(&Path, usize) -> Result<(), String>,
) -> Result<String, String> {
    // (renaming keeps the exe's current jar icon; only recolor swaps it)
    if old.eq_ignore_ascii_case(&app.name) {
        return Err("The launcher cannot rename itself.".into());
    }
    if !valid_jar_name(old) {
        return Err(format!("\"{}\" is not a jar name.", old));
    }
    let want = sanitize(new);
    if want != new {
        return Err("Name may only use letters, numbers, - and _".into());
    }
    if want.is_empty() || want.len() > 40 {
        return Err("Name must be 1–40 characters.".into());
    }
    let taken: Vec<String> = list_instances(app)
        .iter()
        .filter(|i| !i.name.eq_ignore_ascii_case(old))
        .map(|i| i.name.clone())
        .collect();
    if taken.iter().any(|t| t.eq_ignore_ascii_case(&want)) {
        return Err(format!("\"{}\" is already taken by another browser.", want));
    }

    let old_exe = resolve_jar_exe(app, old).ok_or_else(|| format!("\"{}\" not found.", old))?;
    // a leftover profile folder (deleted jar, hand-copied profile) must NEVER
    // be silently wiped and inherited: that handed the renamed jar another
    // jar's passwords and history
    let old_data = app.root.join("profiles").join(old);
    let new_data = app.root.join("profiles").join(&want);
    let same_dir = if cfg!(windows) {
        old_data.to_string_lossy().eq_ignore_ascii_case(&new_data.to_string_lossy())
    } else {
        old_data == new_data
    };
    if new_data.exists() && !same_dir && dir_has_entries(&new_data) {
        return Err(format!(
            "A data folder for \"{}\" already exists — move or delete it first.",
            want
        ));
    }
    let new_exe = exe_file(&app.jars_dir, &want);
    fs::rename(&old_exe, &new_exe)
        .map_err(|e| format!("Could not rename the exe: {}", e))?;
    // a rename must never cost the family marker (a marker-less jar vanishes
    // from the launcher)
    if let Err(e) = ensure_marker(&new_exe) {
        let _ = fs::rename(&new_exe, &old_exe);
        return Err(format!("Could not rename {}: {}", want, e));
    }

    // data folder: profiles/<old> -> profiles/<new>
    if old_data.exists() {
        if new_data.exists() {
            let _ = fs::remove_dir_all(&new_data);
        }
        if let Err(e) = fs::rename(&old_data, &new_data) {
            // roll the exe back so we never end up half-renamed
            let _ = fs::rename(&new_exe, &old_exe);
            return Err(format!("Could not rename the data folder: {}", e));
        }
    }

    // preserve the jar's color BEFORE the registry entry moves (color_for
    // after the move would mint a fresh random color AND resurrect the old
    // name's registry entry)
    let kept_color = app.color_for(old);

    // registry: move entry, keep color/created
    registry_update(&app.root, |reg| {
        let entry = reg.remove(old);
        if let Some(e) = entry {
            reg.insert(want.clone(), e);
        } else {
            reg.insert(
                want.clone(),
                serde_json::json!({ "color": kept_color, "created": now() }),
            );
        }
    });

    // per-profile config: the folder rename already moved config.json with
    // it — only seed one when the profile has none, and NEVER overwrite the
    // moved file (that used to re-randomize the jar's color on rename)
    let new_cfg = app.root.join("profiles").join(&want).join("config.json");
    if new_data.exists() && !new_cfg.exists() {
        let _ = save_config(
            &app.root,
            &want,
            &Config { color: kept_color, created: now(), engine: "google".into(), theme: String::new() },
            false,
        );
    }

    app.log(&format!("renamed instance {} -> {}", old, want));
    Ok(want)
}

/// Change an instance's jar color (registry + exe icon via `icon_swapper`).
pub fn set_instance_color(
    app: &App,
    name: &str,
    color: usize,
    icon_swapper: &dyn Fn(&Path, usize) -> Result<(), String>,
) -> Result<(), String> {
    let c = color % 16;
    // the launcher itself: stamp its own exe + own config (registry has no
    // entry for self) — its shelf card then shows the new color too
    if name.eq_ignore_ascii_case(&app.name) {
        // the launcher recoloring ITSELF: on Windows the running exe is
        // locked, so a failed icon swap must not fail the whole recolor —
        // remember it and stamp on the next start
        if let Err(e) = icon_swapper(&app.exe_path, c) {
            let mut s = app.settings();
            s.launcher_icon_color = Some(c);
            app.settings_save(&s);
            app.log(&format!("launcher icon deferred to next start: {}", e));
        } else if app.settings().launcher_icon_color.is_some() {
            let mut s = app.settings();
            s.launcher_icon_color = None;
            app.settings_save(&s);
        }
        let _ = save_config(
            &app.root,
            &app.name,
            &Config { color: c, created: 0, engine: app.engine(), theme: String::new() },
            true,
        );
        app.log(&format!("launcher recolored itself -> {}", c));
        return Ok(());
    }
    if !valid_jar_name(name) {
        return Err(format!("\"{}\" is not a jar name.", name));
    }
    let exe = resolve_jar_exe(app, name).ok_or_else(|| format!("\"{}\" not found.", name))?;
    // a failed icon swap must never leave the jar unmarked (invisible in the
    // launcher) — report the icon error only after the marker is safe
    let icon_err = icon_swapper(&exe, c).err();
    ensure_marker(&exe)?;
    if let Some(e) = icon_err {
        app.log(&format!("icon swap failed for {}: {}", name, e));
    }

    registry_update(&app.root, |reg| {
        let mut entry = reg
            .get(name)
            .and_then(|v| v.as_object().cloned())
            .unwrap_or_default();
        entry.insert("color".into(), serde_json::json!(c));
        reg.insert(name.to_string(), serde_json::Value::Object(entry));
    });
    let _ = save_config(
        &app.root,
        name,
        // empty engine = keep the jar's chosen search engine (merge);
        // passing "google" here used to reset it on every recolor
        &Config { color: c, created: now(), engine: String::new(), theme: String::new() },
        true,
    );
    app.log(&format!("recolor instance {} -> {}", name, c));
    Ok(())
}

// ---------------------------------------------------------------- pure helpers

/// Extract a normalizable host from a URL-ish string.
pub fn host_of(url: &str) -> String {
    let u = url.trim();
    let u = u
        .strip_prefix("https://")
        .or_else(|| u.strip_prefix("http://"))
        .or_else(|| u.strip_prefix("https:"))
        .or_else(|| u.strip_prefix("http:"))
        .unwrap_or(u);
    // The AUTHORITY ends at the first / ? # — and only inside it may an '@'
    // introduce userinfo. Cutting the userinfo first (rfind('@') over the
    // whole remainder, path included) let a page forge the host it is keyed
    // under: "https://evil.tld/x@victim.com" used to yield "victim.com", so
    // the vault autofilled the victim's login into the attacker's document
    // and history / site stats were filed under the wrong site.
    let authority = u.split(['/', '?', '#']).next().unwrap_or("");
    let authority = match authority.rfind('@') {
        Some(i) => &authority[i + 1..],
        None => authority,
    };
    // port: an IPv6 literal keeps its colons, so only strip a trailing :port
    let host = match authority.rsplit_once(':') {
        Some((h, p)) if !h.is_empty() && p.chars().all(|c| c.is_ascii_digit()) => h,
        _ => authority,
    };
    let host = host.trim_matches(|c| c == '[' || c == ']');
    // strip ONE leading "www." — and only when something is left that still
    // looks like a host. (`trim_start_matches` stripped repeats, so
    // "www.www.a.com" became "a.com", and a host literally named "www.com"
    // collapsed to the bare TLD "com".)
    let host = match host.strip_prefix("www.") {
        Some(rest) if rest.contains('.') => rest,
        _ => host,
    };
    host.to_lowercase()
}

/// The omnibox decision: URL vs web search.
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
    // an IP address (every octet non-empty: "1..2.3" is a search, not a URL)
    if t.split('.').count() == 4
        && t.split('.').all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
    {
        return Target::Url(format!("http://{}", t));
    }
    // IP:port ("192.168.1.4:8080") is a local address, not a https domain
    if let Some((h, p)) = t.rsplit_once(':') {
        let host_ok = h
            .split('.')
            .count() == 4
            && h.split('.').all(|o| !o.is_empty() && o.chars().all(|c| c.is_ascii_digit()));
        if host_ok && !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()) {
            return Target::Url(format!("http://{}", t));
        }
    }
    let looks_domain = {
        let no_space = !t.contains(char::is_whitespace);
        let has_dot = t.contains('.');
        // empty labels ("1..2.3", ".com") are not domains
        let labels_ok = !t.contains("..") && !t.starts_with('.');
        let ascii_ok = t
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._-:%/?=&#~+".contains(c));
        no_space && has_dot && labels_ok && ascii_ok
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

pub fn random_color() -> usize {
    use rand::Rng;
    rand::thread_rng().gen_range(0..16)
}

/// Pick a color for a NEW jar that looks distinct on the shelf: prefer
/// palette entries not used by existing jars (then one differing from the
/// launcher itself). Falls back to random only when the shelf is a rainbow.
pub fn pick_shelf_color(app: &App) -> usize {
    let used: std::collections::HashSet<usize> =
        list_instances(app).iter().map(|i| i.color).collect();
    let free: Vec<usize> = (0..16usize).filter(|c| !used.contains(c)).collect();
    if free.is_empty() {
        let mut c = random_color();
        if c == app.color {
            c = (c + 1) % 16;
        }
        return c;
    }
    // among free colors avoid the launcher's own color too if possible
    let preferred: Vec<usize> = free.iter().copied().filter(|c| *c != app.color).collect();
    let pool: &[usize] = if preferred.is_empty() { &free } else { &preferred };
    use rand::seq::SliceRandom;
    let mut rng = rand::thread_rng();
    pool.choose(&mut rng).copied().unwrap_or_else(random_color)
}

fn sanitize(stem: &str) -> String {
    let cleaned: String = stem
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect();
    if cleaned.is_empty() {
        "JarBrowser".into()
    } else {
        cleaned
    }
}

/// true when `dir` contains at least one entry (an empty leftover folder is
/// safe to reuse; one holding a profile is not).
fn dir_has_entries(dir: &Path) -> bool {
    fs::read_dir(dir).map(|mut rd| rd.next().is_some()).unwrap_or(false)
}

#[cfg(windows)]
fn fallback_root() -> PathBuf {
    let la = std::env::var("LOCALAPPDATA").unwrap_or_else(|_| {
        std::env::var("USERPROFILE")
            .map(|h| format!("{}\\AppData\\Local", h))
            .unwrap_or_else(|_| ".".into())
    });
    PathBuf::from(la).join("JarBrowser")
}

#[cfg(not(windows))]
fn fallback_root() -> PathBuf {
    // XDG data home, honoring $JARBROWSER_HOME as an escape hatch
    if let Ok(h) = std::env::var("JARBROWSER_HOME") {
        if !h.is_empty() {
            return PathBuf::from(h);
        }
    }
    let xdg = std::env::var("XDG_DATA_HOME").ok().filter(|s| !s.is_empty());
    let base = match xdg {
        Some(x) => PathBuf::from(x),
        None => std::env::var("HOME")
            .map(|h| PathBuf::from(h).join(".local/share"))
            .unwrap_or_else(|_| PathBuf::from(".")),
    };
    base.join("jarbrowser")
}

/// true when `dir` exists (creating it if needed) AND a file can be written
/// in it — the WRITE is the test: an existing-but-read-only C:\JarBrowser (or
/// /usr/bin from the .deb) must not be treated as usable.
fn ensure_writable_dir(dir: &Path) -> bool {
    if fs::create_dir_all(dir).is_err() {
        return false;
    }
    let probe = dir.join(format!(".write-probe-{}", std::process::id()));
    let ok = fs::write(&probe, b"t").is_ok();
    let _ = fs::remove_file(&probe);
    ok
}

/// Where jars live. Order: an explicit `settings.browsers_dir`, then the
/// launcher's own folder (the historical layout), then `<root>/browsers`.
/// Returns (dir, is_fallback).
fn resolve_jars_dir(exe_dir: &Path, root: &Path) -> (PathBuf, bool) {
    if let Some(dir) = read_json::<Settings>(&root.join("settings.json"))
        .map(|s| s.browsers_dir)
        .filter(|d| !d.trim().is_empty())
    {
        let p = PathBuf::from(dir.trim());
        if ensure_writable_dir(&p) {
            return (p, false);
        }
    }
    if ensure_writable_dir(exe_dir) {
        return (exe_dir.to_path_buf(), false);
    }
    let p = root.join("browsers");
    let _ = fs::create_dir_all(&p);
    (p, true)
}

/// Read `instances.json`, apply `f`, write it back — serialized by an
/// advisory lock file so two jars starting at once (or a background recolor
/// racing the UI thread) cannot lose each other's entries.
pub fn registry_update<T>(root: &Path, f: impl FnOnce(&mut serde_json::Map<String, serde_json::Value>) -> T) -> T {
    let p = root.join("instances.json");
    let lock = root.join("instances.json.lock");
    // best-effort lock: wait up to ~2s, then proceed anyway (a stale lock
    // must never wedge the launcher)
    for _ in 0..40 {
        match fs::OpenOptions::new().write(true).create_new(true).open(&lock) {
            Ok(_) => break,
            Err(_) => std::thread::sleep(std::time::Duration::from_millis(50)),
        }
    }
    let mut reg: serde_json::Map<String, serde_json::Value> = fs::read_to_string(&p)
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default();
    let out = f(&mut reg);
    let _ = write_json_atomic(&p, &reg);
    let _ = fs::remove_file(&lock);
    out
}

/// color for `name` from instances.json, minting + persisting a fresh one when
/// the registry has no entry yet.
fn registry_color_or_new(root: &Path, name: &str) -> usize {
    registry_update(root, |reg| {
        if let Some(c) = reg
            .get(name)
            .and_then(|v| v.get("color"))
            .and_then(|c| c.as_u64())
        {
            return (c % 16) as usize;
        }
        let c = random_color();
        reg.insert(name.into(), serde_json::json!({ "color": c, "created": now() }));
        c
    })
}

fn config_path(root: &Path, name: &str) -> PathBuf {
    root.join("profiles").join(name).join("config.json")
}

fn load_config(root: &Path, name: &str) -> Option<Config> {
    // Always the RESOLVED data root. Probing the fixed C:\JarBrowser first
    // (the old behavior) made a jar whose root fell back to %LOCALAPPDATA%
    // read a stale C: config while every write went to the fallback — engine
    // and theme changes silently reverted.
    read_json(&config_path(root, name))
}

fn save_config(root: &Path, name: &str, c: &Config, merge: bool) -> std::io::Result<()> {
    let p = config_path(root, name);
    let final_cfg = if merge {
        let mut old: Config = read_json(&p).unwrap_or_default();
        if !c.engine.is_empty() {
            old.engine = c.engine.clone();
        }
        // theme follows the engine pattern: empty = keep the jar's choice
        if !c.theme.is_empty() {
            old.theme = c.theme.clone();
        }
        // every caller passes an explicit color (0 is a VALID palette entry —
        // the old `c.color != 0` guard made recoloring to amber a silent no-op)
        old.color = c.color;
        old.created = if old.created != 0 { old.created } else { c.created };
        old
    } else {
        c.clone()
    };
    write_json_atomic(&p, &final_cfg)
}

fn read_json<T: serde::de::DeserializeOwned>(p: &Path) -> Option<T> {
    fs::read_to_string(p).ok().and_then(|s| serde_json::from_str(&s).ok())
}

fn write_json_atomic<T: serde::Serialize>(p: &Path, v: &T) -> std::io::Result<()> {
    // unique temp name: instances.json has concurrent writers (the shelf
    // watcher thread, background create/recolor, the UI thread) and a shared
    // fixed ".tmp" could interleave into a truncated file — a corrupt
    // instances.json silently re-randomizes every jar's color.
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp = p.with_extension(format!("tmp{}-{}", std::process::id(), n));
    let j = serde_json::to_string_pretty(v)
        .map_err(std::io::Error::other)?;
    if let Err(e) = fs::write(&tmp, j) {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    if let Err(e) = fs::rename(&tmp, p) {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(())
}

/// Make sure the family marker is the tail of `path`, appending it if not.
///
/// Windows can keep a file locked for a few milliseconds after a resource
/// update (or while a scanner walks it), so this retries. A jar without the
/// marker is invisible to `list_instances` — that is exactly the "the file is
/// in the folder but the launcher does not show it" bug — so every code path
/// that touches a jar exe must end here.
pub fn ensure_marker(path: &Path) -> Result<(), String> {
    use std::io::Write;
    if marker_present(path) {
        return Ok(());
    }
    let mut last = String::new();
    for attempt in 0..12 {
        match fs::OpenOptions::new().append(true).open(path) {
            Ok(mut f) => match f.write_all(MARKER) {
                Ok(()) => {
                    if marker_present(path) {
                        return Ok(());
                    }
                    last = "marker not readable after append".into();
                }
                Err(e) => last = e.to_string(),
            },
            Err(e) => last = e.to_string(),
        }
        // 40ms * 12 = ~0.5s of patience, enough for an AV scan / a closing
        // resource handle, short enough that the UI never feels stuck
        std::thread::sleep(std::time::Duration::from_millis(40));
        if attempt == 11 {
            break;
        }
    }
    Err(format!("could not restore the jar marker on {}: {}", path.display(), last))
}

/// Re-copy the launcher exe over a jar and re-stamp its marker. The last
/// resort when an icon swap left the jar unreadable or unmarked: a jar with
/// the default icon beats a jar that is invisible in the launcher and refuses
/// to start.
pub fn reseal_instance(app: &App, name: &str) -> Result<(), String> {
    let target = exe_file(&app.jars_dir, name);
    copy_self(app, &target).map_err(|e| format!("could not rewrite {}: {}", name, e))?;
    ensure_marker(&target)?;
    app.log(&format!("resealed instance {} from the launcher exe", name));
    Ok(())
}

/// Held for the lifetime of the process; removing it on drop lets the next
/// launch start normally. (A crash leaves it behind — `acquire_instance_lock`
/// treats a lock whose PID is gone as stale and takes it over.)
pub struct InstanceLock {
    path: PathBuf,
}

impl Drop for InstanceLock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

/// One window per profile: the launcher may run once, and so may each jar.
///
/// Two processes sharing one profile is not a supported state — WebView2
/// refuses a second environment for the same user-data folder with different
/// browser arguments, so the second copy used to fail with a baffling error
/// (or a window that could not open a tab). This turns that into one clear
/// sentence. The lock is per profile, so the launcher and every jar can run
/// side by side.
pub fn acquire_instance_lock(app: &App) -> Result<InstanceLock, String> {
    let path = app.profile.join("instance.lock");
    for _ in 0..2 {
        match fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut f) => {
                use std::io::Write as _;
                let _ = writeln!(f, "{}", std::process::id());
                return Ok(InstanceLock { path });
            }
            Err(_) => {
                // it exists: only a LIVE owner blocks us
                let owner = fs::read_to_string(&path)
                    .ok()
                    .and_then(|s| s.trim().parse::<u32>().ok());
                match owner {
                    Some(pid) if pid != std::process::id() && process_alive(pid) => {
                        return Err(if app.is_launcher {
                            "The launcher is already open.\n\nJarBrowser is running \u{2014} bring it to the front, or look for it in the system tray.".to_string()
                        } else {
                            format!(
                                "The jar \u{201c}{}\u{201d} is already open.\n\nJarBrowser opens one window per jar \u{2014} open another jar from the launcher, or create a new one.",
                                app.name
                            )
                        });
                    }
                    _ => {
                        // stale (crashed process, or our own leftover): take it
                        let _ = fs::remove_file(&path);
                    }
                }
            }
        }
    }
    Err("could not take the single-instance lock".into())
}

/// Is `pid` a live process?
fn process_alive(pid: u32) -> bool {
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::CloseHandle;
        use windows::Win32::System::Threading::{
            GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
        };
        unsafe {
            match OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
                Ok(h) => {
                    let mut code = 0u32;
                    let alive = GetExitCodeProcess(h, &mut code).is_ok() && code == 259; // STILL_ACTIVE
                    let _ = CloseHandle(h);
                    alive
                }
                // ERROR_INVALID_PARAMETER (87) means "no such process": the
                // lock is stale and must NOT block startup forever. Anything
                // else (typically access denied) means a process with that id
                // really is running.
                Err(e) => e.code().0 != -2147024809i32, // HRESULT_FROM_WIN32(ERROR_INVALID_PARAMETER)
            }
        }
    }
    #[cfg(not(windows))]
    {
        std::path::Path::new(&format!("/proc/{}", pid)).exists()
    }
}

pub fn marker_present(path: &Path) -> bool {
    use std::io::Read;
    use std::io::Seek;
    // tail read: only the last MARKER.len() bytes (the exe is ~3 MB)
    let mut f = match fs::File::open(path) {
        Ok(f) => f,
        Err(_) => return false,
    };
    let len = match f.metadata() {
        Ok(m) => m.len(),
        Err(_) => return false,
    };
    if len < MARKER.len() as u64 {
        return false;
    }
    if f.seek(std::io::SeekFrom::End(-(MARKER.len() as i64))).is_err() {
        return false;
    }
    let mut buf = vec![0u8; MARKER.len()];
    f.read_exact(&mut buf).is_ok() && buf == MARKER
}

// ------------------------------------------------- hotkey capability tokens
//
// `USER_JS` is injected into EVERY page, so `window.ipc` is reachable from
// hostile page JS: checking `e.isTrusted` in the keydown forwarder only stops
// forged *events*, not a direct `ipc.postMessage({cmd:"hotkey"})`. A forged
// hotkey is not cosmetic — `p` toggles the VPN tunnel and `w` closes the tab.
//
// So each document proves its hotkeys with a process-wide one-time pad that
// lives only inside the injected closure (never on `window`) and is handed
// out by `ui::user_js()`:
//     idx = (n - 1 + sid_sum) % 64            sid_sum = sum of sid bytes % 64
//     t   = pad[idx] ^ (n & 0xff)             n = 1, 2, 3, … per document
// and Rust requires STRICT SUCCESSION: the first proof of a document must be
// n = 1 and every later one exactly last + 1. Reading one (n, t) pair from a
// patched `window.ipc` therefore buys nothing — the pad byte for the next n
// is unknown, and a skipped or replayed n is refused.

static HOTKEY_PAD: std::sync::OnceLock<[u8; 64]> = std::sync::OnceLock::new();
static HOTKEY_SEEN: std::sync::Mutex<Option<std::collections::HashMap<String, u64>>> =
    std::sync::Mutex::new(None);

fn hotkey_pad() -> &'static [u8; 64] {
    HOTKEY_PAD.get_or_init(|| {
        use rand::RngCore;
        let mut pad = [0u8; 64];
        rand::thread_rng().fill_bytes(&mut pad);
        pad
    })
}

/// The pad as 128 lowercase hex chars, for `ui::user_js()`.
pub fn hotkey_pad_hex() -> String {
    hotkey_pad().iter().map(|b| format!("{:02x}", b)).collect()
}

/// The pad byte a document must use for its n-th hotkey. MUST match
/// `hkProof()` in `ui::USER_JS` byte for byte.
pub fn hotkey_token_byte(sid: &str, n: u64) -> u8 {
    let sum: usize = sid.bytes().map(|b| b as usize).sum();
    let idx = ((n as usize).wrapping_sub(1).wrapping_add(sum)) % 64;
    hotkey_pad()[idx] ^ (n as u8)
}

/// Verify one hotkey proof. `sid` identifies the document (so two tabs can
/// each keep their own counter), `n` must rise by exactly one per document.
pub fn hotkey_token_ok(sid: &str, n: u64, t: &str) -> bool {
    if sid.is_empty() || sid.len() > 64 || n == 0 || t.len() != 2 {
        return false;
    }
    let want = hotkey_token_byte(sid, n);
    match u8::from_str_radix(t, 16) {
        Ok(got) if got == want => {}
        _ => return false,
    }
    let mut guard = HOTKEY_SEEN.lock().unwrap_or_else(|e| e.into_inner());
    let seen = guard.get_or_insert_with(std::collections::HashMap::new);
    if seen.len() > 256 {
        seen.clear(); // bounded: a long session must not grow this forever
    }
    match seen.get_mut(sid) {
        // strict succession: a gap or a replay is a forgery attempt
        Some(last) if n != *last + 1 => false,
        Some(last) => {
            *last = n;
            true
        }
        None => {
            if n != 1 {
                return false; // a fresh document must start at 1
            }
            seen.insert(sid.to_string(), n);
            true
        }
    }
}

fn copy_self(app: &App, target: &Path) -> std::io::Result<()> {
    fs::copy(&app.exe_path, target)?;
    // ensure the copy ends with the marker (self may have been launched from
    // an untagged copy; then append it)
    let mut d = fs::read(target)?;
    if d.len() < MARKER.len() || &d[d.len() - MARKER.len()..] != MARKER {
        d.extend_from_slice(MARKER);
        fs::write(target, d)?;
    }
    Ok(())
}

// ---------------------------------------------------------------- tests

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hotkey_tokens_reject_forgeries_and_replays() {
        let tok = |sid: &str, n: u64| -> String { format!("{:02x}", hotkey_token_byte(sid, n)) };
        // a forged post without a proof, or with a wrong one, is refused
        assert!(!hotkey_token_ok("doc-a", 1, ""));
        assert!(!hotkey_token_ok("doc-a", 1, "zz"));
        assert!(!hotkey_token_ok("", 1, &tok("doc-a", 1)));
        assert!(!hotkey_token_ok("doc-a", 0, &tok("doc-a", 1)));
        // the real sequence is accepted, and each n only once
        assert!(hotkey_token_ok("doc-a", 1, &tok("doc-a", 1)));
        assert!(!hotkey_token_ok("doc-a", 1, &tok("doc-a", 1)));
        assert!(hotkey_token_ok("doc-a", 2, &tok("doc-a", 2)));
        // another document keeps its own counter
        assert!(hotkey_token_ok("doc-b", 1, &tok("doc-b", 1)));
        // and a proof for one n cannot be reused for the next one
        assert!(!hotkey_token_ok("doc-a", 3, &tok("doc-a", 2)));
        assert!(hotkey_token_ok("doc-a", 3, &tok("doc-a", 3)));
        // a page that observed ONE genuine pair learns pad[idx] for that n and
        // nothing else: it cannot skip ahead, cannot start a fresh sid at an
        // arbitrary n, and cannot replay
        let observed = tok("doc-a", 3);
        assert!(!hotkey_token_ok("doc-a", 4, &observed), "replayed pair");
        assert!(!hotkey_token_ok("doc-a", 5, &observed), "skipped n");
        assert!(!hotkey_token_ok("doc-c", 3, &observed), "fresh sid at n=3");
        assert!(!hotkey_token_ok("doc-c", 1, &observed), "fresh sid with a stale pair");
    }

    /// Tests mutate process-wide env (JARBROWSER_HOME) — serialize them so
    /// parallel test threads can't steal each other's data root mid-assert.
    pub(crate) static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    /// Take the env lock without cascading failures: one panicking test used
    /// to poison it and take seven unrelated tests down with it.
    pub(crate) fn env_lock() -> std::sync::MutexGuard<'static, ()> {
        ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn temp_root(tag: &str) -> std::path::PathBuf {
        use std::fs;
        let tmp = std::env::temp_dir().join(format!("jbl_{}", tag));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();
        std::env::set_var("JARBROWSER_HOME", &tmp);
        tmp
    }

    #[test]
    fn settings_roundtrip_and_defaults() {
        let _g = env_lock();
        let dir = temp_root("settings-test");
        let app = App::init(dir.join("JarBrowser.exe"));
        // on Linux JARBROWSER_HOME is the root; on Windows C:\JarBrowser
        // wins when writable (CI), so only assert there
        #[cfg(not(windows))]
        assert_eq!(app.root, dir);
        #[cfg(windows)]
        assert!(app.root.join("settings.json").starts_with(&app.root));
        // defaults on first run
        let s = app.settings();
        assert!(!s.vpn_auto_connect);
        assert!(s.downloads_dir.is_empty());
        // save + reload
        let mut s2 = s.clone();
        s2.vpn_auto_connect = true;
        s2.downloads_dir = dir.join("dl").to_string_lossy().to_string();
        app.settings_save(&s2);
        let s3 = app.settings();
        assert!(s3.vpn_auto_connect);
        assert!(s3.downloads_dir.ends_with("dl"));
        // effective downloads dir honors the setting
        assert_eq!(app.downloads_dir(), std::path::PathBuf::from(&s3.downloads_dir));
        // and without a setting it falls back to the OS default (exists)
        let mut s4 = s3.clone();
        s4.downloads_dir = String::new();
        app.settings_save(&s4);
        assert!(app.downloads_dir().exists());
    }


    #[test]
    fn history_dedupe_order_and_clear() {
        let _g = env_lock();
        let dir = temp_root("history-test");
        let app = App::init(dir.join("JarBrowser"));
        assert!(app.history().is_empty());
        app.history_push("https://example.com/a", "A");
        app.history_push("https://example.com/b", "B");
        app.history_push("https://example.com/a", "A again"); // revisit: move to top, no dup
        let h = app.history();
        assert_eq!(h.len(), 2, "revisits must not duplicate");
        assert_eq!(h[0].url, "https://example.com/a");
        assert_eq!(h[0].title, "A again");
        assert_eq!(h[1].url, "https://example.com/b");
        assert!(h[0].ts >= h[1].ts);
        // internal / blank / non-http never enter
        app.history_push("", "");
        app.history_push("about:blank", "blank");
        assert_eq!(app.history().len(), 2);
        // empty title falls back to the host
        app.history_push("https://example.com/c", "  ");
        assert_eq!(app.history()[0].title, "example.com");
        // cap: pushing 2000 more keeps only the newest HISTORY_CAP
        for i in 0..HISTORY_CAP + 10 {
            app.history_push(&format!("https://example.com/{}", i), "x");
        }
        assert_eq!(app.history().len(), HISTORY_CAP);
        app.history_clear();
        assert!(app.history().is_empty());
    }

    #[test]
    fn net_mode_round_trips_and_defaults_to_direct() {
        // an old settings.json (no net_mode) must behave exactly like before
        let s: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(s.net_mode(), NetMode::Direct);
        assert_eq!(NetMode::parse("tunnel"), Some(NetMode::Tunnel));
        assert_eq!(NetMode::parse("system"), Some(NetMode::System));
        assert_eq!(NetMode::parse("nonsense"), None);
        for m in [NetMode::System, NetMode::Direct, NetMode::Tunnel] {
            assert_eq!(NetMode::parse(m.as_str()), Some(m));
        }
    }

    #[test]
    fn theme_syncs_with_the_os_by_default() {
        let _g = env_lock();
        let dir = temp_root("theme-test");
        let app = App::init(dir.join("JarBrowser"));
        // a jar with no theme choice follows the operating system
        assert_eq!(app.theme_pref(), "sync");
        std::env::set_var("JARB_OS_THEME", "dark");
        assert_eq!(os_theme(), "dark");
        assert_eq!(app.theme(), "dark", "sync must resolve to the OS theme");
        std::env::set_var("JARB_OS_THEME", "light");
        assert_eq!(os_theme(), "light");
        assert_eq!(app.theme(), "light");
        // an explicit choice wins over the OS
        app.set_theme("dark");
        assert_eq!(app.theme_pref(), "dark");
        assert_eq!(app.theme(), "dark");
        // a fresh App on the same identity reads it back from disk
        let app2 = App::init(dir.join("JarBrowser"));
        assert_eq!(app2.theme_pref(), "dark");
        // and back to sync
        app.set_theme("sync");
        assert_eq!(app.theme_pref(), "sync");
        app.set_theme("nonsense"); // unknown value = sync
        assert_eq!(app.theme_pref(), "sync");
        std::env::remove_var("JARB_OS_THEME");
    }

    #[test]
    fn favorites_toggle_dedupe_and_remove() {
        let _g = env_lock();
        let dir = temp_root("favorites-test");
        let app = App::init(dir.join("JarBrowser"));
        assert!(app.favorites().is_empty());
        assert!(!app.is_favorite("https://example.com/a"));
        assert!(app.favorite_toggle("https://example.com/a", "A"));
        assert!(app.is_favorite("https://example.com/a"));
        assert_eq!(app.favorites().len(), 1);
        assert_eq!(app.favorites()[0].host, "example.com");
        assert_eq!(app.favorites()[0].title, "A");
        // toggling again removes it
        assert!(!app.favorite_toggle("https://example.com/a", "A"));
        assert!(app.favorites().is_empty());
        // an empty title falls back to the host
        app.favorite_toggle("https://example.com/b", "  ");
        assert_eq!(app.favorites()[0].title, "example.com");
        // only real pages can be starred
        assert!(!app.favorite_toggle("", "x"));
        assert!(!app.favorite_toggle("about:blank", "x"));
        assert_eq!(app.favorites().len(), 1);
        // newest first, and remove by url
        app.favorite_toggle("https://other.org/", "O");
        assert_eq!(app.favorites()[0].url, "https://other.org/");
        assert!(app.favorite_remove("https://example.com/b"));
        assert!(!app.favorite_remove("https://example.com/b"));
        assert_eq!(app.favorites().len(), 1);
        // survives a fresh App on the same profile
        let app2 = App::init(dir.join("JarBrowser"));
        assert_eq!(app2.favorites().len(), 1);
    }

    #[test]
    fn shelf_signature_changes_on_new_jar() {
        let _g = env_lock();
        // the focus-reload guard: signature must change only when the shelf
        // actually changes, and must be stable across calls otherwise
        let dir = temp_root("shelf-sig-test");
        let mk = |name: &str| {
            let p = dir.join(name);
            fs::write(&p, MARKER).unwrap();
            p
        };
        mk("JarBrowser");
        let app = App::init(dir.join("JarBrowser"));
        let s1 = shelf_signature(&app);
        let s2 = shelf_signature(&app);
        assert_eq!(s1, s2, "stable with no changes");
        let _ = create_instance(&app, Some("Mint9"), Some(3)).unwrap();
        let s3 = shelf_signature(&app);
        assert_ne!(s1, s3, "must change after a new jar");
    }

    #[test]
    fn hand_copied_jar_is_listed_under_its_sanitized_name() {
        let _g = env_lock();
        let dir = temp_root("rawstem-test");
        let lp = dir.join("JarBrowser");
        fs::write(&lp, MARKER).unwrap();
        let app = App::init(lp);
        // a jar copied in by hand with a name the app would never mint
        let raw = exe_file(&app.jars_dir, "My Jar");
        let mut d = b"MZfake".to_vec();
        d.extend_from_slice(MARKER);
        fs::write(&raw, d).unwrap();
        // the jar's own identity is the sanitized stem…
        let jar = App::init(raw.clone());
        assert_eq!(jar.name, "My_Jar");
        // …and so is the card, its profile folder and its registry key
        let listed = list_instances(&app);
        let info = listed.iter().find(|i| i.name == "My_Jar").expect("listed");
        assert_eq!(info.data_dir, app.root.join("profiles").join("My_Jar"));
        assert_eq!(info.exe_path, raw);
        // delete resolves the exe through the scan (exe_file(jars_dir, name)
        // would have missed it and left the profile behind)
        delete_instance(&app, "My_Jar").unwrap();
        assert!(!raw.exists());
        assert!(!app.root.join("profiles").join("My_Jar").exists());
        // a name that is really a path is refused outright
        assert!(delete_instance(&app, "..\\..\\Windows\\System32\\foo").is_err());
        assert!(delete_instance(&app, "../escape").is_err());
    }

    #[test]
    fn launcher_sections_render() {
        let _g = env_lock();
        let dir = temp_root("sections-test");
        let launcher = App::init(dir.join("JarBrowser.exe"));
        let jar = App::init(dir.join("Zephyr42.exe"));
        // nav present in the launcher page + the section hosts exist
        let html = ui::launcher_page(&launcher);
        assert!(html.contains("data-sec=\"vpn\""), "nav VPN missing");
        assert!(html.contains("data-sec=\"settings\""), "nav Settings missing");
        assert!(html.contains("id=\"sec-vpn\""));
        // VPN section renders with an empty service
        let vpn = std::sync::Arc::new(crate::vpn::VpnService::new());
        let vhtml = crate::launcher_vpn::launcher_vpn_page(&launcher, &vpn);
        assert!(vhtml.contains("Add a config"));
        assert!(vhtml.contains("Auto-connect"));
        // Settings section renders with paths + engine chips
        let she = crate::launcher_settings::launcher_settings_page(&launcher);
        assert!(she.contains("Browsers folder"));
        assert!(she.contains("Downloads folder"));
        assert!(she.contains("Search engine"));
        // browser quick panel renders (dock-style: no Add-a-config!)
        let q = crate::vpn_page::vpn_page(&jar, &vpn);
        assert!(q.contains("Disconnect"));
        assert!(q.contains("vpnclose"));
        assert!(!q.contains("Add a config"));
    }

    #[test]
    fn host_extraction() {
        assert_eq!(host_of("https://user:pw@example.com/x"), "example.com");
        assert_eq!(host_of("https://www.example.com/x?y=1"), "example.com");
        assert_eq!(host_of("http://Example.org:8080/"), "example.org");
        assert_eq!(host_of("https://mail.google.com/u/0/#inbox"), "mail.google.com");
        assert_eq!(host_of("example.com"), "example.com");
        assert_eq!(host_of(""), "");
        // an '@' in the PATH must not forge the host (this made the vault
        // autofill a victim's login into an attacker's document)
        assert_eq!(host_of("https://evil.tld/x@victim.com"), "evil.tld");
        assert_eq!(host_of("https://evil.tld/?next=a@b.com"), "evil.tld");
        // only ONE "www." is stripped
        assert_eq!(host_of("https://www.www.a.com/"), "www.a.com");
        assert_eq!(host_of("https://www.com/"), "www.com");
        // IPv6 literals survive
        assert_eq!(host_of("http://[::1]:8080/x"), "::1");
    }

    #[test]
    fn classify_urls_vs_search() {
        for (q, is_url) in [
            ("google.com", true),
            ("  hello world ", false),
            ("how do cats purr", false),
            ("localhost:3000", true),
            ("192.168.1.4", true),
            ("github.com/Daronely/JarBrowser", true),
            ("what is 2+2", false),
            ("www.wikipedia.org", true),
            ("Cats & dogs", false),
            ("1..2.3", false),
            ("192.168.1.4:8080", true),
        ] {
            let got = matches!(classify_input(q), Target::Url(_));
            assert_eq!(got, is_url, "query: {:?}", q);
        }
    }

    #[test]
    fn encode() {
        assert_eq!(url_encode("cats and dogs"), "cats+and+dogs");
        assert_eq!(url_encode("héllo"), "h%C3%A9llo");
        assert_eq!(url_encode("a+b"), "a%2Bb");
    }


    #[test]
    fn rename_and_recolor_pipeline() {
        let _g = env_lock();
        use std::fs;
        // a sandbox root of its own: this test used to inherit whatever
        // JARBROWSER_HOME the previous test leaked (or the user's REAL data
        // root on Linux), so it created jars in a live installation
        let dir = temp_root("rename-test");
        let tmp = dir.join("sandbox");
        fs::create_dir_all(&tmp).unwrap();
        let mk = |n: &str| {
            let p = exe_file(&tmp, n);
            let mut d = b"MZfake".to_vec();
            d.extend_from_slice(MARKER);
            fs::write(&p, d).unwrap();
            p
        };
        mk("Zephyr42");
        let lp = mk("JarBrowser");
        let app = App::init(lp);

        let inst = create_instance(&app, Some("Bolt7"), Some(4)).unwrap();
        assert!(inst.exe_path.exists());

        // rename: exe + data dir + registry all move
        let noop_swapper = |p: &Path, _c: usize| -> Result<(), String> {
            assert!(p.file_stem().and_then(|s| s.to_str()) == Some("Rename9"));
            Ok(())
        };
        let renamed = rename_instance(&app, "Bolt7", "Rename9", &noop_swapper).unwrap();
        assert_eq!(renamed, "Rename9");
        assert!(exe_file(&app.exe_dir, "Rename9").exists());
        assert!(!exe_file(&app.exe_dir, "Bolt7").exists());
        assert!(app.root.join("profiles").join("Rename9").exists());
        assert!(!app.root.join("profiles").join("Bolt7").exists());
        assert!(list_instances(&app).iter().any(|i| i.name == "Rename9"));
        assert!(!list_instances(&app).iter().any(|i| i.name == "Bolt7"));

        // rename must reject invalid / colliding names
        assert!(rename_instance(&app, "Rename9", "bad name!", &noop_swapper).is_err());
        assert!(rename_instance(&app, "Rename9", "Zephyr42", &noop_swapper).is_err());
        // cannot rename self
        assert!(rename_instance(&app, "JarBrowser", "Whatever", &noop_swapper).is_err());

        // recolor: registry updated, swapper invoked
        let calls = std::sync::atomic::AtomicUsize::new(0);
        let swapper = |_p: &Path, _c: usize| -> Result<(), String> {
            calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Ok(())
        };
        set_instance_color(&app, "Rename9", 7, &swapper).unwrap();
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        assert_eq!(app.color_for("Rename9"), 7);
        // the launcher CAN recolor itself now (own exe + config)
        set_instance_color(&app, "JarBrowser", 3, &swapper).unwrap();
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 2);
        // unknown names are still rejected
        assert!(set_instance_color(&app, "NoSuchJar", 3, &swapper).is_err());

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn rename_and_recolor_keep_identity() {
        let _g = env_lock();
        // regression suite for the identity bugs:
        // - rename must KEEP the jar's color (config.json moves with the
        //   folder; it must not be re-seeded with a random color) and must
        //   not resurrect the old name in the registry
        // - recolor must KEEP the jar's search engine
        // - color 0 (amber) is a valid recolor target, not a silent no-op
        let dir = temp_root("identity-test");
        let lp = dir.join("JarBrowser");
        fs::write(&lp, MARKER).unwrap();
        let app = App::init(lp);
        let noop = |_p: &Path, _c: usize| -> Result<(), String> { Ok(()) };

        let inst = create_instance(&app, Some("Kestrel5"), Some(6)).unwrap();
        // give the jar a non-default engine via its profile config
        let jar = App::init(inst.exe_path.clone());
        jar.set_engine("duckduckgo");
        assert_eq!(app.color_for("Kestrel5"), 6);

        let renamed = rename_instance(&app, "Kestrel5", "Kestrel9", &noop).unwrap();
        assert_eq!(renamed, "Kestrel9");
        assert_eq!(app.color_for("Kestrel9"), 6, "rename must keep the color");
        assert!(!app.registry().contains_key("Kestrel5"), "old registry entry leaked");
        let jar2 = App::init(exe_file(&app.exe_dir, "Kestrel9"));
        assert_eq!(jar2.color, 6, "profile config must keep the color");
        assert_eq!(jar2.engine(), "duckduckgo", "rename must keep the engine");

        // recolor keeps the engine, and color 0 actually lands
        set_instance_color(&app, "Kestrel9", 0, &noop).unwrap();
        assert_eq!(app.color_for("Kestrel9"), 0, "color 0 must be settable");
        let jar3 = App::init(exe_file(&app.exe_dir, "Kestrel9"));
        assert_eq!(jar3.color, 0);
        assert_eq!(jar3.engine(), "duckduckgo", "recolor must keep the engine");
    }

    #[test]
    fn jars_folder_falls_back_when_the_exe_dir_is_read_only() {
        let _g = env_lock();
        let dir = temp_root("jars-fallback-test");
        // a read-only "install" folder (like /usr/bin from the .deb): jars
        // must land in <root>/browsers instead of failing with EACCES
        let install = dir.join("install");
        fs::create_dir_all(&install).unwrap();
        let lp = install.join("JarBrowser");
        fs::write(&lp, MARKER).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&install, fs::Permissions::from_mode(0o500)).unwrap();
        }
        #[cfg(unix)]
        {
            // root ignores directory permission bits (the Debian CI container
            // runs as root) — there is nothing to assert there
            let probe = install.join(".root-probe");
            if fs::write(&probe, b"x").is_ok() {
                let _ = fs::remove_file(&probe);
                use std::os::unix::fs::PermissionsExt as _;
                let _ = fs::set_permissions(&install, fs::Permissions::from_mode(0o700));
                eprintln!("skipping: running as root, directory permissions are not enforced");
                return;
            }
        }
        let app = App::init(lp);
        #[cfg(unix)]
        {
            assert!(app.jars_is_fallback, "a read-only exe dir must fall back");
            assert_eq!(app.jars_dir, dir.join("browsers"));
            let inst = create_instance(&app, Some("Fallback1"), Some(2)).unwrap();
            assert!(inst.exe_path.exists(), "jar must be created in the fallback dir");
            assert!(list_instances(&app).iter().any(|i| i.name == "Fallback1"));
            // restore write perms so the temp dir can be cleaned up
            use std::os::unix::fs::PermissionsExt as _;
            let _ = fs::set_permissions(&install, fs::Permissions::from_mode(0o700));
        }
        #[cfg(not(unix))]
        {
            assert!(app.jars_dir.exists());
        }
    }

    #[test]
    fn rename_refuses_to_inherit_a_foreign_profile() {
        let _g = env_lock();
        let dir = temp_root("rename-guard-test");
        let lp = dir.join("JarBrowser");
        fs::write(&lp, MARKER).unwrap();
        let app = App::init(lp);
        let noop = |_p: &Path, _c: usize| -> Result<(), String> { Ok(()) };
        create_instance(&app, Some("Alpha1"), Some(1)).unwrap();
        // a leftover profile folder for the target name (deleted jar, hand copy)
        let foreign = app.root.join("profiles").join("Beta2");
        fs::create_dir_all(&foreign).unwrap();
        fs::write(foreign.join("passwords.json"), b"[]").unwrap();
        let err = rename_instance(&app, "Alpha1", "Beta2", &noop).unwrap_err();
        assert!(err.contains("data folder"), "{}", err);
        // the foreign profile must still be there, untouched
        assert!(foreign.join("passwords.json").exists());
        // and the original jar is still listed under its old name
        assert!(list_instances(&app).iter().any(|i| i.name == "Alpha1"));
    }

    #[test]
    fn search_urls() {
        assert_eq!(
            search_url("google", "rust lang"),
            "https://www.google.com/search?q=rust+lang"
        );
        assert_eq!(search_url("unknown", "x"), "https://www.google.com/search?q=x");
    }
}
