//! VPN core for JarBrowser.
//!
//! A userspace tunnel: outbound engines (WireGuard via boringtun+smoltcp,
//! Trojan/VLESS over TLS via rustls, plain SOCKS5) and a local SOCKS5
//! inbound the browser webviews are pointed at. Only the JarBrowser
//! browser windows route through it — the rest of the system stays direct.
//!
//! Layout:
//! - `parse_config`: WireGuard ini / vless:// / trojan:// / vmess:// / socks5://
//! - `Tunnel`: the running state (engine + iface + stats)
//! - `engine`: session loop driving the tunnel

use serde::Serialize;
use std::sync::atomic::{AtomicU64, Ordering};

pub mod config;
pub mod engine;
pub mod httpget;
pub mod inbound;
pub mod outbound;
pub mod stats;
pub mod subscription;
pub mod ws;

pub use config::{parse_config, Config, ConfigKind};
pub use engine::{TunnelHandle, VpnService};

/// Shared byte counters + handshake timing, updated by the engine threads
/// and polled by the UI every second.
#[derive(Default)]
pub struct Stats {
    pub tx: AtomicU64,
    pub rx: AtomicU64,
    /// millis of the handshake round-trip (first successful response)
    pub ping_ms: AtomicU64,
    /// Unix ms when the tunnel came up
    pub since_ms: AtomicU64,
    /// measured throughput bytes/sec of the last probe
    pub speed: AtomicU64,
}

impl Stats {
    pub fn snapshot(&self) -> StatsSnap {
        StatsSnap {
            tx: self.tx.load(Ordering::Relaxed),
            rx: self.rx.load(Ordering::Relaxed),
            ping_ms: self.ping_ms.load(Ordering::Relaxed),
            since_ms: self.since_ms.load(Ordering::Relaxed),
            speed: self.speed.load(Ordering::Relaxed),
        }
    }
}

#[derive(Serialize, Clone, Copy, Default)]
pub struct StatsSnap {
    pub tx: u64,
    pub rx: u64,
    pub ping_ms: u64,
    pub since_ms: u64,
    pub speed: u64,
}

/// What the UI gets when it polls: status + counters + error string.
#[derive(Serialize, Clone)]
pub struct VpnStatus {
    pub state: String, // "off" | "connecting" | "connected" | "error"
    pub name: String,
    pub kind: String,
    /// `name:server:port` fingerprint of the live config (rows match on this)
    pub key: String,
    pub stats: StatsSnap,
    pub error: String,
}
