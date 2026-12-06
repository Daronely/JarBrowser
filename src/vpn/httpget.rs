//! Minimal async HTTP(S) GET client — used by subscription imports and
//! omnibox search suggestions. Deliberately tiny: no reqwest dependency,
//! just tokio + rustls (already in the tree) and a hand-rolled response
//! reader that speaks Content-Length, chunked and read-to-EOF bodies.
//!
//! When a tunnel is up the request can be routed through the local SOCKS5
//! inbound (`http_get_via_socks`) — the same path the webviews use — so a
//! sub URL that is only reachable *through* the VPN still imports.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

/// Max body we accept (subscriptions and suggestion lists are small; this
/// also caps a hostile/looping server from feeding us forever).
const MAX_BODY: usize = 4 * 1024 * 1024;
const CONNECT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(8);
const BODY_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(12);

/// the stream type the (optional) SOCKS dial and TLS wrap produce — same
/// blanket-trait trick outbound.rs uses
type BoxStream = Box<dyn crate::vpn::outbound::Stream>;

/// Parsed pieces of an absolute http(s) URL.
struct Url {
    https: bool,
    host: String,
    port: u16,
    /// path + query, always starting with '/'
    target: String,
}

fn parse_url(url: &str) -> Result<Url, String> {
    let (scheme, rest) = match url.find("://") {
        Some(i) => (&url[..i], &url[i + 3..]),
        None => return Err("URL must start with http:// or https://".into()),
    };
    let https = match scheme {
        "https" => true,
        "http" => false,
        other => return Err(format!("unsupported scheme \"{}\"", other)),
    };
    // split host[:port] from the path at the first '/' — or at '?' when the
    // URL has no path at all ("https://sub?token=x" used to lose the token
    // and request "/")
    let cut = rest.find('/').or_else(|| rest.find('?'));
    let (hostport, target) = match cut {
        Some(i) => (&rest[..i], rest[i..].to_string()),
        None => (rest, "/".to_string()),
    };
    let hostport = hostport.split('?').next().unwrap_or(hostport);
    if hostport.is_empty() {
        return Err("URL has no host".into());
    }
    // IPv6 brackets
    let (host, port) = if let Some(rest) = hostport.strip_prefix('[') {
        match rest.find(']') {
            Some(i) => {
                let h = &rest[..i];
                let p = rest[i + 1..].strip_prefix(':').and_then(|p| p.parse().ok());
                (h.to_string(), p.unwrap_or(if https { 443 } else { 80 }))
            }
            None => return Err("bad IPv6 URL".into()),
        }
    } else {
        match hostport.rfind(':') {
            Some(i) => {
                let p = hostport[i + 1..].parse::<u16>().map_err(|_| "bad port".to_string())?;
                (hostport[..i].to_string(), p)
            }
            None => (hostport.to_string(), if https { 443 } else { 80 }),
        }
    };
    let target = if target.starts_with('/') {
        target
    } else {
        format!("/{}", target)
    };
    // `target` and `host` are written into the request line and the Host
    // header VERBATIM, and a redirect `Location` is server-controlled: a
    // CR/LF in either would inject headers (or smuggle a second request).
    let bad = |s: &str| s.chars().any(|c| c.is_control() || c == ' ');
    if bad(&target) || bad(&host) {
        return Err("URL contains illegal characters".into());
    }
    Ok(Url { https, host, port, target })
}

/// GET `url` directly. Follows up to 4 redirects. Returns the final body.
pub async fn http_get(url: &str) -> Result<String, String> {
    http_get_inner(url.to_string(), None).await
}

/// GET `url` through the local SOCKS5 inbound at 127.0.0.1:`socks_port`
/// (the tunnel path). Errors bubble up to the UI — silently falling back
/// to a direct connection would be a routing surprise.
pub async fn http_get_via_socks(url: &str, socks_port: u16) -> Result<String, String> {
    http_get_inner(url.to_string(), Some(socks_port)).await
}

fn http_get_inner(url: String, socks: Option<u16>) -> Pin<Box<dyn Future<Output = Result<String, String>> + Send>> {
    Box::pin(async move {
        let mut current = url;
        for _ in 0..5 {
            let u = parse_url(&current)?;
            let stream = match socks {
                Some(p) => socks_dial(&u, p).await?,
                None => direct_dial(&u).await?,
            };
            let (status, headers, body) = send_and_read(stream, &u).await?;
            if (301..=308).contains(&status) {
                if let Some(loc) = header(&headers, "location") {
                    // absolute redirects pass through; "/" redirects re-attach
                    // scheme + host[:port]; anything else is too exotic
                    let scheme = if u.https { "https" } else { "http" };
                    let host_hdr = if (u.https && u.port != 443) || (!u.https && u.port != 80) {
                        format!("{}:{}", u.host, u.port)
                    } else {
                        u.host.clone()
                    };
                    if loc.starts_with("https://") || (loc.starts_with("http://") && !u.https) {
                        current = loc;
                        continue;
                    } else if loc.starts_with("http://") && u.https {
                        // never silently downgrade a subscription fetch to
                        // plaintext: the token in the URL would leak
                        return Err("refusing an https -> http redirect".into());
                    } else if loc.starts_with('/') {
                        current = format!("{}://{}{}", scheme, host_hdr, loc);
                        continue;
                    }
                }
            }
            if !(200..300).contains(&status) {
                return Err(format!("HTTP {} from {}", status, u.host));
            }
            // lossy: a sub with one stray byte must still import, not fail
            return Ok(String::from_utf8_lossy(&body).into_owned());
        }
        Err("too many redirects".into())
    })
}

fn header(headers: &[(String, String)], name: &str) -> Option<String> {
    headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(name))
        .map(|(_, v)| v.trim().to_string())
}

/// Plain TCP or TLS connect to the URL's host:port.
async fn direct_dial(u: &Url) -> Result<BoxStream, String> {
    let addr = crate::vpn::outbound::resolve(&u.host, u.port).await?;
    let tcp = tokio::time::timeout(CONNECT_TIMEOUT, tokio::net::TcpStream::connect(addr))
        .await
        .map_err(|_| format!("connect {}:{} timed out", u.host, u.port))?
        .map_err(|e| format!("connect: {}", e))?;
    let _ = tcp.set_nodelay(true);
    if u.https {
        let tls = tls_handshake(tcp, &u.host).await?;
        Ok(Box::new(tls))
    } else {
        Ok(Box::new(tcp))
    }
}

/// Dial through the local SOCKS5 inbound, then TLS if the URL is https.
async fn socks_dial(u: &Url, socks_port: u16) -> Result<BoxStream, String> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let mut s = tokio::time::timeout(CONNECT_TIMEOUT, tokio::net::TcpStream::connect(("127.0.0.1", socks_port)))
        .await
        .map_err(|_| "VPN inbound not reachable".to_string())?
        .map_err(|e| format!("vpn inbound: {}", e))?;
    // greeting (no-auth) + CONNECT by domain
    s.write_all(&[5, 1, 0]).await.map_err(|e| e.to_string())?;
    let mut r = [0u8; 2];
    s.read_exact(&mut r).await.map_err(|e| e.to_string())?;
    if r[1] != 0 {
        return Err("vpn inbound refused the connection".into());
    }
    if u.host.len() > 255 {
        return Err("host too long for SOCKS5".into());
    }
    let mut req = Vec::with_capacity(7 + u.host.len());
    req.extend_from_slice(&[5, 1, 0, 3, u.host.len() as u8]);
    req.extend_from_slice(u.host.as_bytes());
    req.extend_from_slice(&u.port.to_be_bytes());
    s.write_all(&req).await.map_err(|e| e.to_string())?;
    let mut head = [0u8; 4];
    s.read_exact(&mut head).await.map_err(|e| e.to_string())?;
    if head[1] != 0 {
        return Err("vpn inbound could not reach the host".into());
    }
    // skip the bound address (4/3/16 + port)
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
        _ => return Err("bad inbound reply".into()),
    }
    if u.https {
        let tls = tls_handshake(s, &u.host).await?;
        Ok(Box::new(tls))
    } else {
        Ok(Box::new(s))
    }
}

async fn tls_handshake(
    tcp: tokio::net::TcpStream,
    host: &str,
) -> Result<tokio_rustls::client::TlsStream<tokio::net::TcpStream>, String> {
    let mut roots = tokio_rustls::rustls::RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    let cfg = tokio_rustls::rustls::ClientConfig::builder()
        .with_root_certificates(roots)
        .with_no_client_auth();
    let name = tokio_rustls::rustls::pki_types::ServerName::try_from(host.to_string())
        .map_err(|_| format!("bad server name {:?}", host))?;
    let connector = tokio_rustls::TlsConnector::from(Arc::new(cfg));
    tokio::time::timeout(std::time::Duration::from_secs(10), connector.connect(name, tcp))
        .await
        .map_err(|_| "TLS handshake timeout".to_string())?
        .map_err(|e| format!("TLS: {}", e))
}

/// Send the GET, read status line + headers + full body.
async fn send_and_read(mut s: BoxStream, u: &Url) -> Result<(u16, Vec<(String, String)>, Vec<u8>), String> {
    use tokio::io::AsyncWriteExt;
    // the Host header must carry the port only when non-default
    let host_hdr = if (u.https && u.port != 443) || (!u.https && u.port != 80) {
        format!("{}:{}", u.host, u.port)
    } else {
        u.host.clone()
    };
    let req = format!(
        "GET {} HTTP/1.1\r\nHost: {}\r\nUser-Agent: JarBrowser/{}\r\nAccept: */*\r\nConnection: close\r\n\r\n",
        u.target, host_hdr, env!("CARGO_PKG_VERSION")
    );
    s.write_all(req.as_bytes()).await.map_err(|e| format!("send: {}", e))?;
    read_response(&mut s).await
}

/// Read one full HTTP response off a stream (status + headers + body).
/// Handles Content-Length, chunked and read-to-EOF. Public for tests.
pub async fn read_response<R: tokio::io::AsyncRead + Unpin>(
    s: &mut R,
) -> Result<(u16, Vec<(String, String)>, Vec<u8>), String> {
    // bounded exact read of `n` bytes with the body timeout
    macro_rules! read {
        ($n:expr) => {{
            let want = $n;
            match tokio::time::timeout(BODY_TIMEOUT, async {
                let mut b = vec![0u8; want];
                let mut got = 0;
                while got < want {
                    let r = tokio::io::AsyncReadExt::read(s, &mut b[got..]).await.map_err(|e| e.to_string())?;
                    if r == 0 {
                        return Err("connection closed mid-response".to_string());
                    }
                    got += r;
                }
                Ok(b)
            })
            .await
            {
                Err(_) => Err("read timed out".to_string()),
                Ok(inner) => inner,
            }
        }};
    }

    // ---- head: read until CRLFCRLF ----
    // The per-byte timeout alone is not a bound: a slow-loris peer that sends
    // one byte every few seconds would keep the task alive forever.
    let head_deadline = std::time::Instant::now() + BODY_TIMEOUT;
    let mut head: Vec<u8> = Vec::with_capacity(1024);
    loop {
        if std::time::Instant::now() > head_deadline {
            return Err("response head timed out".into());
        }
        let b = read!(1)?;
        head.extend_from_slice(&b);
        if head.len() > 64 * 1024 {
            return Err("response header too large".into());
        }
        if head.ends_with(b"\r\n\r\n") {
            break;
        }
    }
    let head_txt = String::from_utf8_lossy(&head).into_owned();
    let mut lines = head_txt.split("\r\n");
    let status_line = lines.next().unwrap_or("");
    let status: u16 = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| format!("bad status line \"{}\"", status_line.trim()))?;
    let headers: Vec<(String, String)> = lines
        .filter_map(|l| l.find(':').map(|i| (l[..i].trim().to_lowercase(), l[i + 1..].trim().to_string())))
        .collect();

    // ---- body ----
    let mut body = Vec::new();
    if header(&headers, "transfer-encoding").map(|v| v.to_ascii_lowercase().contains("chunked")).unwrap_or(false) {
        // dechunk: [size-hex]\r\n [data]\r\n ... 0\r\n\r\n
        loop {
            let mut line = Vec::new();
            loop {
                let b = read!(1)?;
                line.extend_from_slice(&b);
                if line.ends_with(b"\r\n") {
                    break;
                }
                if line.len() > 64 {
                    return Err("bad chunk header".into());
                }
            }
            let sz_txt = String::from_utf8_lossy(&line[..line.len() - 2]).into_owned();
            let sz = usize::from_str_radix(sz_txt.trim().split(';').next().unwrap_or("0"), 16)
                .map_err(|_| format!("bad chunk size \"{}\"", sz_txt.trim()))?;
            // cap BEFORE allocating: `read!(sz)` used to vec![0; sz] straight
            // from an attacker-controlled hex field (ffffffff = 4 GB, or a
            // capacity-overflow panic)
            if sz > MAX_BODY {
                return Err("chunk larger than the body cap".into());
            }
            if sz == 0 {
                // trailing CRLF (may include trailers) — best effort read
                let _ = read!(2);
                break;
            }
            let chunk = read!(sz)?;
            body.extend_from_slice(&chunk);
            let _ = read!(2); // chunk-terminating CRLF
            if body.len() > MAX_BODY {
                return Err("response body too large".into());
            }
        }
    } else if let Some(len) = header(&headers, "content-length").and_then(|v| v.parse::<usize>().ok()) {
        if len > MAX_BODY {
            return Err("response body too large".into());
        }
        if len > 0 {
            body = read!(len)?;
        }
    } else {
        // read to EOF (Connection: close is set on our requests)
        let deadline = std::time::Instant::now() + BODY_TIMEOUT;
        let mut buf = [0u8; 8192];
        loop {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            if left.is_zero() {
                return Err("body read timed out".into());
            }
            let n = match tokio::time::timeout(left, tokio::io::AsyncReadExt::read(s, &mut buf)).await {
                Err(_) => return Err("body read timed out".into()),
                Ok(Err(e)) => return Err(format!("body: {}", e)),
                Ok(Ok(0)) => break,
                Ok(Ok(n)) => n,
            };
            body.extend_from_slice(&buf[..n]);
            if body.len() > MAX_BODY {
                return Err("response body too large".into());
            }
        }
    }
    Ok((status, headers, body))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// canned responses through an in-memory duplex stream
    async fn resp(raw: &'static str) -> (u16, Vec<(String, String)>, Vec<u8>) {
        let (mut client, mut server) = tokio::io::duplex(64 * 1024);
        tokio::spawn(async move {
            use tokio::io::AsyncWriteExt;
            let _ = server.write_all(raw.as_bytes()).await;
        });
        read_response(&mut client).await.unwrap()
    }

    #[tokio::test]
    async fn parses_content_length_response() {
        let (_, h, b) = resp("HTTP/1.1 200 OK\r\nContent-Length: 5\r\nContent-Type: text/plain\r\n\r\nhello").await;
        assert_eq!(b, b"hello");
        assert_eq!(header(&h, "content-type").unwrap(), "text/plain");
    }

    #[tokio::test]
    async fn parses_chunked_response() {
        let (_, _, b) = resp("HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhello\r\n6\r\n world\r\n0\r\n\r\n").await;
        assert_eq!(b, b"hello world");
    }

    #[tokio::test]
    async fn parses_read_to_eof_response() {
        let (_, _, b) = resp("HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\n\r\nstreaming body").await;
        assert_eq!(b, b"streaming body");
    }

    #[tokio::test]
    async fn parses_redirect_status() {
        let (st, h, _) = resp("HTTP/1.1 302 Found\r\nLocation: /next\r\n\r\n").await;
        assert_eq!(st, 302);
        assert_eq!(header(&h, "location").unwrap(), "/next");
    }

    /// full client path against a REAL local server: dial, send GET, parse
    /// the response — no mocks between http_get and the kernel.
    #[tokio::test]
    async fn http_get_full_roundtrip_local_server() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        // server: read the request, assert it, answer with a sub-like body
        tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.unwrap();
            let mut req = Vec::new();
            let mut b = [0u8; 1];
            // read until end of headers
            while !req.ends_with(b"\r\n\r\n") {
                assert!(sock.read(&mut b).await.unwrap() > 0);
                req.extend_from_slice(&b);
            }
            let req_txt = String::from_utf8_lossy(&req).into_owned();
            assert!(req_txt.starts_with("GET /sub/xyz HTTP/1.1"), "got: {}", req_txt.lines().next().unwrap());
            assert!(req_txt.contains(&format!("Host: 127.0.0.1:{}", port)));
            assert!(req_txt.contains("Connection: close"));
            let body = "dmxlc3M6Ly91dWlkQGV4YW1wbGUuY29tOjQ0Mz9zZWN1cml0eT10bHMmdHlwZT13cyZwYXRoPS9hI1NydjEK";
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: {}\r\n\r\n{}",
                body.len(), body
            );
            sock.write_all(resp.as_bytes()).await.unwrap();
        });
        let body = http_get(&format!("http://127.0.0.1:{}/sub/xyz", port)).await.unwrap();
        assert_eq!(body, "dmxlc3M6Ly91dWlkQGV4YW1wbGUuY29tOjQ0Mz9zZWN1cml0eT10bHMmdHlwZT13cyZwYXRoPS9hI1NydjEK");
        // and it decodes as a real subscription line
        let lines = crate::vpn::subscription::parse_subscription(&body);
        assert_eq!(lines.len(), 1);
        assert!(lines[0].starts_with("vless://"));
    }

    #[tokio::test]
    async fn oversized_chunk_is_rejected_before_allocating() {
        let raw = "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\nffffffffffffffff\r\n";
        let (mut client, mut server) = tokio::io::duplex(4096);
        tokio::spawn(async move {
            use tokio::io::AsyncWriteExt;
            let _ = server.write_all(raw.as_bytes()).await;
        });
        let r = read_response(&mut client).await;
        assert!(r.is_err(), "a hostile chunk size must be refused");
    }

    #[test]
    fn url_parsing() {
        let u = parse_url("https://arc.example.com/sub/djMsMTkz").unwrap();
        assert!(u.https);
        assert_eq!(u.host, "arc.example.com");
        assert_eq!(u.port, 443);
        assert_eq!(u.target, "/sub/djMsMTkz");
        let u2 = parse_url("http://example.com:8080/q?x=1").unwrap();
        assert!(!u2.https);
        assert_eq!(u2.port, 8080);
        assert_eq!(u2.target, "/q?x=1");
        let u3 = parse_url("https://example.com").unwrap();
        assert_eq!(u3.target, "/");
        // a query with no path must survive (sub tokens live there)
        let u4 = parse_url("https://panel.example/sub?token=abc").unwrap();
        assert_eq!(u4.host, "panel.example");
        assert_eq!(u4.target, "/sub?token=abc");
        let u5 = parse_url("https://panel.example?token=abc").unwrap();
        assert_eq!(u5.target, "/?token=abc");
        assert!(parse_url("ftp://example.com").is_err());
        assert!(parse_url("example.com/no-scheme").is_err());
    }
}
