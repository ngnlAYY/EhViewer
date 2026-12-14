//! The archive page loader: the images of a ZIP, TAR or compressed archive as
//! the pages of a [`PageLoader`].
//!
//! Image members (known image extensions, regular files) are the pages. They
//! are sorted by natural name order for an archive that is not a downloaded
//! gallery and for a file named `*.zip`; otherwise they keep the archive's
//! order. An archive with an encrypted member opens as
//! [`Opening::PasswordRequired`], a typed state a caller answers with
//! [`PasswordPrompt::provide_password`]; passwords the application saved are
//! tried first.

mod entries;
mod reader;

use std::fs::File;
use std::io;
use std::ops::RangeInclusive;
use std::sync::Mutex;

use ehviewer_archive::production_tar::TarError;
use ehviewer_archive::production_zip::ProductionZipError;
use ehviewer_domain::file_rules::basename;
use ehviewer_domain::reader_navigation::sorts_archive;
use thiserror::Error;

use crate::loader::{self, Config, PageLoader, PageSource};
use crate::locks::Locked;
use reader::ArchiveReader;

/// Why an archive cannot be opened or read.
#[derive(Debug, Error)]
pub enum ArchiveError {
    /// Reading the archive file failed.
    #[error("archive I/O failed: {0}")]
    Io(#[from] io::Error),
    /// The ZIP decoder failed.
    #[error(transparent)]
    Zip(#[from] ProductionZipError),
    /// The TAR decoder failed.
    #[error(transparent)]
    Tar(#[from] TarError),
    /// The archive format is not read.
    #[error("{0} archives are not supported")]
    Unsupported(&'static str),
    /// The archive has no image member.
    #[error("the archive has no images")]
    NoImages,
    /// An image member has no bytes.
    #[error("the archive member {name} is empty")]
    EmptyEntry {
        /// The member name.
        name: String,
    },
    /// An image member is larger than the extraction limit.
    #[error("the archive member {name} is too large")]
    EntryTooLarge {
        /// The member name.
        name: String,
    },
    /// The archive is locked.
    #[error("the archive needs a password")]
    PasswordRequired,
    /// A password with a NUL byte cannot be passed to the decoders.
    #[error("the password contains a NUL byte")]
    InvalidPassword,
    /// The image index is outside the archive.
    #[error("image {index} is outside the archive's {count} images")]
    OutOfRange {
        /// The requested index.
        index: usize,
        /// The number of images.
        count: usize,
    },
    /// The loader cannot be built.
    #[error(transparent)]
    Loader(#[from] loader::Error),
}

/// A downloaded gallery the archive holds.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ArchiveGallery {
    /// The gallery id, for the reading progress.
    pub id: i64,
    /// The title page file names derive from.
    pub title: String,
}

/// An archive file to open.
#[derive(Debug)]
pub struct ArchiveFile {
    /// The opened file.
    pub file: File,
    /// The file's display name, for example `gallery.cbz`.
    pub name: String,
    /// The gallery the archive belongs to, when it is a download.
    pub gallery: Option<ArchiveGallery>,
}

/// One image member of an archive.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ArchiveEntry {
    /// The member's path in the archive.
    pub name: String,
    /// The lowercase image extension.
    pub extension: String,
    /// The uncompressed size in bytes.
    pub size: u64,
}

/// An open archive: the loader and what the archive holds.
pub struct OpenedArchive {
    /// The loader of the archive's images, one page per entry.
    pub loader: PageLoader,
    /// The image members, in page order.
    pub entries: Vec<ArchiveEntry>,
    /// Whether any member path is absolute or climbs out of its directory.
    pub has_unsafe_path: bool,
    /// The password the archive was unlocked with, for the caller to save.
    pub password: Option<String>,
}

/// The result of opening an archive.
pub enum Opening {
    /// The archive is readable.
    Ready(OpenedArchive),
    /// The archive needs a password.
    PasswordRequired(PasswordPrompt),
}

/// A locked archive waiting for its password.
pub struct PasswordPrompt {
    reader: ArchiveReader,
    name: String,
    gallery: Option<ArchiveGallery>,
    config: Config,
}

impl PasswordPrompt {
    /// Checks `password`; true unlocks the archive.
    ///
    /// # Errors
    /// [`ArchiveError::InvalidPassword`] for a NUL byte, and decoder failures.
    pub fn provide_password(&mut self, password: &str) -> Result<bool, ArchiveError> {
        self.reader.provide_password(password)
    }

    /// Opens the unlocked archive.
    ///
    /// # Errors
    /// [`ArchiveError::PasswordRequired`] while it is locked.
    pub fn into_opened(self) -> Result<OpenedArchive, ArchiveError> {
        if self.reader.needs_password() {
            return Err(ArchiveError::PasswordRequired);
        }
        build(self.reader, &self.name, self.gallery, self.config)
    }
}

/// The page source of an archive.
pub struct ArchivePageLoader {
    reader: Mutex<ArchiveReader>,
    title: String,
    extensions: Vec<&'static str>,
}

impl ArchivePageLoader {
    /// Opens `archive`, trying `saved_passwords` in order when it is locked.
    /// Must be called inside a Tokio runtime.
    ///
    /// # Errors
    /// [`ArchiveError`] for an unreadable archive, an unsupported format or
    /// an archive without images.
    pub fn open(
        archive: ArchiveFile,
        saved_passwords: &[String],
        config: Config,
    ) -> Result<Opening, ArchiveError> {
        let sort = sorts_archive(archive.gallery.is_some(), &archive.name);
        let mut reader = ArchiveReader::open(archive.file, sort)?;
        let mut unlocked = !reader.needs_password();
        for password in saved_passwords {
            if unlocked {
                break;
            }
            unlocked = reader.provide_password(password)?;
        }
        if unlocked {
            return build(reader, &archive.name, archive.gallery, config).map(Opening::Ready);
        }
        Ok(Opening::PasswordRequired(PasswordPrompt {
            reader,
            name: archive.name,
            gallery: archive.gallery,
            config,
        }))
    }
}

fn build(
    reader: ArchiveReader,
    name: &str,
    gallery: Option<ArchiveGallery>,
    mut config: Config,
) -> Result<OpenedArchive, ArchiveError> {
    let entries = reader
        .entries()
        .iter()
        .map(|entry| ArchiveEntry {
            name: entry.name.clone(),
            extension: entry.extension.to_owned(),
            size: entry.size,
        })
        .collect();
    let has_unsafe_path = reader.has_unsafe_path();
    let password = reader.password().map(str::to_owned);
    let title = gallery.as_ref().map_or_else(
        || basename(name).unwrap_or(name).to_owned(),
        |gallery| gallery.title.clone(),
    );
    config.gallery_id = gallery.map(|gallery| gallery.id);
    let source = ArchivePageLoader {
        extensions: reader
            .entries()
            .iter()
            .map(|entry| entry.extension)
            .collect(),
        reader: Mutex::new(reader),
        title,
    };
    Ok(OpenedArchive {
        loader: PageLoader::new(source, config)?,
        entries,
        has_unsafe_path,
        password,
    })
}

impl PageSource for ArchivePageLoader {
    fn page_count(&self) -> usize {
        self.extensions.len()
    }

    fn title(&self) -> String {
        self.title.clone()
    }

    fn extension(&self, index: usize) -> Option<String> {
        self.extensions
            .get(index)
            .map(|extension| (*extension).to_owned())
    }

    fn open(&self, index: usize) -> io::Result<Vec<u8>> {
        let mut bytes = Vec::new();
        self.reader
            .locked()
            .extract_to(index, &mut bytes)
            .map_err(io::Error::other)?;
        Ok(bytes)
    }

    fn fetch(&self, loader: &PageLoader, index: usize, _force: bool, _original: bool) {
        loader.notify_source_ready(index);
    }

    fn prefetch(&self, _pages: &[usize], _alive: &RangeInclusive<usize>) {}

    fn save(&self, index: usize, out: &mut dyn io::Write) -> bool {
        self.reader.locked().extract_to(index, out).is_ok()
    }
}
