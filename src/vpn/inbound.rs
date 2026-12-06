//! Local proxy the browser talks to.
//!
//! ONE listener pair per process, bound once at startup and never torn down:
//! every webview is created with the SAME proxy endpoint, so the WebView2
//! environment options are identical for every webview. That matters: WebView2
//! refuses to create a second environment for the same user-data folder with
//! DIFFERENT browser arguments, so switching a tab from "no proxy" to
//! "socks5 proxy" (what v4.4.104 did on every connect) made the tab's
//! `build_as_child` fail — the page went white and no new tab could ever open
//! again.
//!
//! Because the listeners outlive every connect/disconnect, the route is just a
//! value the accept loops read per connection:
//! - `Route::Direct` — dial the target ourselves (no VPN, no accounting);
//! - `Route::Tunnel { cfg, stats }` — dial through the VPN engine and count
//!   the bytes into the tunnel's stats block.
//!
//! Switching routes is therefore free: connecting or disconnecting the VPN
//! never touches a webview, so no page ever reloads for it.
//!
//! Two front-ends speak to the same route:
//! - **SOCKS5** (Windows / Chromium: `--proxy-server=socks5://…`, hostnames
//!   are resolved by the proxy, so no DNS leak);
//! - **HTTP proxy** (Linux / WebKitGTK, which CANCELS every page load when it
//!   is handed a `socks5://` proxy URI — verified under Xvfb).

use crate::vpn::outbound::{dial, resolve, Target, VpnStream};
use std::io;
use std::pin::Pin;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

/// Errors from the inbound layer.
pub type InboundError = String;

/// Where a new connection should go. Read once per connection.
#[derive(Clone)]
pub enum Route {
    /// no tunnel: connect straight to the target
    Direct,
    /// follow the operating system: chain through the OS proxy when it has
    /// one, otherwise dial (which follows the system routing table, so a
    /// TUN-based system VPN is used)
    System,
    /// through the VPN engine; `stats` is the live tunnel's counter block
    Tunnel {
        cfg: Arc<crate::vpn::Config>,
        stats: Arc<crate::vpn::Stats>,
    },
}

pub struct Inbound {
    /// SOCKS5 front-end (Windows / Chromium)
    pub port: u16,
    /// HTTP-proxy front-end (Linux / WebKitGTK)
    pub http_port: u16,
    shutdown: Arc<std::sync::atomic::AtomicBool>,
    route: Arc<Mutex<Route>>,
}

impl Inbound {
    /// Bind both front-ends and start accepting; the accept loops are spawned
    /// on the given runtime. Port 0 picks an ephemeral port (tests). The route
    /// starts as `Route::Direct`.
    pub async fn start(rt: &tokio::runtime::Handle, socks_port: u16, http_port: u16) -> Result<Self, InboundError> {
        let shutdown = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let route = Arc::new(Mutex::new(Route::Direct));

        let socks = TcpListener::bind(("127.0.0.1", socks_port))
            .await
            .map_err(|e| format!("bind socks5: {}", e))?;
        let http = TcpListener::bind(("127.0.0.1", http_port))
            .await
            .map_err(|e| format!("bind http proxy: {}", e))?;
        let port = socks.local_addr().map_err(|e| e.to_string())?.port();
        let http_port = http.local_addr().map_err(|e| e.to_string())?.port();

        // SOCKS5 accept loop
        let sd = shutdown.clone();
        let route2 = route.clone();
        rt.spawn(async move {
            loop {
                if sd.load(Ordering::Relaxed) {
                    break; // drops the listener -> the port is released
                }
                // select against a short sleep: a bare accept().await blocks
                // forever after stop(), leaking the listener AND its port
                let incoming = tokio::select! {
                    r = socks.accept() => r,
                    _ = tokio::time::sleep(std::time::Duration::from_millis(200)) => continue,
                };
                let (stream, _) = match incoming {
                    Ok(x) => x,
                    Err(_) => {
                        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
                        continue;
                    }
                };
                // snapshot the route NOW: a connect/disconnect that lands
                // while this connection is being served must not re-route it
                // half-way (that would splice a direct socket into a tunnel)
                let r = route2.lock().unwrap().clone();
                tokio::spawn(async move {
                    let _ = serve(stream, r).await;
                });
            }
        });

        // HTTP-proxy accept loop (same route, different wire protocol)
        let sd = shutdown.clone();
        let route3 = route.clone();
        rt.spawn(async move {
            loop {
                if sd.load(Ordering::Relaxed) {
                    break;
                }
                let incoming = tokio::select! {
                    r = http.accept() => r,
                    _ = tokio::time::sleep(std::time::Duration::from_millis(200)) => continue,
                };
                let (stream, _) = match incoming {
                    Ok(x) => x,
                    Err(_) => {
                        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
                        continue;
                    }
                };
                let r = route3.lock().unwrap().clone();
                tokio::spawn(async move {
                    let _ = serve_http(stream, r).await;
                });
            }
        });

        Ok(Self { port, http_port, shutdown, route })
    }

    /// Bind on fixed ports and route every connection through `cfg` (tests).
/// Prove the front-ends actually serve before the app points a single webview
/// at them. A listener whose `accept()` never becomes ready still binds, so
/// "the port is listening" proves nothing — and a webview pointed at a dead
/// proxy hangs EVERY page ("not responding", no internet) while every other
/// browser works. That is exactly what v4.9.119..v4.9.123 shipped, so this
/// check now gates the whole feature: if it fails, the app browses directly.
///
/// Both front-ends are exercised end to end: a loopback target echoes five
/// bytes, and we go through the SOCKS5 listener (greeting + CONNECT + payload)
/// and the HTTP listener (CONNECT + payload).
pub async fn self_test(port: u16, http_port: u16) -> Result<(), String> {
    // Hard bound: a dead proxy must fail FAST. Hanging here would hang the
    // app's startup, which is worse than the bug this check exists for.
    tokio::time::timeout(Self::SELF_TEST_TIMEOUT, Self::self_test_inner(port, http_port))
        .await
        .map_err(|_| format!("self-test timed out after {:?}", Self::SELF_TEST_TIMEOUT))?
}

/// How long the whole self-test may take before we call the proxy dead.
const SELF_TEST_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);

async fn self_test_inner(port: u16, http_port: u16) -> Result<(), String> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let target = TcpListener::bind(("127.0.0.1", 0))
        .await
        .map_err(|e| format!("self-test target: {}", e))?;
    let tport = target.local_addr().map_err(|e| e.to_string())?.port();
    tokio::spawn(async move {
        // one connection per front-end, five bytes each
        for _ in 0..2 {
            if let Ok((mut s, _)) = target.accept().await {
                let mut b = [0u8; 5];
                if s.read_exact(&mut b).await.is_ok() {
                    let _ = s.write_all(b"pong!").await;
                }
            }
        }
    });

    // ---- SOCKS5 ----
    let mut c = tokio::time::timeout(
        HANDSHAKE_TIMEOUT,
        TcpStream::connect(("127.0.0.1", port)),
    )
    .await
    .map_err(|_| "self-test: socks5 connect timed out".to_string())?
    .map_err(|e| format!("self-test: socks5 connect: {}", e))?;
    c.write_all(&[5, 1, 0]).await.map_err(|e| e.to_string())?;
    let mut r = [0u8; 2];
    c.read_exact(&mut r).await.map_err(|e| format!("self-test: socks5 greeting: {}", e))?;
    if r != [5, 0] {
        return Err(format!("self-test: socks5 greeting reply {:02x?}", r));
    }
    let mut req = vec![5u8, 1, 0, 1];
    req.extend_from_slice(&[127, 0, 0, 1]);
    req.extend_from_slice(&tport.to_be_bytes());
    c.write_all(&req).await.map_err(|e| e.to_string())?;
    let mut rep = [0u8; 10];
    c.read_exact(&mut rep).await.map_err(|e| format!("self-test: socks5 reply: {}", e))?;
    if rep[1] != 0 {
        return Err(format!("self-test: socks5 CONNECT failed ({})", rep[1]));
    }
    c.write_all(b"hello").await.map_err(|e| e.to_string())?;
    let mut back = [0u8; 5];
    c.read_exact(&mut back).await.map_err(|e| format!("self-test: socks5 payload: {}", e))?;
    if &back != b"pong!" {
        return Err("self-test: socks5 payload mismatch".into());
    }
    drop(c);

    // ---- HTTP proxy ----
    let mut c = tokio::time::timeout(
        HANDSHAKE_TIMEOUT,
        TcpStream::connect(("127.0.0.1", http_port)),
    )
    .await
    .map_err(|_| "self-test: http connect timed out".to_string())?
    .map_err(|e| format!("self-test: http connect: {}", e))?;
    c.write_all(
        format!("CONNECT 127.0.0.1:{} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n\r\n", tport, tport).as_bytes(),
    )
    .await
    .map_err(|e| e.to_string())?;
    let mut head = Vec::new();
    let mut b = [0u8; 1];
    loop {
        let n = c.read(&mut b).await.map_err(|e| format!("self-test: http head: {}", e))?;
        if n == 0 {
            return Err("self-test: http proxy closed before replying".into());
        }
        head.push(b[0]);
        if head.ends_with(b"\r\n\r\n") || head.len() > 4096 {
            break;
        }
    }
    let head_txt = String::from_utf8_lossy(&head);
    if !head_txt.starts_with("HTTP/1.1 200") {
        return Err(format!("self-test: http CONNECT reply {:?}", head_txt.lines().next()));
    }
    c.write_all(b"hello").await.map_err(|e| e.to_string())?;
    let mut back = [0u8; 5];
    c.read_exact(&mut back).await.map_err(|e| format!("self-test: http payload: {}", e))?;
    if &back != b"pong!" {
        return Err("self-test: http payload mismatch".into());
    }
    Ok(())
}

    pub async fn start_on(
        rt: &tokio::runtime::Handle,
        port: u16,
        cfg: crate::vpn::Config,
        stats: Arc<crate::vpn::Stats>,
    ) -> Result<Self, InboundError> {
        let me = Self::start(rt, port, 0).await?;
        me.set_route(Route::Tunnel { cfg: Arc::new(cfg), stats });
        Ok(me)
    }

    /// Switch where NEW connections go. Existing connections keep the route
    /// they were accepted with.
    pub fn set_route(&self, r: Route) {
        *self.route.lock().unwrap() = r;
    }

    /// back to a plain direct dial (VPN off)
    pub fn set_direct(&self) {
        self.set_route(Route::Direct);
    }

    /// The stats block of the current tunnel route (None when direct).
    pub fn stats(&self) -> Option<Arc<crate::vpn::Stats>> {
        match &*self.route.lock().unwrap() {
            Route::Tunnel { stats, .. } => Some(stats.clone()),
            Route::Direct | Route::System => None,
        }
    }

    /// Which route the next connection will be served with (for logs/tests).
    pub fn route_name(&self) -> &'static str {
        match &*self.route.lock().unwrap_or_else(|e| e.into_inner()) {
            Route::Direct => "direct",
            Route::System => "system",
            Route::Tunnel { .. } => "tunnel",
        }
    }

    pub fn stop(&self) {
        self.shutdown.store(true, Ordering::Relaxed);
    }
}

impl Drop for Inbound {
    /// A dropped listener must release its ports: the accept loops hold the
    /// `TcpListener`s and only exit when `shutdown` is set, so without this
    /// every abandoned `Inbound` (a failed self-test, a test scope) leaked a
    /// ghost proxy on loopback for the life of the process.
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::Relaxed);
    }
}

/// One client connection: negotiate SOCKS5, then splice client <-> outbound.
/// A client that opens the SOCKS5 connection and then says nothing must not
/// park a task + socket forever.
const HANDSHAKE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(15);
/// direct-mode dial budget (the browser is waiting on this)
const DIRECT_CONNECT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);
/// cap for an HTTP-proxy request head
const MAX_HEAD: usize = 64 * 1024;

fn debug_proxy() -> bool {
    std::env::var_os("JARB_DEBUG_PROXY").is_some()
}

/// One upstream proxy the OS wants us to use.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpstreamProxy {
    pub kind: UpstreamKind,
    pub host: String,
    pub port: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpstreamKind {
    /// `CONNECT host:port` then splice (works for https and plain http).
    Http,
    /// a SOCKS5 CONNECT (hostnames are resolved by the upstream).
    Socks5,
}

/// What the operating system asks applications to use. Cached and refreshed
/// on a timer — reading the registry / env on every connection would be
/// wasteful, and proxies rarely change mid-session.
#[derive(Clone, Debug, Default)]
pub struct SystemProxy {
    /// the catch-all entry (no `scheme=` prefix), if any
    pub default: Option<UpstreamProxy>,
    pub http: Option<UpstreamProxy>,
    pub https: Option<UpstreamProxy>,
    pub socks: Option<UpstreamProxy>,
    /// hosts that must NOT go through the proxy (exact, `*.suffix`, `<local>`)
    pub bypass: Vec<String>,
}

impl SystemProxy {
    /// Which upstream (if any) applies to `host:port`.
    pub fn pick(&self, host: &str, port: u16) -> Option<&UpstreamProxy> {
        if self.bypasses(host) {
            return None;
        }
        let by_scheme = if port == 443 { self.https.as_ref() } else { self.http.as_ref() };
        by_scheme.or(self.socks.as_ref()).or(self.default.as_ref())
    }

    pub fn bypasses(&self, host: &str) -> bool {
        let h = host.trim_end_matches('.').to_ascii_lowercase();
        if h == "localhost" || h == "127.0.0.1" || h == "::1" || h.starts_with("127.") {
            return true;
        }
        for b in &self.bypass {
            let b = b.trim().to_ascii_lowercase();
            if b.is_empty() {
                continue;
            }
            if b == "<local>" {
                if !h.contains('.') {
                    return true;
                }
                continue;
            }
            if let Some(suffix) = b.strip_prefix('*') {
                if h.ends_with(suffix.trim_start_matches('.')) {
                    return true;
                }
                continue;
            }
            if h == b || h.ends_with(&format!(".{}", b)) {
                return true;
            }
        }
        false
    }
}

/// Parse a Windows-style proxy string: `host:port`, or per-scheme entries
/// like `http=1.2.3.4:8080;https=1.2.3.4:8443;socks=127.0.0.1:1080`.
pub fn parse_proxy_list(list: &str, out: &mut SystemProxy) {
    for part in list.split([';', ',']) {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let (scheme, addr) = match part.split_once('=') {
            Some((s, a)) => (s.trim().to_ascii_lowercase(), a.trim()),
            None => (String::new(), part),
        };
        let Some(up) = parse_proxy_addr(&scheme, addr) else {
            continue;
        };
        match scheme.as_str() {
            "http" => out.http = Some(up),
            "https" => out.https = Some(up),
            "socks" | "socks5" => out.socks = Some(up),
            _ => out.default = Some(up),
        }
    }
}

fn parse_proxy_addr(scheme: &str, addr: &str) -> Option<UpstreamProxy> {
    // strip a scheme prefix if the OS wrote one (`http://1.2.3.4:8080`)
    let (scheme, addr) = match addr.split_once("://") {
        Some((s, rest)) => (s.to_ascii_lowercase(), rest),
        None => (scheme.to_string(), addr),
    };
    let addr = addr.trim_end_matches('/');
    let (host, port) = match addr.rsplit_once(':') {
        Some((h, p)) if !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()) => {
            (h.to_string(), p.parse::<u16>().ok()?)
        }
        _ => (addr.to_string(), if scheme == "https" { 443 } else { 8080 }),
    };
    if host.is_empty() {
        return None;
    }
    let kind = if scheme.contains("socks") { UpstreamKind::Socks5 } else { UpstreamKind::Http };
    Some(UpstreamProxy { kind, host, port })
}

fn parse_bypass(list: &str, out: &mut SystemProxy) {
    for part in list.split([';', ',']) {
        let p = part.trim();
        if !p.is_empty() {
            out.bypass.push(p.to_string());
        }
    }
}

/// Read the OS proxy configuration (Windows: the per-user Internet Settings
/// key; elsewhere: the `*_proxy` environment variables). A PAC script is NOT
/// evaluated — see the module docs; `JARB_NO_PROXY=1` is the escape hatch for
/// that case (it leaves the webviews on the OS stack entirely).
pub fn read_system_proxy() -> SystemProxy {
    let mut out = SystemProxy::default();

    #[cfg(windows)]
    {
        use windows::core::PCWSTR;
        use windows::Win32::System::Registry::{
            RegCloseKey, RegGetValueW, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, KEY_READ,
            REG_VALUE_TYPE, RRF_RT_REG_DWORD, RRF_RT_REG_SZ,
        };
        let sub: Vec<u16> = r"Software\Microsoft\Windows\CurrentVersion\Internet Settings"
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let mut key = HKEY::default();
        let opened = unsafe {
            RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(sub.as_ptr()), None, KEY_READ, &mut key).is_ok()
        };
        if opened {
            let mut enabled = 0u32;
            let mut cb = std::mem::size_of::<u32>() as u32;
            let mut ty = REG_VALUE_TYPE(0);
            let name_enable: Vec<u16> = "ProxyEnable".encode_utf16().chain(std::iter::once(0)).collect();
            let ok = unsafe {
                RegGetValueW(
                    key,
                    PCWSTR(std::ptr::null()),
                    PCWSTR(name_enable.as_ptr()),
                    RRF_RT_REG_DWORD,
                    Some(&mut ty),
                    Some(&mut enabled as *mut u32 as *mut std::ffi::c_void),
                    Some(&mut cb),
                )
                .is_ok()
            };
            let read_str = |name: &str| -> Option<String> {
                let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
                let mut buf = vec![0u16; 512];
                let mut cb = (buf.len() * 2) as u32;
                let mut ty = REG_VALUE_TYPE(0);
                let r = unsafe {
                    RegGetValueW(
                        key,
                        PCWSTR(std::ptr::null()),
                        PCWSTR(wide.as_ptr()),
                        RRF_RT_REG_SZ,
                        Some(&mut ty),
                        Some(buf.as_mut_ptr() as *mut std::ffi::c_void),
                        Some(&mut cb),
                    )
                };
                if r.is_err() || cb == 0 {
                    return None;
                }
                let len = (cb as usize / 2).saturating_sub(1).min(buf.len());
                Some(String::from_utf16_lossy(&buf[..len]))
            };
            // ProxyEnable = 0 means "no static proxy" (a PAC script may still be
            // configured — we cannot evaluate PAC)
            if ok && enabled != 0 {
                if let Some(v) = read_str("ProxyServer") {
                    parse_proxy_list(&v, &mut out);
                }
                if let Some(v) = read_str("ProxyBypass") {
                    parse_bypass(&v, &mut out);
                }
            }
            unsafe {
                let _ = RegCloseKey(key);
            }
        }
    }

    #[cfg(not(windows))]
    {
        let env = |k: &str| std::env::var(k).ok().filter(|v| !v.trim().is_empty());
        if let Some(v) = env("all_proxy").or_else(|| env("ALL_PROXY")) {
            parse_proxy_list(&v, &mut out);
        }
        if let Some(v) = env("http_proxy").or_else(|| env("HTTP_PROXY")) {
            parse_proxy_list(&format!("http={}", v), &mut out);
        }
        if let Some(v) = env("https_proxy").or_else(|| env("HTTPS_PROXY")) {
            parse_proxy_list(&format!("https={}", v), &mut out);
        }
        if let Some(v) = env("no_proxy").or_else(|| env("NO_PROXY")) {
            parse_bypass(&v, &mut out);
        }
    }

    out
}

/// The cached OS proxy, refreshed at most every 30 s.
pub fn system_proxy() -> SystemProxy {
    use std::sync::Mutex;
    use std::time::{Duration, Instant};
    static CACHE: Mutex<Option<(SystemProxy, Instant)>> = Mutex::new(None);
    let mut g = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((p, at)) = g.as_ref() {
        if at.elapsed() < Duration::from_secs(30) {
            return p.clone();
        }
    }
    let fresh = read_system_proxy();
    *g = Some((fresh.clone(), Instant::now()));
    fresh
}

/// Dial `target` through an upstream OS proxy.
async fn chain_through(up: &UpstreamProxy, target: &Target) -> Result<VpnStream, String> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let addr = resolve(&up.host, up.port).await?;
    let mut s = tokio::time::timeout(DIRECT_CONNECT_TIMEOUT, TcpStream::connect(addr))
        .await
        .map_err(|_| "upstream proxy connect timed out".to_string())?
        .map_err(|e| format!("upstream proxy connect: {}", e))?;
    let _ = s.set_nodelay(true);

    match up.kind {
        UpstreamKind::Http => {
            let req = format!(
                "CONNECT {}:{} HTTP/1.1\r\nHost: {}:{}\r\nProxy-Connection: keep-alive\r\n\r\n",
                target.host, target.port, target.host, target.port
            );
            s.write_all(req.as_bytes()).await.map_err(|e| e.to_string())?;
            let mut head = Vec::with_capacity(256);
            let mut b = [0u8; 1];
            // one deadline for the WHOLE head (a slow-loris upstream must not
            // hold the connection for days)
            let deadline = tokio::time::Instant::now() + HANDSHAKE_TIMEOUT;
            loop {
                if tokio::time::Instant::now() > deadline {
                    return Err("upstream proxy head too slow".into());
                }
                let n = tokio::time::timeout(HANDSHAKE_TIMEOUT, s.read(&mut b))
                    .await
                    .map_err(|_| "upstream proxy head timeout".to_string())?
                    .map_err(|e| e.to_string())?;
                if n == 0 {
                    return Err("upstream proxy closed before replying".into());
                }
                head.push(b[0]);
                if head.ends_with(b"\r\n\r\n") || head.len() > 8192 {
                    break;
                }
            }
            let txt = String::from_utf8_lossy(&head);
            let first = txt.lines().next().unwrap_or("");
            if !first.starts_with("HTTP/1.1 200") && !first.starts_with("HTTP/1.0 200") {
                return Err(format!("upstream proxy refused: {}", first.trim()));
            }
        }
        UpstreamKind::Socks5 => {
            s.write_all(&[5, 1, 0]).await.map_err(|e| e.to_string())?;
            let mut r = [0u8; 2];
            tokio::time::timeout(HANDSHAKE_TIMEOUT, s.read_exact(&mut r))
                .await
                .map_err(|_| "upstream socks5 greeting timeout".to_string())?
                .map_err(|e| e.to_string())?;
            if r != [5, 0] {
                return Err(format!("upstream socks5 greeting {:02x?}", r));
            }
            // always send the hostname: the upstream resolves it, like we do
            let hb = target.host.as_bytes();
            if hb.len() > 255 {
                return Err("target host too long for socks5".into());
            }
            let mut req = vec![5u8, 1, 0, 3, hb.len() as u8];
            req.extend_from_slice(hb);
            req.extend_from_slice(&target.port.to_be_bytes());
            s.write_all(&req).await.map_err(|e| e.to_string())?;
            let mut rep = [0u8; 4];
            tokio::time::timeout(HANDSHAKE_TIMEOUT, s.read_exact(&mut rep))
                .await
                .map_err(|_| "upstream socks5 reply timeout".to_string())?
                .map_err(|e| e.to_string())?;
            if rep[1] != 0 {
                return Err(format!("upstream socks5 CONNECT failed ({})", rep[1]));
            }
            let skip = match rep[3] {
                1 => 4 + 2,
                4 => 16 + 2,
                3 => {
                    let mut l = [0u8; 1];
                    s.read_exact(&mut l).await.map_err(|e| e.to_string())?;
                    l[0] as usize + 2
                }
                _ => return Err("upstream socks5 bad address type".into()),
            };
            let mut sink = vec![0u8; skip];
            s.read_exact(&mut sink).await.map_err(|e| e.to_string())?;
        }
    }
    Ok(Box::new(s))
}

/// Dial `target` through the current route.
async fn dial_route(route: &Route, target: &Target) -> Result<VpnStream, String> {
    if debug_proxy() {
        eprintln!(
            "[proxy] {}:{} via {}",
            target.host,
            target.port,
            match route {
                Route::Direct => "direct",
                Route::System => "system",
                Route::Tunnel { .. } => "tunnel",
            }
        );
    }
    match route {
        Route::Direct => {
            let addr = resolve(&target.host, target.port).await?;
            let s = tokio::time::timeout(DIRECT_CONNECT_TIMEOUT, TcpStream::connect(addr))
                .await
                .map_err(|_| "connect timed out".to_string())?
                .map_err(|e| format!("connect: {}", e))?;
            let _ = s.set_nodelay(true);
            Ok(Box::new(s))
        }
        Route::System => {
            // "System internet": follow the OS. A static system proxy is
            // chained; with no proxy configured (or a PAC script we cannot
            // evaluate) we simply dial, which still follows the system routing
            // table — so a TUN-based system VPN is used.
            let sys = system_proxy();
            match sys.pick(&target.host, target.port) {
                Some(up) => chain_through(up, target).await,
                None => {
                    let addr = resolve(&target.host, target.port).await?;
                    let s = tokio::time::timeout(DIRECT_CONNECT_TIMEOUT, TcpStream::connect(addr))
                        .await
                        .map_err(|_| "connect timed out".to_string())?
                        .map_err(|e| format!("connect: {}", e))?;
                    let _ = s.set_nodelay(true);
                    Ok(Box::new(s))
                }
            }
        }
        Route::Tunnel { cfg, .. } => dial(cfg, target).await,
    }
}

/// Splice the browser side to the outbound side, counting bytes when the
/// route is a tunnel.
async fn splice(client: TcpStream, outbound: VpnStream, route: &Route) -> io::Result<()> {
    match route {
        Route::Direct | Route::System => {
            let mut outbound = outbound;
            let mut client = client;
            let _ = tokio::io::copy_bidirectional(&mut client, &mut outbound).await?;
            Ok(())
        }
        Route::Tunnel { stats, .. } => {
            let mut client = CountingStream::new(client, stats);
            let mut outbound = CountingOutbound::new(outbound, stats);
            let _ = tokio::io::copy_bidirectional(&mut client, &mut outbound).await?;
            Ok(())
        }
    }
}

async fn serve(mut client: TcpStream, route: Route) -> io::Result<()> {
    let _ = client.set_nodelay(true);
    // ---- greeting ----
    let mut b1 = [0u8; 2];
    tokio::time::timeout(HANDSHAKE_TIMEOUT, client.read_exact(&mut b1))
        .await
        .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "socks5 greeting timeout"))??;
    if b1[0] != 5 {
        if debug_proxy() {
            eprintln!("[proxy] not a socks5 greeting: {:02x?}", b1);
        }
        return Err(io::Error::new(io::ErrorKind::InvalidData, "not socks5"));
    }
    let nmethods = b1[1] as usize;
    let mut methods = vec![0u8; nmethods];
    // every read of the handshake is bounded: a client that sends the 2-byte
    // greeting and then nothing must not park a task + socket forever
    tokio::time::timeout(HANDSHAKE_TIMEOUT, client.read_exact(&mut methods))
        .await
        .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "socks5 methods timeout"))??;
    if !methods.contains(&0) {
        // we don't do auth on the local hop
        client.write_all(&[5, 0xFF]).await?;
        return Ok(());
    }
    client.write_all(&[5, 0]).await?;

    // ---- request ----
    let mut h = [0u8; 4];
    tokio::time::timeout(HANDSHAKE_TIMEOUT, client.read_exact(&mut h))
        .await
        .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "socks5 request timeout"))??;
    if h[0] != 5 || h[1] != 1 {
        // only CONNECT (1) is supported; BIND/UDP_ASSOCIATE rejected
        client.write_all(&[5, 7, 0, 1, 0, 0, 0, 0, 0, 0]).await?;
        return Ok(());
    }
    let target = match h[3] {
        1 => {
            let mut a = [0u8; 4];
            let mut p = [0u8; 2];
            tokio::time::timeout(HANDSHAKE_TIMEOUT, async {
                client.read_exact(&mut a).await?;
                client.read_exact(&mut p).await
            })
            .await
            .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "socks5 address timeout"))??;
            Target {
                host: format!("{}.{}.{}.{}", a[0], a[1], a[2], a[3]),
                port: u16::from_be_bytes(p),
            }
        }
        3 => {
            let mut l = [0u8; 1];
            let mut p = [0u8; 2];
            let mut name = Vec::new();
            tokio::time::timeout(HANDSHAKE_TIMEOUT, async {
                client.read_exact(&mut l).await?;
                name = vec![0u8; l[0] as usize];
                client.read_exact(&mut name).await?;
                client.read_exact(&mut p).await
            })
            .await
            .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "socks5 name timeout"))??;
            Target {
                host: String::from_utf8_lossy(&name).into_owned(),
                port: u16::from_be_bytes(p),
            }
        }
        4 => {
            let mut a = [0u8; 16];
            let mut p = [0u8; 2];
            tokio::time::timeout(HANDSHAKE_TIMEOUT, async {
                client.read_exact(&mut a).await?;
                client.read_exact(&mut p).await
            })
            .await
            .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "socks5 v6 timeout"))??;
            Target {
                host: std::net::Ipv6Addr::from(a).to_string(),
                port: u16::from_be_bytes(p),
            }
        }
        _ => {
            let _ = client.write_all(&[5, 8, 0, 1, 0, 0, 0, 0, 0, 0]).await; // ATYP not supported
            return Ok(());
        }
    };

    let outbound = match dial_route(&route, &target).await {
        Ok(s) => s,
        Err(e) => {
            eprintln!("[jarbrowser] proxy dial {}:{}: {}", target.host, target.port, e);
            // general failure
            client.write_all(&[5, 1, 0, 1, 0, 0, 0, 0, 0, 0]).await?;
            return Ok(());
        }
    };
    // success reply
    client.write_all(&[5, 0, 0, 1, 0, 0, 0, 0, 0, 0]).await?;
    splice(client, outbound, &route).await
}

// ------------------------------------------------------------- HTTP proxy

/// `host:port` (CONNECT form) -> Target. Default port when absent.
fn split_host_port(s: &str, default_port: u16) -> Result<Target, String> {
    let s = s.trim();
    if let Some(rest) = s.strip_prefix('[') {
        // [v6]:port
        let (h, p) = rest.split_once(']').ok_or("bad IPv6 target")?;
        let port = p
            .strip_prefix(':')
            .and_then(|p| p.parse::<u16>().ok())
            .unwrap_or(default_port);
        return Ok(Target { host: h.to_string(), port });
    }
    match s.rsplit_once(':') {
        Some((h, p)) if !h.is_empty() && p.chars().all(|c| c.is_ascii_digit()) => {
            let port = p.parse::<u16>().map_err(|_| "bad port".to_string())?;
            Ok(Target { host: h.to_string(), port })
        }
        _ if !s.is_empty() => Ok(Target { host: s.to_string(), port: default_port }),
        _ => Err("empty target".into()),
    }
}

/// Absolute-URI request target (`http://host[:port]/path`) -> (Target, path).
/// An `https://` absolute URI is REFUSED: forwarding it would send the
/// request (and any credentials in it) in cleartext to port 80 while the
/// client believes it is encrypted. https must go through `CONNECT`.
fn parse_abs_uri(uri: &str) -> Result<(Target, String), String> {
    let rest = uri
        .strip_prefix("http://")
        .ok_or_else(|| format!("unsupported request target \"{}\" (https needs CONNECT)", uri))?;
    let cut = rest.find('/').unwrap_or(rest.len());
    let (hostport, path) = rest.split_at(cut);
    let target = split_host_port(hostport, 80)?;
    let path = if path.is_empty() { "/".to_string() } else { path.to_string() };
    Ok((target, path))
}

/// One HTTP-proxy connection: `CONNECT host:port` (https / websockets) or an
/// absolute-URI request (plain http). Same route as the SOCKS5 front-end.
async fn serve_http(mut client: TcpStream, route: Route) -> io::Result<()> {
    let _ = client.set_nodelay(true);
    // ---- read the request head ----
    // The per-read timeout alone is not a bound: a slow-loris client that
    // sends one byte every 14 s kept a task + socket alive for days. The
    // whole head must arrive inside ONE deadline.
    let head_deadline = tokio::time::Instant::now() + HANDSHAKE_TIMEOUT;
    let mut head: Vec<u8> = Vec::with_capacity(1024);
    let mut b = [0u8; 1];
    loop {
        if tokio::time::Instant::now() > head_deadline {
            return Err(io::Error::new(io::ErrorKind::TimedOut, "http proxy: head too slow"));
        }
        let n = tokio::time::timeout(HANDSHAKE_TIMEOUT, client.read(&mut b))
            .await
            .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "http proxy head timeout"))??;
        if n == 0 {
            return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "http proxy: client closed"));
        }
        head.push(b[0]);
        if head.len() > MAX_HEAD {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "http proxy: head too large"));
        }
        if head.ends_with(b"\r\n\r\n") {
            break;
        }
    }
    let head_txt = String::from_utf8_lossy(&head).into_owned();
    let mut lines = head_txt.split("\r\n");
    let req_line = lines.next().unwrap_or("").to_string();
    let mut parts = req_line.split_whitespace();
    let method = parts.next().unwrap_or("").to_ascii_uppercase();
    let raw_target = parts.next().unwrap_or("").to_string();
    let version = parts.next().unwrap_or("HTTP/1.1").to_string();

    if method == "CONNECT" {
        let target = match split_host_port(&raw_target, 443) {
            Ok(t) => t,
            Err(e) => {
                let _ = client
                    .write_all(b"HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\n\r\n")
                    .await;
                return Err(io::Error::new(io::ErrorKind::InvalidData, e));
            }
        };
        let outbound = match dial_route(&route, &target).await {
            Ok(s) => s,
            Err(e) => {
                eprintln!("[jarbrowser] proxy CONNECT {}:{}: {}", target.host, target.port, e);
                let _ = client
                    .write_all(b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\n\r\n")
                    .await;
                return Ok(());
            }
        };
        client
            .write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n")
            .await?;
        return splice(client, outbound, &route).await;
    }

    // ---- plain http: rewrite to origin-form and forward ----
    let (target, path) = match parse_abs_uri(&raw_target) {
        Ok(x) => x,
        Err(e) => {
            let _ = client
                .write_all(b"HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\n\r\n")
                .await;
            return Err(io::Error::new(io::ErrorKind::InvalidData, e));
        }
    };
    let outbound = match dial_route(&route, &target).await {
        Ok(s) => s,
        Err(e) => {
            eprintln!("[jarbrowser] proxy GET {}:{}: {}", target.host, target.port, e);
            let _ = client
                .write_all(b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\n\r\n")
                .await;
            return Ok(());
        }
    };
    // origin-form request line, hop-by-hop proxy headers dropped, and
    // `Connection: close` so the client never reuses this socket for a
    // DIFFERENT host (we only rewrote the first request on it).
    let mut out = format!("{} {} {}\r\n", method, path, version);
    for l in lines {
        if l.is_empty() {
            continue;
        }
        let lower = l.to_ascii_lowercase();
        if lower.starts_with("proxy-connection:") || lower.starts_with("connection:") {
            continue;
        }
        out.push_str(l);
        out.push_str("\r\n");
    }
    out.push_str("Connection: close\r\n\r\n");
    let mut outbound = outbound;
    outbound
        .write_all(out.as_bytes())
        .await
        .map_err(|e| io::Error::other(format!("proxy forward: {}", e)))?;
    splice(client, outbound, &route).await
}

/// Tokio stream wrapper that counts tunnel->browser bytes (rx) on writes.
struct CountingStream {
    inner: TcpStream,
    stats: Arc<crate::vpn::Stats>,
}

impl CountingStream {
    fn new(inner: TcpStream, stats: &Arc<crate::vpn::Stats>) -> Self {
        Self { inner, stats: stats.clone() }
    }
}

impl tokio::io::AsyncRead for CountingStream {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
        buf: &mut tokio::io::ReadBuf<'_>,
    ) -> std::task::Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_read(cx, buf)
    }
}

impl tokio::io::AsyncWrite for CountingStream {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
        buf: &[u8],
    ) -> std::task::Poll<io::Result<usize>> {
        let r = Pin::new(&mut self.inner).poll_write(cx, buf);
        if let std::task::Poll::Ready(Ok(n)) = &r {
            self.stats.rx.fetch_add(*n as u64, Ordering::Relaxed); // tunnel->browser
        }
        r
    }
    fn poll_flush(
        mut self: Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_flush(cx)
    }
    fn poll_shutdown(
        mut self: Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_shutdown(cx)
    }
}

/// Wraps the outbound stream to count browser->tunnel bytes (tx).
struct CountingOutbound {
    inner: VpnStream,
    stats: Arc<crate::vpn::Stats>,
}

impl CountingOutbound {
    fn new(inner: VpnStream, stats: &Arc<crate::vpn::Stats>) -> Self {
        Self { inner, stats: stats.clone() }
    }
}

impl tokio::io::AsyncRead for CountingOutbound {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
        buf: &mut tokio::io::ReadBuf<'_>,
    ) -> std::task::Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_read(cx, buf)
    }
}

impl tokio::io::AsyncWrite for CountingOutbound {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
        buf: &[u8],
    ) -> std::task::Poll<io::Result<usize>> {
        let r = Pin::new(&mut self.inner).poll_write(cx, buf);
        if let std::task::Poll::Ready(Ok(n)) = &r {
            self.stats.tx.fetch_add(*n as u64, Ordering::Relaxed);
        }
        r
    }
    fn poll_flush(
        mut self: Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_flush(cx)
    }
    fn poll_shutdown(
        mut self: Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_shutdown(cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn https_absolute_uri_is_refused() {
        // forwarding an `https://` absolute URI would send the request (and
        // any credentials in it) in cleartext to port 80
        assert!(parse_abs_uri("https://example.com/x").is_err());
        let (t, path) = parse_abs_uri("http://example.com:8080/x?y=1").unwrap();
        assert_eq!(t.host, "example.com");
        assert_eq!(t.port, 8080);
        assert_eq!(path, "/x?y=1");
    }

    /// The OS proxy string parser + bypass rules (Windows' `ProxyServer` /
    /// `ProxyBypass` and the `*_proxy` env vars on Linux).
    #[test]
    fn system_proxy_parsing_and_bypass() {
        let mut sp = SystemProxy::default();
        parse_proxy_list("127.0.0.1:1080", &mut sp);
        assert_eq!(
            sp.default,
            Some(UpstreamProxy { kind: UpstreamKind::Http, host: "127.0.0.1".into(), port: 1080 })
        );

        let mut sp = SystemProxy::default();
        parse_proxy_list("http=1.2.3.4:8080;https=1.2.3.4:8443;socks=127.0.0.1:1080", &mut sp);
        assert_eq!(sp.http.as_ref().unwrap().port, 8080);
        assert_eq!(sp.https.as_ref().unwrap().port, 8443);
        assert_eq!(sp.socks.as_ref().unwrap().kind, UpstreamKind::Socks5);
        // a port-443 target uses the https entry, anything else the http one
        assert_eq!(sp.pick("example.com", 443).unwrap().port, 8443);
        assert_eq!(sp.pick("example.com", 80).unwrap().port, 8080);

        // a scheme in the address is tolerated (`http://1.2.3.4:8080`)
        let mut sp = SystemProxy::default();
        parse_proxy_list("http://1.2.3.4:8080", &mut sp);
        assert_eq!(sp.default.as_ref().unwrap().host, "1.2.3.4");

        // bypass: loopback always, plus exact / suffix / wildcard / <local>
        let mut sp = SystemProxy::default();
        parse_proxy_list("1.2.3.4:8080", &mut sp);
        parse_bypass("example.com;*.internal;<local>", &mut sp);
        assert!(sp.bypasses("127.0.0.1"));
        assert!(sp.bypasses("localhost"));
        assert!(sp.bypasses("example.com"));
        assert!(sp.bypasses("www.example.com"));
        assert!(sp.bypasses("host.internal"));
        assert!(sp.bypasses("intranet"));
        assert!(!sp.bypasses("other.org"));
        assert!(sp.pick("127.0.0.1", 80).is_none());
        assert!(sp.pick("other.org", 80).is_some());
    }

    /// "System internet" must chain through the OS proxy when there is one.
    #[tokio::test]
    async fn system_route_chains_through_the_os_proxy() {
        // a fake upstream HTTP proxy: answers CONNECT, then echoes
        let up = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let uport = up.local_addr().unwrap().port();
        tokio::spawn(async move {
            use tokio::io::{AsyncReadExt, AsyncWriteExt};
            if let Ok((mut s, _)) = up.accept().await {
                let mut head = Vec::new();
                let mut b = [0u8; 1];
                while s.read(&mut b).await.unwrap_or(0) == 1 {
                    head.push(b[0]);
                    if head.ends_with(b"\r\n\r\n") {
                        break;
                    }
                }
                let _ = s.write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n").await;
                let mut buf = [0u8; 5];
                if s.read_exact(&mut buf).await.is_ok() {
                    let _ = s.write_all(&buf).await;
                }
            }
        });
        // and a target that must never be dialled directly
        let up2 = UpstreamProxy { kind: UpstreamKind::Http, host: "127.0.0.1".into(), port: uport };
        let out = chain_through(&up2, &Target { host: "example.invalid".into(), port: 443 })
            .await
            .expect("chain");
        let mut out = out;
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        out.write_all(b"hello").await.unwrap();
        let mut back = [0u8; 5];
        out.read_exact(&mut back).await.unwrap();
        assert_eq!(&back, b"hello");
    }

    /// The gate that keeps a dead proxy from taking the whole browser
    /// offline: a bound listener proves nothing, so both front-ends must
    /// actually move bytes before the app points a webview at them.
    #[tokio::test]
    async fn self_test_passes_on_a_live_inbound() {
        let rt = tokio::runtime::Handle::current();
        let inbound = Inbound::start(&rt, 0, 0).await.expect("start");
        Inbound::self_test(inbound.port, inbound.http_port)
            .await
            .expect("both front-ends must serve");
    }

    /// And it must FAIL when the accept loops are not being driven — the
    /// v4.9.119..v4.9.123 bug (listeners bound on a runtime that was already
    /// dropped, so `accept()` never became ready and every page hung).
    #[tokio::test]
    async fn self_test_fails_when_nothing_accepts() {
        // a listener nobody accepts on: exactly the shape of the bug
        let dead = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let port = dead.local_addr().unwrap().port();
        // self_test must not hang forever either
        let res = tokio::time::timeout(
            std::time::Duration::from_secs(20),
            Inbound::self_test(port, port),
        )
        .await
        .expect("self_test must not hang");
        assert!(res.is_err(), "a listener that never accepts must fail the self-test");
    }

    /// A tiny echo server; returns its port.
    async fn echo_server() -> u16 {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = l.local_addr().unwrap().port();
        tokio::spawn(async move {
            loop {
                let (mut s, _) = match l.accept().await {
                    Ok(x) => x,
                    Err(_) => return,
                };
                tokio::spawn(async move {
                    use tokio::io::{AsyncReadExt, AsyncWriteExt};
                    let mut b = vec![0u8; 4096];
                    while let Ok(n) = s.read(&mut b).await {
                        if n == 0 || s.write_all(&b[..n]).await.is_err() {
                            break;
                        }
                    }
                });
            }
        });
        port
    }

    #[tokio::test]
    async fn stop_releases_the_port() {
        // regression: the accept loop used to block on accept() forever
        // after stop(), leaking the listener and its port. It must notice
        // shutdown and drop the listener so the port can be bound again.
        let rt = tokio::runtime::Handle::current();
        let inbound = Inbound::start(&rt, 0, 0).await.unwrap();
        let port = inbound.port;
        inbound.stop();
        tokio::time::sleep(std::time::Duration::from_millis(600)).await;
        assert!(
            tokio::net::TcpListener::bind(("127.0.0.1", port)).await.is_ok(),
            "port {} still bound after stop()",
            port
        );
    }

    /// The direct route must actually carry bytes: this is the path EVERY
    /// browser tab takes while the VPN is off.
    #[tokio::test]
    async fn direct_route_roundtrips_through_the_local_proxy() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let echo_port = echo_server().await;
        let rt = tokio::runtime::Handle::current();
        let inbound = Inbound::start(&rt, 0, 0).await.unwrap();
        assert!(inbound.stats().is_none(), "starts direct");

        let mut c = tokio::net::TcpStream::connect(("127.0.0.1", inbound.port)).await.unwrap();
        c.write_all(&[5, 1, 0]).await.unwrap();
        let mut r = [0u8; 2];
        c.read_exact(&mut r).await.unwrap();
        assert_eq!(r, [5, 0]);
        let host = "127.0.0.1";
        let mut req = vec![5u8, 1, 0, 3, host.len() as u8];
        req.extend_from_slice(host.as_bytes());
        req.extend_from_slice(&echo_port.to_be_bytes());
        c.write_all(&req).await.unwrap();
        let mut head = [0u8; 10];
        c.read_exact(&mut head).await.unwrap();
        assert_eq!(head[1], 0, "direct connect must be accepted");
        let payload = b"direct-route-works";
        c.write_all(payload).await.unwrap();
        let mut out = vec![0u8; payload.len()];
        c.read_exact(&mut out).await.unwrap();
        assert_eq!(out, payload.to_vec());
        // a direct connection must NOT touch any tunnel counters
        assert!(inbound.stats().is_none());
        inbound.stop();
    }

    /// The HTTP front-end (the one Linux/WebKitGTK gets) must serve both a
    /// CONNECT tunnel and an absolute-URI GET through the same route.
    #[tokio::test]
    async fn http_front_end_serves_connect_and_get() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let echo_port = echo_server().await;
        let rt = tokio::runtime::Handle::current();
        let inbound = Inbound::start(&rt, 0, 0).await.unwrap();

        // --- CONNECT ---
        let mut c = tokio::net::TcpStream::connect(("127.0.0.1", inbound.http_port)).await.unwrap();
        c.write_all(format!("CONNECT 127.0.0.1:{} HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n", echo_port).as_bytes())
            .await
            .unwrap();
        let mut buf = vec![0u8; 1024];
        let n = c.read(&mut buf).await.unwrap();
        let head = String::from_utf8_lossy(&buf[..n]).to_string();
        assert!(head.starts_with("HTTP/1.1 200"), "got {}", head);
        c.write_all(b"through-connect").await.unwrap();
        let mut out = vec![0u8; 15];
        c.read_exact(&mut out).await.unwrap();
        assert_eq!(&out, b"through-connect");

        // --- absolute-URI GET against a real one-shot HTTP server ---
        let srv = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let srv_port = srv.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (mut s, _) = srv.accept().await.unwrap();
            let mut req = Vec::new();
            let mut b = [0u8; 1];
            while !req.ends_with(b"\r\n\r\n") {
                if s.read(&mut b).await.unwrap() == 0 {
                    return;
                }
                req.extend_from_slice(&b);
            }
            let txt = String::from_utf8_lossy(&req).to_string();
            // the proxy must rewrite the absolute URI to origin-form
            assert!(txt.starts_with("GET /hello HTTP/1.1"), "got {}", txt.lines().next().unwrap_or(""));
            let body = "hello-from-origin";
            let _ = s
                .write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{}", body.len(), body).as_bytes())
                .await;
        });
        let mut c2 = tokio::net::TcpStream::connect(("127.0.0.1", inbound.http_port)).await.unwrap();
        c2.write_all(
            format!(
                "GET http://127.0.0.1:{}/hello HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nProxy-Connection: keep-alive\r\n\r\n",
                srv_port, srv_port
            )
            .as_bytes(),
        )
        .await
        .unwrap();
        let mut all = Vec::new();
        let mut chunk = [0u8; 512];
        loop {
            let n = c2.read(&mut chunk).await.unwrap();
            if n == 0 {
                break;
            }
            all.extend_from_slice(&chunk[..n]);
            if String::from_utf8_lossy(&all).contains("hello-from-origin") {
                break;
            }
        }
        let txt = String::from_utf8_lossy(&all).to_string();
        assert!(txt.contains("hello-from-origin"), "body missing: {}", txt);
        inbound.stop();
    }

    /// Switching the route must not disturb the listeners: the same ports keep
    /// serving, and a connection accepted after the switch uses the new route.
    #[tokio::test]
    async fn route_switch_keeps_the_listener_alive() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let rt = tokio::runtime::Handle::current();
        let inbound = Inbound::start(&rt, 0, 0).await.unwrap();
        let port = inbound.port;

        // a tunnel route pointing at a dead socks5 proxy: the dial fails, but
        // the listener must answer the SOCKS5 handshake and refuse cleanly
        let cfg = crate::vpn::config::parse_config("socks5://127.0.0.1:1#dead").unwrap();
        let stats = Arc::new(crate::vpn::Stats::default());
        inbound.set_route(Route::Tunnel { cfg: Arc::new(cfg), stats: stats.clone() });
        assert!(inbound.stats().is_some());

        let mut c = tokio::net::TcpStream::connect(("127.0.0.1", port)).await.unwrap();
        c.write_all(&[5, 1, 0]).await.unwrap();
        let mut r = [0u8; 2];
        c.read_exact(&mut r).await.unwrap();
        let host = "127.0.0.1";
        let mut req = vec![5u8, 1, 0, 3, host.len() as u8];
        req.extend_from_slice(host.as_bytes());
        req.extend_from_slice(&80u16.to_be_bytes());
        c.write_all(&req).await.unwrap();
        let mut head = [0u8; 10];
        c.read_exact(&mut head).await.unwrap();
        assert_eq!(head[1], 1, "a dead tunnel must answer with a SOCKS5 failure");

        // back to direct: the same port still works
        inbound.set_direct();
        assert!(inbound.stats().is_none());
        let mut c2 = tokio::net::TcpStream::connect(("127.0.0.1", port)).await.unwrap();
        c2.write_all(&[5, 1, 0]).await.unwrap();
        let mut r2 = [0u8; 2];
        c2.read_exact(&mut r2).await.unwrap();
        assert_eq!(r2, [5, 0], "the listener survived the route switch");
        inbound.stop();
    }

    #[test]
    fn host_port_and_uri_parsing() {
        assert_eq!(split_host_port("example.com:8443", 443).unwrap().port, 8443);
        assert_eq!(split_host_port("example.com", 443).unwrap().port, 443);
        assert_eq!(split_host_port("[::1]:9000", 443).unwrap().host, "::1");
        let (t, p) = parse_abs_uri("http://example.com/a/b?c=1").unwrap();
        assert_eq!(t.host, "example.com");
        assert_eq!(t.port, 80);
        assert_eq!(p, "/a/b?c=1");
        let (t, p) = parse_abs_uri("http://example.com:8080").unwrap();
        assert_eq!(t.port, 8080);
        assert_eq!(p, "/");
        assert!(parse_abs_uri("ftp://example.com/x").is_err());
    }
}
