//! Stats formatting helpers (human-readable bytes / ms / uptime).

pub fn bytes_h(n: u64) -> String {
    let f = n as f64;
    if n < 1024 {
        format!("{} B", n)
    } else if n < 1024 * 1024 {
        format!("{:.1} KB", f / 1024.0)
    } else if n < 1024 * 1024 * 1024 {
        format!("{:.2} MB", f / (1024.0 * 1024.0))
    } else {
        format!("{:.2} GB", f / (1024.0 * 1024.0 * 1024.0))
    }
}

pub fn ping_h(ms: u64) -> String {
    if ms == 0 {
        "—".into()
    } else {
        format!("{} ms", ms)
    }
}

pub fn uptime_h(since_ms: u64, now_ms: u64) -> String {
    if since_ms == 0 {
        "—".into()
    } else {
        let s = now_ms.saturating_sub(since_ms) / 1000;
        let (h, m, sec) = (s / 3600, (s % 3600) / 60, s % 60);
        if h > 0 {
            format!("{}h {}m", h, m)
        } else if m > 0 {
            format!("{}m {}s", m, sec)
        } else {
            format!("{}s", sec)
        }
    }
}

pub fn speed_h(bps: u64) -> String {
    format!("{}/s", bytes_h(bps))
}

pub fn now_ms() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vpn::StatsSnap;

    #[test]
    fn formats() {
        assert_eq!(bytes_h(0), "0 B");
        assert_eq!(bytes_h(1536), "1.5 KB");
        assert_eq!(bytes_h(3 * 1024 * 1024), "3.00 MB");
        assert_eq!(ping_h(42), "42 ms");
        assert_eq!(uptime_h(1000, 61_000), "1m 0s");
        assert_eq!(uptime_h(0, 5), "—");
    }

    #[test]
    fn snap_defaults() {
        let s = StatsSnap::default();
        assert_eq!((s.tx, s.rx, s.ping_ms), (0, 0, 0));
    }
}
