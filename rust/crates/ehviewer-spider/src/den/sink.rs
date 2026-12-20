//! The destination of one downloading page.

use std::io::{self, Write};
use std::sync::Arc;

use crate::storage::Directory;

const MAX_CACHE_ENTRY_BYTES: usize = 128 * 1024 * 1024;

/// The bytes a file sink collects before they go to the file in one write.
pub(super) const FILE_BLOCK_BYTES: usize = 256 * 1024;

/// A page being written.
pub(crate) enum Sink {
    /// A temporary file of the download directory.
    File {
        directory: Arc<dyn Directory>,
        temp: String,
        name: String,
        writer: Box<dyn Write + Send>,
        /// The bytes received since the last write to `writer`.
        pending: Vec<u8>,
    },
    /// A buffer that enters the read cache when it is complete.
    Cache {
        key: String,
        extension: String,
        data: Vec<u8>,
    },
}

/// A completed page, ready to move into place.
pub(super) enum Finished {
    File {
        directory: Arc<dyn Directory>,
        temp: String,
        name: String,
    },
    Cache {
        key: String,
        extension: String,
        data: Vec<u8>,
    },
}

impl Sink {
    pub(super) fn file(
        directory: Arc<dyn Directory>,
        temp: String,
        name: String,
        writer: Box<dyn Write + Send>,
    ) -> Self {
        Self::File {
            directory,
            temp,
            name,
            writer,
            pending: Vec::with_capacity(FILE_BLOCK_BYTES),
        }
    }

    pub(super) fn cache(key: String, extension: String) -> Self {
        Self::Cache {
            key,
            extension,
            data: Vec::new(),
        }
    }

    /// Makes room for a body of `expected` bytes in a cache sink, up to the
    /// largest entry; a file sink needs none.
    pub(crate) fn reserve(&mut self, expected: Option<u64>) {
        if let Self::Cache { data, .. } = self {
            let expected = expected.map_or(0, |bytes| {
                usize::try_from(bytes).unwrap_or(MAX_CACHE_ENTRY_BYTES)
            });
            let _ = data.try_reserve_exact(expected.min(MAX_CACHE_ENTRY_BYTES));
        }
    }

    /// Appends bytes. A file sink hands them to a blocking thread only when
    /// they complete a block; the bytes before that are collected inline, as
    /// are those of a cache sink.
    pub(crate) async fn write_chunk(mut self, bytes: bytes::Bytes) -> io::Result<Self> {
        let completes_block = matches!(
            &self,
            Self::File { pending, .. } if pending.len() + bytes.len() >= FILE_BLOCK_BYTES
        );
        if completes_block {
            crate::queen::blocking(move || {
                self.write(&bytes)?;
                Ok(self)
            })
            .await?
        } else {
            self.write(&bytes)?;
            Ok(self)
        }
    }

    /// Appends bytes; a file sink collects them until they complete a block,
    /// and then writes the collected bytes and these.
    pub(crate) fn write(&mut self, bytes: &[u8]) -> io::Result<()> {
        match self {
            Self::File {
                writer, pending, ..
            } => {
                if pending.len() + bytes.len() < FILE_BLOCK_BYTES {
                    pending.extend_from_slice(bytes);
                    return Ok(());
                }
                writer.write_all(pending)?;
                pending.clear();
                writer.write_all(bytes)
            }
            Self::Cache { data, .. } => {
                if bytes.len() > MAX_CACHE_ENTRY_BYTES.saturating_sub(data.len()) {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "cached page exceeds memory limit",
                    ));
                }
                data.extend_from_slice(bytes);
                Ok(())
            }
        }
    }

    pub(super) fn finish(self) -> io::Result<Finished> {
        match self {
            Self::File {
                directory,
                temp,
                name,
                mut writer,
                pending,
            } => {
                writer.write_all(&pending)?;
                writer.flush()?;
                drop(writer);
                Ok(Finished::File {
                    directory,
                    temp,
                    name,
                })
            }
            Self::Cache {
                key,
                extension,
                data,
            } => Ok(Finished::Cache {
                key,
                extension,
                data,
            }),
        }
    }
}
