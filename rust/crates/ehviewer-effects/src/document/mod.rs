//! A document opened for writing, whose provider learns how the writing ended.

use std::fmt;
use std::fs::File;
use std::io::{self, Write};

#[cfg(test)]
mod tests;

/// Tells the provider of a document that its writer is closed; the argument is
/// false when a write failed.
type Close = Box<dyn FnOnce(bool) -> io::Result<()> + Send>;

/// The file of a document and the telling of its provider. A provider may
/// store the document only once it is told, so the file is closed first and
/// the provider told after it, by [`DocumentWriter::finish`] or else on drop.
pub struct DocumentWriter {
    /// Present until the writer is closed.
    open: Option<(File, Close)>,
    failed: bool,
}

impl DocumentWriter {
    /// Writes to `file` and runs `close` once the file is closed.
    #[must_use]
    pub fn new(file: File, close: impl FnOnce(bool) -> io::Result<()> + Send + 'static) -> Self {
        Self {
            open: Some((file, Box::new(close))),
            failed: false,
        }
    }

    /// Closes the document and reports whether its provider took it.
    ///
    /// # Errors
    /// The failure to tell the provider.
    pub fn finish(mut self) -> io::Result<()> {
        self.close()
    }

    fn close(&mut self) -> io::Result<()> {
        let whole = !self.failed;
        self.open.take().map_or(Ok(()), |(file, close)| {
            drop(file);
            close(whole)
        })
    }
}

impl Write for DocumentWriter {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        let written = self
            .open
            .as_mut()
            .map_or(Ok(0), |(file, _)| file.write(buffer));
        self.failed |= written
            .as_ref()
            .is_err_and(|error| error.kind() != io::ErrorKind::Interrupted);
        written
    }

    fn flush(&mut self) -> io::Result<()> {
        self.open.as_mut().map_or(Ok(()), |(file, _)| file.flush())
    }
}

impl Drop for DocumentWriter {
    fn drop(&mut self) {
        // Nothing hears a failure here; a caller that needs it finishes.
        let _ = self.close();
    }
}

impl fmt::Debug for DocumentWriter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DocumentWriter")
            .field("failed", &self.failed)
            .finish_non_exhaustive()
    }
}
