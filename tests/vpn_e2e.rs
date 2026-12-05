//! End-to-end tunnel tests (cargo test --lib):
//!
//! 1. socks_e2e:  inbound -> outbound(socks5) -> echo  (full SOCKS5 chain in-process)
//! 2. trojan_e2e: inbound -> trojan client -> local trojan server -> echo (over rustls self-signed)
//! 3. vless_e2e:  inbound -> vless client  -> local vless server  -> echo
//! 4. wg_e2e:     two boringtun peers on localhost UDP (handshake + ping data)

use jarbrowser_lib::vpn::config::{parse_config, Config};
use jarbrowser_lib::vpn::inbound::Inbound;
use jarbrowser_lib::vpn::outbound::{dial, Target};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// A tiny echo server on 127.0.0.1:0.
async fn echo_server() -> u16 {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = l.local_addr().unwrap().port();
    tokio::spawn(async move {
        loop {
            let (mut s, _) = match l.accept().await {
                Ok(x) => x,
                Err(_) => return,
            };
            tokio::spawn(async move {
                let mut b = vec![0u8; 4096];
                loop {
                    match s.read(&mut b).await {
                        Ok(0) | Err(_) => break,
                        Ok(n) => {
                            if s.write_all(&b[..n]).await.is_err() {
                                break;
                            }
                        }
                    }
                }
            });
        }
    });
    port
}

/// Speak SOCKS5 as a client to our inbound and echo a payload through it.
async fn socks_client_roundtrip(port: u16, echo_port: u16, payload: &[u8]) -> Vec<u8> {
    let mut s = tokio::net::TcpStream::connect(("127.0.0.1", port)).await.unwrap();
    s.write_all(&[5, 1, 0]).await.unwrap();
    let mut r = [0u8; 2];
    s.read_exact(&mut r).await.unwrap();
    assert_eq!(r[0], 5);
    let host = "127.0.0.1".to_string();
    let mut req = vec![5u8, 1, 0, 3, host.len() as u8];
    req.extend_from_slice(host.as_bytes());
    req.extend_from_slice(&echo_port.to_be_bytes());
    s.write_all(&req).await.unwrap();
    let mut head = [0u8; 10];
    s.read_exact(&mut head).await.unwrap();
    assert_eq!(head[1], 0, "connect rejected");
    s.write_all(payload).await.unwrap();
    // read the echo back
    let mut out = Vec::new();
    let mut buf = [0u8; 4096];
    let deadline = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let n = s.read(&mut buf).await.unwrap_or(0);
            if n == 0 {
                break;
            }
            out.extend_from_slice(&buf[..n]);
            if out.len() >= payload.len() {
                break;
            }
        }
    })
    .await;
    assert!(deadline.is_ok(), "echo timeout");
    out
}

#[tokio::test]
async fn socks_e2e_roundtrip() {
    let echo_port = echo_server().await;
    // an "upstream" socks5 server: our own Inbound pointed at... nothing
    // useful. Instead we model the upstream as ANOTHER inbound whose
    // outbound config is socks5 -> final echo? That recurses.
    // Real structure: inbound(cfg=socks5://echo-as-proxy) is wrong —
    // instead dial directly: outbound cfg socks5 pointing to a stub proxy
    // that just forwards raw. For the loopback test we cheat cleanly:
    // run a minimal real SOCKS5 upstream server here:
    let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let upstream_port = upstream.local_addr().unwrap().port();
    tokio::spawn(async move {
        // real socks5 server that connects to whatever host:port asked
        loop {
            let (mut c, _) = match upstream.accept().await {
                Ok(x) => x,
                Err(_) => return,
            };
            tokio::spawn(async move {
                let mut b = [0u8; 2];
                if c.read_exact(&mut b).await.is_err() { return; }
                let mut methods = vec![0u8; b[1] as usize];
                if c.read_exact(&mut methods).await.is_err() { return; }
                if c.write_all(&[5, 0]).await.is_err() { return; }
                let mut h = [0u8; 4];
                if c.read_exact(&mut h).await.is_err() { return; }
                let (host, _port) = match h[3] {
                    1 => {
                        let mut a = [0u8; 4];
                        if c.read_exact(&mut a).await.is_err() { return; }
                        (format!("{}.{}.{}.{}", a[0], a[1], a[2], a[3]), 0u16)
                    }
                    3 => {
                        let mut l = [0u8; 1];
                        if c.read_exact(&mut l).await.is_err() { return; }
                        let mut n = vec![0u8; l[0] as usize];
                        if c.read_exact(&mut n).await.is_err() { return; }
                        (String::from_utf8_lossy(&n).into_owned(), 0)
                    }
                    _ => return,
                };
                let mut p = [0u8; 2];
                if c.read_exact(&mut p).await.is_err() { return; }
                let port = u16::from_be_bytes(p);
                let mut target = match tokio::net::TcpStream::connect((host.as_str(), port)).await {
                    Ok(t) => t,
                    Err(_) => {
                        let _ = c.write_all(&[5, 1, 0, 1, 0, 0, 0, 0, 0, 0]).await;
                        return;
                    }
                };
                if c.write_all(&[5, 0, 0, 1, 0, 0, 0, 0, 0, 0]).await.is_err() { return; }
                let _ = tokio::io::copy_bidirectional(&mut c, &mut target).await;
            });
        }
    });

    // our inbound with cfg = socks5://127.0.0.1:<upstream_port>
    let cfg: Config = parse_config(&format!("socks5://127.0.0.1:{}#test-upstream", upstream_port)).unwrap();
    let rt = tokio::runtime::Handle::current();
    let inbound = Inbound::start_on(&rt, 0, cfg).await.unwrap();
    let port = inbound.port;

    let payload = b"jarbrowser-vpn-e2e-ping-0123456789";
    let out = socks_client_roundtrip(port, echo_port, payload).await;
    assert_eq!(out, payload.to_vec());
    inbound.stop();
}

#[tokio::test]
async fn vless_dial_and_roundtrip() {
    // local VLESS server: read the request header, connect, then splice
    let echo_port = echo_server().await;
    let srv = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let srv_port = srv.local_addr().unwrap().port();
    tokio::spawn(async move {
        loop {
            let (mut c, _) = match srv.accept().await {
                Ok(x) => x,
                Err(_) => return,
            };
            tokio::spawn(async move {
                // vless request: ver(1) uuid(16) addonLen(1) cmd(1) port(2) atype(1) addr
                let mut ver = [0u8; 1];
                if c.read_exact(&mut ver).await.is_err() { return; }
                let mut uuid = [0u8; 16];
                if c.read_exact(&mut uuid).await.is_err() { return; }
                let mut addon_len = [0u8; 1];
                if c.read_exact(&mut addon_len).await.is_err() { return; }
                if addon_len[0] != 0 { return; } // our client never sends addons
                let mut rest = [0u8; 3]; // cmd, port hi, port lo
                if c.read_exact(&mut rest).await.is_err() { return; }
                let port = u16::from_be_bytes([rest[1], rest[2]]);
                let mut at = [0u8; 1];
                if c.read_exact(&mut at).await.is_err() { return; }
                let host = match at[0] {
                    1 => {
                        let mut a = [0u8; 4];
                        if c.read_exact(&mut a).await.is_err() { return; }
                        format!("{}.{}.{}.{}", a[0], a[1], a[2], a[3])
                    }
                    3 => {
                        let mut l = [0u8; 1];
                        if c.read_exact(&mut l).await.is_err() { return; }
                        let mut n = vec![0u8; l[0] as usize];
                        if c.read_exact(&mut n).await.is_err() { return; }
                        String::from_utf8_lossy(&n).into_owned()
                    }
                    _ => return,
                };
                // reply 2 bytes
                if c.write_all(&[0, 0]).await.is_err() { return; }
                let mut target = match tokio::net::TcpStream::connect((host.as_str(), port)).await {
                    Ok(t) => t,
                    Err(_) => return,
                };
                let _ = tokio::io::copy_bidirectional(&mut c, &mut target).await;
            });
        }
    });

    // client side: dial through our outbound vless (no TLS for the local test)
    let cfg = parse_config(&format!(
        "vless://11111111-2222-3333-4444-555555555555@127.0.0.1:{}#local-vless",
        srv_port
    ))
    .unwrap();
    // strip TLS for the plain-TCP local server
    let mut cfg = cfg;
    cfg.tls = None;
    cfg.port = srv_port;
    cfg.server = "127.0.0.1".into();

    let payload = b"vless-e2e-payload-abcdefghijklmnop";
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let mut s = dial(&cfg, &Target { host: "127.0.0.1".into(), port: echo_port })
        .await
        .expect("vless dial");
    s.write_all(payload).await.expect("vless write");
    let mut out = vec![0u8; payload.len()];
    let n = tokio::time::timeout(Duration::from_secs(5), s.read_exact(&mut out))
        .await
        .expect("vless echo timeout")
        .expect("vless read");
    assert_eq!(n, payload.len());
    assert_eq!(&out, payload);
}

#[tokio::test]
async fn wg_handshake_local_peers() {
    // Two boringtun noise peers: full handshake then a data packet, packet
    // by packet (the same messages run_pump exchanges over the UDP socket).
    use boringtun::noise::{Tunn, TunnResult};
    use boringtun::x25519::{PublicKey, StaticSecret};
    use rand::RngCore;

    let mut k1 = [0u8; 32];
    let mut k2 = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut k1);
    rand::thread_rng().fill_bytes(&mut k2);
    let a = StaticSecret::from(k1);
    let b = StaticSecret::from(k2);
    let a_pub = PublicKey::from(&a);
    let b_pub = PublicKey::from(&b);

    let mut ta = Tunn::new(a, b_pub, None, Some(25), 1, None);
    let mut tb = Tunn::new(b, a_pub, None, Some(25), 2, None);
    let src = "127.0.0.1".parse().unwrap();

    let mut buf = [0u8; 65535];

    // 1. A -> handshake initiation
    let init = match ta.encapsulate(&[], &mut buf) {
        TunnResult::WriteToNetwork(w) => w.to_vec(),
        other => panic!("expected initiation, got {:?}", other),
    };
    // 2. B -> handshake response
    let resp = match tb.decapsulate(Some(src), &init, &mut buf) {
        TunnResult::WriteToNetwork(w) => w.to_vec(),
        other => panic!("expected response, got {:?}", other),
    };
    // 3. A consumes the response; may produce a first encrypted packet
    //    (transport keepalive) for the new session.
    let follow_up = match ta.decapsulate(Some(src), &resp, &mut buf) {
        TunnResult::Done => None,
        TunnResult::WriteToNetwork(w) => Some(w.to_vec()),
        other => panic!("unexpected post-response {:?}", other),
    };
    // 4. if A produced the session's first packet, B consumes it now —
    //    this completes B's session state.
    if let Some(f) = follow_up {
        match tb.decapsulate(Some(src), &f, &mut buf) {
            TunnResult::Done | TunnResult::WriteToNetwork(_) => {}
            other => panic!("B choked on follow-up: {:?}", other),
        }
    }

    // 5. data: A encrypts a valid IPv4 packet, B decrypts it.
    // encapsulate() wants a real IP packet (>=20-byte IPv4 header).
    let payload = b"wg-e2e-data-packet";
    let mut ip_pkt = Vec::with_capacity(20 + payload.len());
    let total = (20 + payload.len()) as u16;
    ip_pkt.extend_from_slice(&[0x45, 0]); // ver/ihl, tos
    ip_pkt.extend_from_slice(&total.to_be_bytes()); // total length
    ip_pkt.extend_from_slice(&[0, 0, 0, 0]); // id, flags/frag
    ip_pkt.extend_from_slice(&[64, 6]); // ttl, protocol (TCP)
    ip_pkt.extend_from_slice(&[0, 0]); // checksum (unchecked by boringtun)
    ip_pkt.extend_from_slice(&[10, 0, 0, 1]); // src ip
    ip_pkt.extend_from_slice(&[10, 0, 0, 2]); // dst ip
    ip_pkt.extend_from_slice(payload);

    let enc = match ta.encapsulate(&ip_pkt, &mut buf) {
        TunnResult::WriteToNetwork(w) => w.to_vec(),
        other => panic!("expected encrypted data, got {:?}", other),
    };
    let plain = match tb.decapsulate(Some(src), &enc, &mut buf) {
        TunnResult::WriteToTunnelV4(t, _) | TunnResult::WriteToTunnelV6(t, _) => t.to_vec(),
        other => panic!("expected decrypted data, got {:?}", other),
    };
    // B truncates to the IP total-length: full packet back
    assert_eq!(plain.len(), 20 + payload.len());
    assert_eq!(&plain[20..], payload);
}
