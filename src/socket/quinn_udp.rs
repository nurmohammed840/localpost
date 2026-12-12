use std::{
    array,
    cell::{Cell, RefCell},
    io::{self, ErrorKind, IoSliceMut, Result},
    net::{SocketAddr, ToSocketAddrs},
    time::Duration,
};

use log::trace;
use quinn_udp::{BATCH_SIZE, RecvMeta, UdpSockRef, UdpSocketState};
use socket2::SockRef;

use crate::socket::{AsyncDatagramSocket, utils::with_read_timeout};

pub struct UdpSocket {
    pub socket: nio::net::UdpSocket,
    timeout: Cell<Option<Duration>>,
    state: UdpSocketState,
    peer_addr: SocketAddr,
    receiver: RefCell<Receiver>,
}

impl TryFrom<std::net::UdpSocket> for UdpSocket {
    type Error = io::Error;

    fn try_from(socket: std::net::UdpSocket) -> std::result::Result<Self, Self::Error> {
        let s = SockRef::from(&socket);

        s.set_send_buffer_size(16 * 1024 * 1024)?;
        s.set_recv_buffer_size(32 * 1024 * 1024)?;

        trace!(
            "SNDBUF: {}; RCVBUF: {}",
            s.send_buffer_size()?,
            s.recv_buffer_size()?
        );

        let state = UdpSocketState::new((&socket).into())?;
        let peer_addr = socket.peer_addr()?;

        Ok(Self {
            socket: nio::net::UdpSocket::from_std(socket)?,
            timeout: Cell::new(None),
            state,
            peer_addr,
            receiver: RefCell::default(),
        })
    }
}

impl UdpSocket {
    pub async fn bind<A: ToSocketAddrs>(addr: A) -> Result<Self> {
        Self::try_from(std::net::UdpSocket::bind(addr)?)
    }

    /// Waits until at least one datagram is queued.
    async fn fill(&self, size: u16, out: &mut Vec<Box<[u8]>>) -> io::Result<()> {
        loop {
            let count = self
                .socket
                .io_read(|socket| {
                    self.receiver.borrow_mut().read(
                        &self.state,
                        socket.into(),
                        self.peer_addr,
                        size,
                        out,
                    )
                })
                .await?;

            if count != 0 {
                break Ok(());
            }
        }
    }
}

impl AsyncDatagramSocket for UdpSocket {
    fn set_read_timeout(&self, dur: Option<Duration>) -> Result<()> {
        self.timeout.set(dur);
        Ok(())
    }

    fn read_timeout(&self) -> Result<Option<Duration>> {
        Ok(self.timeout.get())
    }

    async fn send(&self, buf: &[u8]) -> Result<()> {
        let len = self.socket.send(buf).await?;
        if len != buf.len() {
            return Err(io::Error::new(
                ErrorKind::WriteZero,
                "datagram partially sent",
            ));
        }
        Ok(())
    }

    async fn recv(&self, buf: &mut [u8]) -> Result<usize> {
        with_read_timeout(self.read_timeout()?, self.socket.recv(buf)).await
    }

    async fn send_many(&self, _: impl Iterator<Item = &[u8]>) -> Result<()> {
        todo!()
    }

    async fn recv_many(&self, out: &mut Vec<Box<[u8]>>, size: u16) -> Result<()> {
        with_read_timeout(self.read_timeout()?, async {
            self.fill(size, out).await?;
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
    fn read(
        &mut self,
        state: &UdpSocketState,
        socket: UdpSockRef,
        peer_addr: SocketAddr,
        size: u16,
        out: &mut Vec<Box<[u8]>>,
    ) -> Result<usize> {
        let segment_size = state.gro_segments() * size as usize;

        self.buf.resize(segment_size * BATCH_SIZE, 0);

        let mut bufs = self.buf.chunks_mut(segment_size).map(IoSliceMut::new);
        let mut bufs: [_; BATCH_SIZE] = array::from_fn(|_| bufs.next().unwrap());

        let count = state.recv(socket, &mut bufs, &mut *self.metas)?;

        for (buf, meta) in bufs.into_iter().zip(&self.metas).take(count) {
            if meta.addr != peer_addr {
                continue;
            }

            let data = &buf[..meta.len];

            if !data.is_empty() {
                out.extend(data.chunks(meta.stride).map(Box::from));
            }
        }

        Ok(count)
    }
}
