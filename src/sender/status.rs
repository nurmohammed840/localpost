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

    srtt_ms: AtomicU32,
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

    pub fn set_srtt(&self, srtt: Duration) {
        self.srtt_ms.store(srtt.as_millis() as u32, Relaxed);
    }

    pub fn set_window(&self, window: u32) {
        self.window.store(window, Relaxed);
    }

    pub fn srtt_ms(&self) -> u32 {
        self.srtt_ms.load(Relaxed)
    }

    pub fn window(&self) -> u32 {
        self.window.load(Relaxed)
    }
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
