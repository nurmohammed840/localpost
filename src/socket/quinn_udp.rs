use std::{
    cell::Cell,
    io::{self, ErrorKind, Result},
    net::ToSocketAddrs,
    time::Duration,
};

use log::trace;
use quinn_udp::UdpSocketState;
use socket2::SockRef;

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
