use std::{
    array,
    cell::{Cell, RefCell},
    io::{Error, ErrorKind, IoSliceMut, Result},
    net::{SocketAddr, ToSocketAddrs},
    time::Duration,
};

use log::trace;
use quinn_udp::{BATCH_SIZE, RecvMeta, Transmit, UdpSockRef, UdpSocketState};
use socket2::SockRef;

use crate::socket::{AsyncDatagramSocket, utils::with_read_timeout};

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
        let s = SockRef::from(&socket);

        s.set_send_buffer_size(16 * 1024 * 1024)?;
        s.set_recv_buffer_size(32 * 1024 * 1024)?;

        trace!(
            "SNDBUF: {}; RCVBUF: {}",
            s.send_buffer_size()?,
            s.recv_buffer_size()?
        );

        let state = UdpSocketState::new((&socket).into())?;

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

    /// Waits until at least one datagram is queued.
    async fn read_vectored(&self, size: u16, out: &mut Vec<Box<[u8]>>) -> Result<()> {
        let before = out.len();

        while out.len() == before {
            self.socket
                .io_read(|udp| {
                    self.receiver.borrow_mut().read_vectored(
                        &self.state,
                        udp.into(),
                        self.peer_addr()?,
                        size,
                        out,
                    )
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

    async fn recv(&self, buf: &mut [u8]) -> Result<usize> {
        with_read_timeout(self.read_timeout()?, self.socket.recv(buf)).await
    }

    async fn send_many(&self, size: u16, frames: impl Iterator<Item = &[u8]>) -> Result<()> {
        let size = size as usize;
        let max_segments = self.state.max_gso_segments();

        if max_segments <= 1 {
            for frame in frames {
                self.send(frame).await?;
            }
            return Ok(());
        }

        let max_segments = max_segments.min(65_000 / size.max(1)).max(1);

        let capacity = {
            let (lower, upper) = frames.size_hint();
            size * upper.unwrap_or(lower).clamp(1, max_segments)
        };

        let mut contents = Vec::with_capacity(capacity);
        let mut count = 0;

        for frame in frames {
            if frame.len() > size {
                return Err(Error::new(
                    ErrorKind::InvalidInput,
                    "frame larger than segment size",
                ));
            }
            contents.extend_from_slice(frame);
            count += 1;

            if frame.len() < size || count == max_segments {
                let segment = (count > 1).then_some(size);
                self.send_transmit(segment, &contents).await?;
                contents.clear();
                count = 0;
            }
        }

        if count > 0 {
            self.send_transmit(Some(size), &contents).await?;
        }

        Ok(())
    }

    async fn recv_many(&self, size: u16, out: &mut Vec<Box<[u8]>>) -> Result<()> {
        with_read_timeout(self.read_timeout()?, async {
            self.read_vectored(size, out).await?;
            Ok(())
        })
        .await
    }
}

#[derive(Default)]
struct Receiver {
    buf: Vec<u8>,
    metas: Box<[RecvMeta; BATCH_SIZE]>,
}

impl Receiver {
    fn read_vectored(
        &mut self,
        state: &UdpSocketState,
        socket: UdpSockRef,
        peer_addr: SocketAddr,
        size: u16,
        out: &mut Vec<Box<[u8]>>,
    ) -> Result<usize> {
        let gro_buffer_size = state.gro_segments() * size as usize;

        self.buf.resize(gro_buffer_size * BATCH_SIZE, 0);

        let mut bufs = self.buf.chunks_mut(gro_buffer_size).map(IoSliceMut::new);
        let mut bufs: [_; BATCH_SIZE] = array::from_fn(|_| bufs.next().unwrap());

        let count = state.recv(socket, &mut bufs, &mut *self.metas)?;

        for (buf, meta) in bufs.into_iter().zip(&self.metas).take(count) {
            if meta.addr != peer_addr {
                continue;
            }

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
