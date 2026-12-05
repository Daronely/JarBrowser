//! Local SOCKS5 inbound the browser talks to. One listener per tunnel on
//! 127.0.0.1:<ephemeral>, only bound while the VPN is up.

use crate::vpn::outbound::{dial, Target};
use std::io;
use std::pin::Pin;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

/// Errors from the inbound layer.
pub type InboundError = String;

pub struct Inbound {
    pub port: u16,
    shutdown: Arc<std::sync::atomic::AtomicBool>,
    stats: Arc<crate::vpn::Stats>,
}

impl Inbound {
    /// Bind and start accepting; spawns the accept loop on the given runtime.
    /// `stats` is the handle's shared counter block — the tunnel handle and
    /// the inbound MUST share it (a second, private `Stats` here used to make
    /// every number the UI showed stay at zero).
    pub async fn start(
        cfg: crate::vpn::Config,
        rt: &tokio::runtime::Handle,
        stats: Arc<crate::vpn::Stats>,
    ) -> Result<Self, InboundError> {
        let shutdown = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let listener = TcpListener::bind(("127.0.0.1", 0))
            .await
            .map_err(|e| format!("bind: {}", e))?;
        let port = listener.local_addr().map_err(|e| e.to_string())?.port();

        let stats2 = stats.clone();
        let sd = shutdown.clone();
        rt.spawn(async move {
            loop {
                if sd.load(Ordering::Relaxed) {
                    break; // drops the listener -> the port is released
                }
                // select against a short sleep: a bare accept().await blocks
                // forever after stop(), leaking the listener AND its port
                let incoming = tokio::select! {
                    r = listener.accept() => r,
                    _ = tokio::time::sleep(std::time::Duration::from_millis(200)) => continue,
                };
                let (stream, _) = match incoming {
                    Ok(x) => x,
                    Err(_) => {
                        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
                        continue;
                    }
                };
                let cfg = cfg.clone();
                let st = stats2.clone();
                tokio::spawn(async move {
                    if let Err(e) = serve(stream, cfg, st).await {
                        let _ = e;
                    }
                });
            }
        });

        Ok(Self { port, shutdown, stats })
    }

    /// Bind on a fixed port (0 = ephemeral; tests).
    pub async fn start_on(
        rt: &tokio::runtime::Handle,
        port: u16,
        cfg: crate::vpn::Config,
        stats: Arc<crate::vpn::Stats>,
    ) -> Result<Self, InboundError> {
        let shutdown = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let listener = TcpListener::bind(("127.0.0.1", port))
            .await
            .map_err(|e| format!("bind: {}", e))?;
        let port = listener
            .local_addr()
            .map_err(|e| e.to_string())?
            .port();
        let stats2 = stats.clone();
        let sd = shutdown.clone();
        rt.spawn(async move {
            loop {
                if sd.load(Ordering::Relaxed) {
                    break; // drops the listener -> the port is released
                }
                let (stream, _) = tokio::select! {
                    r = listener.accept() => match r {
                        Ok(x) => x,
                        Err(_) => break,
                    },
                    _ = tokio::time::sleep(std::time::Duration::from_millis(200)) => continue,
                };
                let cfg = cfg.clone();
                let st = stats2.clone();
                tokio::spawn(async move {
                    let _ = serve(stream, cfg, st).await;
                });
            }
        });
        Ok(Self { port, shutdown, stats })
    }

    pub fn stats(&self) -> Arc<crate::vpn::Stats> {
        self.stats.clone()
    }

    pub fn stop(&self) {
        self.shutdown.store(true, Ordering::Relaxed);
    }
}

/// One client connection: negotiate SOCKS5, then splice client <-> outbound.
/// A client that opens the SOCKS5 connection and then says nothing must not
/// park a task + socket forever.
const HANDSHAKE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(15);

async fn serve(mut client: TcpStream, cfg: crate::vpn::Config, stats: Arc<crate::vpn::Stats>) -> io::Result<()> {
    let _ = client.set_nodelay(true);
    // ---- greeting ----
    let mut b1 = [0u8; 2];
    tokio::time::timeout(HANDSHAKE_TIMEOUT, client.read_exact(&mut b1))
        .await
        .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "socks5 greeting timeout"))??;
    if b1[0] != 5 {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "not socks5"));
    }
    let nmethods = b1[1] as usize;
    let mut methods = vec![0u8; nmethods];
    client.read_exact(&mut methods).await?;
    if !methods.contains(&0) {
        // we don't do auth on the local hop
        client.write_all(&[5, 0xFF]).await?;
        return Ok(());
    }
    client.write_all(&[5, 0]).await?;

    // ---- request ----
    let mut h = [0u8; 4];
    tokio::time::timeout(HANDSHAKE_TIMEOUT, client.read_exact(&mut h))
        .await
        .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "socks5 request timeout"))??;
    if h[0] != 5 || h[1] != 1 {
        // only CONNECT (1) is supported; BIND/UDP_ASSOCIATE rejected
        client.write_all(&[5, 7, 0, 1, 0, 0, 0, 0, 0, 0]).await?;
        return Ok(());
    }
    let target = match h[3] {
        1 => {
            let mut a = [0u8; 4];
            client.read_exact(&mut a).await?;
            let mut p = [0u8; 2];
            client.read_exact(&mut p).await?;
            Target {
                host: format!("{}.{}.{}.{}", a[0], a[1], a[2], a[3]),
                port: u16::from_be_bytes(p),
            }
        }
        3 => {
            let mut l = [0u8; 1];
            client.read_exact(&mut l).await?;
            let mut name = vec![0u8; l[0] as usize];
            client.read_exact(&mut name).await?;
            let mut p = [0u8; 2];
            client.read_exact(&mut p).await?;
            Target {
                host: String::from_utf8_lossy(&name).into_owned(),
                port: u16::from_be_bytes(p),
            }
        }
        4 => {
            let mut a = [0u8; 16];
            client.read_exact(&mut a).await?;
            let mut p = [0u8; 2];
            client.read_exact(&mut p).await?;
            Target {
                host: std::net::Ipv6Addr::from(a).to_string(),
                port: u16::from_be_bytes(p),
            }
        }
        _ => {
            let _ = client.write_all(&[5, 8, 0, 1, 0, 0, 0, 0, 0, 0]).await; // ATYP not supported
            return Ok(());
        }
    };

    // ---- dial through the tunnel ----
    let outbound = match dial(&cfg, &target).await {
        Ok(s) => s,
        Err(e) => {
            eprintln!("[jarbrowser] vpn dial {}:{}: {}", target.host, target.port, e);
            // general failure
            client.write_all(&[5, 1, 0, 1, 0, 0, 0, 0, 0, 0]).await?;
            return Ok(());
        }
    };

    // success reply
    client.write_all(&[5, 0, 0, 1, 0, 0, 0, 0, 0, 0]).await?;

    // ---- splice: bidirectional copy with byte accounting ----
    let mut client = CountingStream::new(client, &stats);
    let mut outbound = CountingOutbound::new(outbound, &stats);
    let _ = tokio::io::copy_bidirectional(&mut client, &mut outbound).await?;
    Ok(())
}



/// Tokio stream wrapper that counts tunnel->browser bytes (rx) on writes.
struct CountingStream {
    inner: TcpStream,
    stats: Arc<crate::vpn::Stats>,
}

impl CountingStream {
    fn new(inner: TcpStream, stats: &Arc<crate::vpn::Stats>) -> Self {
        Self { inner, stats: stats.clone() }
    }
}

impl tokio::io::AsyncRead for CountingStream {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
        buf: &mut tokio::io::ReadBuf<'_>,
    ) -> std::task::Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_read(cx, buf)
    }
}

impl tokio::io::AsyncWrite for CountingStream {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
        buf: &[u8],
    ) -> std::task::Poll<io::Result<usize>> {
        let r = Pin::new(&mut self.inner).poll_write(cx, buf);
        if let std::task::Poll::Ready(Ok(n)) = &r {
            self.stats.rx.fetch_add(*n as u64, Ordering::Relaxed); // tunnel->browser
        }
        r
    }
    fn poll_flush(
        mut self: Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_flush(cx)
    }
    fn poll_shutdown(
        mut self: Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_shutdown(cx)
    }
}

/// Wraps the outbound stream to count browser->tunnel bytes (tx).
struct CountingOutbound {
    inner: crate::vpn::outbound::VpnStream,
    stats: Arc<crate::vpn::Stats>,
}

impl CountingOutbound {
    fn new(inner: crate::vpn::outbound::VpnStream, stats: &Arc<crate::vpn::Stats>) -> Self {
        Self { inner, stats: stats.clone() }
    }
}

impl tokio::io::AsyncRead for CountingOutbound {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
        buf: &mut tokio::io::ReadBuf<'_>,
    ) -> std::task::Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_read(cx, buf)
    }
}

impl tokio::io::AsyncWrite for CountingOutbound {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
        buf: &[u8],
    ) -> std::task::Poll<io::Result<usize>> {
        let r = Pin::new(&mut self.inner).poll_write(cx, buf);
        if let std::task::Poll::Ready(Ok(n)) = &r {
            self.stats.tx.fetch_add(*n as u64, Ordering::Relaxed);
        }
        r
    }
    fn poll_flush(
        mut self: Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_flush(cx)
    }
    fn poll_shutdown(
        mut self: Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_shutdown(cx)
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn stop_releases_the_port() {
        // regression: the accept loop used to block on accept() forever
        // after stop(), leaking the listener and its port. It must notice
        // shutdown and drop the listener so the port can be bound again.
        let cfg = crate::vpn::config::parse_config("socks5://127.0.0.1:1#up").unwrap();
        let rt = tokio::runtime::Handle::current();
        let inbound = Inbound::start_on(&rt, 0, cfg, Arc::new(crate::vpn::Stats::default()))
            .await
            .unwrap();
        let port = inbound.port;
        inbound.stop();
        tokio::time::sleep(std::time::Duration::from_millis(600)).await;
        assert!(
            tokio::net::TcpListener::bind(("127.0.0.1", port)).await.is_ok(),
            "port {} still bound after stop()",
            port
        );
    }
}
