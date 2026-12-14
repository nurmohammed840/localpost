pub mod async_udp;
pub mod quinn_udp;
mod utils;

use std::{io::Result, rc::Rc, time::Duration};

#[allow(async_fn_in_trait)]
pub trait AsyncDatagramSocket {
    fn set_read_timeout(&self, dur: Option<Duration>) -> Result<()>;
    fn read_timeout(&self) -> Result<Option<Duration>>;

    async fn send(&self, buf: &[u8]) -> Result<()>;
    async fn recv(&self, buf: &mut [u8]) -> Result<usize>;

    async fn send_many(&self, size: u16, bufs: impl Iterator<Item = &[u8]>) -> Result<()>;
    async fn recv_many(&self, size: u16, bufs: &mut Vec<Box<[u8]>>) -> Result<()>;
}

impl<T> AsyncDatagramSocket for Rc<T>
where
    T: AsyncDatagramSocket + ?Sized,
{
    fn set_read_timeout(&self, dur: Option<Duration>) -> Result<()> {
        T::set_read_timeout(self, dur)
    }

    fn read_timeout(&self) -> Result<Option<Duration>> {
        T::read_timeout(self)
    }

    async fn send(&self, buf: &[u8]) -> Result<()> {
        T::send(self, buf).await
    }

    async fn recv(&self, buf: &mut [u8]) -> Result<usize> {
        T::recv(self, buf).await
    }

    async fn send_many(&self, size: u16, bufs: impl Iterator<Item = &[u8]>) -> Result<()> {
        T::send_many(self, size, bufs).await
    }

    async fn recv_many(&self, size: u16, bufs: &mut Vec<Box<[u8]>>) -> Result<()> {
        T::recv_many(self, size, bufs).await
    }
}

#[cfg(not(windows))]
pub fn tcp_mss_of(socket: socket2::SockRef<'_>) -> Result<u32> {
    socket.tcp_mss()
}

/// Copied from `socket2::SockRef::tcp_mss`.
///
/// TCP_MAXSEG flag only supported in Windows 10 and newer versions.
#[cfg(windows)]
pub fn tcp_mss_of(socket: socket2::SockRef<'_>) -> Result<u32> {
    use std::{mem::size_of, os::windows::io::AsRawSocket};

    use windows_sys::Win32::Networking::WinSock::{
        IPPROTO_TCP, SOCKET, SOCKET_ERROR, TCP_MAXSEG, getsockopt,
    };

    let mut mss: i32 = 0;
    let mut len = size_of::<i32>() as i32;

    let ret = unsafe {
        getsockopt(
            socket.as_raw_socket() as SOCKET,
            IPPROTO_TCP,
            TCP_MAXSEG,
            (&mut mss as *mut i32).cast(),
            &mut len,
        )
    };

    if ret == SOCKET_ERROR {
        return Err(std::io::Error::last_os_error());
    }

    Ok(mss as u32)
}
