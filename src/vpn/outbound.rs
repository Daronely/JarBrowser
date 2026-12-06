//! Outbound engines: turn a `Config` into a connected stream.
//!
//! Every engine returns a boxed `AsyncRead + AsyncWrite` (tokio traits) so
//! the SOCKS5 inbound can splice it with `copy_bidirectional` — plain
//! tokio streams for socks5/trojan/vless, and a custom WG socket for the
//! WireGuard engine.

use crate::vpn::config::{Config, ConfigKind, TlsConf, Transport};
use std::sync::Arc;

pub mod wg;

/// The stream type every dial returns.
pub type VpnStream = Box<dyn Stream>;

pub trait Stream: tokio::io::AsyncRead + tokio::io::AsyncWrite + Send + Unpin {}
impl<T> Stream for T where T: tokio::io::AsyncRead + tokio::io::AsyncWrite + Send + Unpin {}

pub type DialError = String;

/// Where the browser wants to go (from the SOCKS5 request).
#[derive(Debug, Clone)]
pub struct Target {
    pub host: String,
    pub port: u16,
}

const CONNECT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(8);
/// every handshake read is bounded: a peer that accepts and then says
/// nothing must not park a task + socket forever
const HANDSHAKE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);

/// Resolve `host:port` without blocking a runtime worker. The old
/// `std::net::ToSocketAddrs` call runs a blocking getaddrinfo inside an async
/// fn — on the 2-worker VPN runtime two slow lookups froze every tunnel.
pub(crate) async fn resolve(host: &str, port: u16) -> Result<std::net::SocketAddr, DialError> {
    if let Ok(ip) = host.parse::<std::net::IpAddr>() {
        return Ok(std::net::SocketAddr::new(ip, port));
    }
    // a blackholed resolver must not park the task (and the tab waiting on it)
    // forever: every caller used to await this outside its timeout
    let mut it = tokio::time::timeout(DNS_TIMEOUT, tokio::net::lookup_host((host, port)))
        .await
        .map_err(|_| format!("resolve {}: timed out", host))?
        .map_err(|e| format!("resolve {}: {}", host, e))?;
    it.next().ok_or_else(|| format!("no address for {}", host))
}

/// Budget for one DNS lookup.
const DNS_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(6);

/// SOCKS5/VLESS/Trojan address fields carry a one-byte length: a host longer
/// than 255 bytes used to be silently truncated (`as u8`), desyncing the
/// whole stream.
fn check_host_len(host: &str) -> Result<(), DialError> {
    if host.is_empty() || host.len() > 255 {
        return Err(format!("target host length {} is out of range", host.len()));
    }
    Ok(())
}

/// Async dial through whatever the config says.
pub async fn dial(cfg: &Config, target: &Target) -> Result<VpnStream, DialError> {
    match cfg.kind {
        ConfigKind::Socks5 => dial_socks5(cfg, target).await,
        ConfigKind::Trojan => dial_trojan(cfg, target).await,
        ConfigKind::Vless => dial_vless(cfg, target).await,
        ConfigKind::Vmess => Err(
            "VMess links need full protocol support — convert the server to VLESS/Trojan, or paste a WireGuard conf"
                .into(),
        ),
        ConfigKind::WireGuard => wg::dial(cfg, target).await,
    }
}

// ----------------------------------------------------------------- SOCKS5

async fn dial_socks5(cfg: &Config, target: &Target) -> Result<VpnStream, DialError> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let addr = resolve(&cfg.server, cfg.port).await?;
    let mut s = tokio::time::timeout(CONNECT_TIMEOUT, tokio::net::TcpStream::connect(addr))
        .await
        .map_err(|_| "proxy connect timeout".to_string())?
        .map_err(|e| format!("proxy connect: {}", e))?;
    let _ = s.set_nodelay(true);
    check_host_len(&target.host)?;

    // greeting: no-auth (plus user/pass if configured)
    let has_auth = !cfg.user.is_empty();
    let greet: &[u8] = if has_auth { &[5, 2, 0, 2] } else { &[5, 1, 0] };
    s.write_all(greet).await.map_err(|e| e.to_string())?;
    let mut r = [0u8; 2];
    tokio::time::timeout(HANDSHAKE_TIMEOUT, s.read_exact(&mut r))
        .await
        .map_err(|_| "proxy greeting timeout".to_string())?
        .map_err(|e| e.to_string())?;
    if r[0] != 5 {
        return Err("not a SOCKS5 proxy".into());
    }
    if r[1] == 2 {
        // RFC 1929 user/pass: each field carries a ONE-BYTE length, so a
        // longer credential used to be truncated with `as u8` and desynced
        // the whole auth frame (an opaque "proxy auth failed")
        if cfg.user.len() > 255 || cfg.password.len() > 255 {
            return Err("socks5 credentials are too long (255 bytes each)".into());
        }
        if !has_auth {
            return Err("proxy wants user/pass but the config has no credentials".into());
        }
        let mut auth = Vec::with_capacity(3 + cfg.user.len() + cfg.password.len());
        auth.push(1);
        auth.push(cfg.user.len() as u8);
        auth.extend_from_slice(cfg.user.as_bytes());
        auth.push(cfg.password.len() as u8);
        auth.extend_from_slice(cfg.password.as_bytes());
        s.write_all(&auth).await.map_err(|e| e.to_string())?;
        let mut ar = [0u8; 2];
        tokio::time::timeout(HANDSHAKE_TIMEOUT, s.read_exact(&mut ar))
            .await
            .map_err(|_| "proxy auth timeout".to_string())?
            .map_err(|e| e.to_string())?;
        if ar[1] != 0 {
            return Err("proxy auth failed".into());
        }
    } else if r[1] != 0 {
        return Err("proxy wants an auth method we don't speak".into());
    }

    // CONNECT with domain name
    let mut req = Vec::with_capacity(7 + target.host.len());
    req.extend_from_slice(&[5, 1, 0, 3]);
    req.push(target.host.len() as u8);
    req.extend_from_slice(target.host.as_bytes());
    req.extend_from_slice(&target.port.to_be_bytes());
    s.write_all(&req).await.map_err(|e| e.to_string())?;
    let mut head = [0u8; 4];
    tokio::time::timeout(HANDSHAKE_TIMEOUT, s.read_exact(&mut head))
        .await
        .map_err(|_| "proxy reply timeout".to_string())?
        .map_err(|e| e.to_string())?;
    if head[1] != 0 {
        return Err(format!("proxy refused target: status {}", head[1]));
    }
    match head[3] {
        1 => {
            let mut skip = [0u8; 6];
            s.read_exact(&mut skip).await.map_err(|e| e.to_string())?;
        }
        3 => {
            let mut l = [0u8; 1];
            s.read_exact(&mut l).await.map_err(|e| e.to_string())?;
            let mut skip = vec![0u8; l[0] as usize + 2];
            s.read_exact(&mut skip).await.map_err(|e| e.to_string())?;
        }
        4 => {
            let mut skip = [0u8; 18];
            s.read_exact(&mut skip).await.map_err(|e| e.to_string())?;
        }
        _ => return Err("bad proxy reply".into()),
    }
    Ok(Box::new(s))
}

// ----------------------------------------------------------------- TLS base

/// plain TCP connect to the config's server (the no-TLS carrier path)
async fn tcp_connect(cfg: &Config) -> Result<tokio::net::TcpStream, DialError> {
    let addr = resolve(&cfg.server, cfg.port).await?;
    let tcp = tokio::time::timeout(CONNECT_TIMEOUT, tokio::net::TcpStream::connect(addr))
        .await
        .map_err(|_| "server connect timeout".to_string())?
        .map_err(|e| format!("server connect: {}", e))?;
    let _ = tcp.set_nodelay(true);
    Ok(tcp)
}

/// The carrier + transport layer every TLS-based protocol rides on:
/// TCP, optional TLS, then an HTTP Upgrade when the link is `type=ws`
/// (the CDN-friendly form most subscriptions actually carry).
async fn carrier(cfg: &Config) -> Result<Box<dyn Stream>, DialError> {
    let s: Box<dyn Stream> = match cfg.tls.as_ref() {
        Some(tls) => Box::new(tls_connect(cfg, tls).await?),
        None => Box::new(tcp_connect(cfg).await?),
    };
    if let Transport::Ws { path, host } = &cfg.transport {
        // the upgrade has no timeout of its own: a server (or CDN) that
        // accepts TCP+TLS and never answers the GET parked the task, both
        // sockets and the browser request forever
        let ws = tokio::time::timeout(HANDSHAKE_TIMEOUT, crate::vpn::ws::upgrade(s, path, host))
            .await
            .map_err(|_| "ws upgrade timed out".to_string())??;
        return Ok(Box::new(ws));
    }
    Ok(s)
}

async fn tls_connect(
    cfg: &Config,
    tls: &TlsConf,
) -> Result<tokio_rustls::client::TlsStream<tokio::net::TcpStream>, DialError> {
    let addr = resolve(&cfg.server, cfg.port).await?;
    let tcp = tokio::time::timeout(CONNECT_TIMEOUT, tokio::net::TcpStream::connect(addr))
        .await
        .map_err(|_| "server connect timeout".to_string())?
        .map_err(|e| format!("server connect: {}", e))?;
    let _ = tcp.set_nodelay(true);

    let mut roots = tokio_rustls::rustls::RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    let builder = tokio_rustls::rustls::ClientConfig::builder();
    let cfg = if tls.insecure {
        // dangerous: accept any cert (self-signed lab setups) — flagged in UI
        builder
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(danger::NoVerify))
            .with_no_client_auth()
    } else {
        builder.with_root_certificates(roots).with_no_client_auth()
    };
    let server_name = tokio_rustls::rustls::pki_types::ServerName::try_from(tls.sni.clone())
        .map_err(|_| format!("bad SNI {:?}", tls.sni))?;
    let connector = tokio_rustls::TlsConnector::from(Arc::new(cfg));
    let stream = tokio::time::timeout(
        std::time::Duration::from_secs(10),
        connector.connect(server_name, tcp),
    )
    .await
    .map_err(|_| "TLS handshake timeout".to_string())?
    .map_err(|e| format!("TLS: {}", e))?;
    Ok(stream)
}

mod danger {
        use tokio_rustls::rustls::client::danger::{
        HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier,
    };
    use tokio_rustls::rustls::pki_types::{CertificateDer, ServerName, UnixTime};
    use tokio_rustls::rustls::{DigitallySignedStruct, Error as TlsError, SignatureScheme};

    #[derive(Debug)]
    pub struct NoVerify;
    impl ServerCertVerifier for NoVerify {
        fn verify_server_cert(
            &self,
            _end_chain: &CertificateDer<'_>,
            _intermediates: &[CertificateDer<'_>],
            _server_name: &ServerName<'_>,
            _ocsp: &[u8],
            _now: UnixTime,
        ) -> Result<ServerCertVerified, TlsError> {
            Ok(ServerCertVerified::assertion())
        }
        fn verify_tls12_signature(
            &self,
            _message: &[u8],
            _cert: &CertificateDer<'_>,
            _dss: &DigitallySignedStruct,
        ) -> Result<HandshakeSignatureValid, TlsError> {
            Ok(HandshakeSignatureValid::assertion())
        }
        fn verify_tls13_signature(
            &self,
            _message: &[u8],
            _cert: &CertificateDer<'_>,
            _dss: &DigitallySignedStruct,
        ) -> Result<HandshakeSignatureValid, TlsError> {
            Ok(HandshakeSignatureValid::assertion())
        }
        fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
            // the full default set: with only three schemes advertised, the
            // ClientHello offered no RSA-PSS / P-384 and most TLS 1.3 servers
            // (RSA certs) refused the "insecure" path outright
            vec![
                SignatureScheme::RSA_PKCS1_SHA256,
                SignatureScheme::RSA_PKCS1_SHA384,
                SignatureScheme::RSA_PKCS1_SHA512,
                SignatureScheme::ECDSA_NISTP256_SHA256,
                SignatureScheme::ECDSA_NISTP384_SHA384,
                SignatureScheme::ECDSA_NISTP521_SHA512,
                SignatureScheme::RSA_PSS_SHA256,
                SignatureScheme::RSA_PSS_SHA384,
                SignatureScheme::RSA_PSS_SHA512,
                SignatureScheme::ED25519,
                SignatureScheme::ED448,
                SignatureScheme::RSA_PKCS1_SHA1,
                SignatureScheme::ECDSA_SHA1_Legacy,
            ]
        }
    }
}

// ----------------------------------------------------------------- Trojan

/// Build a spec-compliant Trojan request:
/// hex(SHA224(password)) CRLF CMD(1) ATYP(1) ADDR PORT(2) CRLF.
/// (The old code sent hex of the RAW password plus a textual "host:port" —
/// no real Trojan server would ever accept that.)
fn trojan_request(password: &str, target: &Target) -> Vec<u8> {
    use sha2::{Digest, Sha224};
    let hash = Sha224::digest(password.as_bytes());
    let mut req = Vec::with_capacity(56 + 2 + 1 + 1 + target.host.len() + 2 + 2);
    for b in hash.iter() {
        req.extend_from_slice(format!("{:02x}", b).as_bytes());
    }
    req.extend_from_slice(b"\r\n");
    req.push(1); // CMD: CONNECT
    if let Ok(v) = target.host.parse::<std::net::Ipv4Addr>() {
        req.push(1);
        req.extend_from_slice(&v.octets());
    } else if let Ok(v) = target.host.parse::<std::net::Ipv6Addr>() {
        req.push(4);
        req.extend_from_slice(&v.octets());
    } else {
        req.push(3);
        req.push(target.host.len() as u8);
        req.extend_from_slice(target.host.as_bytes());
    }
    req.extend_from_slice(&target.port.to_be_bytes());
    req.extend_from_slice(b"\r\n");
    req
}



async fn dial_trojan(cfg: &Config, target: &Target) -> Result<VpnStream, DialError> {
    use tokio::io::AsyncWriteExt;

    // trojan is always TLS-carried (a bare-TCP trojan link is malformed)
    if cfg.tls.is_none() {
        return Err("trojan without tls".into());
    }
    check_host_len(&target.host)?;
    let mut s = carrier(cfg).await?;
    let req = trojan_request(&cfg.password, target);
    s.write_all(&req).await.map_err(|e| e.to_string())?;
    // trojan sends nothing back before data — the stream is ready
    Ok(s)
}

// ----------------------------------------------------------------- VLESS

async fn dial_vless(cfg: &Config, target: &Target) -> Result<VpnStream, DialError> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    check_host_len(&target.host)?;
    let mut s: Box<dyn Stream> = carrier(cfg).await?;

    // VLESS request: ver(1) uuid(16) addonLen(1) cmd(1) port(2) addrType(1)
    // addr(len+bytes); then payload flows both ways.
    let uuid = uuid_bytes(&cfg.uuid)?;
    let mut req = Vec::with_capacity(3 + 16 + 1 + target.host.len());
    req.push(0); // version
    req.extend_from_slice(&uuid);
    req.push(0); // no addons
    req.push(1); // TCP
    req.extend_from_slice(&target.port.to_be_bytes());
    push_vless_addr(&mut req, &target.host);
    s.write_all(&req).await.map_err(|e| e.to_string())?;

    // VLESS response: ver(1) + addonLen(1) + addons. Read the header AND the
    // addons so neither leaks into the browser's stream (the old code read
    // exactly 2 bytes and let any addons corrupt the first payload bytes).
    let mut hdr = [0u8; 2];
    tokio::time::timeout(HANDSHAKE_TIMEOUT, s.read_exact(&mut hdr))
        .await
        .map_err(|_| "vless reply timeout".to_string())?
        .map_err(|e| format!("vless reply: {}", e))?;
    if hdr[1] > 0 {
        let mut addons = vec![0u8; hdr[1] as usize];
        tokio::time::timeout(HANDSHAKE_TIMEOUT, s.read_exact(&mut addons))
            .await
            .map_err(|_| "vless addons timeout".to_string())?
            .map_err(|e| format!("vless addons: {}", e))?;
    }
    Ok(s)
}

/// VLESS address encoding: 1 = IPv4, 2 = DOMAIN, 3 = IPv6 (the spec's order).
/// This is the function the dialer actually uses — the unit test below calls
/// it, so a regression here fails the suite (the previous test asserted on a
/// throwaway copy, which is exactly how the swapped codes shipped).
fn push_vless_addr(req: &mut Vec<u8>, host: &str) {
    if let Ok(v) = host.parse::<std::net::Ipv4Addr>() {
        req.push(1);
        req.extend_from_slice(&v.octets());
    } else if let Ok(v) = host.parse::<std::net::Ipv6Addr>() {
        req.push(3);
        req.extend_from_slice(&v.octets());
    } else {
        req.push(2);
        req.push(host.len() as u8);
        req.extend_from_slice(host.as_bytes());
    }
}

/// vless uuid string -> 16 bytes, or a clear error. A malformed uuid used to
/// slice the string at fixed byte offsets (panic on a multibyte char) or
/// silently produce an all-zero uuid that failed auth with no diagnostic.
fn uuid_bytes(u: &str) -> Result<[u8; 16], DialError> {
    let clean: String = u.chars().filter(|c| *c != '-').collect();
    if clean.len() != 32 || !clean.is_ascii() {
        return Err(format!("vless: invalid uuid {:?}", u));
    }
    let b = clean.as_bytes();
    let mut out = [0u8; 16];
    for (i, o) in out.iter_mut().enumerate() {
        *o = u8::from_str_radix(std::str::from_utf8(&b[i * 2..i * 2 + 2]).unwrap_or(""), 16)
            .map_err(|_| format!("vless: invalid uuid {:?}", u))?;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trojan_request_is_spec_compliant() {
        let req = trojan_request("s3cr3t", &Target { host: "example.com".into(), port: 443 });
        // hex(SHA224) = 56 hex chars, then CRLF
        assert!(req[..56].iter().all(|b| b.is_ascii_hexdigit()));
        assert_eq!(&req[56..58], b"\r\n");
        assert_eq!(req[58], 1, "CMD must be CONNECT");
        assert_eq!(req[59], 3, "ATYP must be domain");
        assert_eq!(req[60] as usize, "example.com".len());
        let n = req.len();
        assert_eq!(&req[n - 2..], b"\r\n");
        assert_eq!(u16::from_be_bytes([req[n - 4], req[n - 3]]), 443);
        // IPv4 target uses ATYP 1 + 4 octets
        let req4 = trojan_request("p", &Target { host: "1.2.3.4".into(), port: 80 });
        assert_eq!(req4[59], 1);
        assert_eq!(&req4[60..64], &[1, 2, 3, 4]);
    }

    #[test]
    fn vless_address_types_match_the_spec() {
        // 1 = IPv4, 2 = domain, 3 = IPv6 — asserted on the bytes the DIALER
        // writes (the old test checked a throwaway copy, which is how the
        // swapped codes shipped green)
        let enc = |h: &str| {
            let mut v = Vec::new();
            push_vless_addr(&mut v, h);
            v
        };
        assert_eq!(enc("1.2.3.4"), vec![1, 1, 2, 3, 4]);
        assert_eq!(enc("::1"), {
            let mut want = vec![3u8];
            want.extend_from_slice(&"::1".parse::<std::net::Ipv6Addr>().unwrap().octets());
            want
        });
        let d = enc("example.com");
        assert_eq!(d[0], 2, "a domain must use ATYP 2");
        assert_eq!(d[1] as usize, "example.com".len());
        assert_eq!(&d[2..], b"example.com");
    }

    #[test]
    fn uuid_parsing_is_total() {
        assert_eq!(
            uuid_bytes("11111111-2222-3333-4444-555555555555").unwrap()[0],
            0x11
        );
        // multibyte garbage must not panic, and must be REFUSED (an all-zero
        // uuid used to be sent, failing auth with no diagnostic)
        assert!(uuid_bytes("éééééééééééééééé").is_err());
        assert!(uuid_bytes("not-a-uuid").is_err());
        // over-long host is refused instead of silently truncated
        assert!(check_host_len(&"a".repeat(300)).is_err());
        assert!(check_host_len("example.com").is_ok());
    }
}

