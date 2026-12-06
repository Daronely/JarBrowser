//! WireGuard engine: boringtun noise sessions over UDP, smoltcp for the
//! virtual interface (TCP through the tunnel), userspace — no root needed.
//!
//! One pump thread owns: the UDP socket, the Tunn (crypto), and the
//! smoltcp Interface with a single TCP socket. The async `WgStream`
//! exchanges data with the pump through queues + wakers, implementing
//! tokio's AsyncRead/AsyncWrite.

use crate::vpn::config::{Config, WgConf};
use crate::vpn::outbound::{DialError, Target, VpnStream};
use std::collections::VecDeque;
use std::io;
use std::net::{IpAddr, SocketAddr};
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker};
use std::time::{Duration, Instant};

use smoltcp::iface::{Config as IfaceCfg, Interface, SocketSet};
use smoltcp::phy::{Device, DeviceCapabilities, Medium, RxToken, TxToken};
use smoltcp::socket::tcp::SocketBuffer;
use smoltcp::time::Instant as SmolInstant;
use smoltcp::wire::{EthernetAddress, HardwareAddress, IpAddress, IpCidr, Ipv4Address};

const TUN_MTU: usize = 1400;

// ------------------------------------------------------------ device queues

/// Plaintext IP frames crossing between smoltcp and the crypto engine.
struct DeviceQueue {
    to_crypto: Mutex<VecDeque<Vec<u8>>>,
    to_iface: Mutex<VecDeque<Vec<u8>>>,
    iface_waker: Mutex<Option<Waker>>,
    mtu: usize,
}

impl DeviceQueue {
    fn new(mtu: usize) -> Arc<Self> {
        Arc::new(Self {
            to_crypto: Mutex::new(VecDeque::new()),
            to_iface: Mutex::new(VecDeque::new()),
            iface_waker: Mutex::new(None),
            mtu,
        })
    }
    fn pop_iface(&self) -> Option<Vec<u8>> {
        self.to_iface.lock().unwrap().pop_front()
    }
    fn push_iface(&self, p: Vec<u8>) {
        self.to_iface.lock().unwrap().push_back(p);
        if let Some(w) = self.iface_waker.lock().unwrap().take() {
            w.wake();
        }
    }
    fn pop_crypto(&self) -> Option<Vec<u8>> {
        self.to_crypto.lock().unwrap().pop_front()
    }
}

/// smoltcp Device backed by the queues.
struct QueueDevice {
    q: Arc<DeviceQueue>,
}

impl Device for QueueDevice {
    type RxToken<'a> = QdRx;
    type TxToken<'a> = QdTx;

    fn capabilities(&self) -> DeviceCapabilities {
        let mut c = DeviceCapabilities::default();
        c.medium = Medium::Ip;
        c.max_transmission_unit = self.q.mtu;
        c
    }

    fn receive(&mut self, _ts: SmolInstant) -> Option<(Self::RxToken<'_>, Self::TxToken<'_>)> {
        let pkt = self.q.pop_iface()?;
        Some((QdRx { pkt }, QdTx { q: self.q.clone() }))
    }

    fn transmit(&mut self, _ts: SmolInstant) -> Option<Self::TxToken<'_>> {
        Some(QdTx { q: self.q.clone() })
    }
}

struct QdRx {
    pkt: Vec<u8>,
}
impl RxToken for QdRx {
    fn consume<R, F>(self, f: F) -> R
    where
        F: FnOnce(&[u8]) -> R,
    {
        f(&self.pkt)
    }
}

struct QdTx {
    q: Arc<DeviceQueue>,
}
impl TxToken for QdTx {
    fn consume<R, F>(self, len: usize, f: F) -> R
    where
        F: FnOnce(&mut [u8]) -> R,
    {
        let mut buf = vec![0u8; len];
        let r = f(&mut buf);
        self.q.to_crypto.lock().unwrap().push_back(buf);
        r
    }
}

// ------------------------------------------------------------ the session

/// Async TCP stream through the tunnel. Data flows via queues to the pump.
pub struct WgStream {
    inner: Arc<Shared>,
}

/// Cap for the browser->tunnel queue. `poll_write` used to accept every byte
/// into an unbounded VecDeque, so a slow peer grew it without limit.
const UP_CAP: usize = 256 * 1024;
/// Cap for the tunnel->browser queue. The pump drains smoltcp's receive
/// buffer on every iteration whether or not the browser is reading, so a
/// stalled tab used to grow `down` until the machine ran out of memory.
const DOWN_CAP: usize = 512 * 1024;

struct Shared {
    /// browser -> pump (plaintext app bytes)
    up: Mutex<VecDeque<Vec<u8>>>,
    /// pump -> browser (plaintext app bytes)
    down: Mutex<VecDeque<Vec<u8>>>,
    down_waker: Mutex<Option<Waker>>,
    up_waker: Mutex<Option<Waker>>,
    /// both directions are done (EOF for the reader, error for the writer)
    closed: AtomicBool,
    /// the writer half was shut down (FIN) — the read side must keep working
    /// until the peer actually closes, otherwise a half-close killed the
    /// response direction mid-download
    write_closed: AtomicBool,
    /// connect error, if any
    error: Mutex<String>,
}

impl Shared {
    fn wake_down(&self) {
        if let Some(w) = self.down_waker.lock().unwrap().take() {
            w.wake();
        }
    }
    fn wake_up(&self) {
        if let Some(w) = self.up_waker.lock().unwrap().take() {
            w.wake();
        }
    }
    fn up_queued(&self) -> usize {
        self.up.lock().unwrap().iter().map(|v| v.len()).sum()
    }
    fn down_queued(&self) -> usize {
        self.down.lock().unwrap().iter().map(|v| v.len()).sum()
    }
}

impl tokio::io::AsyncRead for WgStream {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut tokio::io::ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let s = &*self.inner;
        loop {
            {
                let mut q = s.down.lock().unwrap();
                if let Some(front) = q.front() {
                    let n = front.len().min(buf.remaining());
                    buf.put_slice(&front[..n]);
                    if n == front.len() {
                        q.pop_front();
                    } else {
                        let rest = front[n..].to_vec();
                        q.pop_front();
                        q.push_front(rest);
                    }
                    return Poll::Ready(Ok(()));
                }
            }
            if s.closed.load(Ordering::Relaxed) {
                return Poll::Ready(Ok(())); // EOF
            }
            // register the waker, then re-check: data that arrived in the
            // window (before the waker was stored) must be DELIVERED. Falling
            // through to Ready with an empty buffer reported a spurious EOF
            // and tore the connection down mid-download.
            *s.down_waker.lock().unwrap() = Some(cx.waker().clone());
            if s.down.lock().unwrap().is_empty() && !s.closed.load(Ordering::Relaxed) {
                return Poll::Pending;
            }
            s.down_waker.lock().unwrap().take();
            // something changed — loop and deliver it (or the EOF)
        }
    }
}

impl tokio::io::AsyncWrite for WgStream {
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        let s = &*self.inner;
        if s.closed.load(Ordering::Relaxed) || s.write_closed.load(Ordering::Relaxed) {
            return Poll::Ready(Err(io::Error::new(io::ErrorKind::BrokenPipe, "tunnel closed")));
        }
        let mut q = s.up.lock().unwrap();
        let queued: usize = q.iter().map(|v| v.len()).sum();
        if queued > 0 && queued + buf.len() > UP_CAP {
            // backpressure: wait until the pump drained the queue
            drop(q);
            *s.up_waker.lock().unwrap() = Some(cx.waker().clone());
            if s.up_queued() > UP_CAP / 2 {
                return Poll::Pending;
            }
            s.up_waker.lock().unwrap().take();
            q = s.up.lock().unwrap();
        }
        q.push_back(buf.to_vec());
        drop(q);
        Poll::Ready(Ok(buf.len()))
    }
    fn poll_flush(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(Ok(()))
    }
    fn poll_shutdown(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        // only the WRITE half: the read side must keep delivering until the
        // peer closes (copy_bidirectional shuts down one direction at a time)
        self.inner.write_closed.store(true, Ordering::Relaxed);
        self.inner.wake_up();
        Poll::Ready(Ok(()))
    }
}

impl Drop for WgStream {
    fn drop(&mut self) {
        // the pump thread must not outlive the stream: without this every WG
        // connection leaked a thread + UDP socket spinning at ~333 wakeups/s
        self.inner.closed.store(true, Ordering::Relaxed);
        self.inner.wake_down();
        self.inner.wake_up();
    }
}

/// Dial a TCP connection through the WG tunnel.
pub async fn dial(cfg: &Config, target: &Target) -> Result<VpnStream, DialError> {
    let wg = cfg.wg.as_ref().ok_or("wg config missing")?;
    let shared = Arc::new(Shared {
        up: Mutex::new(VecDeque::new()),
        down: Mutex::new(VecDeque::new()),
        down_waker: Mutex::new(None),
        up_waker: Mutex::new(None),
        closed: AtomicBool::new(false),
        write_closed: AtomicBool::new(false),
        error: Mutex::new(String::new()),
    });
    let q = DeviceQueue::new(TUN_MTU);
    let wg2 = wg.clone();
    let shared2 = shared.clone();
    let target2 = target.clone();
    std::thread::Builder::new()
        .name("jarb-wg".into())
        .spawn(move || run_pump(q, wg2, target2, shared2))
        .map_err(|e| format!("spawn wg pump: {}", e))?;

    // wait for the pump to signal connect/error via a status frame in `down`
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        {
            let mut d = shared.down.lock().unwrap();
            if let Some(f) = d.pop_front() {
                match f.first() {
                    Some(&0xC2) => {
                        let sh = shared.clone();
                        return Ok(Box::new(WgStream { inner: sh }));
                    }
                    Some(&0xC3) => return Err(String::from_utf8_lossy(&f[1..]).into_owned()),
                    _ => {
                        d.push_front(f);
                    }
                }
            }
        }
        if !shared.error.lock().unwrap().is_empty() {
            return Err(shared.error.lock().unwrap().clone());
        }
        if shared.closed.load(Ordering::Relaxed) {
            return Err("tunnel closed before connect".into());
        }
        if Instant::now() > deadline {
            // tell the pump to stop — otherwise the thread kept running
            shared.closed.store(true, Ordering::Relaxed);
            shared.wake_down();
            return Err("tunnel connect timeout".into());
        }
        // async sleep: `std::thread::sleep` here blocked one of the two VPN
        // runtime workers for up to 10s, freezing every other tunnel
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
}

/// The pump: UDP <-> Tunn <-> queues <-> smoltcp, plus our TCP socket.
fn run_pump(q: Arc<DeviceQueue>, wg: WgConf, target: Target, shared: Arc<Shared>) {
    use boringtun::noise::{Tunn, TunnResult};

    // non-blocking UDP socket for the WG transport
    let sock = match std::net::UdpSocket::bind("0.0.0.0:0") {
        Ok(s) => s,
        Err(e) => {
            *shared.error.lock().unwrap() = format!("udp bind: {}", e);
            shared.closed.store(true, Ordering::Relaxed);
            shared.wake_down();
            return;
        }
    };
    if let Err(e) = sock.set_nonblocking(true) {
        *shared.error.lock().unwrap() = format!("udp nonblock: {}", e);
        shared.closed.store(true, Ordering::Relaxed);
        shared.wake_down();
        return;
    }
    // resolve the endpoint HERE (pump thread), never in parse_config: the
    // config's endpoint may be a hostname and parsing happens on the UI thread
    let endpoint: SocketAddr = match resolve_host_sync(&wg.endpoint) {
        Some(ip) => SocketAddr::new(ip, wg.endpoint.rsplit_once(':').and_then(|(_, p)| p.parse().ok()).unwrap_or(51820)),
        None => {
            *shared.error.lock().unwrap() = format!("cannot resolve WireGuard endpoint {}", wg.endpoint);
            shared.closed.store(true, Ordering::Relaxed);
            shared.wake_down();
            return;
        }
    };

    // static keys
    let static_private = boringtun::x25519::StaticSecret::from(wg.private_key);
    let peer_static_public = boringtun::x25519::PublicKey::from(wg.peer_pubkey);
    let mut tunn = Tunn::new(
        static_private,
        peer_static_public,
        wg.preshared_key,
        // 0 = "PersistentKeepalive = 0" in the conf: disabled. Passing
        // Some(0) to boringtun would ask for a keepalive every 0 seconds.
        if wg.keepalive == 0 { None } else { Some(wg.keepalive) },
        0,
        None,
    );

    // smoltcp iface over the queue device
    let mut device = QueueDevice { q: q.clone() };
    let iface_cfg = IfaceCfg::new(HardwareAddress::Ethernet(EthernetAddress([0x02, 0, 0, 0, 0, 0x01])));
    let mut iface = Interface::new(iface_cfg, &mut device, SmolInstant::from_millis(0));
    let our_oct = wg.address.octets();
    let our_ip = IpCidr::new(
        IpAddress::Ipv4(Ipv4Address::new(our_oct[0], our_oct[1], our_oct[2], our_oct[3])),
        32,
    );
    iface.update_ip_addrs(|addrs| {
        let _ = addrs.push(our_ip);
    });
    // a route for everything so smoltcp knows where to send
    let _ = iface.routes_mut().add_default_ipv4_route(Ipv4Address::new(our_oct[0], our_oct[1], our_oct[2], 1));

    let mut sockets = SocketSet::new(vec![]);
    // TCP socket toward the target — SYN_SENT via connect()
    let tcp_socket = smoltcp::socket::tcp::Socket::new(
        SocketBuffer::new(vec![0u8; 4096]),
        SocketBuffer::new(vec![0u8; 4096]),
    );
    let handle = sockets.add(tcp_socket);

    // resolve the target host (DNS goes out-of-tunnel for the first connect;
    // the browser normally gives us IPs or names both fine)
    let ip = match resolve_host_sync(&target.host) {
        Some(ip) => ip,
        None => {
            // the old fallback silently connected to 127.0.0.1 inside the
            // tunnel, which looks like a working tunnel serving nothing
            *shared.error.lock().unwrap() = format!("cannot resolve {}", target.host);
            shared.closed.store(true, Ordering::Relaxed);
            shared.wake_down();
            return;
        }
    };
    {
        let cx = iface.context();
        let s = sockets.get_mut::<smoltcp::socket::tcp::Socket>(handle);
        if let Err(e) = s.connect(
            cx,
            (IpAddress::from(ip), target.port),
            smoltcp::wire::IpListenEndpoint {
                addr: Some(IpAddress::Ipv4(Ipv4Address::new(
                    our_oct[0], our_oct[1], our_oct[2], our_oct[3],
                ))),
                port: 0,
            },
        ) {
            let msg = format!("smoltcp connect: {:?}", e);
            *shared.error.lock().unwrap() = msg;
            shared.closed.store(true, Ordering::Relaxed);
            shared.wake_down();
            return;
        }
    }

    let mut net_buf = [0u8; 65535];
    let mut reported_connect = false;
    let mut last_now = SmolInstant::from_millis(0);
    let mut wall = Instant::now();
    let mut last_handshake = Instant::now();
    let mut handshake_tries = 0;

    'outer: loop {
        // the stream was dropped / shut down: close the TCP socket (FIN) and
        // let this thread actually exit
        if shared.closed.load(Ordering::Relaxed) {
            let s = sockets.get_mut::<smoltcp::socket::tcp::Socket>(handle);
            s.close();
            let _ = iface.poll(last_now, &mut device, &mut sockets);
            break 'outer;
        }
        if shared.write_closed.load(Ordering::Relaxed) {
            // FIN — but only once the bytes the browser already handed us are
            // on the wire. Closing first moved the socket to FinWait1
            // (may_send() == false), so every queued frame was dropped and
            // the pump spun on it forever: the request never reached the
            // server.
            let s = sockets.get_mut::<smoltcp::socket::tcp::Socket>(handle);
            if s.is_active() && shared.up.lock().unwrap().is_empty() {
                s.close();
            }
        }
        // advance smoltcp clock from real elapsed time
        let elapsed_ms = wall.elapsed().as_millis() as i64;
        if elapsed_ms > 0 {
            wall = Instant::now();
            last_now = SmolInstant::from_millis(last_now.total_micros() / 1000 + elapsed_ms);
        }
        let now = last_now;

        // 1. app bytes (from async writes) -> smoltcp socket send buffer
        'drain: loop {
            let frame = shared.up.lock().unwrap().pop_front();
            let Some(frame) = frame else { break };
            // drop everything if already closed
            if shared.closed.load(Ordering::Relaxed) {
                continue;
            }
            let s = sockets.get_mut::<smoltcp::socket::tcp::Socket>(handle);
            let mut off = 0;
            while off < frame.len() {
                match s.send_slice(&frame[off..]) {
                    // Ok(0) means "the send buffer is full" (send_slice
                    // returns the number of bytes it took). The old loop did
                    // `off += 0` forever: a 100% CPU spin that also never
                    // reached the shutdown check, so the thread leaked.
                    Ok(0) | Err(_) => {
                        // requeue the rest, retry on the next iteration
                        let rest = frame[off..].to_vec();
                        shared.up.lock().unwrap().push_front(rest);
                        break 'drain;
                    }
                    Ok(n) => off += n,
                }
            }
        }

        // 2. poll the iface: drives TCP + emits IP frames via TxToken
        let _ = iface.poll(now, &mut device, &mut sockets);
        // the writer may be parked on backpressure — wake it once the queue
        // drained below half the cap
        if shared.up_queued() < UP_CAP / 2 {
            shared.wake_up();
        }

        // 3. socket -> browser (received data)
        {
            let s = sockets.get_mut::<smoltcp::socket::tcp::Socket>(handle);
            // backpressure: while the browser is not reading, stop draining
            // smoltcp's receive buffer (it keeps ACKing, so an uncapped queue
            // grew to hundreds of MB on a stalled tab)
            if s.can_recv() && shared.down_queued() < DOWN_CAP {
                let mut chunk = vec![0u8; 8192];
                let n = s.recv_slice(&mut chunk).unwrap_or(0);
                if n > 0 {
                    chunk.truncate(n);
                    shared.down.lock().unwrap().push_back(chunk);
                    shared.wake_down();
                }
            }
            if !reported_connect && s.state() == smoltcp::socket::tcp::State::Established {
                reported_connect = true;
                shared.down.lock().unwrap().push_back(vec![0xC2]);
                shared.wake_down();
            }
            if !s.is_active() && (reported_connect || shared.write_closed.load(Ordering::Relaxed)) {
                shared.closed.store(true, Ordering::Relaxed);
                shared.wake_down();
                break 'outer;
            }
            if !s.is_active() && !reported_connect {
                // SYN never completed
                *shared.error.lock().unwrap() = format!(
                    "tunnel connect failed ({} handshake retr{})",
                    handshake_tries,
                    if handshake_tries == 1 { "y" } else { "ies" }
                );
                shared.closed.store(true, Ordering::Relaxed);
                shared.wake_down();
                break 'outer;
            }
        }

        // 4. encrypt to_crypto frames -> UDP
        while let Some(ip_pkt) = q.pop_crypto() {
            if let TunnResult::WriteToNetwork(wg_pkt) = tunn.encapsulate(&ip_pkt, &mut net_buf) {
                let _ = sock.send_to(wg_pkt, endpoint);
            }
        }

        // 5. read UDP (nonblocking) -> decapsulate -> to_iface
        loop {
            match sock.recv_from(&mut net_buf) {
                Ok((n, _)) => {
                    let mut out = [0u8; 65535];
                    match tunn.decapsulate(None, &net_buf[..n], &mut out) {
                        TunnResult::WriteToTunnelV4(t, _) | TunnResult::WriteToTunnelV6(t, _) => {
                            q.push_iface(t.to_vec());
                        }
                        TunnResult::WriteToNetwork(w) => {
                            let _ = sock.send_to(w, endpoint);
                        }
                        TunnResult::Done => {}
                        TunnResult::Err(_) => {}
                    }
                    // boringtun: "should repeat the call with an empty
                    // datagram until Done" — the packets queued while the
                    // handshake was in flight (and the session's first
                    // keepalive) only go out on those repeated calls. Without
                    // them the SYN sat in the queue until the next frame.
                    for _ in 0..8 {
                        let mut out2 = [0u8; 65535];
                        match tunn.decapsulate(None, &[], &mut out2) {
                            TunnResult::WriteToNetwork(w) => {
                                let _ = sock.send_to(w, endpoint);
                            }
                            TunnResult::WriteToTunnelV4(t, _)
                            | TunnResult::WriteToTunnelV6(t, _) => {
                                q.push_iface(t.to_vec());
                            }
                            _ => break,
                        }
                    }
                }
                Err(ref e) if e.kind() == io::ErrorKind::WouldBlock => break,
                Err(_) => break,
            }
        }

        // 6. retransmit the handshake until the session is up (every 2s).
        //    The old counter only advanced when a DATA frame was encapsulated,
        //    and a connect attempt produces exactly one (the SYN) — so a lost
        //    handshake init was never retransmitted and the tunnel hung.
        if !reported_connect && last_handshake.elapsed() >= Duration::from_secs(2) {
            last_handshake = Instant::now();
            handshake_tries += 1;
            let mut out = [0u8; 65535];
            // an empty packet asks boringtun for a fresh initiation
            if let TunnResult::WriteToNetwork(w) = tunn.encapsulate(&[], &mut out) {
                let _ = sock.send_to(w, endpoint);
            }
        }

        // gentle idle so we don't spin the core
        std::thread::sleep(Duration::from_millis(3));
    }
}

/// Synchronous DNS resolve for the connect step (runs once per connection,
/// on the pump thread — never on a runtime worker). `None` = unresolvable;
/// the caller MUST fail instead of silently dialling localhost.
fn resolve_host_sync(host: &str) -> Option<IpAddr> {
    use std::net::ToSocketAddrs;
    // accept "host", "host:port" and "[v6]:port"
    let host = host.trim();
    let host = match host.rsplit_once(':') {
        Some((h, p)) if p.chars().all(|c| c.is_ascii_digit()) && !h.is_empty() => h,
        _ => host,
    };
    let host = host.trim_matches(|c| c == '[' || c == ']');
    if let Ok(ip) = host.parse::<IpAddr>() {
        return Some(ip);
    }
    (host, 80)
        .to_socket_addrs()
        .ok()
        .and_then(|mut it| it.next())
        .map(|a| a.ip())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_loopback() {
        assert_eq!(
            resolve_host_sync("127.0.0.1"),
            Some(IpAddr::V4(std::net::Ipv4Addr::LOCALHOST))
        );
        assert_eq!(
            resolve_host_sync("127.0.0.1:51820"),
            Some(IpAddr::V4(std::net::Ipv4Addr::LOCALHOST))
        );
        // an unresolvable name must NOT silently become localhost
        assert_eq!(resolve_host_sync("no-such-host.invalid"), None);
    }
}
