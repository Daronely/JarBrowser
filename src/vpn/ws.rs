//! WebSocket transport for VLESS/Trojan (the `type=ws` / `net=ws` links that
//! dominate real-world subscriptions — they ride an HTTP Upgrade so CDNs
//! can carry them).
//!
//! `upgrade()` performs the RFC 6455 handshake on any stream and returns a
//! `WsStream` that transparently frames writes (client frames are masked,
//! as required) and deframes reads (data frames surface as bytes; pings are
//! swallowed and answered with queued pongs; close = EOF).

use std::io;
use std::pin::Pin;
use std::task::{Context, Poll};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, ReadBuf};

const SCRATCH: usize = 8 * 1024;
/// one frame payload cap — anything larger is a hostile/misbehaving server
const MAX_FRAME: u64 = 16 * 1024 * 1024;
/// handshake response head cap
const MAX_HEAD: usize = 8 * 1024;

/// Where the read state machine is.
enum ReadState {
    /// accumulating the frame header (2..14 bytes)
    Head { have: Vec<u8>, need: usize },
    /// inside a data-frame payload; `mask.1` is the rolling key position
    Payload { remaining: u64, mask: Option<([u8; 4], u8)> },
    /// inside a control-frame payload (ping to echo, pong to drop)
    Control { remaining: usize, ping: bool, collected: Vec<u8> },
    /// close frame seen: EOF forever after
    Closed,
}

impl ReadState {
    fn fresh_head() -> ReadState {
        ReadState::Head { have: Vec::with_capacity(14), need: 2 }
    }
}

pub struct WsStream<S> {
    inner: S,
    rstate: ReadState,
    scratch: Vec<u8>,
    /// pending encoded frame bytes (writes may be partial)
    wbuf: Vec<u8>,
    wpos: usize,
    /// payload length of the DATA frame being written (reported to caller)
    wlast: usize,
    /// the pending frame is a control frame: when it completes, continue
    /// instead of reporting wlast — otherwise the caller's bytes would be
    /// reported as written while never actually framed
    wctl: bool,
    /// a pong waiting to go out before the next data frame
    pong: Option<Vec<u8>>,
    /// xorshift mask seed (one fresh mask per frame)
    seed: u64,
    /// the close frame already went out (poll_shutdown may be called twice)
    close_sent: bool,
}

/// Perform the HTTP Upgrade handshake over `inner` and return the framed
/// stream. `path`/`host` come from the config's ws transport settings.
pub async fn upgrade<S>(mut inner: S, path: &str, host: &str) -> Result<WsStream<S>, String>
where
    S: AsyncRead + AsyncWrite + Unpin + Send,
{
    use base64::Engine;
    let mut key_bytes = [0u8; 16];
    {
        use rand::RngCore;
        rand::thread_rng().fill_bytes(&mut key_bytes);
    }
    let key = base64::engine::general_purpose::STANDARD.encode(key_bytes);
    let req = format!(
        "GET {} HTTP/1.1\r\nHost: {}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\
         Sec-WebSocket-Key: {}\r\nSec-WebSocket-Version: 13\r\n\r\n",
        path, host, key
    );
    inner
        .write_all(req.as_bytes())
        .await
        .map_err(|e| format!("ws: send upgrade: {}", e))?;

    // read the response head byte-by-byte until CRLFCRLF
    let mut head: Vec<u8> = Vec::with_capacity(256);
    let mut b = [0u8; 1];
    loop {
        let n = inner
            .read(&mut b)
            .await
            .map_err(|e| format!("ws: read upgrade: {}", e))?;
        if n == 0 {
            return Err("ws: connection closed during upgrade".into());
        }
        head.push(b[0]);
        if head.len() > MAX_HEAD {
            return Err("ws: upgrade response too large".into());
        }
        if head.ends_with(b"\r\n\r\n") {
            break;
        }
    }
    let head_txt = String::from_utf8_lossy(&head).into_owned();
    let first = head_txt.split("\r\n").next().unwrap_or("");
    // "HTTP/1.1 101 Switching Protocols" — accept any 101
    if !first.split_whitespace().nth(1).is_some_and(|c| c == "101") {
        return Err(format!("ws: upgrade refused ({})", first.trim()));
    }
    Ok(WsStream {
        inner,
        rstate: ReadState::fresh_head(),
        scratch: vec![0u8; SCRATCH],
        wbuf: Vec::new(),
        wpos: 0,
        wlast: 0,
        wctl: false,
        pong: None,
        close_sent: false,
        seed: 0x9E3779B97F4A7C15
            ^ std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos() as u64)
                .unwrap_or(0x5DEECE66D),
    })
}

impl<S: AsyncRead + AsyncWrite + Unpin> WsStream<S> {
    fn next_mask(&mut self) -> [u8; 4] {
        // xorshift64* — plenty for frame masking (not crypto)
        let mut x = self.seed;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.seed = x;
        x = x.wrapping_mul(0x2545F4914F6CDD1D);
        [(x >> 24) as u8, (x >> 16) as u8, (x >> 8) as u8, x as u8]
    }

    /// push the pending frame out; Ready(true) = fully written
    fn flush_pending(&mut self, cx: &mut Context<'_>) -> Poll<io::Result<bool>> {
        while self.wpos < self.wbuf.len() {
            match Pin::new(&mut self.inner).poll_write(cx, &self.wbuf[self.wpos..]) {
                Poll::Ready(Ok(n)) => self.wpos += n,
                Poll::Ready(Err(e)) => return Poll::Ready(Err(e)),
                Poll::Pending => return Poll::Pending,
            }
        }
        Poll::Ready(Ok(true))
    }

    /// pump one bounded inner read into scratch; returns the bytes read.
    /// `max` MUST bound the read to what the current state can accept —
    /// leftover bytes would otherwise be dropped (data corruption).
    fn read_inner(&mut self, cx: &mut Context<'_>, max: usize) -> Poll<io::Result<Vec<u8>>> {
        let max = max.min(self.scratch.len());
        let filled = {
            let mut rb = ReadBuf::new(&mut self.scratch[..max]);
            match Pin::new(&mut self.inner).poll_read(cx, &mut rb) {
                Poll::Pending => return Poll::Pending,
                Poll::Ready(Err(e)) => return Poll::Ready(Err(e)),
                Poll::Ready(Ok(())) => rb.filled().to_vec(),
            }
        };
        Poll::Ready(Ok(filled))
    }

    /// Header phase: accumulate, learn the true size, parse, transition.
    /// Ready(true) = header consumed, continue the read loop.
    fn step_head(&mut self, cx: &mut Context<'_>) -> Poll<io::Result<bool>> {
        // Keep polling the inner stream until the header is complete.
        // CRITICAL: Pending may ONLY be returned from an inner Pending (the
        // waker must be registered with the underlying stream) — returning
        // Pending after partial progress with no registration meant nobody
        // ever woke the future: a mid-header deadlock on 10-byte headers.
        loop {
            // 1. learn the full header size once two bytes are in
            {
                let ReadState::Head { have, need } = &mut self.rstate else {
                    return Poll::Ready(Ok(true));
                };
                if have.len() >= 2 && *need == 2 {
                    let mask = have[1] & 0x80 != 0;
                    let ext = match have[1] & 0x7F {
                        126 => 2,
                        127 => 8,
                        _ => 0,
                    };
                    *need = 2 + ext + if mask { 4 } else { 0 };
                }
            }
            // 2. read up to what we still need (bounded!)
            let want = {
                let ReadState::Head { have, need } = &self.rstate else {
                    return Poll::Ready(Ok(true));
                };
                (*need).saturating_sub(have.len()).min(self.scratch.len())
            };
            if want == 0 {
                break; // header complete
            }
            let filled = match self.read_inner(cx, want) {
                Poll::Pending => return Poll::Pending, // waker registered
                Poll::Ready(Err(e)) => return Poll::Ready(Err(e)),
                Poll::Ready(Ok(f)) => f,
            };
            if filled.is_empty() {
                return Poll::Ready(Err(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    "ws: stream ended mid-header",
                )));
            }
            let ReadState::Head { have, .. } = &mut self.rstate else {
                unreachable!()
            };
            have.extend_from_slice(&filled[..filled.len().min(want)]);
        }
        // 3. full header in hand — take it out and parse
        let have = match std::mem::replace(&mut self.rstate, ReadState::fresh_head()) {
            ReadState::Head { have, .. } => have,
            _ => unreachable!(),
        };
        let opcode = have[0] & 0x0F;
        let fin = have[0] & 0x80 != 0;
        let masked = have[1] & 0x80 != 0;
        let len7 = (have[1] & 0x7F) as u64;
        let mut off = 2;
        let len = match len7 {
            126 => {
                let l = u16::from_be_bytes([have[2], have[3]]) as u64;
                off = 4;
                l
            }
            127 => {
                let l = u64::from_be_bytes(have[2..10].try_into().unwrap());
                off = 10;
                l
            }
            _ => len7,
        };
        if len > MAX_FRAME {
            return Poll::Ready(Err(io::Error::new(io::ErrorKind::InvalidData, "ws: frame too large")));
        }
        let mask = if masked {
            Some(([have[off], have[off + 1], have[off + 2], have[off + 3]], 0u8))
        } else {
            None
        };
        match opcode {
            8 => {
                // close: EOF for the reader; the writer side tears down with
                // the stream (copy_bidirectional stops on EOF both ways)
                self.rstate = ReadState::Closed;
            }
            9 | 10 => {
                // ping (echo it back) / unsolicited pong (drop it). RFC 6455
                // caps control frames at 125 bytes; without the cap a hostile
                // peer could make us buffer a 16 MB "ping".
                if len > 125 {
                    return Poll::Ready(Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "ws: oversized control frame",
                    )));
                }
                self.rstate = ReadState::Control {
                    remaining: len as usize,
                    ping: opcode == 9,
                    collected: Vec::new(),
                };
            }
            0..=2 => {
                // text / binary / continuation all carry tunnel data;
                // fragmentation (FIN=0 + continuations) is transparent: we
                // deliver each frame's payload as it arrives
                let _ = fin;
                self.rstate = ReadState::Payload { remaining: len, mask };
            }
            other => {
                return Poll::Ready(Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("ws: unexpected opcode {}", other),
                )));
            }
        }
        Poll::Ready(Ok(true))
    }

    /// Payload phase: deliver bytes to the caller's ReadBuf.
    fn step_payload(&mut self, cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<io::Result<usize>> {
        if buf.remaining() == 0 {
            return Poll::Ready(Ok(0)); // caller handed us an empty buffer
        }
        // compute how much we can deliver, then take the mask out (two
        // borrows: the read below needs &mut self)
        let rem = match &self.rstate {
            ReadState::Payload { remaining, .. } => *remaining,
            _ => return Poll::Ready(Ok(0)),
        };
        if rem == 0 {
            // an EMPTY data frame is legal (keepalives / stream boundaries).
            // Returning Ready with nothing filled reads as EOF and tore the
            // connection down — go back to the header state and keep going.
            self.rstate = ReadState::fresh_head();
            return Poll::Ready(Ok(0));
        }
        let want = rem.min(buf.remaining() as u64).min(self.scratch.len() as u64) as usize;
        let mask = match &mut self.rstate {
            ReadState::Payload { mask, .. } => mask.take(),
            _ => None,
        };
        if want == 0 {
            return Poll::Ready(Ok(0));
        }
        let filled = match self.read_inner(cx, want) {
            Poll::Pending => {
                // give the mask back; the next poll resumes where we left
                if let Some(m) = mask {
                    if let ReadState::Payload { mask: slot, .. } = &mut self.rstate {
                        *slot = Some(m);
                    }
                }
                return Poll::Pending;
            }
            Poll::Ready(Err(e)) => return Poll::Ready(Err(e)),
            Poll::Ready(Ok(f)) => f,
        };
        if filled.is_empty() {
            if let Some(m) = mask {
                if let ReadState::Payload { mask: slot, .. } = &mut self.rstate {
                    *slot = Some(m);
                }
            }
            return Poll::Ready(Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "ws: stream ended mid-payload",
            )));
        }
        let take = filled.len().min(want);
        let mut data = filled[..take].to_vec();
        // unmask with the rolling key (server frames are normally unmasked;
        // we still defend against masked ones)
        let mut m = mask;
        if let Some((key, pos)) = &mut m {
            for b in data.iter_mut() {
                // `& 3`, not a bare index: after four bytes `pos` is 4 and
                // `key[4]` panicked — a masked server frame of >=5 bytes
                // (RFC 6455 forbids them, hosts do send them) killed the app
                *b ^= key[(*pos & 3) as usize];
                *pos = pos.wrapping_add(1);
            }
        }
        buf.put_slice(&data);
        let n = data.len();
        let new_rem = {
            let ReadState::Payload { remaining: rem, mask: slot } = &mut self.rstate else {
                return Poll::Ready(Ok(n));
            };
            if let Some(m2) = m {
                *slot = Some(m2);
            }
            *rem -= n as u64;
            *rem
        };
        if new_rem == 0 {
            self.rstate = ReadState::fresh_head();
        }
        Poll::Ready(Ok(n))
    }

    /// Control phase: swallow ping/pong payloads; on completion queue the
    /// pong. Ready(true) = keep the read loop going.
    fn step_control(&mut self, cx: &mut Context<'_>) -> Poll<io::Result<bool>> {
        // complete a zero-length control immediately (pings may be empty)
        let already_done = {
            let ReadState::Control { remaining, .. } = &self.rstate else {
                return Poll::Ready(Ok(true));
            };
            *remaining == 0
        };
        if already_done {
            let (was_ping, payload) = {
                let ReadState::Control { ping, collected, .. } = &mut self.rstate else {
                    unreachable!()
                };
                (*ping, std::mem::take(collected))
            };
            self.rstate = ReadState::fresh_head();
            if was_ping {
                self.pong = Some(payload);
            }
            return Poll::Ready(Ok(true));
        }
        let want = {
            let ReadState::Control { remaining, .. } = &self.rstate else {
                return Poll::Ready(Ok(true));
            };
            (*remaining).min(self.scratch.len())
        };
        let filled = match self.read_inner(cx, want) {
            Poll::Pending => return Poll::Pending,
            Poll::Ready(Err(e)) => return Poll::Ready(Err(e)),
            Poll::Ready(Ok(f)) => f,
        };
        if filled.is_empty() {
            return Poll::Ready(Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "ws: stream ended in control frame",
            )));
        }
        let take = filled.len().min(want);
        let done = {
            let ReadState::Control { remaining, ping, collected } = &mut self.rstate else {
                unreachable!()
            };
            collected.extend_from_slice(&filled[..take]);
            *remaining -= take;
            if *remaining == 0 {
                Some((std::mem::take(collected), *ping))
            } else {
                None
            }
        };
        if let Some((payload, was_ping)) = done {
            self.rstate = ReadState::fresh_head();
            if was_ping {
                self.pong = Some(payload);
            }
        }
        Poll::Ready(Ok(true)) // progress made; the loop re-enters and returns
                              // Pending once the inner stream has nothing more
    }
}

impl<S: AsyncRead + AsyncWrite + Unpin> AsyncRead for WsStream<S> {
    fn poll_read(self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        // a queued pong used to wait for the next WRITE, so an idle tunnel
        // never answered the server's pings (and many CDNs drop it)
        if this.pong.is_some() && this.wpos >= this.wbuf.len() {
            if let Some(payload) = this.pong.take() {
                let mask = this.next_mask();
                this.wbuf = encode_frame(0xA, &payload, &mask);
                this.wpos = 0;
                this.wlast = 0;
                this.wctl = true;
                match this.flush_pending(cx) {
                    Poll::Pending => {}
                    Poll::Ready(Err(_)) | Poll::Ready(Ok(_)) => {
                        this.wbuf.clear();
                        this.wpos = 0;
                        this.wctl = false;
                    }
                }
            }
        }
        // …and a PARTIALLY written control frame must be retried here too:
        // `flush_pending` returning Pending registered no waker for the read
        // side, and the inner `poll_read` below overwrites tokio's single
        // writability slot — the pong bytes sat in `wbuf` until some unrelated
        // write happened (or forever, on an idle tunnel).
        if this.wctl && this.wpos < this.wbuf.len() {
            match this.flush_pending(cx) {
                Poll::Pending => {}
                Poll::Ready(Err(e)) => return Poll::Ready(Err(e)),
                Poll::Ready(Ok(_)) => {
                    this.wbuf.clear();
                    this.wpos = 0;
                    this.wlast = 0;
                    this.wctl = false;
                }
            }
        }
        loop {
            if matches!(this.rstate, ReadState::Closed) {
                return Poll::Ready(Ok(())); // clean EOF
            }
            if matches!(this.rstate, ReadState::Head { .. }) {
                match this.step_head(cx) {
                    Poll::Pending => return Poll::Pending,
                    Poll::Ready(Err(e)) => return Poll::Ready(Err(e)),
                    Poll::Ready(Ok(_)) => continue,
                }
            }
            if matches!(this.rstate, ReadState::Payload { .. }) {
                match this.step_payload(cx, buf) {
                    Poll::Pending => return Poll::Pending,
                    Poll::Ready(Err(e)) => return Poll::Ready(Err(e)),
                    // Ok(n>0) delivers; Ok(0) with a fresh header state means
                    // "that frame was empty, keep reading" — only an empty
                    // BUFFER from the caller is a real stop
                    Poll::Ready(Ok(n)) => {
                        if n > 0 || buf.remaining() == 0 {
                            return Poll::Ready(Ok(()));
                        }
                        continue;
                    }
                }
            }
            if matches!(this.rstate, ReadState::Control { .. }) {
                match this.step_control(cx) {
                    Poll::Pending => return Poll::Pending,
                    Poll::Ready(Err(e)) => return Poll::Ready(Err(e)),
                    Poll::Ready(Ok(_)) => continue,
                }
            }
        }
    }
}

impl<S: AsyncRead + AsyncWrite + Unpin> AsyncWrite for WsStream<S> {
    fn poll_write(self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &[u8]) -> Poll<io::Result<usize>> {
        let this = self.get_mut();
        // 1. finish any in-flight frame; a CONTROL frame completing here
        //    must fall through (its 0 bytes are not the caller's write)
        if this.wpos < this.wbuf.len() {
            match this.flush_pending(cx) {
                Poll::Pending => return Poll::Pending,
                Poll::Ready(Err(e)) => return Poll::Ready(Err(e)),
                Poll::Ready(Ok(_)) => {
                    let was_ctl = this.wctl;
                    let n = this.wlast;
                    this.wbuf.clear();
                    this.wpos = 0;
                    this.wlast = 0;
                    this.wctl = false;
                    if !was_ctl {
                        return Poll::Ready(Ok(n));
                    }
                }
            }
        }
        // 2. a queued pong goes out before any data frame
        if let Some(payload) = this.pong.take() {
            let mask = this.next_mask();
            this.wbuf = encode_frame(0xA, &payload, &mask);
            this.wpos = 0;
            this.wlast = 0;
            this.wctl = true;
            match this.flush_pending(cx) {
                Poll::Pending => return Poll::Pending,
                Poll::Ready(Err(e)) => return Poll::Ready(Err(e)),
                Poll::Ready(Ok(_)) => {
                    this.wbuf.clear();
                    this.wpos = 0;
                    this.wctl = false;
                }
            }
        }
        // 3. frame the caller's whole buffer as one masked binary frame
        if buf.is_empty() {
            return Poll::Ready(Ok(0));
        }
        let mask = this.next_mask();
        this.wbuf = encode_frame(0x2, buf, &mask);
        this.wpos = 0;
        this.wlast = buf.len();
        this.wctl = false;
        match this.flush_pending(cx) {
            Poll::Pending => Poll::Pending,
            Poll::Ready(Err(e)) => Poll::Ready(Err(e)),
            Poll::Ready(Ok(_)) => {
                let n = this.wlast;
                this.wbuf.clear();
                this.wpos = 0;
                this.wlast = 0;
                Poll::Ready(Ok(n))
            }
        }
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        if this.wpos < this.wbuf.len() {
            match this.flush_pending(cx) {
                Poll::Pending => return Poll::Pending,
                Poll::Ready(Err(e)) => return Poll::Ready(Err(e)),
                Poll::Ready(Ok(_)) => {
                    this.wbuf.clear();
                    this.wpos = 0;
                    this.wlast = 0;
                    this.wctl = false;
                }
            }
        }
        Pin::new(&mut this.inner).poll_flush(cx)
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        // 1. finish whatever is still in flight (a data frame, a pong): the
        //    close frame below REPLACES wbuf, so a Pending flush here used to
        //    abandon those bytes.
        if this.wpos < this.wbuf.len() {
            match this.flush_pending(cx) {
                Poll::Pending => return Poll::Pending,
                Poll::Ready(Err(e)) => return Poll::Ready(Err(e)),
                Poll::Ready(Ok(_)) => {
                    this.wbuf.clear();
                    this.wpos = 0;
                    this.wlast = 0;
                    this.wctl = false;
                }
            }
        }
        // 2. one empty close frame, and it must be FULLY written before the
        //    TCP write half goes down: `close_sent` used to be set BEFORE the
        //    flush, so a Pending flush truncated the frame and every later
        //    poll_shutdown skipped it and shut the socket down mid-frame.
        if !this.close_sent {
            let mask = this.next_mask();
            this.wbuf = encode_frame(0x8, &[], &mask);
            this.wpos = 0;
            this.wlast = 0;
            this.wctl = true;
            match this.flush_pending(cx) {
                Poll::Pending => return Poll::Pending,
                Poll::Ready(Err(e)) => return Poll::Ready(Err(e)),
                Poll::Ready(Ok(_)) => {
                    this.wbuf.clear();
                    this.wpos = 0;
                    this.wctl = false;
                    this.close_sent = true;
                }
            }
        }
        Pin::new(&mut this.inner).poll_shutdown(cx)
    }
}

/// encode a client frame (masked). opcodes: 0x2 binary, 0x8 close, 0xA pong.
fn encode_frame(opcode: u8, payload: &[u8], mask: &[u8; 4]) -> Vec<u8> {
    let mut out = Vec::with_capacity(payload.len() + 14);
    out.push(0x80 | opcode); // FIN + opcode
    let len = payload.len();
    let mask_bit = 0x80u8;
    if len < 126 {
        out.push(mask_bit | len as u8);
    } else if len <= u16::MAX as usize {
        out.push(mask_bit | 126);
        out.extend_from_slice(&(len as u16).to_be_bytes());
    } else {
        out.push(mask_bit | 127);
        out.extend_from_slice(&(len as u64).to_be_bytes());
    }
    out.extend_from_slice(mask);
    for (i, b) in payload.iter().enumerate() {
        out.push(b ^ mask[i % 4]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A minimal fake ws SERVER: answers the upgrade, then echoes every
    /// received data frame back as an unmasked binary frame.
    async fn echo_ws_server(mut side: tokio::io::DuplexStream) {
        // read the upgrade request head
        let mut head = Vec::new();
        let mut b = [0u8; 1];
        while !head.ends_with(b"\r\n\r\n") {
            if side.read(&mut b).await.unwrap() == 0 {
                return;
            }
            head.push(b[0]);
        }
        side.write_all(b"HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\n\r\n")
            .await
            .unwrap();
        // echo loop: parse client frames (masked), reply unmasked
        let mut carry = Vec::new();
        loop {
            while carry.len() < 2 {
                let mut tmp = [0u8; 64];
                let n = side.read(&mut tmp).await.unwrap();
                if n == 0 {
                    return;
                }
                carry.extend_from_slice(&tmp[..n]);
            }
            let opcode = carry[0] & 0x0F;
            let masked = carry[1] & 0x80 != 0;
            let len7 = (carry[1] & 0x7F) as usize;
            let ext = match len7 {
                126 => 2usize,
                127 => 8,
                _ => 0,
            };
            let mask_len = if masked { 4 } else { 0 };
            let total_head = 2 + ext + mask_len;
            let len = match len7 {
                126 => u16::from_be_bytes([carry[2], carry[3]]) as usize,
                127 => u64::from_be_bytes(carry[2..10].try_into().unwrap()) as usize,
                _ => len7,
            };
            while carry.len() < total_head + len {
                let mut tmp = [0u8; 1024];
                let n = side.read(&mut tmp).await.unwrap();
                if n == 0 {
                    return;
                }
                carry.extend_from_slice(&tmp[..n]);
            }
            let mut mask = [0u8; 4];
            if masked {
                mask.copy_from_slice(&carry[2 + ext..2 + ext + 4]);
            }
            let mut payload = carry[total_head..total_head + len].to_vec();
            if masked {
                for (i, p) in payload.iter_mut().enumerate() {
                    *p ^= mask[i % 4];
                }
            }
            carry.drain(..total_head + len);
            if opcode == 8 {
                return; // client closed
            }
            if opcode == 2 || opcode == 1 {
                // echo back as an UNSMASKED binary frame (server rule)
                let mut reply = Vec::with_capacity(payload.len() + 10);
                reply.push(0x82);
                if payload.len() < 126 {
                    reply.push(payload.len() as u8);
                } else if payload.len() <= u16::MAX as usize {
                    reply.push(126);
                    reply.extend_from_slice(&(payload.len() as u16).to_be_bytes());
                } else {
                    reply.push(127);
                    reply.extend_from_slice(&(payload.len() as u64).to_be_bytes());
                }
                reply.extend_from_slice(&payload);
                side.write_all(&reply).await.unwrap();
            }
            // pings from the client are ignored (server pongs not needed here)
        }
    }

    #[tokio::test]
    async fn ws_roundtrip_small() {
        let (client, server) = tokio::io::duplex(64 * 1024);
        tokio::spawn(echo_ws_server(server));
        let mut ws = upgrade(client, "/ray", "cdn.example.com").await.unwrap();
        ws.write_all(b"hello world").await.unwrap();
        let mut buf = vec![0u8; 64];
        let n = ws.read(&mut buf).await.unwrap();
        assert_eq!(&buf[..n], b"hello world");
    }

    #[tokio::test]
    async fn ws_roundtrip_large_uses_16bit_lengths() {
        // 1 MB duplex so a 200 KB write never back-pressures into the echo
        // server's write side while we're still writing (deadlock otherwise)
        let (client, server) = tokio::io::duplex(1 << 20);
        tokio::spawn(echo_ws_server(server));
        let mut ws = upgrade(client, "/", "x.example.com").await.unwrap();
        let payload: Vec<u8> = (0..200_000u32).map(|i| (i % 251) as u8).collect();
        ws.write_all(&payload).await.unwrap();
        let mut got = Vec::new();
        while got.len() < payload.len() {
            let mut buf = vec![0u8; 8192];
            let n = ws.read(&mut buf).await.unwrap();
            if n == 0 {
                break;
            }
            got.extend_from_slice(&buf[..n]);
        }
        assert_eq!(got, payload);
    }

    #[tokio::test]
    async fn ws_write_ordering_preserved() {
        // two writes back-to-back: each becomes its own frame; the echo
        // server frames them back separately and order must hold
        let (client, server) = tokio::io::duplex(64 * 1024);
        tokio::spawn(echo_ws_server(server));
        let mut ws = upgrade(client, "/", "x.example.com").await.unwrap();
        ws.write_all(b"one").await.unwrap();
        ws.write_all(b"two").await.unwrap();
        let mut buf = vec![0u8; 64];
        let mut got = Vec::new();
        for _ in 0..2 {
            let n = ws.read(&mut buf).await.unwrap();
            assert!(n > 0);
            got.extend_from_slice(&buf[..n]);
        }
        assert_eq!(got, b"onetwo");
    }

    #[tokio::test]
    async fn ws_swallows_ping_and_queues_pong() {
        let (client, mut server) = tokio::io::duplex(64 * 1024);
        tokio::spawn(async move {
            // read the upgrade request
            let mut head = Vec::new();
            let mut b = [0u8; 1];
            while !head.ends_with(b"\r\n\r\n") {
                if server.read(&mut b).await.unwrap() == 0 {
                    return;
                }
                head.push(b[0]);
            }
            server
                .write_all(b"HTTP/1.1 101 Switching Protocols\r\n\r\n")
                .await
                .unwrap();
            // server sends a PING then a data frame
            server.write_all(&[0x89, 0x03, b'p', b'i', b'n']).await.unwrap();
            let data = b"after-ping";
            let mut f = vec![0x82, data.len() as u8];
            f.extend_from_slice(data);
            server.write_all(&f).await.unwrap();
            // then read whatever the client sends (the queued pong frame:
            // 0x8A 0x84 + 4 mask + 3 masked bytes) and echo it as data so we
            // can see it went out
            let mut buf = vec![0u8; 64];
            let n = server.read(&mut buf).await.unwrap();
            assert!(n >= 2);
            assert_eq!(buf[0] & 0x0F, 0xA, "first client frame must be the pong");
        });
        let mut ws = upgrade(client, "/", "x.example.com").await.unwrap();
        let mut buf = vec![0u8; 64];
        let n = ws.read(&mut buf).await.unwrap();
        assert_eq!(&buf[..n], b"after-ping");
        // trigger the queued pong by writing
        ws.write_all(b"x").await.unwrap();
    }

    #[tokio::test]
    async fn ws_close_frame_is_eof() {
        let (client, mut server) = tokio::io::duplex(64 * 1024);
        tokio::spawn(async move {
            let mut head = Vec::new();
            let mut b = [0u8; 1];
            while !head.ends_with(b"\r\n\r\n") {
                if server.read(&mut b).await.unwrap() == 0 {
                    return;
                }
                head.push(b[0]);
            }
            server
                .write_all(b"HTTP/1.1 101 Switching Protocols\r\n\r\n")
                .await
                .unwrap();
            server.write_all(&[0x88, 0x00]).await.unwrap(); // close
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        });
        let mut ws = upgrade(client, "/", "x.example.com").await.unwrap();
        let mut buf = vec![0u8; 16];
        let n = ws.read(&mut buf).await.unwrap();
        assert_eq!(n, 0, "close frame must surface as EOF");
    }

    #[tokio::test]
    async fn ws_masked_server_frame_does_not_panic() {
        // RFC 6455 forbids masked server frames, but a buggy/hostile peer can
        // send one — the unmask path indexed key[4] and panicked (abort)
        let (client, mut server) = tokio::io::duplex(64 * 1024);
        tokio::spawn(async move {
            let mut head = Vec::new();
            let mut b = [0u8; 1];
            while !head.ends_with(b"\r\n\r\n") {
                if server.read(&mut b).await.unwrap() == 0 {
                    return;
                }
                head.push(b[0]);
            }
            server.write_all(b"HTTP/1.1 101 Switching Protocols\r\n\r\n").await.unwrap();
            // masked binary frame, 9-byte payload ("masked!!!")
            let payload = b"masked!!!";
            let mask = [0xAAu8, 0xBB, 0xCC, 0xDD];
            let mut f = vec![0x82, 0x80 | payload.len() as u8];
            f.extend_from_slice(&mask);
            for (i, p) in payload.iter().enumerate() {
                f.push(p ^ mask[i % 4]);
            }
            server.write_all(&f).await.unwrap();
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        });
        let mut ws = upgrade(client, "/", "x.example.com").await.unwrap();
        let mut buf = vec![0u8; 64];
        let n = ws.read(&mut buf).await.unwrap();
        assert_eq!(&buf[..n], b"masked!!!");
    }

    #[tokio::test]
    async fn ws_empty_data_frame_is_not_eof() {
        let (client, mut server) = tokio::io::duplex(64 * 1024);
        tokio::spawn(async move {
            let mut head = Vec::new();
            let mut b = [0u8; 1];
            while !head.ends_with(b"\r\n\r\n") {
                if server.read(&mut b).await.unwrap() == 0 {
                    return;
                }
                head.push(b[0]);
            }
            server.write_all(b"HTTP/1.1 101 Switching Protocols\r\n\r\n").await.unwrap();
            // an empty binary frame (keepalive) followed by real data
            server.write_all(&[0x82, 0x00]).await.unwrap();
            let data = b"after-empty";
            let mut f = vec![0x82, data.len() as u8];
            f.extend_from_slice(data);
            server.write_all(&f).await.unwrap();
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        });
        let mut ws = upgrade(client, "/", "x.example.com").await.unwrap();
        let mut buf = vec![0u8; 64];
        let n = ws.read(&mut buf).await.unwrap();
        assert_eq!(&buf[..n], b"after-empty", "an empty frame must not read as EOF");
    }

    #[tokio::test]
    async fn ws_upgrade_rejection_is_an_error() {
        let (client, mut server) = tokio::io::duplex(1024);
        tokio::spawn(async move {
            let mut head = Vec::new();
            let mut b = [0u8; 1];
            while !head.ends_with(b"\r\n\r\n") {
                if server.read(&mut b).await.unwrap() == 0 {
                    return;
                }
                head.push(b[0]);
            }
            server
                .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n")
                .await
                .unwrap();
        });
        assert!(upgrade(client, "/", "x.example.com").await.is_err());
    }

    #[test]
    fn frame_encoding_shapes() {
        let m = [1, 2, 3, 4];
        let f = encode_frame(0x2, b"hi", &m);
        assert_eq!(f[0], 0x82);
        assert_eq!(f[1], 0x82); // masked + len 2
        assert_eq!(&f[2..6], &m);
        assert_eq!(f.len(), 6 + 2);
        // 126-length form
        let big = vec![0u8; 300];
        let f2 = encode_frame(0x2, &big, &m);
        assert_eq!(f2[1], 0x80 | 126);
        assert_eq!(u16::from_be_bytes([f2[2], f2[3]]), 300);
        // mask applies (header = 2 + 2 ext + 4 mask = 8 bytes)
        assert_eq!(f2[8 + 5], big[5] ^ m[1]);
        // close frame: empty payload
        let f3 = encode_frame(0x8, &[], &m);
        assert_eq!(f3[0], 0x88);
        assert_eq!(f3[1], 0x80);
    }
}
