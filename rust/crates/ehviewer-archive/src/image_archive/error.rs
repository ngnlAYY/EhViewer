use std::io;

use thiserror::Error;

use crate::production_tar::TarError;
use crate::production_zip::ProductionZipError;

/// Why an archive cannot be opened, unlocked or read.
#[derive(Debug, Error)]
pub enum ImageArchiveError {
    /// Reading the archive file failed.
    #[error("archive I/O failed: {0}")]
    Io(#[from] io::Error),
    /// The ZIP decoder failed.
    #[error(transparent)]
    Zip(#[from] ProductionZipError),
    /// The TAR decoder failed.
    #[error(transparent)]
    Tar(#[from] TarError),
    /// The RAR decoder failed.
    #[error("{context}: {cause}")]
    Rar {
        /// The step that failed.
        context: &'static str,
        /// The decoder's failure.
        cause: rars::Error,
    },
    /// The 7z decoder failed.
    #[error("{context}: {cause}")]
    SevenZip {
        /// The step that failed.
        context: &'static str,
        /// The decoder's failure.
        cause: sevenz_rust2::Error,
    },
    /// Decoding would make the RAR decoder keep more history than the reader
    /// allows.
    #[error("RAR dictionary exceeds the supported size limit")]
    DictionaryTooLarge,
    /// The archive lists more entries than the reader indexes.
    #[error("Archive contains too many entries")]
    TooManyEntries,
    /// The archive has no image member.
    #[error("the archive has no images")]
    NoImages,
    /// An image member has no bytes.
    #[error("Archive image entry is empty")]
    EmptyEntry,
    /// An image member is larger than the extraction limit.
    #[error("Archive image entry exceeds the supported size limit")]
    EntryTooLarge,
    /// The archive is locked.
    #[error("the archive needs a password")]
    PasswordRequired,
    /// A password with a NUL byte cannot be passed to the decoders.
    #[error("the password contains a NUL byte")]
    InvalidPassword,
    /// A 7z password is text; other bytes cannot be passed to its key derivation.
    #[error("7z password is not valid UTF-8")]
    PasswordNotUtf8,
    /// The image index is outside the archive.
    #[error("image {index} is outside the archive's {count} images")]
    OutOfRange {
        /// The requested index.
        index: usize,
        /// The number of images.
        count: usize,
    },
    /// Decoding an image member failed.
    #[error("Failed to decode archive image entry: {0}")]
    Decode(io::Error),
    /// Writing a decoded image failed.
    #[error("Failed to write decoded archive image: {0}")]
    Write(io::Error),
    /// A member decoded to more bytes than it declares.
    #[error("Decoded archive image exceeds its declared size")]
    SizeExceeded,
    /// A member decoded to fewer bytes than it declares.
    #[error("Decoded archive image size does not match metadata")]
    SizeMismatch,
}
