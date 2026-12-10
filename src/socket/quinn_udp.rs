use std::{
    cell::Cell,
    io::{self, ErrorKind, Result},
    net::ToSocketAddrs,
    time::Duration,
};

use log::trace;
use quinn_udp::UdpSocketState;
use socket2::SockRef;

use crate::socket::AsyncDatagramSocket;

pub struct UdpSocket {
    pub socket: nio::net::UdpSocket,
    timeout: Cell<Option<Duration>>,
    state: UdpSocketState,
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

        Ok(Self {
            socket: nio::net::UdpSocket::from_std(socket)?,
            timeout: Cell::new(None),
            state,
        })
    }
}

impl UdpSocket {
    pub async fn bind<A: ToSocketAddrs>(addr: A) -> Result<Self> {
        Self::try_from(std::net::UdpSocket::bind(addr)?)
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
        todo!()
    }

    async fn recv(&self, buf: &mut [u8]) -> Result<usize> {
        todo!()
    }

    async fn recv_many(&self, bufs: &mut Vec<Box<[u8]>>, size: u16, limit: u8) -> Result<()> {
        todo!()
    }
}
