use flutter_rust_bridge::frb;
use localpost::deps::{flume, log};
use log::{LevelFilter, Log, Metadata, Record};
use std::sync::LazyLock;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::frb_generated::StreamSink;

#[derive(Clone, Copy, Debug)]
pub enum LogLevel {
    Off,
    Error,
    Warn,
    Info,
    Debug,
    Trace,
}

#[derive(Clone, Debug)]
pub struct LogEntry {
    pub time_millis: i64,
    pub level: LogLevel,
    pub target: String,
    pub message: String,
}

#[frb(ignore)]
pub fn init_logger() {
    let _ = log::set_logger(&LOGGER);

    let lvl = if cfg!(debug_assertions) {
        LevelFilter::Debug
    } else {
        LevelFilter::Error
    };

    log::set_max_level(lvl)
}

#[frb(sync)]
pub fn set_log_level(level: LogLevel) {
    log::set_max_level(match level {
        LogLevel::Off => LevelFilter::Off,
        LogLevel::Error => LevelFilter::Error,
        LogLevel::Warn => LevelFilter::Warn,
        LogLevel::Info => LevelFilter::Info,
        LogLevel::Debug => LevelFilter::Debug,
        LogLevel::Trace => LevelFilter::Trace,
    });
}

#[frb(sync)]
pub fn get_log_level() -> LogLevel {
    match log::max_level() {
        LevelFilter::Off => LogLevel::Off,
        LevelFilter::Error => LogLevel::Error,
        LevelFilter::Warn => LogLevel::Warn,
        LevelFilter::Info => LogLevel::Info,
        LevelFilter::Debug => LogLevel::Debug,
        LevelFilter::Trace => LogLevel::Trace,
    }
}

pub fn create_log_stream(sink: StreamSink<LogEntry>) {
    init_logger();
    for entry in CHANNEL.rx.iter() {
        if sink.add(entry).is_err() {
            break;
        }
    }
}

impl<'a> From<&Record<'a>> for LogEntry {
    fn from(r: &Record) -> Self {
        Self {
            time_millis: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_millis() as i64)
                .unwrap_or(0),
            level: match r.level() {
                log::Level::Error => LogLevel::Error,
                log::Level::Warn => LogLevel::Warn,
                log::Level::Info => LogLevel::Info,
                log::Level::Debug => LogLevel::Debug,
                log::Level::Trace => LogLevel::Trace,
            },
            target: r.target().to_string(),
            message: r.args().to_string(),
        }
    }
}

// --------------------------------------------------

struct Channel<T> {
    tx: flume::Sender<T>,
    rx: flume::Receiver<T>,
}

static CHANNEL: LazyLock<Channel<LogEntry>> = LazyLock::new(|| {
    let (tx, rx) = flume::bounded(1000);
    Channel { tx, rx }
});

struct DartLogger {}
static LOGGER: DartLogger = DartLogger {};

impl Log for DartLogger {
    fn enabled(&self, m: &Metadata) -> bool {
        m.level() <= log::max_level()
    }

    fn log(&self, r: &Record) {
        if !self.enabled(r.metadata()) {
            return;
        }
        let _ = CHANNEL.tx.try_send(LogEntry::from(r));
    }

    fn flush(&self) {}
}
