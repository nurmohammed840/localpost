use std::{
    io::{self, ErrorKind, Result},
    time::Duration,
};

pub async fn with_read_timeout<T>(
    fut: impl Future<Output = Result<T>>,
    timeout: Option<Duration>,
) -> Result<T> {
    match timeout {
        None => fut.await,
        Some(duration) => match nio::timeout(duration, fut).await {
            None => Err(io::Error::new(ErrorKind::TimedOut, "read timed out")),
            Some(res) => res,
        },
    }
}
