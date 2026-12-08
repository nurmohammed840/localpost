use std::{fs::File, path::PathBuf, sync::Arc, time::Duration};

use crate::{file::NoopFile, frb_generated::StreamSink, resource::Res, runtime::*};
use anyhow::{Context, Error, Result};
use flutter_rust_bridge::frb;
use localpost::{
    deps::*,
    endpoint::{self, Connection, Endpoint, FileRequest, Listener, Task},
    file::FileReader,
    receiver::RecvStatus,
    sender::SendStatus,
    status,
};
use qrcode::{render::svg, QrCode};

use log::info;

pub use localpost::protocol::{FileInfo, SystemInfo, TransferID};

#[frb(mirror(SystemInfo))]
pub struct _SystemInfo {
    pub os_name: String,
    pub os_version: String,
    pub os_type: String,
    pub architecture: String,
    pub hostname: String,
    pub port: u16,
}

#[frb(mirror(TransferID))]
pub struct _TransferID {
    pub udp_port: u16,
    pub id: Option<u32>,
}

#[frb(mirror(FileInfo))]
pub struct _FileInfo {
    pub tid: TransferID,
    pub name: Vec<u8>,
    pub size: u64,
    pub frame_size: u16,
    pub last_modified: u64,
}

#[frb(external)]
impl FileInfo {
    #[frb(sync)]
    pub fn num_of_frames(&self) -> u32 {}
}

pub struct AckCounter {
    pub cumulative: u32,
    pub selective: u32,
}

pub struct SendStats {
    pub ack: AckCounter,
    pub progress: u32,
    pub sent: u64,
    pub lost: u32,
    pub srtt: u32,
    pub rto: u32,
    pub window: u32,
}

pub struct RecvStats {
    pub ack: AckCounter,
    pub total: u64,
    pub duplicate: u32,
}

pub enum SendError {
    Canceled,
    Other(String),
}

#[frb(init)]
pub fn init_app() {
    init_async_runtime();
    super::logger::init_logger();
}

#[frb(opaque)]
pub struct Server {
    listener: Res<Listener>,
}

impl Server {
    pub fn bind(port: u16) -> Result<(Server, String, String)> {
        run(async move || {
            let ip = local_ip_address::local_ip()?;

            let listener = match Listener::listen((ip, port)).await {
                Err(_) if port != 0 => Listener::listen((ip, 0)).await,
                res => res,
            }?;

            let addr = listener.tcp.local_addr()?.to_string();

            info!("Listening {addr}");

            let svg = QrCode::new(addr.as_bytes())?
                .render::<svg::Color>()
                .quiet_zone(true)
                .build();

            Ok((listener.into(), addr, svg))
        })
    }

    pub fn run(self, sink: StreamSink<(ResConnection, SystemInfo)>) {
        run(async move || loop {
            let sent = match self.listener.accept().await {
                Ok((conn, info)) => sink.add((conn.into(), info)),
                Err(error) => sink.add_error(error),
            };

            if sent.is_err() {
                break;
            }
        })
    }
}

#[frb(opaque)]
pub struct ResConnection {
    conn: Res<Connection>,
}

impl ResConnection {
    pub fn handshake(self) -> Result<(ResEndpoint, String, u32)> {
        run(async move || {
            let endpoint = self.conn.take().handshake().await?;
            let peer_addr = endpoint.peer_addr();

            let mss = endpoint.tcp_mss();
            Ok((endpoint.into(), peer_addr.to_string(), mss))
        })
    }
}

#[frb(opaque)]
pub struct ResEndpoint {
    endpoint: Arc<Res<Endpoint>>,
}

impl ResEndpoint {
    pub fn open(
        addr: String,
        timeout_ms: u64,
        server_port: u16,
    ) -> Result<(ResEndpoint, SystemInfo, u32)> {
        run(async move || {
            let (endpoint, info) =
                Endpoint::open_with_timeout(addr, Duration::from_millis(timeout_ms), server_port)
                    .await?;

            let mss = endpoint.tcp_mss();
            Ok((endpoint.into(), info, mss))
        })
    }

    pub fn send_file(
        &self,
        file: ResFileReader,
        status: &ResSendStatus,
    ) -> Result<(ResTaskAbortHandle, ResTask), SendError> {
        let status = status.inner.clone();
        let endpoint = self.endpoint.clone();
        let task = run(async move || endpoint.send(file.reader, file.file_info, status).await)
            .map_err(SendError::from)?;

        Ok((
            ResTaskAbortHandle {
                handle: task.abort_handle(),
            },
            ResTask { task },
        ))
    }

    pub fn accept_requests(&self, sink: StreamSink<ResFileRequest>) {
        let endpoint = self.endpoint.clone();

        run(async move || {
            while let Some(result) = endpoint.accept_request().await.transpose() {
                let sent = match result {
                    Ok(request) => sink.add(request.into()),
                    Err(error) => sink.add_error(error),
                };
                if sent.is_err() {
                    break;
                }
            }
        })
    }

    pub fn disconnect(&self) -> Result<()> {
        let endpoint = self.endpoint.clone();
        run(async move || endpoint.disconnect().await)
    }
}

#[frb(opaque)]
pub struct ResFileRequest {
    req: Arc<Res<FileRequest>>,
}

impl ResFileRequest {
    pub fn file_info(&self) -> Result<FileInfo> {
        let req = self.req.clone();
        run(async move || req.file_info().await)
    }

    pub fn receive(
        self,
        file: ResFile,
        status: &ResRecvStatus,
    ) -> Result<(ResTaskAbortHandle, ResTask)> {
        let status = status.inner.clone();
        let task = run(async move || self.req.arc_inner()?.receive(file.inner, status).await)?;

        Ok((
            ResTaskAbortHandle {
                handle: task.abort_handle(),
            },
            ResTask { task },
        ))
    }

    pub fn receive_without_saving(
        self,
        status: &ResRecvStatus,
    ) -> Result<(ResTaskAbortHandle, ResTask)> {
        let file = NoopFile::default();
        let status = status.inner.clone();
        let task = run(async move || self.req.arc_inner()?.receive(file, status).await)?;

        Ok((
            ResTaskAbortHandle {
                handle: task.abort_handle(),
            },
            ResTask { task },
        ))
    }

    pub fn close_without_response(self) -> Result<()> {
        run(async move || self.req.arc_inner()?.close_without_response().await)
    }
}

#[frb(opaque)]
pub struct ResFile {
    inner: File,
}

impl ResFile {
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    pub fn create(_name: String, _truncate: bool) -> Result<Self> {
        unreachable!()
    }

    #[cfg(any(target_os = "windows", target_os = "linux"))]
    pub fn create(name: String, truncate: bool) -> Result<Self> {
        let dir = dirs::download_dir()
            .or_else(dirs::home_dir)
            .context("could not determine download or home directory")?;

        let path = dir.join(name);

        let inner = File::options()
            .truncate(truncate)
            .create(true)
            .write(true)
            .open(path)?;

        Ok(Self { inner })
    }

    #[frb(sync)]
    #[cfg(not(target_os = "android"))]
    pub fn open(_fd: i32, _truncate: bool) -> Result<Self> {
        unreachable!()
    }

    #[frb(sync)]
    #[cfg(target_os = "android")]
    pub fn open(fd: i32, truncate: bool) -> Result<Self> {
        use std::io::{Seek, SeekFrom};
        use std::os::fd::FromRawFd;
        // SAFETY: `fd` was detached on the Android side, so we are its sole owner,
        // and it is closed exactly once when `file` drops.
        let mut file = unsafe { File::from_raw_fd(fd) };

        if truncate {
            file.set_len(0)?;
        }

        file.seek(SeekFrom::Start(0))?;
        Ok(Self { inner: file })
    }
}

#[frb(opaque)]
pub struct ResFileReader {
    reader: FileReader<File>,
    file_info: FileInfo,
}

impl ResFileReader {
    #[frb(sync)]
    pub fn from_fd(fd: i32, name: String, frame_size: u16) -> Result<Self> {
        let file = ResFile::open(fd, false)?;

        let (reader, file_info) =
            FileReader::from(file.inner, name.into(), frame_size, FileReader::BUFFER_SIZE)?;

        Ok(Self { reader, file_info })
    }

    #[frb(sync)]
    pub fn from_path(path: String, frame_size: u16) -> Result<Self> {
        let (reader, file_info) = FileReader::open(path, frame_size)?;
        Ok(Self { reader, file_info })
    }

    #[frb(sync)]
    pub fn info(&self) -> FileInfo {
        self.file_info.clone()
    }
}

pub struct ResSendStatus {
    inner: Arc<SendStatus>,
}

impl ResSendStatus {
    #[frb(sync)]
    pub fn new() -> Self {
        Self {
            inner: SendStatus::new(),
        }
    }

    #[frb(sync)]
    pub fn read(&self) -> SendStats {
        let (srtt, rto) = self.inner.rtt();
        SendStats {
            ack: (&self.inner.ack_counter).into(),
            progress: self.inner.progress(),
            sent: self.inner.sent(),
            lost: self.inner.lost(),
            window: self.inner.window(),
            srtt,
            rto,
        }
    }
}

#[frb(opaque)]
pub struct ResRecvStatus {
    inner: Arc<RecvStatus>,
}

impl ResRecvStatus {
    #[frb(sync)]
    pub fn new() -> Self {
        Self {
            inner: RecvStatus::new(),
        }
    }

    #[frb(sync)]
    pub fn read(&self) -> RecvStats {
        let (total, duplicate) = self.inner.total_and_duplicate_count();
        RecvStats {
            ack: (&self.inner.ack_counter).into(),
            total,
            duplicate,
        }
    }
}

// ---

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
pub fn pick_file(from_dir: Option<String>) -> Option<String> {
    unreachable!()
}

#[cfg(any(target_os = "windows", target_os = "linux"))]
pub fn pick_file(from_dir: Option<String>) -> Option<String> {
    let mut dialog = rfd::FileDialog::new()
        .set_title("Select file to send")
        .set_show_hidden_files(true);

    let dir = from_dir
        .map(PathBuf::from)
        .filter(|p| p.is_dir())
        .or_else(dirs::download_dir)
        .or_else(dirs::home_dir);

    if let Some(path) = dir {
        dialog = dialog.set_directory(path);
    }

    dialog.pick_file().map(|p| p.to_string_lossy().into_owned())
}

// ---

#[frb(opaque)]
pub struct ResTaskAbortHandle {
    handle: nio::AbortHandle,
}

impl ResTaskAbortHandle {
    #[frb(sync)]
    pub fn abort(self) {
        self.handle.abort();
    }
}

#[frb(opaque)]
pub struct ResTask {
    task: Task,
}

impl ResTask {
    pub fn wait(self) -> Result<()> {
        block_on(self.task)?
    }
}

// ---

impl From<&status::AckCounter> for AckCounter {
    fn from(ack_counter: &status::AckCounter) -> Self {
        let (selective, cumulative) = ack_counter.count();
        Self {
            selective,
            cumulative,
        }
    }
}

// ---

impl From<Listener> for Server {
    fn from(value: Listener) -> Self {
        Self {
            listener: value.into(),
        }
    }
}

impl From<Connection> for ResConnection {
    fn from(value: Connection) -> Self {
        Self { conn: value.into() }
    }
}

impl From<Endpoint> for ResEndpoint {
    fn from(value: Endpoint) -> Self {
        Self {
            endpoint: Arc::new(value.into()),
        }
    }
}

impl From<FileRequest> for ResFileRequest {
    fn from(req: FileRequest) -> Self {
        Self {
            req: Arc::new(Res::from(req)),
        }
    }
}

// ---

impl From<Error> for SendError {
    fn from(e: Error) -> Self {
        match e.downcast::<endpoint::error::Canceled>() {
            Ok(_) => Self::Canceled,
            Err(e) => Self::Other(e.to_string()),
        }
    }
}
