//! Tunnel lifecycle: start/stop a VPN, keep its stats fresh, probe ping
//! and throughput so the UI has something honest to show.

use crate::vpn::config::{parse_config, Config};
use crate::vpn::inbound::{Inbound, Route};
use crate::vpn::stats::now_ms;
use crate::vpn::{Stats, VpnStatus};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// state codes (atomic so the poller is lock-free)
pub const S_OFF: u8 = 0;
pub const S_CONNECTING: u8 = 1;
pub const S_CONNECTED: u8 = 2;
pub const S_ERROR: u8 = 3;

pub struct TunnelHandle {
    pub state: Arc<AtomicU8>,
    pub name: Arc<Mutex<String>>,
    pub kind: Arc<Mutex<String>>,
    /// `name:server:port` fingerprint of the live config — the UI matches
    /// rows by this, never by the display name (two servers can share a name,
    /// and real subscription names contain ':' more often than you'd think)
    pub key: Arc<Mutex<String>>,
    pub stats: Arc<Stats>,
    pub error: Arc<Mutex<String>>,
    pub inbound_port: Arc<Mutex<u16>>,
    pub shutdown: Arc<AtomicBool>,
}

impl TunnelHandle {
    /// status snapshot for the UI
    pub fn status(&self) -> VpnStatus {
        let s = self.stats.snapshot();
        VpnStatus {
            state: match self.state.load(Ordering::Relaxed) {
                S_OFF => "off".into(),
                S_CONNECTING => "connecting".into(),
                S_CONNECTED => "connected".into(),
                _ => "error".into(),
            },
            name: self.name.lock().unwrap().clone(),
            kind: self.kind.lock().unwrap().clone(),
            key: self.key.lock().unwrap().clone(),
            stats: s,
            error: self.error.lock().unwrap().clone(),
        }
    }

    /// the socks5 endpoint the webviews should use (0 = no local proxy)
    pub fn socks_port(&self) -> u16 {
        *self.inbound_port.lock().unwrap()
    }

    pub fn stop(&self) {
        self.shutdown.store(true, Ordering::Relaxed);
        self.state.store(S_OFF, Ordering::Relaxed);
        *self.inbound_port.lock().unwrap() = 0;
        // stats reset
        self.stats.since_ms.store(0, Ordering::Relaxed);
    }
}

/// Everything the app keeps alive between calls.
pub struct VpnService {
    handle: Mutex<Option<Arc<TunnelHandle>>>,
    /// saved configs: fingerprint key -> raw text
    saved: Mutex<Vec<(String, String)>>,
    /// vpn.json path in the app's data dir (configs persist across restarts)
    store: Mutex<Option<std::path::PathBuf>>,
    /// the ONE local SOCKS5 listener every webview is pointed at. It lives for
    /// the whole process: the route (direct / tunnel) is switched inside it,
    /// so connecting or disconnecting never has to touch a webview.
    local: Mutex<Option<Arc<Inbound>>>,
    /// The installation's network mode. The route the inbound serves is
    /// ALWAYS derived from it (plus the tunnel, when one is up) — that is what
    /// makes switching modes instant: no webview is ever rebuilt.
    mode: Mutex<crate::NetMode>,
    /// The tunnel route while a tunnel is up (None otherwise). Shared with
    /// the probe task so a failed connect can forget the dead tunnel.
    tunnel: Arc<Mutex<Option<Route>>>,
}

impl VpnService {
    pub fn new() -> Self {
        Self {
            handle: Mutex::new(None),
            saved: Mutex::new(Vec::new()),
            store: Mutex::new(None),
            local: Mutex::new(None),
            mode: Mutex::new(crate::NetMode::Direct),
            tunnel: Arc::new(Mutex::new(None)),
        }
    }

    /// Point the service at a data dir; loads vpn.json if present.
    /// Called once from main() with the app's data root.
    pub fn use_data_dir(&self, dir: std::path::PathBuf) {
        let path = dir.join("vpn.json");
        *self.store.lock().unwrap() = Some(path.clone());
        if let Ok(txt) = std::fs::read_to_string(&path) {
            if let Ok(list) = serde_json::from_str::<Vec<(String, String)>>(&txt) {
                *self.saved.lock().unwrap() = list;
            }
        }
    }

    /// Bind the local SOCKS5 listener (once, at startup — BEFORE the first
    /// webview exists, because the proxy endpoint is baked into every
    /// WebView2 environment). Returns the port.
    ///
    /// A handful of fixed ports are tried so a stale process cannot make the
    /// whole browser unusable; if none binds, the app runs without a proxy
    /// (direct) and the VPN stays unavailable — reported in the UI.
    /// Bind the local proxy and prove it serves.
    ///
    /// MUST be awaited on the runtime that will drive the accept loops: a
    /// `TcpListener` registers with the IO driver of the runtime it was
    /// created in, so binding elsewhere leaves `accept()` permanently
    /// un-ready (that shipped in v4.9.119 and made every page hang).
    /// `main` calls this through `vpn_rt.block_on(..)`.
    pub async fn start_local_proxy(&self, rt: &tokio::runtime::Handle) -> Result<(u16, u16), String> {
        let mut last = String::new();
        // a few fixed ports so a stale process cannot make the browser
        // unusable; 0 (ephemeral) is the last resort
        let socks = [43137u16, 43138, 43139, 43140, 43141, 0];
        let http = [43147u16, 43148, 43149, 43150, 43151, 0];
        for (sp, hp) in socks.into_iter().zip(http) {
            match Inbound::start(rt, sp, hp).await {
                Ok(inbound) => {
                    // A bound listener proves nothing: if the accept loops are
                    // not actually being polled, every page hangs. So prove
                    // the front-ends serve before anything is pointed at them
                    // (see Inbound::self_test).
                    let (p, hp2) = (inbound.port, inbound.http_port);
                    if let Err(e) = Inbound::self_test(p, hp2).await {
                        last = format!("self-test failed: {}", e);
                        // `Inbound` has no Drop that stops it: without this the
                        // two accept loops (and their ports) stayed alive for
                        // the rest of the process, serving a ghost proxy on
                        // loopback while the app browsed directly.
                        inbound.stop();
                        continue;
                    }
                    *self.local.lock().unwrap() = Some(Arc::new(inbound));
                    // the listener starts on Route::Direct; the network mode
                    // may already be set, so apply it now that it exists
                    self.apply_route();
                    return Ok((p, hp2));
                }
                Err(e) => last = e,
            }
        }
        Err(format!("local proxy: {}", last))
    }

    /// Which network mode this process serves.
    pub fn mode(&self) -> crate::NetMode {
        *self.mode.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Switch the network mode. Takes effect on the next connection — no
    /// window is rebuilt, no page reloads.
    pub fn set_mode(&self, m: crate::NetMode) {
        *self.mode.lock().unwrap_or_else(|e| e.into_inner()) = m;
        self.apply_route();
    }

    /// The single source of truth for what the inbound serves.
    fn apply_route(&self) {
        let Some(inbound) = self.local() else { return };
        let route = match self.mode() {
            crate::NetMode::Tunnel => self
                .tunnel
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone()
                .unwrap_or(Route::Direct),
            crate::NetMode::System => Route::System,
            crate::NetMode::Direct => Route::Direct,
        };
        inbound.set_route(route);
    }

    /// The local SOCKS5 port (Windows / Chromium).
    pub fn local_port(&self) -> Option<u16> {
        self.local.lock().unwrap().as_ref().map(|i| i.port)
    }

    /// The local HTTP-proxy port (Linux / WebKitGTK).
    pub fn local_http_port(&self) -> Option<u16> {
        self.local.lock().unwrap().as_ref().map(|i| i.http_port)
    }

    fn local(&self) -> Option<Arc<Inbound>> {
        self.local.lock().unwrap().clone()
    }

    fn persist(&self) {
        let path = match self.store.lock().unwrap().clone() {
            Some(p) => p,
            None => return,
        };
        let list = self.saved.lock().unwrap().clone();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(&list) {
            // this file holds WireGuard private keys and trojan/socks passwords
            // in clear text: create it owner-only (a chmod after the write
            // leaves a window where it is world-readable)
            let mut opts = std::fs::OpenOptions::new();
            opts.write(true).create(true).truncate(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                opts.mode(0o600);
            }
            if let Ok(mut f) = opts.open(&path) {
                use std::io::Write;
                let _ = f.write_all(json.as_bytes());
                // `mode(0o600)` only applies when the file is CREATED: a
                // vpn.json written by an older build, restored from a backup
                // or copied between profiles kept its 0644 and stayed
                // world-readable (it holds WireGuard private keys).
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let _ = f.set_permissions(std::fs::Permissions::from_mode(0o600));
                }
            }
        }
    }

    pub fn current(&self) -> Option<Arc<TunnelHandle>> {
        self.handle.lock().unwrap().clone()
    }

    pub fn configs(&self) -> Vec<(String, String)> {
        self.saved.lock().unwrap().clone()
    }

    /// The fingerprint a config is stored under.
    pub fn config_key(cfg: &Config) -> String {
        format!("{}:{}:{}", cfg.name, cfg.server, cfg.port)
    }

    /// Save a parsed config (dedupe by fingerprint; persists to vpn.json).
    pub fn save_config(&self, raw: &str) -> Result<Config, String> {
        let cfg = parse_config(raw)?;
        let key = Self::config_key(&cfg);
        {
            let mut s = self.saved.lock().unwrap();
            // same fingerprint: keep the newer text
            s.retain(|(k, _)| *k != key);
            s.push((key, raw.to_string()));
        }
        self.persist();
        Ok(cfg)
    }

    /// raw text of the config stored under `key` (exact match)
    pub fn find_config(&self, key: &str) -> Option<String> {
        self.saved
            .lock()
            .unwrap()
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, r)| r.clone())
    }

    /// Delete by exact fingerprint. (Deleting by display name used to remove
    /// every server sharing that name — and names with ':' never matched.)
    pub fn delete_config(&self, key: &str) {
        {
            let mut s = self.saved.lock().unwrap();
            s.retain(|(k, _)| k != key);
        }
        self.persist();
    }

    /// Import every parsable line of a subscription body. Re-importing the
    /// same sub refreshes configs in place (dedupe is by name:server:port).
    /// Returns (imported, skipped) — skipped lines are counted, not named.
    pub fn import_subscription(&self, body: &str) -> (usize, usize) {
        let lines = crate::vpn::subscription::parse_subscription(body);
        let mut imported = 0usize;
        let mut skipped = 0usize;
        for raw in lines {
            match parse_config(&raw) {
                Ok(cfg) => {
                    let key = Self::config_key(&cfg);
                    let mut s = self.saved.lock().unwrap();
                    s.retain(|(k, _)| *k != key);
                    s.push((key, raw));
                    imported += 1;
                }
                Err(_) => skipped += 1,
            }
        }
        // one write for the whole sub instead of one per line
        self.persist();
        (imported, skipped)
    }

    /// Connect: parse, flip the local proxy's route to this config, probe
    /// through it, flip state. Runs the heavy work on a background thread so
    /// the UI call returns immediately. No webview is touched: the browser
    /// keeps every page, scroll position and form exactly as it was.
    pub fn connect(&self, raw: &str, rt: tokio::runtime::Handle) -> Result<(), String> {
        let cfg = parse_config(raw)?;
        let inbound = self
            .local()
            .ok_or_else(|| "the local proxy is not running — restart JarBrowser".to_string())?;
        // stop any previous tunnel
        if let Some(h) = self.current() {
            h.stop();
        }
        let handle = Arc::new(TunnelHandle {
            state: Arc::new(AtomicU8::new(S_CONNECTING)),
            name: Arc::new(Mutex::new(cfg.name.clone())),
            kind: Arc::new(Mutex::new(cfg.kind_str().to_string())),
            key: Arc::new(Mutex::new(Self::config_key(&cfg))),
            // ONE counter block, shared with the inbound route (a second,
            // private `Stats` made every number the UI showed stay at zero)
            stats: Arc::new(Stats::default()),
            error: Arc::new(Mutex::new(String::new())),
            inbound_port: Arc::new(Mutex::new(inbound.port)),
            shutdown: Arc::new(AtomicBool::new(false)),
        });
        *self.handle.lock().unwrap() = Some(handle.clone());

        // persist for next time
        let _ = self.save_config(raw);

        // from this instant every NEW browser connection goes through the
        // tunnel; connections already open keep their own route
        let cfg = Arc::new(cfg);
        *self.tunnel.lock().unwrap_or_else(|e| e.into_inner()) =
            Some(Route::Tunnel { cfg: cfg.clone(), stats: handle.stats.clone() });
        self.apply_route();

        // background: probe + keep the stats fresh. Runs on the VPN runtime
        // (no extra thread, no second runtime — the old code spawned a thread
        // AND built a current-thread runtime per connect).
        let h2 = handle.clone();
        let inbound2 = inbound.clone();
        let tunnel_slot = self.tunnel.clone();
        rt.spawn(async move {
            let stats = h2.stats.clone();
            // probe THROUGH the real local proxy (the same port the webviews
            // use) — one roundtrip proves the whole chain: socks5 handshake +
            // outbound dial + server reply.
            match probe(inbound2.port, &cfg).await {
                Some(ping) => {
                    stats.ping_ms.store(ping, Ordering::Relaxed);
                    stats.since_ms.store(now_ms(), Ordering::Relaxed);
                    h2.state.store(S_CONNECTED, Ordering::Relaxed);
                }
                None => {
                    eprintln!("[jarbrowser] vpn: probe failed");
                    h2.state.store(S_ERROR, Ordering::Relaxed);
                    *h2.error.lock().unwrap() =
                        "the tunnel came up but no test target was reachable through it — check the server, your routing, or AllowedIPs".into();
                    // fall back to a direct route so the browser keeps
                    // working; the listener itself stays up
                    inbound2.set_direct();
                    h2.shutdown.store(true, Ordering::Relaxed);
                    // …and forget the dead tunnel: `apply_route` derives the
                    // route from `self.tunnel` in Tunnel mode, so leaving it
                    // here re-installed a dead Route::Tunnel the next time
                    // the network mode was touched
                    *tunnel_slot.lock().unwrap_or_else(|e| e.into_inner()) = None;
                    return;
                }
            }

            // 1 Hz stats refresher; exits with the tunnel
            let mut last_rx = 0u64;
            let mut last_tx = 0u64;
            loop {
                tokio::time::sleep(Duration::from_millis(1000)).await;
                if h2.shutdown.load(Ordering::Relaxed) {
                    break;
                }
                let rx = stats.rx.load(Ordering::Relaxed);
                let tx = stats.tx.load(Ordering::Relaxed);
                // saturating: a counter reset (reconnect) must not underflow
                // into a u64 wrap-around
                stats.speed.store(
                    rx.saturating_sub(last_rx) + tx.saturating_sub(last_tx),
                    Ordering::Relaxed,
                );
                last_rx = rx;
                last_tx = tx;
            }
        });
        Ok(())
    }

    pub fn disconnect(&self) {
        if let Some(h) = self.current() {
            h.stop();
        }
        *self.handle.lock().unwrap() = None;
        *self.tunnel.lock().unwrap_or_else(|e| e.into_inner()) = None;
        // new connections follow the network mode again; the listener stays
        // bound so no webview ever has to be rebuilt
        self.apply_route();
    }
}

impl Default for VpnService {
    fn default() -> Self {
        Self::new()
    }
}

/// Targets the connect probe tries to reach THROUGH the tunnel, in order.
/// Neutral anycast addresses first: for WireGuard the config's own server is
/// the UDP endpoint (there is no TCP service there, so every WG config failed
/// the probe), and for SOCKS5/VLESS/Trojan a self-CONNECT is often refused.
/// The config's own server is kept as a LAST resort so a provider that blocks
/// the anycast ranges (or a split-tunnel AllowedIPs) still connects.
const PROBE_TARGETS: [(&str, u16); 3] = [("1.1.1.1", 443), ("8.8.8.8", 443), ("9.9.9.9", 443)];
const PROBE_TARGET_TIMEOUT: Duration = Duration::from_secs(6);

/// Probe the tunnel end-to-end through the REAL inbound port: one SOCKS5
/// CONNECT roundtrip proves the whole chain (socks5 handshake + outbound dial
/// + server reply). Returns the round-trip in ms, or None when it failed.
///
/// Bounded by a timeout — an unresponsive server must not leave the UI on
/// "Connecting…" forever.
async fn probe(inbound_port: u16, cfg: &Config) -> Option<u64> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpStream;

    // the config's own server is a usable TCP target for everything except
    // WireGuard (whose "server" is a UDP endpoint)
    let own = if cfg.kind == crate::vpn::config::ConfigKind::WireGuard {
        None
    } else {
        Some((cfg.server.clone(), cfg.port))
    };
    let mut targets: Vec<(String, u16)> = PROBE_TARGETS
        .iter()
        .map(|(h, p)| (h.to_string(), *p))
        .collect();
    if let Some(o) = own {
        targets.push(o);
    }

    for (host, port) in targets {
        // one blackholed target must not eat the whole budget
        let one = tokio::time::timeout(PROBE_TARGET_TIMEOUT, async {
            let t0 = std::time::Instant::now();
            let mut s = TcpStream::connect(("127.0.0.1", inbound_port)).await.ok()?;
            s.write_all(&[5, 1, 0]).await.ok()?;
            let mut r = [0u8; 2];
            s.read_exact(&mut r).await.ok()?;
            if r[0] != 5 {
                return None;
            }
            let mut req = vec![5u8, 1, 0, 3, host.len() as u8];
            req.extend_from_slice(host.as_bytes());
            req.extend_from_slice(&port.to_be_bytes());
            s.write_all(&req).await.ok()?;
            let mut head = [0u8; 10];
            s.read_exact(&mut head).await.ok()?;
            if head[1] != 0 {
                return None;
            }
            Some(t0.elapsed().as_millis() as u64)
        })
        .await;
        if let Ok(Some(rtt)) = one {
            return Some(rtt);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The bug the owner hit: switching the Network mode did not take effect
    /// until a restart. The route is derived from the mode on every change
    /// now, so it applies to the very next connection.
    #[tokio::test]
    async fn set_mode_switches_the_served_route_immediately() {
        let svc = VpnService::new();
        let rt = tokio::runtime::Handle::current();
        svc.start_local_proxy(&rt).await.expect("local proxy");
        let inbound = svc.local().expect("inbound");

        assert_eq!(inbound.route_name(), "direct", "default");
        svc.set_mode(crate::NetMode::System);
        assert_eq!(inbound.route_name(), "system", "system mode applies at once");
        svc.set_mode(crate::NetMode::Tunnel);
        assert_eq!(inbound.route_name(), "direct", "tunnel mode, no tunnel up");
        svc.set_mode(crate::NetMode::Direct);
        assert_eq!(inbound.route_name(), "direct");
    }

    #[test]
    fn service_starts_empty() {
        let s = VpnService::new();
        assert!(s.current().is_none());
        assert!(s.configs().is_empty());
    }

    #[test]
    fn save_and_delete() {
        let s = VpnService::new();
        let c = s.save_config("socks5://127.0.0.1:1080#lab").unwrap();
        assert_eq!(c.kind_str(), "SOCKS5");
        assert_eq!(s.configs().len(), 1);
        let key = VpnService::config_key(&c);
        // exact-key delete: a name-only delete removed every server sharing
        // the name and never matched names containing ':'
        s.delete_config("lab");
        assert_eq!(s.configs().len(), 1, "name-only delete must not match");
        s.delete_config(&key);
        assert!(s.configs().is_empty());
    }

    #[test]
    fn keys_keep_names_with_colons() {
        let s = VpnService::new();
        let c = s.save_config("socks5://127.0.0.1:1080#US: New York").unwrap();
        assert_eq!(c.name, "US: New York");
        let key = VpnService::config_key(&c);
        assert!(s.find_config(&key).is_some());
        // two servers, one display name: both stay addressable
        s.save_config("socks5://127.0.0.1:1081#US: New York").unwrap();
        assert_eq!(s.configs().len(), 2);
        s.delete_config(&key);
        assert_eq!(s.configs().len(), 1);
    }

    #[test]
    fn import_subscription_counts_and_dedupes() {
        use base64::Engine;
        let s = VpnService::new();
        let body = "vless://a2c907ff-efee-4b0d-9a4f-3d1f7b2e9c11@one.example.com:443?security=tls&type=ws&path=/a#Srv1\n\
                    trojan://s3cr3t@two.example.com:443?sni=two.example.com#Srv2\n\
                    ss://notsupported@three.example.com:8388#Shadow\n\
                    vless://bad-no-host#Broken";
        let b64 = base64::engine::general_purpose::STANDARD.encode(body.as_bytes());
        let (added, skipped) = s.import_subscription(&b64);
        assert_eq!(added, 2, "vless-ws + trojan import");
        assert_eq!(skipped, 1, "ss:// line is filtered before parse, bad vless is counted");
        assert_eq!(s.configs().len(), 2);
        // re-import is idempotent by fingerprint
        let (added2, _) = s.import_subscription(&b64);
        assert_eq!(added2, 2);
        assert_eq!(s.configs().len(), 2, "dedupe keeps it at two");
        // names surface in the config list
        let names: Vec<String> = s.configs().iter().map(|(k, _)| k.split(':').next().unwrap_or("").to_string()).collect();
        assert!(names.contains(&"Srv1".to_string()));
        assert!(names.contains(&"Srv2".to_string()));
    }
}
