//! Tunnel lifecycle: start/stop a VPN, keep its stats fresh, probe ping
//! and throughput so the UI has something honest to show.

use crate::vpn::config::{parse_config, Config};
use crate::vpn::inbound::Inbound;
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

    /// the socks5 endpoint the webviews should use (empty when off)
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
}

impl VpnService {
    pub fn new() -> Self {
        Self {
            handle: Mutex::new(None),
            saved: Mutex::new(Vec::new()),
            store: Mutex::new(None),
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
            let _ = std::fs::write(&path, json);
            // this file holds WireGuard private keys and trojan/socks
            // passwords in clear text — keep it owner-only
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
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

    /// Connect: parse, start inbound, probe, flip state. Runs the heavy work
    /// on a background thread so the UI call returns immediately.
    pub fn connect(&self, raw: &str, rt: tokio::runtime::Handle) -> Result<(), String> {
        let cfg = parse_config(raw)?;
        // stop any previous tunnel
        if let Some(h) = self.current() {
            h.stop();
        }
        let handle = Arc::new(TunnelHandle {
            state: Arc::new(AtomicU8::new(S_CONNECTING)),
            name: Arc::new(Mutex::new(cfg.name.clone())),
            kind: Arc::new(Mutex::new(cfg.kind_str().to_string())),
            key: Arc::new(Mutex::new(Self::config_key(&cfg))),
            // ONE counter block, shared with the inbound (a second, private
            // Stats made every number the UI showed stay at zero forever)
            stats: Arc::new(Stats::default()),
            error: Arc::new(Mutex::new(String::new())),
            inbound_port: Arc::new(Mutex::new(0u16)),
            shutdown: Arc::new(AtomicBool::new(false)),
        });
        *self.handle.lock().unwrap() = Some(handle.clone());

        // persist for next time
        let _ = self.save_config(raw);

        // background: bind inbound + probe + keep stats fresh
        let h2 = handle.clone();
        let h3 = handle.clone();
        std::thread::Builder::new()
            .name("jarb-vpn".into())
            .spawn(move || {
                let inner = move || -> Result<(), String> {
                    // mini runtime for inbound + probes
                    let local = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                        .map_err(|e| e.to_string())?;
                    local.block_on(async move {
                        let inbound = Inbound::start(cfg.clone(), &rt, h2.stats.clone()).await?;
                        *h2.inbound_port.lock().unwrap() = inbound.port;
                        let stats = inbound.stats();

                        // probe THROUGH the real inbound (same port the webviews
                        // will use) — one roundtrip proves the whole chain:
                        // socks5 handshake + outbound dial + server reply.
                        match probe(inbound.port).await {
                            Some(ping) => {
                                stats.ping_ms.store(ping, Ordering::Relaxed);
                                stats.since_ms.store(now_ms(), Ordering::Relaxed);
                                h2.state.store(S_CONNECTED, Ordering::Relaxed);
                            }
                            None => {
                                h2.state.store(S_ERROR, Ordering::Relaxed);
                                *h2.error.lock().unwrap() =
                                    "handshake failed — check the config and server".into();
                                // tear the inbound down too — setting the
                                // HANDLE's shutdown flag does nothing to the
                                // listener's own flag, so a failed connect used
                                // to leave it (and its port) alive forever
                                inbound.stop();
                                h2.shutdown.store(true, Ordering::Relaxed);
                                return Err("probe failed".into());
                            }
                        }

                        // stats refresher + shutdown watcher
                        let sd = h2.shutdown.clone();
                        let st2 = stats.clone();
                        tokio::spawn(async move {
                            let mut last_rx = 0u64;
                            let mut last_tx = 0u64;
                            loop {
                                tokio::time::sleep(Duration::from_millis(1000)).await;
                                if sd.load(Ordering::Relaxed) {
                                    break;
                                }
                                let rx = st2.rx.load(Ordering::Relaxed);
                                let tx = st2.tx.load(Ordering::Relaxed);
                                // saturating: a counter reset (reconnect) must
                                // not underflow into a u64 wrap-around
                                st2.speed.store(
                                    rx.saturating_sub(last_rx) + tx.saturating_sub(last_tx),
                                    Ordering::Relaxed,
                                );
                                last_rx = rx;
                                last_tx = tx;
                            }
                        });

                        // wait for shutdown, then stop the listener and let
                        // this thread (and its runtime) actually exit — the old
                        // `pending()` parked it for the life of the process, so
                        // every connect leaked a thread
                        let sd = h2.shutdown.clone();
                        loop {
                            if sd.load(Ordering::Relaxed) {
                                inbound.stop();
                                break;
                            }
                            tokio::time::sleep(Duration::from_millis(200)).await;
                        }
                        Ok(())
                    })
                };
                if let Err(e) = inner() {
                    eprintln!("[jarbrowser] vpn: {}", e);
                    // never leave the UI stuck on "Connecting…" with no reason:
                    // every failure path (bind, runtime, dial) lands here
                    h3.state.store(S_ERROR, Ordering::Relaxed);
                    let mut err = h3.error.lock().unwrap();
                    if err.is_empty() {
                        *err = e;
                    }
                }
            })
            .map_err(|e| format!("spawn: {}", e))?;
        Ok(())
    }

    pub fn disconnect(&self) {
        if let Some(h) = self.current() {
            h.stop();
        }
        *self.handle.lock().unwrap() = None;
    }
}

impl Default for VpnService {
    fn default() -> Self {
        Self::new()
    }
}

/// Targets the connect probe tries to reach THROUGH the tunnel. A neutral
/// anycast address, never the config's own server: for WireGuard that is the
/// UDP endpoint (there is no TCP service there, so every WG config failed the
/// probe with "handshake failed"), and for SOCKS5/VLESS/Trojan a self-CONNECT
/// is usually refused.
const PROBE_TARGETS: [(&str, u16); 3] = [("1.1.1.1", 443), ("8.8.8.8", 443), ("9.9.9.9", 443)];

/// Probe the tunnel end-to-end through the REAL inbound port: one SOCKS5
/// CONNECT roundtrip proves the whole chain (socks5 handshake + outbound dial
/// + server reply). Returns the round-trip in ms, or None when it failed.
///
/// Bounded by a timeout — an unresponsive server must not leave the UI on
/// "Connecting…" forever.
async fn probe(inbound_port: u16) -> Option<u64> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpStream;

    let run = async {
        for (host, port) in PROBE_TARGETS {
            let t0 = std::time::Instant::now();
            let mut s = match TcpStream::connect(("127.0.0.1", inbound_port)).await {
                Ok(s) => s,
                Err(_) => return None, // the inbound itself is gone
            };
            if s.write_all(&[5, 1, 0]).await.is_err() {
                return None;
            }
            let mut r = [0u8; 2];
            if s.read_exact(&mut r).await.is_err() || r[0] != 5 {
                return None;
            }
            let mut req = vec![5u8, 1, 0, 3, host.len() as u8];
            req.extend_from_slice(host.as_bytes());
            req.extend_from_slice(&port.to_be_bytes());
            if s.write_all(&req).await.is_err() {
                return None;
            }
            let mut head = [0u8; 10];
            if s.read_exact(&mut head).await.is_err() || head[1] != 0 {
                continue; // this target is blocked — try the next one
            }
            return Some(t0.elapsed().as_millis() as u64);
        }
        None
    };
    tokio::time::timeout(Duration::from_secs(20), run)
        .await
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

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
