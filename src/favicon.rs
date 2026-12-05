//! Site favicons for the tab strip.
//!
//! The tab strip used to show the first letter of the host on a coloured
//! square. Real site logos read far better, so a finished navigation kicks
//! off a background fetch (through the local proxy, i.e. through the tunnel
//! when a VPN is up) and the answer is pushed into the chrome strip.
//!
//! Everything here is best-effort: a site without a usable icon simply keeps
//! its letter tile.

use std::collections::HashMap;
use std::sync::Mutex;

/// Icons larger than this are not favicons (and would bloat the strip).
const MAX_ICON: usize = 128 * 1024;
/// The HTML head we are willing to scan for `<link rel="icon">`.
const MAX_HTML: usize = 256 * 1024;

/// host -> Some(data URI) | None (tried, nothing usable). Process-wide: a
/// site keeps its icon across tabs, windows and navigations.
static CACHE: Mutex<Option<HashMap<String, Option<String>>>> = Mutex::new(None);

fn cache() -> std::sync::MutexGuard<'static, Option<HashMap<String, Option<String>>>> {
    CACHE.lock().unwrap_or_else(|e| e.into_inner())
}

/// What we already know about `host` (Some(Some(uri)) = have it).
pub fn cached(host: &str) -> Option<Option<String>> {
    cache().as_ref().and_then(|m| m.get(host).cloned())
}

fn store(host: &str, v: Option<String>) {
    let mut g = cache();
    let m = g.get_or_insert_with(HashMap::new);
    if m.len() > 512 {
        m.clear(); // bounded: a long session must not grow this forever
    }
    m.insert(host.to_string(), v);
}

/// Fetch (and cache) the favicon of `host`. `socks` is the local proxy port
/// (the same route the browser itself takes).
pub async fn fetch(host: &str, socks: Option<u16>) -> Option<String> {
    let host = host.trim();
    if host.is_empty() || host.contains(' ') || host.starts_with("about") {
        return None;
    }
    if let Some(hit) = cached(host) {
        return hit;
    }
    let found = fetch_uncached(host, socks).await;
    store(host, found.clone());
    found
}

async fn get(url: &str, socks: Option<u16>) -> Result<String, String> {
    match socks {
        Some(p) => crate::vpn::httpget::http_get_via_socks(url, p).await,
        None => crate::vpn::httpget::http_get(url).await,
    }
}

async fn fetch_uncached(host: &str, socks: Option<u16>) -> Option<String> {
    // 1. the page head usually names the icon explicitly
    let mut candidates: Vec<String> = Vec::new();
    if let Ok(html) = get(&format!("https://{}/", host), socks).await {
        if html.len() <= MAX_HTML {
            for href in icon_hrefs(&html) {
                candidates.push(resolve(&href, host));
            }
        }
    }
    // 2. the conventional location, always tried last
    candidates.push(format!("https://{}/favicon.ico", host));
    candidates.push(format!("http://{}/favicon.ico", host));

    for url in candidates.into_iter().take(5) {
        if let Ok(body) = get(&url, socks).await {
            if let Some(uri) = as_data_uri(body.as_bytes()) {
                return Some(uri);
            }
        }
    }
    None
}

/// every `href` of a `<link rel="…icon…">` tag, in document order
fn icon_hrefs(html: &str) -> Vec<String> {
    let lower = html.to_ascii_lowercase();
    let mut out = Vec::new();
    let mut at = 0usize;
    while let Some(i) = lower[at..].find("<link") {
        let start = at + i;
        let end = match lower[start..].find('>') {
            Some(e) => start + e,
            None => break,
        };
        let tag = &lower[start..end];
        at = end;
        // rel may be "icon", "shortcut icon", "apple-touch-icon"…
        let rel_ok = tag.contains("rel=") && tag.contains("icon");
        if !rel_ok {
            continue;
        }
        if let Some(h) = attr(&html[start..end], "href") {
            if !h.trim().is_empty() {
                out.push(h.trim().to_string());
            }
        }
    }
    out
}

/// value of `name="…"` inside a tag (double or single quotes, case-insensitive)
fn attr(tag: &str, name: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let key = format!("{}=", name);
    let i = lower.find(&key)? + key.len();
    let rest = &tag[i..];
    let q = rest.chars().next()?;
    if q == '"' || q == '\'' {
        let close = rest[1..].find(q)?;
        Some(rest[1..1 + close].to_string())
    } else {
        let end = rest.find(|c: char| c.is_whitespace() || c == '>').unwrap_or(rest.len());
        Some(rest[..end].to_string())
    }
}

/// relative href -> absolute URL on `host`
fn resolve(href: &str, host: &str) -> String {
    let h = href.trim();
    if h.starts_with("http://") || h.starts_with("https://") {
        return h.to_string();
    }
    if h.starts_with("//") {
        return format!("https:{}", h);
    }
    if h.starts_with('/') {
        return format!("https://{}{}", host, h);
    }
    format!("https://{}/{}", host, h)
}

/// `bytes` -> `data:` URI when they are a plausible icon, else None
pub fn as_data_uri(bytes: &[u8]) -> Option<String> {
    use base64::Engine as _;
    if bytes.len() < 8 || bytes.len() > MAX_ICON {
        return None;
    }
    let mime = if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        "image/png"
    } else if bytes.starts_with(b"\x00\x00\x01\x00") {
        "image/x-icon"
    } else if bytes.starts_with(b"GIF8") {
        "image/gif"
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        "image/jpeg"
    } else {
        // SVG is text; look for the root element inside the first 200 bytes
        let head = String::from_utf8_lossy(&bytes[..bytes.len().min(200)]).to_ascii_lowercase();
        if head.contains("<svg") || (head.starts_with("<?xml") && head.contains("svg")) {
            "image/svg+xml"
        } else {
            return None;
        }
    };
    Some(format!(
        "data:{};base64,{}",
        mime,
        base64::engine::general_purpose::STANDARD.encode(bytes)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_icon_links_in_any_order() {
        let html = r#"<html><head>
            <link rel="stylesheet" href="/a.css">
            <link href="/fav.png" rel="icon">
            <link rel='shortcut icon' href='/legacy.ico'>
            <link rel="apple-touch-icon" href="//cdn.example.com/apple.png">
            <link rel="icon" href="rel.png">
        </head><body></body></html>"#;
        let hrefs = icon_hrefs(html);
        assert_eq!(
            hrefs,
            vec!["/fav.png", "/legacy.ico", "//cdn.example.com/apple.png", "rel.png"]
        );
        assert_eq!(resolve("/fav.png", "example.com"), "https://example.com/fav.png");
        assert_eq!(resolve("//cdn.example.com/apple.png", "example.com"), "https://cdn.example.com/apple.png");
        assert_eq!(resolve("rel.png", "example.com"), "https://example.com/rel.png");
        assert_eq!(resolve("https://x.example/i.png", "example.com"), "https://x.example/i.png");
    }

    #[test]
    fn recognizes_icon_magic_bytes() {
        let png = b"\x89PNG\r\n\x1a\n______________________________";
        assert!(as_data_uri(png).unwrap().starts_with("data:image/png;base64,"));
        let ico = b"\x00\x00\x01\x00______________________________";
        assert!(as_data_uri(ico).unwrap().starts_with("data:image/x-icon;base64,"));
        let svg = b"<svg xmlns='http://www.w3.org/2000/svg'></svg>";
        assert!(as_data_uri(svg).unwrap().starts_with("data:image/svg+xml;base64,"));
        // an HTML error page is not an icon
        assert!(as_data_uri(b"<!doctype html><html><body>404 not found</body></html>").is_none());
        // too small / too big
        assert!(as_data_uri(b"1234567").is_none());
        assert!(as_data_uri(&vec![0u8; MAX_ICON + 1]).is_none());
    }

    #[test]
    fn cache_roundtrips() {
        assert!(cached("nope.example").is_none());
        store("nope.example", Some("data:image/png;base64,AA".into()));
        assert_eq!(cached("nope.example"), Some(Some("data:image/png;base64,AA".into())));
    }
}
