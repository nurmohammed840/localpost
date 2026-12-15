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
    socket: nio::net::UdpSocket,
    peer_addr: Cell<Option<SocketAddr>>,
    receiver: RefCell<Receiver>,
    read_timeout: Cell<Option<Duration>>,
}

impl TryFrom<std::net::UdpSocket> for UdpSocket {
    type Error = Error;

    fn try_from(socket: std::net::UdpSocket) -> Result<Self> {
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
            read_timeout: Cell::new(None),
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
        let len = self.socket.send(buf).await?;
        if len != buf.len() {
            return Err(Error::new(ErrorKind::WriteZero, "datagram partially sent"));
        }
        Ok(())
    }

    // TODO: plain `recv(2)`. On a GRO-enabled socket this can return several
    // coalesced datagrams as one blob (and truncate the rest), so this is only
    // correct if GRO is off for this socket.
    async fn recv(&self, buf: &mut [u8]) -> Result<usize> {
        with_read_timeout(self.read_timeout()?, self.socket.recv(buf)).await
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
