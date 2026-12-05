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
        }
    }

    pub fn current(&self) -> Option<Arc<TunnelHandle>> {
        self.handle.lock().unwrap().clone()
    }

    pub fn configs(&self) -> Vec<(String, String)> {
        self.saved.lock().unwrap().clone()
    }

    /// Save a parsed config (dedupe by fingerprint; persists to vpn.json).
    pub fn save_config(&self, raw: &str) -> Result<Config, String> {
        let cfg = parse_config(raw)?;
        let key = format!("{}:{}:{}", cfg.name, cfg.server, cfg.port);
        {
            let mut s = self.saved.lock().unwrap();
            // same fingerprint: keep the newer text
            s.retain(|(k, _)| *k != key);
            s.push((key, raw.to_string()));
        }
        self.persist();
        Ok(cfg)
    }

    pub fn delete_config(&self, name: &str) {
        {
            let mut s = self.saved.lock().unwrap();
            // entries are keyed `name:server:port`; delete any whose name part matches
            s.retain(|(k, _)| {
                k.split(':').next().map(|n| n != name).unwrap_or(true)
            });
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
            if self.save_config(&raw).is_ok() {
                imported += 1;
            } else {
                skipped += 1;
            }
        }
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
                        let inbound = Inbound::start(cfg.clone(), &rt).await?;
                        *h2.inbound_port.lock().unwrap() = inbound.port;
                        let stats = inbound.stats();

                        // probe THROUGH the real inbound (same port the webviews
                        // will use) — one roundtrip proves the whole chain:
                        // socks5 handshake + outbound dial + server reply.
                        let ok = probe(&cfg, inbound.port).await;
                        if ok.is_none() {
                            h2.state.store(S_ERROR, Ordering::Relaxed);
                            *h2.error.lock().unwrap() =
                                "handshake failed — check the config and server".into();
                            // tear the inbound down too — a failed connect
                            // used to leave its listener running forever
                            h2.shutdown.store(true, Ordering::Relaxed);
                            return Err("probe failed".into());
                        }
                        let (ping, speed) = ok.unwrap();
                        stats.ping_ms.store(ping, Ordering::Relaxed);
                        stats.speed.store(speed, Ordering::Relaxed);
                        stats.since_ms.store(now_ms(), Ordering::Relaxed);
                        h2.state.store(S_CONNECTED, Ordering::Relaxed);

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

                        // block this thread until shutdown
                        let sd = h2.shutdown.clone();
                        let sd2 = sd.clone();
                        tokio::spawn(async move {
                            loop {
                                if sd2.load(Ordering::Relaxed) {
                                    inbound.stop();
                                    return;
                                }
                                tokio::time::sleep(Duration::from_millis(200)).await;
                            }
                        });
                        let () = std::future::pending::<()>().await;
                        Ok(())
                    })
                };
                if let Err(e) = inner() {
                    eprintln!("[jarbrowser] vpn: {}", e);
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

/// Probe the tunnel end-to-end: run one SOCKS5 roundtrip through a TEMP
/// inbound bound on another port, measure rtt and throughput. Returns
/// (ping_ms, bytes_per_sec) or None when the handshake failed.
/// Probe the tunnel end-to-end through the REAL inbound port: one SOCKS5
/// CONNECT roundtrip against the config's own server (it is up if the config
/// is real). Returns (rtt_ms, est_bytes_per_sec) or None when it failed.
async fn probe(cfg: &Config, inbound_port: u16) -> Option<(u64, u64)> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpStream;

    let t0 = std::time::Instant::now();
    let mut s = TcpStream::connect(("127.0.0.1", inbound_port)).await.ok()?;
    s.write_all(&[5, 1, 0]).await.ok()?;
    let mut r = [0u8; 2];
    s.read_exact(&mut r).await.ok()?;
    if r[0] != 5 {
        return None;
    }
    // CONNECT to the config's own server (cheap, always up if config is real)
    let host = cfg.server.clone();
    if host.len() > 255 {
        return None; // SOCKS5 domain field is one byte long
    }
    let port_remote = cfg.port;
    let mut req = vec![5u8, 1, 0, 3, host.len() as u8];
    req.extend_from_slice(host.as_bytes());
    req.extend_from_slice(&port_remote.to_be_bytes());
    s.write_all(&req).await.ok()?;
    let mut head = [0u8; 10];
    s.read_exact(&mut head).await.ok()?;
    if head[1] != 0 {
        return None;
    }
    let rtt = t0.elapsed().as_millis() as u64;

    // throughput estimate: write 16 KB through the same connection and time
    // the roundtrip of whatever the server sends back (many servers close on
    // garbage; the write itself still measures the tunnel's data path)
    let payload = [0x42u8; 16 * 1024];
    let t1 = std::time::Instant::now();
    let _ = s.write_all(&payload).await;
    let _ = s.read(&mut [0u8; 64]).await;
    let dt = t1.elapsed().as_millis().max(1) as u64;

    Some((rtt, (16 * 1024 * 2 * 1000) / dt))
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
        s.delete_config("lab");
        assert!(s.configs().is_empty());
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
