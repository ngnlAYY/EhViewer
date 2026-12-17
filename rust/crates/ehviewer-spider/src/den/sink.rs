//! The destination of one downloading page.

use std::io::{self, Write};
use std::sync::Arc;

use crate::storage::Directory;

const MAX_CACHE_ENTRY_BYTES: usize = 128 * 1024 * 1024;

/// A page being written.
pub(crate) enum Sink {
    /// A temporary file of the download directory.
    File {
        directory: Arc<dyn Directory>,
        temp: String,
        name: String,
        writer: Box<dyn Write + Send>,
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
        }
    }

    pub(super) fn cache(key: String, extension: String) -> Self {
        Self::Cache {
            key,
            extension,
            data: Vec::new(),
        }
    }

    /// Appends bytes, offloading file writes to a blocking thread while keeping
    /// in-memory cache buffering inline.
    pub(crate) async fn write_chunk(mut self, bytes: bytes::Bytes) -> io::Result<Self> {
        match self {
            Self::File { .. } => {
                crate::queen::blocking(move || {
                    self.write(&bytes)?;
                    Ok(self)
                })
                .await?
            }
            Self::Cache { .. } => {
                self.write(&bytes)?;
                Ok(self)
            }
        }
    }

    /// Appends bytes.
    pub(crate) fn write(&mut self, bytes: &[u8]) -> io::Result<()> {
        match self {
            Self::File { writer, .. } => writer.write_all(bytes),
            Self::Cache { data, .. } => {
                let next = data.len().checked_add(bytes.len()).ok_or_else(|| {
                    io::Error::new(io::ErrorKind::InvalidData, "cached page size overflow")
                })?;
                if next > MAX_CACHE_ENTRY_BYTES {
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
            } => {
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
