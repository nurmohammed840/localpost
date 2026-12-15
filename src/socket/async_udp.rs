use std::{
    array,
    cell::{Cell, RefCell},
    io::{Error, ErrorKind, IoSliceMut, Result},
    net::{SocketAddr, ToSocketAddrs},
    time::Duration,
};

use log::trace;
use quinn_udp::{BATCH_SIZE, RecvMeta, Transmit, UdpSockRef, UdpSocketState};

use crate::socket::{AsyncDatagramSocket, utils::with_read_timeout};

/// A GSO/GRO-aware UDP socket.
///
/// The socket must be connected to a single peer before use. The kernel then
/// filters incoming datagrams by source address, so no per-packet check is done here.
pub struct UdpSocket {
    state: UdpSocketState,
    pub socket: nio::net::UdpSocket,
    peer_addr: Cell<Option<SocketAddr>>,
    receiver: RefCell<Receiver>,
    read_timeout: Cell<Option<Duration>>,
}

impl TryFrom<std::net::UdpSocket> for UdpSocket {
    type Error = Error;

    fn try_from(socket: std::net::UdpSocket) -> Result<Self> {
        let read_timeout = socket.read_timeout()?;

        socket.set_nonblocking(true)?;

        let state = UdpSocketState::new((&socket).into())?;

        state.set_send_buffer_size((&socket).into(), 16 * 1024 * 1024)?;
        state.set_recv_buffer_size((&socket).into(), 32 * 1024 * 1024)?;

        trace!(
            "SNDBUF: {:?}; RCVBUF: {:?}",
            state.send_buffer_size((&socket).into()),
            state.recv_buffer_size((&socket).into()),
        );

        Ok(Self {
            socket: nio::net::UdpSocket::from_std(socket)?,
            read_timeout: Cell::new(read_timeout),
            state,
            peer_addr: Cell::new(None),
            receiver: RefCell::default(),
        })
    }
}

impl UdpSocket {
    pub async fn bind<A: ToSocketAddrs>(addr: A) -> Result<Self> {
        Self::try_from(std::net::UdpSocket::bind(addr)?)
    }

    pub async fn recv_from(&self, buf: &mut [u8]) -> Result<(usize, SocketAddr)> {
        with_read_timeout(self.read_timeout()?, self.socket.recv_from(buf)).await
    }

    pub fn peer_addr(&self) -> Result<SocketAddr> {
        match self.peer_addr.get() {
            Some(addr) => Ok(addr),
            None => {
                let addr = self.socket.peer_addr()?;
                self.peer_addr.set(Some(addr));
                Ok(addr)
            }
        }
    }

    /// Waits until at least one datagram has been appended to `out`.
    ///
    /// `size` must be at least as large as the largest datagram you expect;
    /// larger datagrams are truncated by the kernel.
    async fn read_vectored(&self, size: u16, out: &mut Vec<Box<[u8]>>) -> Result<()> {
        debug_assert!(size != 0);

        // Require a connected socket so the kernel filters by peer.
        self.peer_addr()?;

        let before = out.len();

        while out.len() == before {
            self.socket
                .io_read(|udp| {
                    self.receiver
                        .borrow_mut()
                        .read_vectored(&self.state, udp.into(), size, out)
                })
                .await?;
        }

        Ok(())
    }

    async fn send_transmit(&self, segment_size: Option<usize>, contents: &[u8]) -> Result<()> {
        let transmit = Transmit {
            segment_size,
            contents,
            destination: self.peer_addr()?,
            ecn: None,
            src_ip: None,
        };

        self.socket
            .io_write(|udp| self.state.try_send(udp.into(), &transmit))
            .await
    }
}

impl AsyncDatagramSocket for UdpSocket {
    fn set_read_timeout(&self, dur: Option<Duration>) -> Result<()> {
        self.read_timeout.set(dur);
        Ok(())
    }

    fn read_timeout(&self) -> Result<Option<Duration>> {
        Ok(self.read_timeout.get())
    }

    async fn send(&self, buf: &[u8]) -> Result<()> {
        //  self.send_transmit(None, buf).await
        let len = self.socket.send(buf).await?;
        if len != buf.len() {
            return Err(Error::new(ErrorKind::WriteZero, "datagram partially sent"));
        }
        Ok(())
    }

    async fn recv(&self, _: &mut [u8]) -> Result<usize> {
        // TODO: plain `recv(2)`. On a GRO-enabled socket this can return several
        // coalesced datagrams as one blob (and truncate the rest)
        unimplemented!()
    }

    async fn send_many(&self, size: u16, frames: impl Iterator<Item = &[u8]>) -> Result<()> {
        debug_assert!(size != 0);

        let size = size as usize;
        let max_segments = self.state.max_gso_segments().min(65_000 / size).max(1);

        // No GSO available (or segments too large to batch): send one by one.
        if max_segments == 1 {
            for frame in frames {
                check_frame(frame, size)?;
                self.send(frame).await?;
            }
            return Ok(());
        }

        let capacity = {
            let (lower, upper) = frames.size_hint();
            size * upper.unwrap_or(lower).clamp(1, max_segments)
        };

        let mut contents = Vec::with_capacity(capacity);
        let mut count = 0;

        for frame in frames {
            check_frame(frame, size)?;

            contents.extend_from_slice(frame);
            count += 1;

            // GSO requires every segment but the last to be exactly `size` bytes,
            // so a short frame always ends the current batch.
            if frame.len() < size || count == max_segments {
                self.send_transmit((count > 1).then_some(size), &contents)
                    .await?;

                contents.clear();
                count = 0;
            }
        }

        if count > 0 {
            self.send_transmit((count > 1).then_some(size), &contents)
                .await?;
        }

        Ok(())
    }

    async fn recv_many(&self, size: u16, out: &mut Vec<Box<[u8]>>) -> Result<()> {
        with_read_timeout(self.read_timeout()?, self.read_vectored(size, out)).await
    }
}

struct Receiver {
    buf: Vec<u8>,
    metas: Box<[RecvMeta; BATCH_SIZE]>,
}

impl Default for Receiver {
    fn default() -> Self {
        Self {
            buf: Vec::new(),
            metas: Box::new(array::from_fn(|_| RecvMeta::default())),
        }
    }
}

impl Receiver {
    fn read_vectored(
        &mut self,
        state: &UdpSocketState,
        socket: UdpSockRef,
        size: u16,
        out: &mut Vec<Box<[u8]>>,
    ) -> Result<usize> {
        let gro_buffer_size = state.gro_segments() * size as usize;

        self.buf.resize(gro_buffer_size * BATCH_SIZE, 0);

        let mut bufs = self.buf.chunks_mut(gro_buffer_size).map(IoSliceMut::new);
        let mut bufs: [_; BATCH_SIZE] = array::from_fn(|_| bufs.next().unwrap());

        let count = state.recv(socket, &mut bufs, &mut *self.metas)?;

        for (buf, meta) in bufs.into_iter().zip(&self.metas).take(count) {
            let len = meta.len.min(buf.len());
            let data = &buf[..len];
            let stride = if meta.stride == 0 { len } else { meta.stride };

            if data.is_empty() {
                out.push(Box::default());
            } else {
                out.extend(data.chunks(stride).map(Box::from));
            }
        }

        Ok(count)
    }
}

fn invalid_input(msg: &'static str) -> Error {
    Error::new(ErrorKind::InvalidInput, msg)
}

fn check_frame(frame: &[u8], size: usize) -> Result<()> {
    if frame.len() > size {
        return Err(invalid_input("frame larger than segment size"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{net::UdpSocket as StdUdpSocket, thread};

    const READ_TIMEOUT: Duration = Duration::from_secs(5);

    fn pair() -> Result<(UdpSocket, StdUdpSocket)> {
        let a = StdUdpSocket::bind("127.0.0.1:0")?;
        let b = StdUdpSocket::bind("127.0.0.1:0")?;

        a.connect(b.local_addr()?)?;
        b.connect(a.local_addr()?)?;

        let a = UdpSocket::try_from(a)?;

        a.set_read_timeout(Some(READ_TIMEOUT))?;
        b.set_read_timeout(Some(READ_TIMEOUT))?;

        Ok((a, b))
    }

    fn connected_pair() -> Result<(UdpSocket, UdpSocket)> {
        let (a, b) = pair()?;
        let b = UdpSocket::try_from(b)?;
        Ok((a, b))
    }

    async fn bind(addr: &str) -> Result<UdpSocket> {
        let socket = UdpSocket::bind(addr).await?;
        socket.set_read_timeout(Some(READ_TIMEOUT))?;
        Ok(socket)
    }

    fn collect(peer: StdUdpSocket, n: usize) -> thread::JoinHandle<Vec<Box<[u8]>>> {
        thread::spawn(move || {
            let mut buf = vec![0u8; u16::MAX as usize];
            (0..n)
                .map(|_| {
                    let len = peer
                        .recv(&mut buf)
                        .expect("peer timed out waiting for a datagram");

                    buf[..len].into()
                })
                .collect()
        })
    }

    fn frame(i: usize, len: usize) -> Vec<u8> {
        vec![i as u8; len]
    }

    fn frames(lens: &[usize]) -> Vec<Vec<u8>> {
        lens.iter()
            .enumerate()
            .map(|(i, &len)| frame(i, len))
            .collect()
    }

    async fn recv_n(sock: &UdpSocket, size: u16, n: usize) -> Result<Vec<Box<[u8]>>> {
        let mut out = Vec::with_capacity(n);
        while out.len() < n {
            sock.recv_many(size, &mut out).await?;
        }
        Ok(out)
    }

    fn assert_datagrams(got: &[Box<[u8]>], want: &[&str]) {
        assert_eq!(got.len(), want.len());

        for (got, expected) in got.iter().zip(want) {
            assert_eq!(&got[..], expected.as_bytes());
        }
    }

    fn assert_frames(got: &[Box<[u8]>], want: &[Vec<u8>]) {
        assert_eq!(got.len(), want.len());

        for (got, expected) in got.iter().zip(want) {
            assert_eq!(&got[..], *expected);
        }
    }

    async fn assert_send_many_delivers(size: u16, frames: Vec<Vec<u8>>) -> Result<()> {
        let (sock, peer) = pair()?;
        let rx = collect(peer, frames.len());

        sock.send_many(size, frames.iter().map(Vec::as_slice))
            .await?;

        assert_frames(&rx.join().unwrap(), &frames);
        Ok(())
    }

    #[nio::test]
    async fn read_timeout() -> Result<()> {
        let (a, b) = connected_pair()?;
        assert_eq!(a.read_timeout()?, b.read_timeout()?);
        Ok(())
    }

    #[nio::test]
    async fn unconnected_socket_reports_not_connected() -> Result<()> {
        let sock = bind("127.0.0.1:0").await?;

        assert_eq!(
            sock.peer_addr().unwrap_err().kind(),
            ErrorKind::NotConnected
        );

        let mut out = Vec::new();
        let err = sock.recv_many(1500, &mut out).await.unwrap_err();
        assert_eq!(err.kind(), ErrorKind::NotConnected);
        assert!(out.is_empty());
        Ok(())
    }

    // ------------------------------ Send ------------------------------

    #[nio::test]
    async fn send_delivers_one_datagram() -> Result<()> {
        let (sock, peer) = pair()?;
        let rx = collect(peer, 1);

        sock.send(b"hello").await?;
        assert_datagrams(&rx.join().unwrap(), &["hello"]);

        Ok(())
    }

    #[nio::test]
    async fn plain_send_is_never_segmented() -> Result<()> {
        let (sock, peer) = pair()?;

        let big = frame(0, 3000);
        let batch = frames(&[1000, 1000, 1000, 1000]);

        let rx = collect(peer, 1 + batch.len() + 1);

        sock.send(&big).await?;
        sock.send_many(1000, batch.iter().map(Vec::as_slice))
            .await?;
        sock.send(&big).await?;

        let mut want = vec![big.clone()];
        want.extend(batch);
        want.push(big);

        assert_frames(&rx.join().unwrap(), &want);
        Ok(())
    }

    // ------------------------------ Send Many ------------------------------

    #[nio::test]
    async fn send_many_full_frames_keep_their_boundaries() -> Result<()> {
        assert_send_many_delivers(1200, frames(&[1200; 8])).await
    }

    #[nio::test]
    async fn send_many_single_frame() -> Result<()> {
        assert_send_many_delivers(1200, frames(&[1200])).await?;
        assert_send_many_delivers(1200, frames(&[10])).await
    }

    #[nio::test]
    async fn send_many_short_last_frame() -> Result<()> {
        assert_send_many_delivers(1200, frames(&[1200, 1200, 1200, 1200, 1200, 300])).await
    }

    #[nio::test]
    async fn send_many_short_frame_in_the_middle() -> Result<()> {
        assert_send_many_delivers(1200, frames(&[1200, 1200, 300, 1200, 1200])).await?;
        assert_send_many_delivers(1200, frames(&[10, 1200, 1200, 20, 30, 1200])).await
    }

    #[nio::test]
    async fn send_many_more_frames_than_one_batch() -> Result<()> {
        assert_send_many_delivers(100, frames(&[100; 200])).await?;

        // 2 full batches of 64, plus a partial one ending in a short frame.
        let mut lens = vec![100; 130];
        lens.push(42);
        assert_send_many_delivers(100, frames(&lens)).await
    }

    /// `65_000 / size == 1`, so batching is impossible and every frame goes
    /// out through the plain `send` path.
    #[nio::test]
    async fn send_many_large_segments_fall_back_to_single_sends() -> Result<()> {
        assert_send_many_delivers(40_000, frames(&[40_000, 40_000, 12_345])).await
    }

    #[nio::test]
    async fn send_many_rejects_frames_larger_than_the_segment_size() -> Result<()> {
        let (sock, _peer) = pair()?;

        let bad = frames(&[1200, 1201]);
        let err = sock
            .send_many(1200, bad.iter().map(Vec::as_slice))
            .await
            .unwrap_err();

        assert_eq!(err.kind(), ErrorKind::InvalidInput);
        Ok(())
    }

    // ------------------------------ Recv Many ------------------------------

    #[nio::test]
    async fn recv_many_returns_datagrams_in_order() -> Result<()> {
        let (sock, peer) = pair()?;
        let sent = frames(&[100, 1, 1500, 700]);

        for frame in &sent {
            peer.send(frame)?;
        }

        let got = recv_n(&sock, 1500, sent.len()).await?;
        assert_frames(&got, &sent);
        Ok(())
    }

    #[nio::test]
    async fn recv_many_splits_equal_sized_datagrams() -> Result<()> {
        let (sock, peer) = pair()?;

        let sent = frames(&[1200; 12]);

        for frame in &sent {
            peer.send(frame)?;
        }

        let got = recv_n(&sock, 1500, sent.len()).await?;
        assert_frames(&got, &sent);
        Ok(())
    }

    #[nio::test]
    async fn recv_many_yields_empty_datagrams() -> Result<()> {
        let (sock, peer) = pair()?;

        peer.send(&[])?;

        let got = recv_n(&sock, 1500, 1).await?;
        assert_eq!(got.len(), 1);
        assert!(got[0].is_empty());
        Ok(())
    }

    #[nio::test]
    async fn recv_from_connected_socket_only() -> Result<()> {
        let (a, b) = connected_pair()?;

        b.send(b"B").await?;
        b.send(b"B").await?;

        let c = StdUdpSocket::bind("127.0.0.1:0")?;
        c.send_to(b"C", a.socket.local_addr()?)?;
        c.send_to(b"C", a.socket.local_addr()?)?;

        let out = recv_n(&a, 1500, 2).await?;
        assert_datagrams(&out, &["B", "B"]);

        a.set_read_timeout(Some(Duration::from_secs(1)))?;
        let mut more = Vec::new();
        assert!(a.recv_many(1500, &mut more).await.is_err());
        assert!(more.is_empty());
        Ok(())
    }

    #[nio::test]
    async fn recv_many_times_out() -> Result<()> {
        let (sock, _) = pair()?;
        sock.set_read_timeout(Some(Duration::from_secs(1)))?;

        let mut out = Vec::new();
        let err = sock.recv_many(1500, &mut out).await.unwrap_err();

        assert_eq!(err.kind(), ErrorKind::TimedOut);
        assert!(out.is_empty());
        Ok(())
    }

    #[nio::test]
    async fn send_many_to_recv_many_roundtrip() -> Result<()> {
        let (a, b) = connected_pair()?;

        let mut lens = vec![1200; 40];
        lens.push(300);
        let sent = frames(&lens);

        a.send_many(1200, sent.iter().map(Vec::as_slice)).await?;

        let got = recv_n(&b, 1200, sent.len()).await?;
        assert_frames(&got, &sent);
        Ok(())
    }
}
