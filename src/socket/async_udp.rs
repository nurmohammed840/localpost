use crate::socket::utils::with_read_timeout;

use super::AsyncDatagramSocket;
use futures::FutureExt;
use log::trace;
use std::{
    cell::Cell,
    future::poll_fn,
    io::{self, ErrorKind, Result},
    net::{SocketAddr, ToSocketAddrs},
    task::Poll,
    time::Duration,
};

pub struct UdpSocket {
    pub socket: nio::net::UdpSocket,
    timeout: Cell<Option<Duration>>,
}

impl TryFrom<std::net::UdpSocket> for UdpSocket {
    type Error = io::Error;

    fn try_from(socket: std::net::UdpSocket) -> std::result::Result<Self, Self::Error> {
        let s = socket2::SockRef::from(&socket);

        s.set_send_buffer_size(16 * 1024 * 1024)?;
        s.set_recv_buffer_size(32 * 1024 * 1024)?;

        trace!(
            "SNDBUF: {}; RCVBUF: {}",
            s.send_buffer_size()?,
            s.recv_buffer_size()?
        );

        Ok(Self {
            socket: nio::net::UdpSocket::from_std(socket)?,
            timeout: Cell::new(None),
        })
    }
}

impl UdpSocket {
    pub async fn bind<A: ToSocketAddrs>(addr: A) -> Result<Self> {
        Self::try_from(std::net::UdpSocket::bind(addr)?)
    }

    async fn recv_now_or_never(&self, buf: &mut [u8]) -> Option<Result<usize>> {
        poll_fn(|cx| match self.socket.recv(buf).poll_unpin(cx) {
            Poll::Ready(x) => Poll::Ready(Some(x)),
            Poll::Pending => Poll::Ready(None),
        })
        .await
    }

    pub async fn recv_from(&self, buf: &mut [u8]) -> Result<(usize, SocketAddr)> {
        with_read_timeout(self.read_timeout()?, self.socket.recv_from(buf)).await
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

    async fn send_many(&self, _: u16, bufs: impl Iterator<Item = &[u8]>) -> Result<()> {
        for buf in bufs {
            self.socket.send(buf).await?;
        }
        Ok(())
    }

    async fn recv_many(&self, size: u16, bufs: &mut Vec<Box<[u8]>>) -> Result<()> {
        let limit = u8::MAX;
        let start = bufs.len();

        let mut buf = vec![0; size as usize];
        let len = self.recv(&mut buf).await?;
        bufs.push(buf[..len].into());

        loop {
            if bufs.len() - start >= limit.into() {
                break Ok(());
            }

            match self.recv_now_or_never(&mut buf).await {
                Some(len) => bufs.push(buf[..len?].into()),
                None => break Ok(()),
            }
        }
    }
}
