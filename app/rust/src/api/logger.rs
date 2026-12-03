use flutter_rust_bridge::frb;
use localpost::deps::log;
use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use log::{LevelFilter, Log, Metadata, Record};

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
    let mut st = STATE.lock().unwrap();
    for e in st.backlog.drain(..) {
        let _ = sink.add(e);
    }
    st.sink = Some(sink);
}

// ----------------------------------------

struct State {
    sink: Option<StreamSink<LogEntry>>,
    backlog: VecDeque<LogEntry>,
}

const BACKLOG_MAX: usize = 1000;
static STATE: Mutex<State> = Mutex::new(State {
    sink: None,
    backlog: VecDeque::new(),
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

        let entry = LogEntry {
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
        };

        if let Ok(mut st) = STATE.lock() {
            let sink_closed = match &st.sink {
                Some(sink) => sink.add(entry).is_err(),
                None => {
                    if st.backlog.len() >= BACKLOG_MAX {
                        st.backlog.pop_front();
                    }
                    st.backlog.push_back(entry);
                    false
                }
            };
            if sink_closed {
                st.sink = None;
            }
        }
    }

    fn flush(&self) {}
}
