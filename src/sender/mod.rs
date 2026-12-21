mod status;
mod utils;

pub mod congestion;
pub mod rtt_estimator;

use crate::{
    file::{AsyncFrameReader, FileReader},
    protocol::{AckFrame, DataFrame, DataFrameLike, FrameType},
    socket::AsyncDatagramSocket as DatagramSocket,
};
use anyhow::{Result, bail};
use congestion::LostList;
use rtt_estimator::RttEstimator;
pub use status::SendStatus;
use std::{
    io::{ErrorKind, Read, Seek},
    sync::Arc,
    time::{Duration, Instant},
};

pub struct FileSender<S> {
    socket: S,
    reader: AsyncFrameReader,

    lost_list: LostList,

    rtt_estimator: RttEstimator,
    outgoing: congestion::FlowControl,

    last_seen: Instant,
    pub conn_timeout: Duration,

    frame_size: u16,
    pending_frames: Vec<Box<[u8]>>,
}

impl<S> FileSender<S>
where
    S: DatagramSocket,
{
    pub fn new<T>(reader: FileReader<T>, socket: S) -> Self
    where
        T: Seek + Read + Send + 'static,
    {
        Self {
            frame_size: reader.frame_size(),
            pending_frames: Vec::new(),

            reader: AsyncFrameReader::new(reader, 8 * 1024),
            socket,
            lost_list: LostList::default(),
            rtt_estimator: RttEstimator::new(Duration::from_secs(3)),
            outgoing: congestion::FlowControl::new(10),
            last_seen: Instant::now(),
            conn_timeout: Duration::from_secs(7),
        }
    }

    async fn recv_frame(&mut self) -> std::io::Result<Box<[u8]>> {
        if self.pending_frames.is_empty() {
            self.socket
                .recv_many(self.frame_size, &mut self.pending_frames)
                .await?;
        }

        Ok(self.pending_frames.remove(0))
    }

    async fn recv_ack(&mut self) -> Result<Option<AckFrame>> {
        let rto = self.rtt_estimator.rto();
        self.socket.set_read_timeout(Some(rto))?;

        let frame = match self.recv_frame().await {
            Err(err) if matches!(err.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                return Ok(None);
            }
            data => data,
        }?;

        if FrameType::check(&frame)?.is_some() {
            return Ok(None); // Ignore TransferID Signal
        }

        AckFrame::try_from(&*frame).map(Some)
    }

    async fn next_frame_to_send(&mut self) -> Result<Option<DataFrame>> {
        // Retransmit lost frames first
        match self.lost_list.pop() {
            Some(frame) => Ok(Some(frame)),
            None => self.reader.next_frame().await,
        }
    }

    pub async fn init_send(&mut self, status: Arc<SendStatus>) -> Result<()> {
        let mut frames = Vec::new();

        loop {
            for _ in 0..self.outgoing.remaining_capacity() {
                let Some(data) = self.next_frame_to_send().await? else {
                    break;
                };
                frames.push(data);
            }

            self.socket
                .send_many(self.frame_size, frames.iter().map(DataFrame::as_bytes))
                .await?;

            for data in frames.drain(..) {
                self.outgoing.send(data);
                status.inc_sent();
            }

            if self.outgoing.is_empty() {
                return Ok(());
            }

            let time_since_last_seen = self.last_seen.elapsed();
            if time_since_last_seen > self.conn_timeout {
                bail!("connection timed out after {time_since_last_seen:.3?}");
            }

            let ack = self.recv_ack().await;

            let is_fin_ack = ack
                .as_ref()
                .is_err_and(|err| err.downcast_ref().is_some_and(FrameType::is_fin_ack));

            if is_fin_ack {
                return Ok(());
            }

            let rtts = ack?.map(|ack| {
                status.on_ack(&ack);
                self.last_seen = Instant::now();

                self.outgoing
                    .mark_as_complete(&ack)
                    .into_iter()
                    .chain(self.lost_list.mark_as_complete(ack))
            });

            for rtt in rtts.into_iter().flatten() {
                self.rtt_estimator.update(rtt.elapsed());
                status.set_rtt(self.rtt_estimator.srtt(), self.rtt_estimator.rto());
            }

            self.outgoing.process_lost(self.rtt_estimator.rto());
            if let Some(lost) = self
                .outgoing
                .take_lost_frames_if_flight_is_empty(&mut self.lost_list)
            {
                status.inc_lost(lost, self.outgoing.capacity() as u32);
            }
        }
    }
}
