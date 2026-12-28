//! The images of an archive in any format the application reads: ZIP, 7z,
//! RAR (4 and 5) and TAR, plain or inside gzip and XZ streams.
//!
//! [`ImageArchive`] opens a file, indexes its image members (regular files with
//! a known image extension, without the `AppleDouble` files macOS adds) and
//! extracts them one at a time into a writer or a buffer. An archive with an encrypted member opens locked until
//! [`ImageArchive::provide_password`] accepts a password. The ZIP, 7z and XZ
//! decoders run under the dictionary and index limits of
//! `ehviewer-codec-limits`, a RAR 5 page or password check whose decoding
//! would keep too much history is refused before anything is decoded, and an
//! image is at most [`MAX_IMAGE_BYTES`].

mod copy;
mod error;
mod filtered;
mod names;
mod rar;
mod scan;
mod seven_zip;
#[cfg(test)]
mod tests;

use std::fmt;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use ehviewer_codec_limits::AllocationBudget;
use zeroize::Zeroizing;
use zip::ZipArchive;

use crate::archive_filters::{DecodedSource, ReplayMeter};
use crate::bounded;
use crate::production_tar::{self, TarMember};
use crate::production_zip::{self, MAX_MEMBER_BYTES, ZipMember};

pub use error::ImageArchiveError;

/// The largest image member the reader indexes or extracts.
pub const MAX_IMAGE_BYTES: u64 = MAX_MEMBER_BYTES;

/// The largest dictionary a 7z block may declare, and the most RAR 5 history a
/// solid member may take over or add to: above the dictionaries the ZIP and XZ
/// decoders get, since 7-Zip's strongest presets declare up to this. A RAR 5
/// member without the solid flag and no larger than an image may leave as much
/// history as its own size.
const MAX_DICTIONARY_BYTES: usize = 256 * 1024 * 1024;

/// The most entries a RAR or 7z archive may list.
const MAX_ARCHIVE_ENTRIES: usize = production_tar::MAX_ENTRIES;

/// One image member of an archive.
#[derive(Clone, Debug)]
pub struct ImageEntry {
    /// The member's path in the archive; bytes that are not UTF-8 are
    /// replaced.
    pub name: String,
    /// The path as the archive stores it, which orders the pages.
    raw_name: Vec<u8>,
    /// The lowercase image extension.
    pub extension: &'static str,
    /// The uncompressed size in bytes.
    pub size: u64,
    locator: Locator,
}

#[derive(Clone, Debug)]
enum Locator {
    Container(Member),
    /// The position among every member of the archive.
    Rar(usize),
    /// The position among the members that have a data stream.
    SevenZip(usize),
}

#[derive(Clone, Debug)]
enum Member {
    Zip(ZipMember),
    Tar(TarMember),
}

#[derive(Clone, Copy, Debug)]
enum Kind {
    Zip,
    Tar,
    /// A gzip or XZ stream around a ZIP or TAR archive.
    Filtered,
    Rar,
    SevenZip,
}

enum Scan {
    Complete {
        entries: Vec<ImageEntry>,
        encrypted: bool,
    },
    PasswordRequired,
}

enum ContainerSource {
    File(File),
    /// The decoded stream of a compressed container, in a file of its own.
    Spooled(File),
    /// A compressed container decoded as it is read.
    Filtered(DecodedSource<'static, filtered::Positioned>),
}

impl ContainerSource {
    fn budget(&self) -> Option<AllocationBudget> {
        match self {
            Self::File(_) | Self::Spooled(_) => None,
            Self::Filtered(source) => Some(source.allocation_budget()),
        }
    }

    fn replay_meter(&self) -> Option<ReplayMeter> {
        match self {
            Self::File(_) | Self::Spooled(_) => None,
            Self::Filtered(source) => Some(source.replay_meter()),
        }
    }
}

impl Read for ContainerSource {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self {
            Self::File(file) | Self::Spooled(file) => file.read(buf),
            Self::Filtered(source) => source.read(buf),
        }
    }
}

impl Seek for ContainerSource {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        match self {
            Self::File(file) | Self::Spooled(file) => file.seek(pos),
            Self::Filtered(source) => source.seek(pos),
        }
    }
}

enum ContainerCache {
    None,
    Zip {
        archive: Box<ZipArchive<ContainerSource>>,
        budget: Option<AllocationBudget>,
        replay: Option<ReplayMeter>,
    },
    Tar(ContainerSource),
    /// The parsed headers, so a page does not parse them again.
    Rar(Box<rars::Archive>),
    SevenZip(Box<sevenz_rust2::Archive>),
}

impl ContainerCache {
    /// Counts the replay work limit of a compressed container from here, so it
    /// bounds one operation and not the life of the archive.
    fn begin_operation(&self) {
        let meter = match self {
            Self::Zip { replay, .. } => replay.clone(),
            Self::Tar(source) => source.replay_meter(),
            Self::None | Self::Rar(_) | Self::SevenZip(_) => None,
        };
        if let Some(meter) = meter {
            meter.reset();
        }
    }
}

impl fmt::Debug for ContainerCache {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::None => f.write_str("None"),
            Self::Zip { .. } => f.write_str("Zip(..)"),
            Self::Tar(_) => f.write_str("Tar(..)"),
            Self::Rar(_) => f.write_str("Rar(..)"),
            Self::SevenZip(_) => f.write_str("SevenZip(..)"),
        }
    }
}

/// An open archive: its image members and the password state.
#[derive(Debug)]
pub struct ImageArchive {
    file: File,
    kind: Kind,
    sort: bool,
    spool: Option<PathBuf>,
    password: Option<Zeroizing<Vec<u8>>>,
    locked: bool,
    entries: Vec<ImageEntry>,
    cache: ContainerCache,
}

impl ImageArchive {
    /// Opens the archive in `file`, whose format is read from its content.
    /// Members sort by natural name order when `sort_entries` is set,
    /// otherwise they keep the archive's order. A member that needs a password
    /// leaves the archive locked until [`ImageArchive::provide_password`]
    /// accepts one. The file's position is unchanged.
    ///
    /// With `spool`, an existing private directory, the decoded stream of a
    /// compressed container is kept in an unlinked file there, so members are
    /// read at any position without decoding from the start. A stream that does
    /// not fit is decoded as it is read.
    ///
    /// # Errors
    /// [`ImageArchiveError`] for an unreadable or corrupt archive, an image
    /// member that is empty or over [`MAX_IMAGE_BYTES`], or an unlocked
    /// archive without images.
    pub fn open_spooling(
        mut file: File,
        sort_entries: bool,
        spool: Option<&Path>,
    ) -> Result<Self, ImageArchiveError> {
        let kind = scan::detect(&mut file)?;
        let (scan_result, cache) = scan::scan(&file, kind, None, sort_entries, false, spool)?;
        let (entries, locked) = match scan_result {
            Scan::Complete { entries, encrypted } => (entries, encrypted),
            Scan::PasswordRequired => (Vec::new(), true),
        };
        if !locked && entries.is_empty() {
            return Err(ImageArchiveError::NoImages);
        }
        Ok(Self {
            file,
            kind,
            sort: sort_entries,
            spool: spool.map(Path::to_path_buf),
            password: None,
            locked,
            entries,
            cache,
        })
    }

    /// Whether a password is required before the images can be read.
    #[must_use]
    pub fn needs_password(&self) -> bool {
        self.locked
    }

    /// Checks `password` against the archive and keeps it, wiped when the
    /// archive is dropped, when it is right. A reader that is not locked
    /// accepts every password.
    ///
    /// # Errors
    /// [`ImageArchiveError::InvalidPassword`] for a NUL byte,
    /// [`ImageArchiveError::NoImages`] when the unlocked archive has none,
    /// [`ImageArchiveError::DictionaryTooLarge`], and decoder failures other than
    /// a wrong password.
    pub fn provide_password(&mut self, password: &[u8]) -> Result<bool, ImageArchiveError> {
        if !self.locked {
            return Ok(true);
        }
        if password.contains(&0) {
            return Err(ImageArchiveError::InvalidPassword);
        }
        let password = Zeroizing::new(password.to_vec());
        self.cache.begin_operation();
        let scan_result = if let ContainerCache::Zip {
            archive, budget, ..
        } = &mut self.cache
        {
            let mut run = || scan::unlock_zip(archive, &password, self.sort);
            match budget {
                Some(budget) => budget.run(run)?,
                None => run()?,
            }
        } else {
            let (result, cache) = scan::scan(
                &self.file,
                self.kind,
                Some(&password),
                self.sort,
                true,
                self.spool.as_deref(),
            )?;
            self.cache = cache;
            result
        };
        match scan_result {
            Scan::PasswordRequired => Ok(false),
            Scan::Complete { entries, .. } => {
                if entries.is_empty() {
                    return Err(ImageArchiveError::NoImages);
                }
                self.password = Some(password);
                self.locked = false;
                self.entries = entries;
                Ok(true)
            }
        }
    }

    /// The image members in page order; empty while the archive is locked.
    #[must_use]
    pub fn entries(&self) -> &[ImageEntry] {
        if self.locked { &[] } else { &self.entries }
    }

    /// The name, extension and size of image `index`.
    ///
    /// # Errors
    /// [`ImageArchiveError::PasswordRequired`] while the archive is locked and
    /// [`ImageArchiveError::OutOfRange`] for an index past the images.
    pub fn entry(&self, index: usize) -> Result<&ImageEntry, ImageArchiveError> {
        if self.locked {
            return Err(ImageArchiveError::PasswordRequired);
        }
        self.entries
            .get(index)
            .ok_or(ImageArchiveError::OutOfRange {
                index,
                count: self.entries.len(),
            })
    }

    /// Decodes image `index` into a buffer.
    ///
    /// # Errors
    /// The failures of [`ImageArchive::extract_to`].
    pub fn extract(&mut self, index: usize) -> Result<Vec<u8>, ImageArchiveError> {
        // The declared size is the file's claim; the buffer grows past this.
        let size = self.entry(index)?.size.min(16 * 1024 * 1024);
        let mut bytes = Vec::with_capacity(usize::try_from(size).unwrap_or_default());
        self.extract_to(index, &mut bytes)?;
        Ok(bytes)
    }

    /// Writes the bytes of image `index` to `output`, checking their length
    /// and the format's checksums; returns the byte count. The file's position
    /// is unchanged.
    ///
    /// # Errors
    /// [`ImageArchiveError::PasswordRequired`] while locked,
    /// [`ImageArchiveError::OutOfRange`],
    /// [`ImageArchiveError::DictionaryTooLarge`], decoder, size and output
    /// failures.
    pub fn extract_to(
        &mut self,
        index: usize,
        output: &mut dyn Write,
    ) -> Result<u64, ImageArchiveError> {
        if self.locked {
            return Err(ImageArchiveError::PasswordRequired);
        }
        let count = self.entries.len();
        let entry = self
            .entries
            .get(index)
            .ok_or(ImageArchiveError::OutOfRange { index, count })?;
        let password = self.password.as_ref().map(|password| password.as_slice());
        let cache = &mut self.cache;
        cache.begin_operation();
        bounded::with_position(&mut &self.file, |file| {
            extract_member(file, cache, password, entry, output)
        })
    }
}

fn extract_member(
    file: &File,
    cache: &mut ContainerCache,
    password: Option<&[u8]>,
    entry: &ImageEntry,
    output: &mut dyn Write,
) -> Result<u64, ImageArchiveError> {
    match (cache, &entry.locator) {
        (ContainerCache::Rar(archive), Locator::Rar(position)) => {
            rar::extract(archive, password, *position, entry.size, output)
        }
        (ContainerCache::SevenZip(archive), Locator::SevenZip(position)) => {
            seven_zip::extract(file, archive, password, *position, entry.size, output)
        }
        (
            ContainerCache::Zip {
                archive, budget, ..
            },
            Locator::Container(Member::Zip(member)),
        ) => {
            let mut run = || {
                Ok(production_zip::extract_from_archive(
                    archive,
                    password,
                    member,
                    &entry.name,
                    output,
                )?)
            };
            match budget {
                Some(budget) => budget.run(run),
                None => run(),
            }
        }
        (ContainerCache::Tar(source), Locator::Container(Member::Tar(member))) => {
            let budget = source.budget();
            let mut run = || Ok(production_tar::extract(source, member, output)?);
            match budget {
                Some(budget) => budget.run(run),
                None => run(),
            }
        }
        _ => unreachable!("the retained state always matches the member locator"),
    }
}
