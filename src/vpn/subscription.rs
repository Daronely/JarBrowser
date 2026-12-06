//! Subscription import: fetch a sub URL, get a wall of base64 (or plain
//! lines), and turn it into saved VPN configs.
//!
//! Real-world subscription bodies come in two shapes:
//! 1. base64 of newline-separated `vless://…` / `trojan://…` / `vmess://…`
//!    / `ss://…` links (the overwhelmingly common one), or
//! 2. the plain links themselves, one per line.
//!
//! We keep every line our parser understands and count the rest (ss://,
//! hysteria://, grpc links, …) as skipped so the UI can report honestly.

use base64::Engine;

/// Lines from a subscription body that might be configs, in body order.
/// Supports both the base64-encoded and the plain-text flavor.
pub fn parse_subscription(body: &str) -> Vec<String> {
    // a UTF-8 BOM (some panels prepend one) made the base64 sniffer bail and
    // the whole sub import zero configs
    let trimmed = body.trim_start_matches('\u{feff}').trim();
    let text = match decode_sub_b64(trimmed) {
        Some(t) => t,
        None => trimmed.to_string(),
    };
    // a whole-body WireGuard conf (some panels serve exactly one): keep it
    // as a single config, not per-line crumbs. Matched case-INsensitively,
    // like the config sniffer: a panel serving "[interface]" / "privatekey"
    // used to import "0 configs, 0 skipped" with no reason at all.
    let lower = text.to_ascii_lowercase();
    if lower.contains("[interface]") && lower.contains("privatekey") {
        return vec![text.trim().to_string()];
    }
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .filter(|l| {
            l.starts_with("vless://")
                || l.starts_with("trojan://")
                || l.starts_with("vmess://")
                || l.starts_with("socks5://")
                || l.starts_with("socks://")
        })
        .map(str::to_string)
        .collect()
}

/// If `s` looks like a base64-encoded sub (no scheme marker inside, base64
/// alphabet, decodes to UTF-8 containing "://"), return the decoded text.
fn decode_sub_b64(s: &str) -> Option<String> {
    // plain link lists carry the markers verbatim
    if s.contains("://") || s.contains("[Interface]") {
        return None;
    }
    // strip whitespace (some panels wrap lines) and normalize alphabets
    let compact: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    if compact.is_empty() {
        return None;
    }
    let mut norm = compact.replace('-', "+").replace('_', "/");
    while !norm.len().is_multiple_of(4) {
        norm.push('=');
    }
    // reject anything outside the base64 alphabet
    if !norm.bytes().all(|b| {
        b.is_ascii_alphanumeric() || b == b'+' || b == b'/' || b == b'='
    }) {
        return None;
    }
    let dec = base64::engine::general_purpose::STANDARD
        .decode(norm.as_bytes())
        .ok()?;
    let txt = String::from_utf8(dec).ok()?;
    // sanity: a real sub decodes to links
    if txt.contains("://") || txt.contains("[Interface]") {
        Some(txt)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn b64(s: &str) -> String {
        base64::engine::general_purpose::STANDARD.encode(s.as_bytes())
    }

    const LINKS: &str = "vless://uuid@one.example.com:443?security=tls&type=ws&path=/a#Srv1
trojan://pw@two.example.com:443?sni=two.example.com#Srv2
ss://bm90LXJlYWx AMp@three.example.com:8388#Shadow
hysteria://four.example.com:443?auth=xyz#Hysteria1
vmess://eyJ2IjoiMiIsInBzIjoiRml2ZSIsImFkZCI6ImZpdmUuZXhhbXBsZS5jb20iLCJwb3J0IjoiNDQzIiwiaWQiOiJiODMxMzgxZC02MzI0LTRkNTMtYWQ0Zi04Y2RhNDhiMzA4MTEiLCJhaWQiOiIwIiwibmV0IjoidGNwIiwidGxzIjoidGxzIn0=";

    #[test]
    fn decodes_base64_subscription() {
        let body = b64(LINKS);
        let lines = parse_subscription(&body);
        assert_eq!(lines.len(), 3, "ss:// and hysteria:// are skipped");
        assert!(lines[0].starts_with("vless://"));
        assert!(lines[1].starts_with("trojan://"));
        assert!(lines[2].starts_with("vmess://"));
    }

    #[test]
    fn plain_text_subscription() {
        let lines = parse_subscription(LINKS);
        assert_eq!(lines.len(), 3);
        // whitespace and CRLF tolerated
        let crlf = LINKS.replace('\n', "\r\n");
        assert_eq!(parse_subscription(&crlf).len(), 3);
    }

    #[test]
    fn url_safe_base64_alphabet_works() {
        // some panels emit url-safe base64
        let body = b64(LINKS).replace('+', "-").replace('/', "_").replace('=', "");
        let lines = parse_subscription(&body);
        assert_eq!(lines.len(), 3);
    }

    #[test]
    fn bom_prefixed_body_still_imports() {
        let body = format!("\u{feff}{}", b64(LINKS));
        assert_eq!(parse_subscription(&body).len(), 3);
    }

    #[test]
    fn garbage_yields_nothing() {
        assert!(parse_subscription("").is_empty());
        assert!(parse_subscription("just some words, no links here").is_empty());
        assert!(parse_subscription(&b64("just some words, no links here")).is_empty());
    }

    #[test]
    fn whole_body_wireguard_conf_is_one_config() {
        let wg = "[Interface]\nPrivateKey = yAnz5NF+lVGwA4xi9Lxk25NUCS3P8VoQApuYtBCUrm0=\nAddress = 10.0.0.2/24\n\n[Peer]\nPublicKey = xTIBA5rboUvnH4htodjb6e63nStlLPQ2Lxjmdvhe6bQ=\nEndpoint = 203.0.113.1:51820\nAllowedIPs = 0.0.0.0/0";
        let lines = parse_subscription(wg);
        assert_eq!(lines.len(), 1);
        assert!(lines[0].contains("[Interface]"));
        // and the base64 flavor of the same
        let lines2 = parse_subscription(&b64(wg));
        assert_eq!(lines2.len(), 1);
        assert!(lines2[0].contains("[Interface]"));
        // a panel that lower-cases the section and key names: the body must
        // still be kept whole (it used to import "0 configs, 0 skipped")
        let lower = wg.to_ascii_lowercase();
        let lines3 = parse_subscription(&lower);
        assert_eq!(lines3.len(), 1);
        assert!(lines3[0].contains("[interface]"));
    }
}
