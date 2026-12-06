//! Config parsing for every subscription style people actually paste.
//!
//! Accepted inputs:
//! - WireGuard `.conf` (full `[Interface]` / `[Peer]` ini)
//! - `vless://uuid@host:port?params#name` (Xtls/flow ignored, TCP+TLS assumed)
//! - `trojan://password@host:port?params#name`
//! - `vmess://base64(json)` (out = socks over TLS or tcp, per "net")
//! - `socks5://[user:pass@]host:port` / `ss://` is NOT supported (no shadowsocks)

use base64::Engine;
use serde::Serialize;
use std::net::Ipv4Addr;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub enum ConfigKind {
    WireGuard,
    Vless,
    Trojan,
    Vmess,
    Socks5,
}

/// How the proxy protocol rides on top of the (optional) TLS connection.
/// Subscriptions overwhelmingly use `type=ws` / `net=ws` (CDN-friendly);
/// plain TCP stays the default. grpc exists in the wild but is unsupported.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Default)]
pub enum Transport {
    #[default]
    Tcp,
    /// websocket: upgrade path + Host header (falls back to the SNI/host)
    Ws { path: String, host: String },
}

impl Transport {
    pub fn is_ws(&self) -> bool {
        matches!(self, Transport::Ws { .. })
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Config {
    pub kind: ConfigKind,
    pub name: String,
    pub server: String,
    pub port: u16,
    /// ws/tcp carrier (vless/trojan/vmess links)
    #[serde(skip)]
    pub transport: Transport,
    #[serde(skip)]
    pub wg: Option<WgConf>,
    #[serde(skip)]
    pub tls: Option<TlsConf>,
    #[serde(skip)]
    pub uuid: String,     // vless
    #[serde(skip)]
    pub password: String, // trojan / socks auth
    #[serde(skip)]
    pub user: String,     // socks username
}

#[derive(Debug, Clone)]
pub struct WgConf {
    pub private_key: [u8; 32],
    pub peer_pubkey: [u8; 32],
    pub preshared_key: Option<[u8; 32]>,
    /// `host:port` exactly as written. Kept as TEXT on purpose: resolving it
    /// in `parse_config` meant a blocking getaddrinfo on the UI thread (once
    /// per saved row on every launcher/dock render, and twice per connect).
    /// The pump thread resolves it when it actually dials.
    pub endpoint: String,
    pub allowed_ips: Vec<String>,
    pub keepalive: u16,
    /// our address inside the tunnel (from `Address =`)
    pub address: Ipv4Addr,
    pub dns: Option<Ipv4Addr>,
}

#[derive(Debug, Clone)]
pub struct TlsConf {
    pub sni: String,
    pub insecure: bool,
}

impl Config {
    pub fn kind_str(&self) -> &'static str {
        match self.kind {
            ConfigKind::WireGuard => "WireGuard",
            ConfigKind::Vless => "VLESS",
            ConfigKind::Trojan => "Trojan",
            ConfigKind::Vmess => "VMess",
            ConfigKind::Socks5 => "SOCKS5",
        }
    }
}

/// Parse any pasted config. `raw` may be a full file or a single URI.
pub fn parse_config(raw: &str) -> Result<Config, String> {
    // a UTF-8 BOM (very common in downloaded .conf files) used to make every
    // line look like garbage: "PrivateKey missing"
    let t = raw.trim_start_matches('\u{feff}').trim();
    if t.is_empty() {
        return Err("Empty config".into());
    }
    if t.starts_with("vless://") {
        parse_vless(t)
    } else if t.starts_with("trojan://") {
        parse_trojan(t)
    } else if t.starts_with("vmess://") {
        parse_vmess(t)
    } else if t.starts_with("socks5://") || t.starts_with("socks://") {
        parse_socks(t)
    } else if looks_like_wireguard(t) {
        parse_wireguard(t)
    } else {
        Err("Unrecognized config — expected WireGuard conf, vless://, trojan://, vmess:// or socks5://".into())
    }
}

/// Section names are matched case-insensitively ("[interface]" is the same
/// section), so the sniffer has to be too.
fn looks_like_wireguard(t: &str) -> bool {
    let lower = t.to_ascii_lowercase();
    lower.contains("[interface]") || (lower.contains("[peer]") && lower.contains("privatekey"))
}

// ------------------------------------------------------------ helpers

/// Percent-decode a URI component (no %2B style surprises for keys).
/// Works on BYTES: slicing the `&str` at i+1..i+3 panicked whenever a `%`
/// was followed by one ASCII byte and a multibyte character (the slice fell
/// mid-char), and a panic in release means the whole app dies mid-import.
fn pdecode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            let hex = [b[i + 1], b[i + 2]];
            if let Ok(v) = u8::from_str_radix(std::str::from_utf8(&hex).unwrap_or(""), 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn b64d(s: &str) -> Vec<u8> {
    // url-safe or standard, with or without padding
    let mut s = s.trim().replace('-', "+").replace('_', "/");
    while !s.len().is_multiple_of(4) {
        s.push('=');
    }
    base64::engine::general_purpose::STANDARD
        .decode(s.as_bytes())
        .unwrap_or_default()
}

/// base64 -> 32-byte key; WireGuard keys are exactly 32 bytes.
fn key32(s: &str) -> Result<[u8; 32], String> {
    let d = b64d(s);
    if d.len() == 32 {
        let mut k = [0u8; 32];
        k.copy_from_slice(&d);
        Ok(k)
    } else {
        Err(format!("bad key length {} (want 32)", d.len()))
    }
}

/// Split `scheme://rest` into (userinfo@host:port?query#frag) pieces.
fn split_uri(t: &str) -> Result<(String, String, String, String), String> {
    // returns (userinfo, hostport, query, frag)
    let rest = &t[t.find("://").map(|i| i + 3).unwrap_or_default()..];
    let (body, frag) = match rest.find('#') {
        Some(i) => (&rest[..i], &rest[i + 1..]),
        None => (rest, ""),
    };
    let (body, query) = match body.find('?') {
        Some(i) => (&body[..i], &body[i + 1..]),
        None => (body, ""),
    };
    let (userinfo, hostport) = match body.rfind('@') {
        Some(i) => (&body[..i], &body[i + 1..]),
        None => ("", body),
    };
    // strip IPv6 brackets
    let hostport = hostport.trim_start_matches('[').trim().to_string();
    // the userinfo is percent-encoded like any URI component: a trojan
    // password "p%40ss" must hash as "p@ss", not as the literal escape
    Ok((pdecode(userinfo), hostport, query.to_string(), pdecode(frag)))
}

fn host_port(hostport: &str) -> Result<(String, u16), String> {
    // host:port or [v6]:port
    if let Some(i) = hostport.rfind(':') {
        let (h, p) = hostport.split_at(i);
        let port = p[1..].parse::<u16>().map_err(|_| "bad port".to_string())?;
        // port 0 parses cleanly but can never be connected to: a subscription
        // full of ":0" entries used to import as "valid" configs that fail
        // every dial with an opaque error
        if port == 0 {
            return Err("port 0".into());
        }
        let h = h.trim_matches(|c| c == '[' || c == ']').to_string();
        if h.is_empty() {
            return Err("no host".into());
        }
        Ok((h, port))
    } else {
        Err("no port in URI".into())
    }
}

fn qp(query: &str, key: &str) -> Option<String> {
    for pair in query.split('&') {
        let (k, v) = match pair.find('=') {
            Some(i) => (&pair[..i], &pair[i + 1..]),
            None => continue,
        };
        if k.eq_ignore_ascii_case(key) {
            return Some(pdecode(v));
        }
    }
    None
}

/// `allowInsecure` / `insecure` query flag. The old `v != "0"` check turned
/// the perfectly normal `allowInsecure=false` into `true`, i.e. it silently
/// disabled certificate verification (full MITM) for anyone who explicitly
/// asked for verification.
fn flag_on(query: &str, key: &str) -> bool {
    qp(query, key)
        .or_else(|| if key == "allowInsecure" { qp(query, "insecure") } else { None })
        .map(|v| {
            matches!(
                v.trim().to_ascii_lowercase().as_str(),
                "1" | "true" | "yes" | "on"
            )
        })
        .unwrap_or(false)
}

/// Transport from URI params — `type=` (vless/trojan) or `net=` (vmess).
/// `ws` carries an optional upgrade path + Host header; grpc and the exotic
/// carriers are rejected up front so subscriptions skip them with a reason.
fn parse_transport(query: &str, kind: &str, host_fallback: &str) -> Result<Transport, String> {
    let t = qp(query, "type")
        .or_else(|| qp(query, "net"))
        .unwrap_or_else(|| "tcp".into());
    match t.as_str() {
        "" | "tcp" | "raw" | "none" => Ok(Transport::Tcp),
        "ws" | "websocket" => {
            // `path` and `host` go into the HTTP Upgrade request VERBATIM, and
            // a subscription body is attacker-controlled: a percent-decoded
            // CR/LF let a link inject arbitrary headers (or a whole second
            // request) into the handshake. Refuse control characters and
            // spaces outright.
            let bad = |s: &str| s.chars().any(|c| c.is_control() || c == ' ');
            let path = qp(query, "path").filter(|p| !p.is_empty()).unwrap_or_else(|| "/".into());
            let host = qp(query, "host")
                .filter(|h| !h.is_empty())
                .unwrap_or_else(|| host_fallback.to_string());
            if bad(&path) || bad(&host) {
                return Err(format!("{}: ws path/host contains illegal characters", kind));
            }
            Ok(Transport::Ws { path, host })
        }
        "grpc" => Err(format!("{}: grpc transport is not supported yet (tcp or ws only)", kind)),
        other => Err(format!("{}: transport \"{}\" is not supported yet (tcp or ws only)", kind, other)),
    }
}

// ------------------------------------------------------------ parsers

/// `host:port` shape check (no resolution): `[v6]:port`, `ip:port` and
/// `name:port` all pass, a bare host or a missing port does not.
fn endpoint_has_port(ep: &str) -> bool {
    let ep = ep.trim();
    if let Some(rest) = ep.strip_prefix('[') {
        return rest.contains("]:") && !rest.starts_with("]:");
    }
    match ep.rsplit_once(':') {
        Some((h, p)) => !h.is_empty() && p.parse::<u16>().is_ok(),
        None => false,
    }
}

fn parse_wireguard(raw: &str) -> Result<Config, String> {
    let mut priv_b64 = String::new();
    let mut address = None;
    let mut dns = None;
    let mut peer_pub_b64 = String::new();
    let mut psk_b64 = String::new();
    let mut endpoint = String::new();
    let mut allowed_ips: Vec<String> = Vec::new();
    // None = the key is absent (default 25 s, which is what keeps NAT
    // mappings alive); Some(0) = the user explicitly disabled it
    let mut keepalive: Option<u16> = None;
    let mut name = "WireGuard".to_string();

    // tolerant ini parse: `Key = value` inside sections (section names are
    // matched case-insensitively — "[interface]" is the same section)
    let mut section = String::new();
    for line in raw.trim_start_matches('\u{feff}').lines() {
        let l = line.trim();
        if l.starts_with('[') {
            section = l
                .trim_matches(|c| c == '[' || c == ']')
                .trim()
                .to_ascii_lowercase();
            continue;
        }
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        let (k, v) = match l.find('=') {
            Some(i) => (l[..i].trim().to_lowercase(), l[i + 1..].trim().to_string()),
            None => continue,
        };
        match (section.as_str(), k.as_str()) {
            ("interface", "privatekey") => priv_b64 = v,
            ("interface", "address") => address = v.split(',').next().map(|s| s.trim().to_string()),
            ("interface", "dns") => dns = v.split(',').next().and_then(|s| s.trim().parse().ok()),
            ("peer", "publickey") => peer_pub_b64 = v,
            ("peer", "presharedkey") => psk_b64 = v,
            ("peer", "endpoint") => endpoint = v,
            ("peer", "allowedips") => allowed_ips = v.split(',').map(|s| s.trim().to_string()).collect(),
            // an explicit `PersistentKeepalive = 0` means DISABLED: the old
            // `unwrap_or(25)` + `.max(25)` silently turned it into 25
            ("peer", "persistentkeepalive") => keepalive = v.parse().ok(),
            ("interface" | "peer", "name") | (_, "title") => name = v,
            _ => {}
        }
    }

    if priv_b64.is_empty() {
        return Err("WireGuard: [Interface] PrivateKey missing".into());
    }
    if peer_pub_b64.is_empty() {
        return Err("WireGuard: [Peer] PublicKey missing".into());
    }
    // Endpoint is very often a hostname (DDNS, mobile configs): accept it and
    // let the pump resolve it at dial time. Validate the shape only.
    let endpoint = endpoint.trim().to_string();
    if !endpoint_has_port(&endpoint) {
        return Err(format!("WireGuard: bad endpoint {:?} (want host:port)", endpoint));
    }
    let address: Ipv4Addr = address
        .as_deref()
        .and_then(|a| {
            let ip = a.split('/').next()?;
            ip.parse().ok()
        })
        .ok_or("WireGuard: Address missing/invalid")?;

    let (server, port) = match endpoint.rsplit_once(':') {
        Some((h, p)) => (h.trim_matches(|c| c == '[' || c == ']').to_string(), p.parse().unwrap_or(51820)),
        None => (endpoint.clone(), 51820),
    };
    let wg = WgConf {
        private_key: key32(&priv_b64)?,
        peer_pubkey: key32(&peer_pub_b64)?,
        preshared_key: if psk_b64.is_empty() { None } else { Some(key32(&psk_b64)?) },
        endpoint,
        allowed_ips,
        keepalive: keepalive.unwrap_or(25),
        address,
        dns,
    };
    Ok(Config {
        kind: ConfigKind::WireGuard,
        name,
        server,
        port,
        transport: Transport::Tcp,
        wg: Some(wg),
        tls: None,
        uuid: String::new(),
        password: String::new(),
        user: String::new(),
    })
}

fn parse_vless(t: &str) -> Result<Config, String> {
    let (userinfo, hostport, query, frag) = split_uri(t)?;
    let (host, port) = host_port(&hostport)?;
    let uuid = userinfo;
    if uuid.is_empty() {
        return Err("vless: uuid missing".into());
    }
    let sni = qp(&query, "sni").or_else(|| qp(&query, "host")).unwrap_or_else(|| host.clone());
    let transport = parse_transport(&query, "vless", &sni)?;
    let security = qp(&query, "security").unwrap_or_default();
    if security.eq_ignore_ascii_case("reality") {
        // REALITY needs a uTLS-style fingerprinted ClientHello with an
        // X25519 auth key — plain rustls cannot produce it, so say so instead
        // of failing with an opaque TLS error
        return Err("vless: security=reality is not supported yet (use tls or none)".into());
    }
    let name = if frag.is_empty() { format!("{}:{}", host, port) } else { frag };
    // security=none (or a missing security on a plain link) is PLAINTEXT —
    // wrapping it in TLS made every such config fail the handshake
    let tls = if security.eq_ignore_ascii_case("none") || security.is_empty() {
        None
    } else {
        Some(TlsConf { sni, insecure: flag_on(&query, "allowInsecure") })
    };
    Ok(Config {
        kind: ConfigKind::Vless,
        name,
        server: host,
        port,
        transport,
        wg: None,
        tls,
        uuid,
        password: String::new(),
        user: String::new(),
    })
}

fn parse_trojan(t: &str) -> Result<Config, String> {
    let (userinfo, hostport, query, frag) = split_uri(t)?;
    let (host, port) = host_port(&hostport)?;
    if userinfo.is_empty() {
        return Err("trojan: password missing".into());
    }
    let sni = qp(&query, "sni").or_else(|| qp(&query, "peer")).unwrap_or_else(|| host.clone());
    let transport = parse_transport(&query, "trojan", &sni)?;
    let name = if frag.is_empty() { format!("{}:{}", host, port) } else { frag };
    Ok(Config {
        kind: ConfigKind::Trojan,
        name,
        server: host,
        port,
        transport,
        wg: None,
        tls: Some(TlsConf { sni, insecure: flag_on(&query, "allowInsecure") }),
        uuid: String::new(),
        password: userinfo,
        user: String::new(),
    })
}

fn parse_vmess(t: &str) -> Result<Config, String> {
    // vmess://base64({"v":"2","ps":"name","add":"host","port":"443","id":"..",
    //   "aid":"0","net":"tcp"|"ws"|"grpc","tls":"","sni":"..","scy":"auto"})
    let raw = &t["vmess://".len()..];
    let dec = String::from_utf8_lossy(&b64d(raw)).into_owned();
    let v: serde_json::Value = serde_json::from_str(&dec).map_err(|_| "vmess: bad base64 JSON".to_string())?;
    let host = v
        .get("add")
        .and_then(|x| x.as_str())
        .filter(|s| !s.is_empty())
        .ok_or("vmess: add (host) missing")?
        .to_string();
    let port = v
        .get("port")
        .and_then(|x| x.as_str().and_then(|s| s.parse().ok()).or_else(|| x.as_u64()))
        .and_then(|p| u16::try_from(p).ok())
        .ok_or("vmess: bad port")?;
    let id = v.get("id").and_then(|x| x.as_str()).unwrap_or("").to_string();
    let net = v.get("net").and_then(|x| x.as_str()).unwrap_or("tcp").to_string();
    if id.is_empty() {
        return Err("vmess: id (uuid) missing".to_string());
    }
    let tls_on = v
        .get("tls")
        .map(|x| x.as_str().map(|s| s == "tls").unwrap_or(false))
        .unwrap_or(false);
    let sni = v
        .get("sni")
        .and_then(|x| x.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(&host)
        .to_string();
    // transport from the JSON body: net/path/host mirror the URI params
    let transport = {
        let path = v.get("path").and_then(|x| x.as_str()).unwrap_or("/");
        let whost = v.get("host").and_then(|x| x.as_str()).unwrap_or("");
        match net.as_str() {
            "" | "tcp" | "raw" => Transport::Tcp,
            "ws" | "websocket" => Transport::Ws {
                path: if path.is_empty() { "/".into() } else { path.to_string() },
                host: if whost.is_empty() { sni.clone() } else { whost.to_string() },
            },
            "grpc" => return Err("vmess: grpc transport is not supported yet (tcp or ws only)".into()),
            other => return Err(format!("vmess: net={} not supported yet (tcp or ws)", other)),
        }
    };
    let name = v
        .get("ps")
        .and_then(|x| x.as_str())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .unwrap_or_else(|| format!("{}:{}", host, port));
    Ok(Config {
        kind: ConfigKind::Vmess,
        name,
        server: host,
        port,
        transport,
        wg: None,
        tls: if tls_on { Some(TlsConf { sni, insecure: false }) } else { None },
        uuid: id,
        password: String::new(),
        user: String::new(),
    })
}

fn parse_socks(t: &str) -> Result<Config, String> {
    let (userinfo, hostport, _query, frag) = split_uri(t)?;
    let (host, port) = host_port(&hostport)?;
    let (user, pass) = match userinfo.find(':') {
        Some(i) => (userinfo[..i].to_string(), userinfo[i + 1..].to_string()),
        None => (userinfo.clone(), String::new()),
    };
    let name = if frag.is_empty() { format!("{}:{}", host, port) } else { frag };
    Ok(Config {
        kind: ConfigKind::Socks5,
        name,
        server: host,
        port,
        transport: Transport::Tcp,
        wg: None,
        tls: None,
        uuid: String::new(),
        password: pass,
        user,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn port_zero_and_ws_header_injection_are_refused() {
        // ":0" parses as a u16 but can never be dialled: a subscription full
        // of them used to import as "valid" configs
        assert!(parse_config("vless://11111111-2222-3333-4444-555555555555@one.example.com:0?security=tls#S").is_err());
        assert!(parse_config("trojan://pw@two.example.com:0#S").is_err());
        assert!(parse_config("socks5://three.example.com:0#S").is_err());
        // a percent-decoded CR/LF in the ws path / host used to inject
        // headers into the HTTP Upgrade (the sub body is remote content)
        let inj = "vless://11111111-2222-3333-4444-555555555555@one.example.com:443?security=tls&type=ws&path=%0d%0aX-Injected:%20foo#S";
        assert!(parse_config(inj).is_err(), "CRLF in the ws path must be refused");
        let inj2 = "vless://11111111-2222-3333-4444-555555555555@one.example.com:443?security=tls&type=ws&host=a%0d%0ab#S";
        assert!(parse_config(inj2).is_err(), "CRLF in the ws host must be refused");
        // a clean ws link still parses
        let ok = parse_config("vless://11111111-2222-3333-4444-555555555555@one.example.com:443?security=tls&type=ws&path=/a&host=cdn.example.com#S").unwrap();
        assert_eq!(ok.port, 443);
    }

    const WG: &str = "[Interface]
PrivateKey = yAnz5NF+lVGwA4xi9Lxk25NUCS3P8VoQApuYtBCUrm0=
Address = 10.0.0.2/24
DNS = 1.1.1.1

[Peer]
PublicKey = xTIBA5rboUvnH4htodjb6e63nStlLPQ2Lxjmdvhe6bQ=
PresharedKey = bBrtXTlH0v0AP0bkBrtnXTlH0v0AP0bkBrtnXTlH0v0=
Endpoint = 203.0.113.1:51820
AllowedIPs = 0.0.0.0/0
PersistentKeepalive = 25";

    #[test]
    fn parses_wireguard() {
        let c = parse_config(WG).unwrap();
        assert_eq!(c.kind, ConfigKind::WireGuard);
        let wg = c.wg.unwrap();
        assert_eq!(wg.endpoint, "203.0.113.1:51820");
        assert_eq!(c.port, 51820);
        assert_eq!(wg.address, "10.0.0.2".parse::<Ipv4Addr>().unwrap());
        assert!(wg.preshared_key.is_some());
    }

    #[test]
    fn parses_vless() {
        let c = parse_config(
            "vless://a2c907ff-efee-4b0d-9a4f-3d1f7b2e9c11@example.com:443?encryption=none&security=tls&sni=cdn.example.com#My%20VLESS",
        )
        .unwrap();
        assert_eq!(c.kind, ConfigKind::Vless);
        assert_eq!(c.server, "example.com");
        assert_eq!(c.port, 443);
        assert_eq!(c.name, "My VLESS");
        assert_eq!(c.tls.as_ref().unwrap().sni, "cdn.example.com");
    }

    #[test]
    fn parses_trojan() {
        let c = parse_config("trojan://s3cr3t@1.2.3.4:443?sni=example.org#TR").unwrap();
        assert_eq!(c.kind, ConfigKind::Trojan);
        assert_eq!(c.password, "s3cr3t");
        assert_eq!(c.tls.as_ref().unwrap().sni, "example.org");
        assert_eq!(c.name, "TR");
    }

    #[test]
    fn parses_socks() {
        let c = parse_config("socks5://user:pass@127.0.0.1:1080#local").unwrap();
        assert_eq!(c.kind, ConfigKind::Socks5);
        assert_eq!(c.user, "user");
        assert_eq!(c.password, "pass");
        assert_eq!(c.port, 1080);
    }

    #[test]
    fn parses_vmess() {
        let json = r#"{"v":"2","ps":"tokyo","add":"jp.example.io","port":"443","id":"b831381d-6324-4d53-ad4f-8cda48b30811","aid":"0","net":"tcp","tls":"tls","sni":"jp.example.io"}"#;
        let b64 = base64::engine::general_purpose::STANDARD.encode(json.as_bytes());
        let c = parse_config(&format!("vmess://{}", b64)).unwrap();
        assert_eq!(c.kind, ConfigKind::Vmess);
        assert_eq!(c.server, "jp.example.io");
        assert_eq!(c.port, 443);
        assert_eq!(c.name, "tokyo");
    }

    #[test]
    fn parses_vless_ws_transport() {
        let c = parse_config(
            "vless://a2c907ff-efee-4b0d-9a4f-3d1f7b2e9c11@example.com:443?encryption=none&security=tls&type=ws&host=cdn.example.com&path=%2Fray#WS1",
        )
        .unwrap();
        assert_eq!(c.transport, Transport::Ws { path: "/ray".into(), host: "cdn.example.com".into() });
        // no type param = plain TCP
        let c2 = parse_config("vless://a2c907ff-efee-4b0d-9a4f-3d1f7b2e9c11@example.com:443?security=tls#T1").unwrap();
        assert_eq!(c2.transport, Transport::Tcp);
        // ws without host/path falls back to sni + "/"
        let c3 = parse_config("vless://a2c907ff-efee-4b0d-9a4f-3d1f7b2e9c11@example.com:443?security=tls&sni=s.example&type=ws#W2").unwrap();
        assert_eq!(c3.transport, Transport::Ws { path: "/".into(), host: "s.example".into() });
        // grpc is rejected at parse time (clear message, sub import skips it)
        assert!(parse_config("vless://a2c907ff-efee-4b0d-9a4f-3d1f7b2e9c11@example.com:443?security=tls&type=grpc#G").is_err());
    }

    #[test]
    fn parses_trojan_ws_transport() {
        let c = parse_config("trojan://s3cr3t@1.2.3.4:443?sni=example.org&type=ws&path=/tg#TW").unwrap();
        assert!(c.transport.is_ws());
        assert!(parse_config("trojan://s3cr3t@1.2.3.4:443?type=grpc#G").is_err());
    }

    #[test]
    fn parses_vmess_ws_transport() {
        let json = r#"{"v":"2","ps":"tokyo-ws","add":"jp.example.io","port":"443","id":"b831381d-6324-4d53-ad4f-8cda48b30811","aid":"0","net":"ws","path":"/ws","host":"cdn.example.io","tls":"tls","sni":"jp.example.io"}"#;
        let b64 = base64::engine::general_purpose::STANDARD.encode(json.as_bytes());
        let c = parse_config(&format!("vmess://{}", b64)).unwrap();
        assert_eq!(
            c.transport,
            Transport::Ws { path: "/ws".into(), host: "cdn.example.io".into() }
        );
    }

    #[test]
    fn vless_security_none_is_plaintext_and_reality_is_rejected() {
        // security=none must NOT be wrapped in TLS (it used to always be)
        let c = parse_config(
            "vless://a2c907ff-efee-4b0d-9a4f-3d1f7b2e9c11@example.com:443?encryption=none&security=none#P1",
        )
        .unwrap();
        assert!(c.tls.is_none(), "security=none must stay plaintext");
        // tls stays tls
        let c2 = parse_config(
            "vless://a2c907ff-efee-4b0d-9a4f-3d1f7b2e9c11@example.com:443?security=tls#T1",
        )
        .unwrap();
        assert!(c2.tls.is_some());
        // reality is refused with a clear message instead of an opaque TLS error
        let e = parse_config(
            "vless://a2c907ff-efee-4b0d-9a4f-3d1f7b2e9c11@example.com:443?security=reality&pbk=x#R1",
        )
        .unwrap_err();
        assert!(e.contains("reality"), "{}", e);
    }

    #[test]
    fn allow_insecure_flag_is_parsed_honestly() {
        // "false" must NOT disable verification (the old `v != "0"` did)
        let c = parse_config("trojan://pw@1.2.3.4:443?allowInsecure=false#A").unwrap();
        assert!(!c.tls.unwrap().insecure);
        let c = parse_config("trojan://pw@1.2.3.4:443?allowInsecure=1#B").unwrap();
        assert!(c.tls.unwrap().insecure);
        let c = parse_config("trojan://pw@1.2.3.4:443?allowInsecure=true#C").unwrap();
        assert!(c.tls.unwrap().insecure);
        // the `insecure=` alias many panels emit
        let c = parse_config("trojan://pw@1.2.3.4:443?insecure=1#D").unwrap();
        assert!(c.tls.unwrap().insecure);
        // no flag at all = verify
        let c = parse_config("trojan://pw@1.2.3.4:443#E").unwrap();
        assert!(!c.tls.unwrap().insecure);
    }

    #[test]
    fn credentials_are_percent_decoded() {
        let c = parse_config("trojan://p%40ss%3Aword@1.2.3.4:443#T").unwrap();
        assert_eq!(c.password, "p@ss:word");
        let c = parse_config("socks5://us%2Fer:p%40ss@127.0.0.1:1080#S").unwrap();
        assert_eq!(c.user, "us/er");
        assert_eq!(c.password, "p@ss");
    }

    #[test]
    fn percent_decode_never_panics_on_multibyte() {
        // "%aé" used to slice mid-character and panic (abort in release)
        assert_eq!(pdecode("%aé"), "%aé");
        assert_eq!(pdecode("%C3%A9"), "é");
        assert_eq!(pdecode("100%"), "100%");
    }

    #[test]
    fn wireguard_tolerates_bom_and_lowercase_sections() {
        let wg = "\u{feff}[interface]\nPrivateKey = yAnz5NF+lVGwA4xi9Lxk25NUCS3P8VoQApuYtBCUrm0=\nAddress = 10.0.0.2/24\n\n[peer]\nPublicKey = xTIBA5rboUvnH4htodjb6e63nStlLPQ2Lxjmdvhe6bQ=\nEndpoint = 127.0.0.1:51820\nAllowedIPs = 0.0.0.0/0";
        let c = parse_config(wg).unwrap();
        assert_eq!(c.kind, ConfigKind::WireGuard);
        assert_eq!(c.wg.unwrap().endpoint, "127.0.0.1:51820");
    }

    #[test]
    fn wireguard_endpoint_accepts_a_hostname() {
        // a hostname endpoint must parse WITHOUT resolving it (that would
        // block the UI thread on every render)
        let wg = "[Interface]\nPrivateKey = yAnz5NF+lVGwA4xi9Lxk25NUCS3P8VoQApuYtBCUrm0=\nAddress = 10.0.0.2/24\n\n[Peer]\nPublicKey = xTIBA5rboUvnH4htodjb6e63nStlLPQ2Lxjmdvhe6bQ=\nEndpoint = vpn.example.invalid:51820\nAllowedIPs = 0.0.0.0/0";
        let c = parse_config(wg).unwrap();
        assert_eq!(c.wg.unwrap().endpoint, "vpn.example.invalid:51820");
        assert_eq!(c.server, "vpn.example.invalid");
        assert_eq!(c.port, 51820);
        // a missing port is still a parse error
        let bad = wg.replace("vpn.example.invalid:51820", "vpn.example.invalid");
        assert!(parse_config(&bad).is_err());
    }

    #[test]
    fn rejects_garbage() {
        assert!(parse_config("hello world").is_err());
        assert!(parse_config("").is_err());
    }
}
