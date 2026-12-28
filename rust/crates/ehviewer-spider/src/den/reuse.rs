//! The copy of a page that an earlier version of the gallery has stored.

use std::io::{self, Write};

use super::{Den, Sink};
use crate::storage::{StoredPage, StoredPages, copy_stored_page};

impl Den {
    /// Stores page `index` from one of the `pages` of its `token`, through a
    /// temporary file like a fetched page. With `original` only the original
    /// image is taken. False, with no file left behind, when the den is not
    /// downloading, no page serves or `cancelled` turns true. It reads and
    /// writes files, so it belongs on a blocking thread.
    pub(crate) fn reuse(
        &self,
        index: usize,
        token: &str,
        original: bool,
        pages: &dyn StoredPages,
        cancelled: &dyn Fn() -> bool,
    ) -> bool {
        for page in pages.find(token) {
            if cancelled() || !self.downloading() {
                break;
            }
            match self.copy_page(index, token, original, pages, &page, cancelled) {
                Ok(()) => return true,
                Err(error) => {
                    log::warn!("stored page {index} not reused: {error}");
                    self.remove_intermediate(index);
                }
            }
        }
        false
    }

    fn copy_page(
        &self,
        index: usize,
        token: &str,
        original: bool,
        pages: &dyn StoredPages,
        page: &StoredPage,
        cancelled: &dyn Fn() -> bool,
    ) -> io::Result<()> {
        let mut sink = self
            .open_sink(index, &page.extension)?
            .ok_or(io::ErrorKind::NotFound)?;
        let mut out = Guarded {
            sink: &mut sink,
            cancelled,
        };
        copy_stored_page(pages, page, token, original, &mut out)?;
        out.check()?;
        self.finish(sink)
    }
}

/// The sink of a copy, which refuses bytes once the job is cancelled.
struct Guarded<'a> {
    sink: &'a mut Sink,
    cancelled: &'a dyn Fn() -> bool,
}

impl Guarded<'_> {
    fn check(&self) -> io::Result<()> {
        if (self.cancelled)() {
            // Not `Interrupted`, which a copy would retry.
            return Err(io::Error::other("cancelled"));
        }
        Ok(())
    }
}

impl Write for Guarded<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.check()?;
        self.sink.write(bytes)?;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
