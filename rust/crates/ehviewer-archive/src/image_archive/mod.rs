//! The images of an archive in any format the application reads: ZIP, 7z,
//! RAR (4 and 5) and TAR, plain or inside gzip and XZ streams.
//!
//! [`ImageArchive`] opens a file, indexes its image members (regular files with
//! a known image extension) and extracts them one at a time into a writer or a
//! buffer. An archive with an encrypted member opens locked until
//! [`ImageArchive::provide_password`] accepts a password. Every decoder runs
//! under the dictionary and index limits of `ehviewer-codec-limits`, and an
//! image is at most [`MAX_IMAGE_BYTES`].

mod copy;
mod error;
mod names;
mod rar;
mod scan;
mod seven_zip;
#[cfg(test)]
mod tests;

use std::fs::File;
use std::io::{Read, Seek, Write};

use zeroize::Zeroizing;

use crate::archive_filters::DecodedSource;
use crate::production_tar::{self, TarMember};
use crate::production_zip::{self, MAX_MEMBER_BYTES, ZipMember};

pub use error::ImageArchiveError;

/// The largest image member the reader indexes or extracts.
pub const MAX_IMAGE_BYTES: u64 = MAX_MEMBER_BYTES;

/// The most entries a RAR or 7z archive may list.
const MAX_ARCHIVE_ENTRIES: usize = 100_000;

/// One image member of an archive.
#[derive(Clone, Debug)]
pub struct ImageEntry {
    /// The member's path in the archive.
    pub name: String,
    /// The lowercase image extension.
    pub extension: &'static str,
    /// The uncompressed size in bytes.
    pub size: u64,
    locator: Locator,
}

#[derive(Clone, Debug)]
enum Locator {
    /// A ZIP or TAR member.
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

/// What a scan found.
enum Scan {
    Complete {
        entries: Vec<ImageEntry>,
        encrypted: bool,
        unsafe_path: bool,
    },
    PasswordRequired,
}

/// An open archive: its image members and the password state.
#[derive(Debug)]
pub struct ImageArchive {
    file: File,
    kind: Kind,
    sort: bool,
    password: Option<Zeroizing<Vec<u8>>>,
    locked: bool,
    entries: Vec<ImageEntry>,
    unsafe_path: bool,
}

impl ImageArchive {
    /// Opens the archive in `file`, whose format is read from its content.
    /// Members sort by natural name order when `sort_entries` is set,
    /// otherwise they keep the archive's order. A member that needs a password
    /// leaves the archive locked until [`ImageArchive::provide_password`]
    /// accepts one. The file's position is unchanged.
    ///
    /// # Errors
    /// [`ImageArchiveError`] for an unreadable or corrupt archive, an image
    /// member that is empty or over [`MAX_IMAGE_BYTES`], or an unlocked
    /// archive without images.
    pub fn open(mut file: File, sort_entries: bool) -> Result<Self, ImageArchiveError> {
        let kind = scan::detect(&mut file)?;
        let (entries, locked, unsafe_path) =
            match scan::scan(&file, kind, None, sort_entries, false)? {
                Scan::Complete {
                    entries,
                    encrypted,
                    unsafe_path,
                } => (entries, encrypted, unsafe_path),
                Scan::PasswordRequired => (Vec::new(), true, false),
            };
        if !locked && entries.is_empty() {
            return Err(ImageArchiveError::NoImages);
        }
        Ok(Self {
            file,
            kind,
            sort: sort_entries,
            password: None,
            locked,
            entries,
            unsafe_path,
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
    /// [`ImageArchiveError::InvalidPassword`] for a NUL byte, and decoder
    /// failures other than a wrong password.
    pub fn provide_password(&mut self, password: &[u8]) -> Result<bool, ImageArchiveError> {
        if !self.locked {
            return Ok(true);
        }
        if password.contains(&0) {
            return Err(ImageArchiveError::InvalidPassword);
        }
        let password = Zeroizing::new(password.to_vec());
        match scan::scan(&self.file, self.kind, Some(&password), self.sort, true)? {
            Scan::PasswordRequired => Ok(false),
            Scan::Complete {
                entries,
                unsafe_path,
                ..
            } => {
                if entries.is_empty() {
                    return Err(ImageArchiveError::NoImages);
                }
                self.password = Some(password);
                self.locked = false;
                self.entries = entries;
                self.unsafe_path = unsafe_path;
                Ok(true)
            }
        }
    }

    /// The password the archive was unlocked with.
    #[must_use]
    pub fn password(&self) -> Option<&[u8]> {
        self.password.as_ref().map(|password| password.as_slice())
    }

    /// The number of images; zero while the archive is locked.
    #[must_use]
    pub fn entry_count(&self) -> usize {
        self.entries().len()
    }

    /// The image members in page order; empty while the archive is locked.
    #[must_use]
    pub fn entries(&self) -> &[ImageEntry] {
        if self.locked { &[] } else { &self.entries }
    }

    /// Whether any member path, image or not, is absolute, names a drive or
    /// climbs out of its directory.
    #[must_use]
    pub fn has_unsafe_path(&self) -> bool {
        self.unsafe_path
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

    /// Decodes image `index` and discards it, proving it is readable.
    ///
    /// # Errors
    /// The failures of [`ImageArchive::extract_to`].
    pub fn verify(&mut self, index: usize) -> Result<(), ImageArchiveError> {
        self.extract_to(index, &mut std::io::sink()).map(|_| ())
    }

    /// Decodes image `index` into a buffer.
    ///
    /// # Errors
    /// The failures of [`ImageArchive::extract_to`].
    pub fn extract(&mut self, index: usize) -> Result<Vec<u8>, ImageArchiveError> {
        let mut bytes =
            Vec::with_capacity(usize::try_from(self.entry(index)?.size).unwrap_or_default());
        self.extract_to(index, &mut bytes)?;
        Ok(bytes)
    }

    /// Writes the bytes of image `index` to `output`, checking their length
    /// and the format's checksums; returns the byte count. The file's position
    /// is unchanged.
    ///
    /// # Errors
    /// [`ImageArchiveError::PasswordRequired`] while locked,
    /// [`ImageArchiveError::OutOfRange`], decoder, size and output failures.
    pub fn extract_to(
        &mut self,
        index: usize,
        output: &mut dyn Write,
    ) -> Result<u64, ImageArchiveError> {
        let entry = self.entry(index)?.clone();
        let password = self.password.as_ref().map(|password| password.as_slice());
        let filtered = matches!(self.kind, Kind::Filtered);
        scan::with_position(&self.file, |file| match &entry.locator {
            Locator::Rar(position) => rar::extract(file, password, *position, entry.size, output),
            Locator::SevenZip(position) => {
                seven_zip::extract(file, password, *position, entry.size, output)
            }
            Locator::Container(member) => {
                extract_container(file, filtered, password, member, output)
            }
        })
    }
}

/// Extracts a ZIP or TAR member, through the gzip and XZ filters when the
/// archive has them.
fn extract_container(
    file: &File,
    filtered: bool,
    password: Option<&[u8]>,
    member: &Member,
    output: &mut dyn Write,
) -> Result<u64, ImageArchiveError> {
    let input = file.try_clone()?;
    if filtered {
        let mut input = DecodedSource::new(input)?;
        let budget = input.allocation_budget();
        budget.run(|| extract_member(&mut input, password, member, output))
    } else {
        extract_member(&mut { input }, password, member, output)
    }
}

fn extract_member<R: Read + Seek>(
    input: &mut R,
    password: Option<&[u8]>,
    member: &Member,
    output: &mut dyn Write,
) -> Result<u64, ImageArchiveError> {
    Ok(match member {
        Member::Zip(member) => production_zip::extract(input, password, member, output)?,
        Member::Tar(member) => production_tar::extract(input, member, output)?,
    })
}
