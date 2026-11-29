use std::io::{Error, ErrorKind, Result, Seek, SeekFrom, Write};

#[derive(Debug, Default, Clone)]
pub struct NoopFile {
    pos: u64,
}

impl Write for NoopFile {
    fn write(&mut self, buf: &[u8]) -> Result<usize> {
        self.pos = self.pos.saturating_add(buf.len() as u64);
        Ok(buf.len())
    }

    fn flush(&mut self) -> Result<()> {
        Ok(())
    }
}

impl Seek for NoopFile {
    fn seek(&mut self, from: SeekFrom) -> Result<u64> {
        let new = match from {
            SeekFrom::Start(n) => Some(n),
            SeekFrom::Current(n) => self.pos.checked_add_signed(n),
            SeekFrom::End(n) => u64::try_from(n).ok(),
        };

        self.pos = new.ok_or_else(|| {
            Error::new(
                ErrorKind::InvalidInput,
                "invalid seek to a negative or overflowing position",
            )
        })?;

        Ok(self.pos)
    }
}
