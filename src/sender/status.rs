use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};
use std::time::Duration;
use std::{fmt, sync::Arc};

use crate::protocol::AckFrame;
use crate::status::AckCounter;

#[derive(Default)]
pub struct SendStatus {
    pub ack_counter: AckCounter,
    progress: AtomicU32,

    sent: AtomicU64,
    lost: AtomicU32,

    rtt: AtomicU64,
    window: AtomicU32,
}

impl SendStatus {
    #[must_use]
    pub fn new() -> Arc<Self> {
        Default::default()
    }

    pub fn inc_sent(&self) {
        self.sent.fetch_add(1, Relaxed);
    }

    pub fn inc_lost(&self, num: usize, window: u32) {
        self.lost.fetch_add(num as u32, Relaxed);
        self.set_window(window);
    }

    pub fn sent(&self) -> u64 {
        self.sent.load(Relaxed)
    }

    pub fn lost(&self) -> u32 {
        self.lost.load(Relaxed)
    }

    pub fn on_ack(&self, ack: &AckFrame) {
        self.ack_counter.increase(ack);
        self.progress.fetch_max(ack.cumulative, Relaxed);
    }

    pub fn progress(&self) -> u32 {
        self.progress.load(Relaxed)
    }

    pub fn set_rtt(&self, srtt: Duration, rto: Duration) {
        let v = (u64::from(to_ms(srtt)) << 32) | u64::from(to_ms(rto));
        self.rtt.store(v, Relaxed);
    }

    pub fn rtt(&self) -> (u32, u32) {
        let v = self.rtt.load(Relaxed);
        ((v >> 32) as u32, v as u32)
    }

    pub fn set_window(&self, window: u32) {
        self.window.store(window, Relaxed);
    }

    pub fn window(&self) -> u32 {
        self.window.load(Relaxed)
    }
}

fn to_ms(d: Duration) -> u32 {
    u32::try_from(d.as_millis()).unwrap_or(u32::MAX)
}

impl fmt::Debug for SendStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SendStatus")
            .field("sent", &self.sent())
            .field("lost", &self.lost())
            .field("acks", &self.ack_counter)
            .finish()
    }
}
