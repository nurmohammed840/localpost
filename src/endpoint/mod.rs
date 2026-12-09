pub mod error;
pub mod frame;
pub mod handshake;
pub mod mux;

use crate::{
    file::{FileReader, FileWriter},
    protocol::{FileInfo, FrameType, Message, SystemInfo, TransferID},
    receiver::{FileReceiver, RecvStatus},
    sender::{FileSender, SendStatus},
    socket::{AsyncDatagramSocket, async_udp::UdpSocket, tcp_mss_of},
};
use anyhow::{Result, bail};
use nio::net::{TcpListener, TcpStream};
use std::{
    cell::RefCell,
    fmt::Debug,
    fs::File,
    io::{self, ErrorKind, Seek, Write},
    net::{SocketAddr, ToSocketAddrs},
    rc::Rc,
    sync::Arc,
    time::Duration,
};
use yamux::Mode;

pub type Task<R = ()> = nio::JoinHandle<Result<R>>;

pub fn create_udp_socket(local_addr: SocketAddr) -> Result<UdpSocket> {
    let socket = std::net::UdpSocket::bind((local_addr.ip(), 0))?;
    let socket = UdpSocket::try_from(socket)?;
    socket.set_read_timeout(Some(Duration::from_secs(30)))?;
    Ok(socket)
}

pub struct Listener {
    pub tcp: TcpListener,
}

impl Listener {
    pub async fn listen(addr: impl ToSocketAddrs) -> Result<Self> {
        Ok(Self {
            tcp: TcpListener::bind(addr).await?,
        })
    }

    pub async fn accept(&self) -> Result<(Connection, SystemInfo)> {
        let conn = self.tcp.accept().await?;
        let mut stream = conn.connect().await?;

        let hello = handshake::read_hello(&mut stream).await?;
        Ok((Connection { stream }, hello.info))
    }
}
pub struct Connection {
    stream: TcpStream,
}

impl Connection {
    pub async fn handshake(mut self) -> Result<Endpoint> {
        let local_addr = self.stream.local_addr()?;
        handshake::send_hello(&mut self.stream, local_addr.port()).await?;

        let mss = tcp_mss_of(socket2::SockRef::from(self.stream.as_ref()))?;

        Ok(Endpoint {
            local_addr,
            peer_addr: self.stream.peer_addr()?,
            endpoint: mux::Endpoint::server(self.stream),
            mode: Mode::Server,
            mss,
        })
    }
}

pub struct Endpoint {
    endpoint: mux::Endpoint,
    local_addr: SocketAddr,
    peer_addr: SocketAddr,
    mss: u32,
    mode: Mode,
}

impl Endpoint {
    pub async fn open(addr: impl ToSocketAddrs, port: u16) -> Result<(Self, SystemInfo)> {
        let mut stream = TcpStream::connect(addr).await?;

        handshake::send_hello(&mut stream, port).await?;
        let hello = handshake::read_hello(&mut stream).await?;

        let mss = tcp_mss_of(socket2::SockRef::from(stream.as_ref()))?;

        Ok((
            Self {
                local_addr: stream.local_addr()?,
                peer_addr: stream.peer_addr()?,
                endpoint: mux::Endpoint::client(stream),
                mode: Mode::Client,
                mss,
            },
            hello.info,
        ))
    }

    pub async fn open_with_timeout(
        addr: impl ToSocketAddrs + Debug,
        duration: Duration,
        port: u16,
    ) -> Result<(Self, SystemInfo)> {
        match nio::timeout(duration, Self::open(&addr, port)).await {
            None => bail!("Connection to {addr:?} timed out after {duration:?}"),
            Some(conn) => conn,
        }
    }

    pub async fn disconnect(&self) -> Result<()> {
        self.endpoint.close().await?;
        Ok(())
    }

    pub async fn accept_request(&self) -> Result<Option<FileRequest>> {
        let req = self
            .endpoint
            .accept_stream()
            .await?
            .map(|stream| FileRequest {
                stream,
                info: RefCell::new(None),
                local_addr: self.local_addr,
                peer_addr: self.peer_addr,
                mode: self.mode,
            });

        Ok(req)
    }

    pub async fn send(
        &self,
        reader: FileReader<File>,
        mut file_info: FileInfo,
        status: Arc<SendStatus>,
    ) -> Result<Task> {
        let stream = self.endpoint.create_stream().await?;

        let sender = create_udp_socket(self.local_addr)?;
        file_info.tid.udp_port = sender.socket.local_addr()?.port();

        match self.mode {
            Mode::Client => {
                let tid = send_file_info(file_info, stream).await?;

                let receiver_socket_addr = (self.peer_addr.ip(), tid.udp_port);
                sender.socket.connect(receiver_socket_addr).await?;

                let task = nio::spawn_local(async {
                    FileSender::new(reader, sender).init_send(status).await
                });

                Ok(task)
            }
            Mode::Server => {
                let random_id = fastrand::u32(..);
                file_info.tid.id = Some(random_id);

                let task = nio::spawn_local(async move {
                    wait_for_signal(&sender, random_id).await?;
                    FileSender::new(reader, sender).init_send(status).await
                });

                let _ = send_file_info(file_info, stream).await?;

                Ok(task)
            }
        }
    }

    pub const fn peer_addr(&self) -> SocketAddr {
        self.peer_addr
    }

    pub fn tcp_mss(&self) -> u32 {
        self.mss
    }
}

async fn send_file_info(file_info: FileInfo, stream: mux::Stream) -> Result<TransferID> {
    stream.send_last(Message::Write(file_info.clone())).await?;

    match stream.recv().await?.tid() {
        Err(err)
            if err
                .downcast_ref()
                .map(io::Error::kind)
                .is_some_and(|kind| kind == ErrorKind::UnexpectedEof) =>
        {
            Err(error::Canceled.into())
        }
        res => res,
    }
}

pub struct FileRequest {
    info: RefCell<Option<FileInfo>>,
    stream: mux::Stream,
    local_addr: SocketAddr,
    peer_addr: SocketAddr,
    mode: Mode,
}

impl FileRequest {
    pub async fn file_info(&self) -> Result<FileInfo> {
        let cached = self.info.borrow().clone();
        if let Some(info) = cached {
            return Ok(info);
        }

        let info: FileInfo = self.stream.recv().await?.file_info()?;

        *self.info.borrow_mut() = Some(info.clone());
        Ok(info)
    }

    pub async fn notify_ready(
        self,
        receiver: Rc<UdpSocket>,
        status: Arc<RecvStatus>,
        tid: TransferID,
    ) -> Result<()> {
        self.stream.send_last(Message::TID(tid)).await?;

        match self.mode {
            Mode::Server => Ok(()),
            Mode::Client => {
                let signal_ready = FrameType::SignalReady(tid).to_bytes()?;

                for _ in 0..10 {
                    receiver.send(&signal_ready).await?;
                    nio::sleep(Duration::from_millis(500)).await;

                    if status.recv_count() > 0 {
                        return Ok(());
                    }
                }

                bail!("no response");
            }
        }
    }

    pub async fn receive(
        self,
        file: impl Write + Seek + Send + 'static,
        status: Arc<RecvStatus>,
    ) -> Result<Task> {
        let mut file_info = self.file_info().await?.clone();
        let receiver = Rc::new(create_udp_socket(self.local_addr)?);
        let sender_socket_addr = (self.peer_addr.ip(), file_info.tid.udp_port);

        receiver.socket.connect(sender_socket_addr).await?;
        file_info.tid.udp_port = receiver.socket.local_addr()?.port();

        let send_signal =
            nio::spawn_local(self.notify_ready(receiver.clone(), status.clone(), file_info.tid));

        let writer = FileWriter::new(file, file_info.frame_size);
        let receiver = FileReceiver::new(writer, receiver, &file_info);
        let task = nio::spawn_local(async { receiver.init_receive(status).await });

        send_signal.await??;
        Ok(task)
    }

    pub async fn close_without_response(self) -> Result<()> {
        self.stream.close_write().await?;
        Ok(())
    }
}

async fn wait_for_signal(sender: &UdpSocket, random_id: u32) -> Result<()> {
    let mut buf = vec![0; 32];
    let (len, addr) = sender.recv_from(&mut buf).await?;

    let Some(tid) = FrameType::check(&buf[..len])? else {
        bail!("received an invalid signal frame from {addr}");
    };

    if tid.udp_port != addr.port() {
        bail!(
            "UDP port mismatch from {addr}: expected {}, got {}",
            addr.port(),
            tid.udp_port,
        );
    }

    if tid.id != Some(random_id) {
        bail!("received unexpected transfer ID from {addr}");
    }

    sender.socket.connect(addr).await?;
    Ok(())
}
