//! The archive page loader: the images of a ZIP, 7z, RAR or TAR archive, plain
//! or inside gzip and XZ streams, as the pages of a [`PageLoader`].
//!
//! Regular files with a known image extension are the pages. They are sorted
//! by natural name order for an archive that is not a downloaded gallery and
//! for a file named `*.zip`; otherwise they keep the archive's order. An
//! archive with an encrypted member opens as
//! [`Opening::PasswordRequired`], a typed state a caller answers with
//! [`PasswordPrompt::provide_password`]; passwords the application saved are
//! tried first.
//!
//! A page of a solid 7z or RAR archive is stored once the archive's decoder has
//! kept it, or given it up, so no decode waits for the decoder.

use std::fs::File;
use std::io;
use std::ops::RangeInclusive;
use std::sync::Mutex;

use ehviewer_archive::image_archive::{ImageArchive, ImageArchiveError, KeptImages};
use ehviewer_domain::file_rules::basename;
use ehviewer_domain::reader_navigation::sorts_archive;
use thiserror::Error;

use crate::loader::{self, Config, PageLoader, PageSource};
use ehviewer_locks::Locked;

/// Why an archive cannot be opened or read.
#[derive(Debug, Error)]
pub enum ArchiveError {
    /// The archive cannot be read.
    #[error(transparent)]
    Archive(#[from] ImageArchiveError),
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

/// An open archive.
pub struct OpenedArchive {
    /// The loader of the archive's images, one page per image member.
    pub loader: PageLoader,
}

/// The result of opening an archive.
pub enum Opening {
    /// The archive is readable.
    Ready(OpenedArchive),
    /// The archive needs a password.
    PasswordRequired(Box<PasswordPrompt>),
}

/// A locked archive waiting for its password.
pub struct PasswordPrompt {
    reader: ImageArchive,
    name: String,
    gallery: Option<ArchiveGallery>,
    config: Box<Config>,
}

impl PasswordPrompt {
    /// Checks `password`; true unlocks the archive.
    ///
    /// # Errors
    /// [`ImageArchiveError::InvalidPassword`] for a NUL byte, and decoder
    /// failures.
    pub fn provide_password(&mut self, password: &str) -> Result<bool, ArchiveError> {
        Ok(self.reader.provide_password(password.as_bytes())?)
    }

    /// Opens the unlocked archive.
    ///
    /// # Errors
    /// [`ImageArchiveError::PasswordRequired`] while it is locked.
    pub fn into_opened(self) -> Result<OpenedArchive, ArchiveError> {
        if self.reader.needs_password() {
            return Err(ImageArchiveError::PasswordRequired.into());
        }
        build(self.reader, &self.name, self.gallery, *self.config)
    }
}

/// The page source of an archive.
pub struct ArchivePageLoader {
    reader: Mutex<ImageArchive>,
    /// Read without the reader's lock, which an extraction holds for long.
    kept: Option<KeptImages>,
    title: String,
    extensions: Vec<&'static str>,
}

impl ArchivePageLoader {
    /// Opens `archive`, trying `saved_passwords` in order when it is locked.
    /// Must be called inside a Tokio runtime.
    ///
    /// # Errors
    /// [`ArchiveError`] for an unreadable archive or an archive without images.
    pub fn open(
        archive: ArchiveFile,
        saved_passwords: &[String],
        config: Config,
    ) -> Result<Opening, ArchiveError> {
        let sort = sorts_archive(archive.gallery.is_some(), &archive.name);
        let mut reader =
            ImageArchive::open_spooling(archive.file, sort, config.spool_directory.as_deref())?;
        let mut unlocked = !reader.needs_password();
        for password in saved_passwords {
            if unlocked {
                break;
            }
            unlocked = reader.provide_password(password.as_bytes())?;
        }
        if unlocked {
            return build(reader, &archive.name, archive.gallery, config).map(Opening::Ready);
        }
        Ok(Opening::PasswordRequired(Box::new(PasswordPrompt {
            reader,
            name: archive.name,
            gallery: archive.gallery,
            config: Box::new(config),
        })))
    }
}

fn build(
    reader: ImageArchive,
    name: &str,
    gallery: Option<ArchiveGallery>,
    mut config: Config,
) -> Result<OpenedArchive, ArchiveError> {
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
        kept: reader.kept_images(),
        reader: Mutex::new(reader),
        title,
    };
    Ok(OpenedArchive {
        loader: PageLoader::new(source, config)?,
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

    fn stored(&self, index: usize) -> bool {
        self.kept
            .as_ref()
            .is_none_or(|kept| !kept.is_pending(index))
    }

    fn open(&self, index: usize) -> io::Result<Vec<u8>> {
        if let Some(kept) = &self.kept {
            let mut bytes = Vec::new();
            if let Some(result) = kept.write_to(index, &mut bytes) {
                return result.map(|_| bytes).map_err(io::Error::other);
            }
        }
        self.reader
            .locked()
            .extract(index)
            .map_err(io::Error::other)
    }

    fn fetch(&self, loader: &PageLoader, index: usize, _force: bool, _original: bool) {
        // A pending page is reported by the watcher of `attach`.
        if self.stored(index) {
            loader.notify_source_ready(index);
        }
    }

    fn prefetch(&self, _loader: &PageLoader, _pages: &[usize], _alive: &RangeInclusive<usize>) {}

    fn save(&self, index: usize, out: &mut dyn io::Write) -> bool {
        if let Some(result) = self
            .kept
            .as_ref()
            .and_then(|kept| kept.write_to(index, out))
        {
            return result.is_ok();
        }
        self.reader.locked().extract_to(index, out).is_ok()
    }

    fn show(&self, index: usize) {
        if let Some(kept) = &self.kept {
            kept.want(index);
        }
    }

    fn attach(&self, loader: &PageLoader) {
        if let Some(kept) = &self.kept {
            let loader = loader.downgrade();
            kept.watch(move |index| {
                if let Some(loader) = loader.upgrade() {
                    loader.notify_source_ready(index);
                }
            });
        }
    }

    fn close(&self) {
        if let Some(kept) = &self.kept {
            kept.stop();
        }
    }
}
