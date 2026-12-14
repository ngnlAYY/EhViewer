//! One ZIP, TAR or compressed (gzip, XZ) archive: its image members, the
//! password state and extraction.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};

use ehviewer_archive::archive_filters::DecodedSource;
use ehviewer_archive::production_tar::{self, TarMember};
use ehviewer_archive::production_zip::{self, MAX_MEMBER_BYTES, ZipMember, ZipScan};

use super::ArchiveError;
use super::entries::{is_unsafe_path, natural_compare, playable_extension};

const RAR4_SIGNATURE: &[u8] = b"Rar!\x1a\x07\x00";
const RAR5_SIGNATURE: &[u8] = b"Rar!\x1a\x07\x01\x00";
const SEVEN_ZIP_SIGNATURE: &[u8] = b"7z\xbc\xaf\x27\x1c";

#[derive(Clone, Copy, Debug)]
enum Kind {
    Zip,
    Tar,
    /// A gzip or XZ stream around a ZIP or TAR archive.
    Filtered,
}

#[derive(Clone, Debug)]
enum Locator {
    Zip(ZipMember),
    Tar(TarMember),
}

/// One image member.
#[derive(Clone, Debug)]
pub(super) struct Entry {
    pub(super) name: String,
    pub(super) extension: &'static str,
    pub(super) size: u64,
    locator: Locator,
}

/// A password that wipes its bytes when dropped.
struct Password(Vec<u8>);

impl Drop for Password {
    fn drop(&mut self) {
        self.0.fill(0);
        std::hint::black_box(&self.0);
    }
}

enum Scan {
    Complete {
        entries: Vec<Entry>,
        encrypted: bool,
        unsafe_path: bool,
    },
    PasswordRequired,
}

pub(super) struct ArchiveReader {
    file: File,
    kind: Kind,
    sort: bool,
    password: Option<Password>,
    locked: bool,
    entries: Vec<Entry>,
    unsafe_path: bool,
}

impl ArchiveReader {
    /// Opens the archive; a member that needs a password leaves the reader
    /// locked until [`ArchiveReader::provide_password`] accepts one.
    pub(super) fn open(mut file: File, sort: bool) -> Result<Self, ArchiveError> {
        let kind = detect(&mut file)?;
        let (entries, locked, unsafe_path) = match scan(&file, kind, None, sort, false)? {
            Scan::Complete {
                entries,
                encrypted,
                unsafe_path,
            } => (entries, encrypted, unsafe_path),
            Scan::PasswordRequired => (Vec::new(), true, false),
        };
        if !locked && entries.is_empty() {
            return Err(ArchiveError::NoImages);
        }
        Ok(Self {
            file,
            kind,
            sort,
            password: None,
            locked,
            entries,
            unsafe_path,
        })
    }

    pub(super) fn needs_password(&self) -> bool {
        self.locked
    }

    /// Checks `password` against the archive and keeps it when it is right.
    pub(super) fn provide_password(&mut self, password: &str) -> Result<bool, ArchiveError> {
        if !self.locked {
            return Ok(true);
        }
        if password.as_bytes().contains(&0) {
            return Err(ArchiveError::InvalidPassword);
        }
        let password = Password(password.as_bytes().to_vec());
        match scan(&self.file, self.kind, Some(&password), self.sort, true)? {
            Scan::PasswordRequired => Ok(false),
            Scan::Complete {
                entries,
                unsafe_path,
                ..
            } => {
                if entries.is_empty() {
                    return Err(ArchiveError::NoImages);
                }
                self.password = Some(password);
                self.locked = false;
                self.entries = entries;
                self.unsafe_path = unsafe_path;
                Ok(true)
            }
        }
    }

    pub(super) fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub(super) fn has_unsafe_path(&self) -> bool {
        self.unsafe_path
    }

    /// The password the archive was unlocked with.
    pub(super) fn password(&self) -> Option<&str> {
        self.password
            .as_ref()
            .and_then(|password| std::str::from_utf8(&password.0).ok())
    }

    /// Writes the bytes of image `index` of an unlocked archive to `output`,
    /// checking their length and checksum.
    pub(super) fn extract_to(
        &self,
        index: usize,
        output: &mut dyn Write,
    ) -> Result<u64, ArchiveError> {
        let entry = self.entries.get(index).ok_or(ArchiveError::OutOfRange {
            index,
            count: self.entries.len(),
        })?;
        let password = self.password.as_ref().map(|password| password.0.as_slice());
        let mut input = self.file.try_clone()?;
        match self.kind {
            Kind::Zip | Kind::Tar => extract(&mut input, password, &entry.locator, output),
            Kind::Filtered => {
                let mut input = DecodedSource::new(input)?;
                let budget = input.allocation_budget();
                budget.run(|| extract(&mut input, password, &entry.locator, output))
            }
        }
    }
}

fn extract<R: Read + Seek>(
    input: &mut R,
    password: Option<&[u8]>,
    locator: &Locator,
    output: &mut dyn Write,
) -> Result<u64, ArchiveError> {
    Ok(match locator {
        Locator::Zip(member) => production_zip::extract(input, password, member, output)?,
        Locator::Tar(member) => production_tar::extract(input, member, output)?,
    })
}

/// The kind of archive in `file`, read from its first bytes.
fn detect(file: &mut File) -> Result<Kind, ArchiveError> {
    let position = file.stream_position()?;
    file.seek(SeekFrom::Start(0))?;
    let mut head = Vec::with_capacity(512);
    (&mut *file).take(512).read_to_end(&mut head)?;
    file.seek(SeekFrom::Start(position))?;
    if head.starts_with(RAR4_SIGNATURE) || head.starts_with(RAR5_SIGNATURE) {
        return Err(ArchiveError::Unsupported("RAR"));
    }
    if head.starts_with(SEVEN_ZIP_SIGNATURE) {
        return Err(ArchiveError::Unsupported("7z"));
    }
    Ok(
        if head.starts_with(b"\x1f\x8b") || head.starts_with(b"\xfd7zXZ\0") {
            Kind::Filtered
        } else if production_tar::recognizes_header(&head) {
            Kind::Tar
        } else if head.starts_with(b"PK\x03\x04")
            || head.starts_with(b"PK\x05\x06")
            || head.starts_with(b"PK\x07\x08")
            || production_zip::recognizes(&mut file.try_clone()?)?
        {
            Kind::Zip
        } else {
            Kind::Tar
        },
    )
}

fn scan(
    file: &File,
    kind: Kind,
    password: Option<&Password>,
    sort: bool,
    validate: bool,
) -> Result<Scan, ArchiveError> {
    let mut input = file.try_clone()?;
    let password = password.map(|password| password.0.as_slice());
    match kind {
        Kind::Zip => scan_zip(&mut input, password, sort, validate),
        Kind::Tar => scan_tar(&mut input, sort),
        Kind::Filtered => {
            let mut input = DecodedSource::new(input)?;
            let budget = input.allocation_budget();
            budget.run(|| {
                let mut header = Vec::with_capacity(512);
                input.by_ref().take(512).read_to_end(&mut header)?;
                input.seek(SeekFrom::Start(0))?;
                if production_tar::recognizes_header(&header) {
                    scan_tar(&mut input, sort)
                } else {
                    scan_zip(&mut input, password, sort, validate)
                }
            })
        }
    }
}

fn scan_zip<R: Read + Seek>(
    input: &mut R,
    password: Option<&[u8]>,
    sort: bool,
    validate: bool,
) -> Result<Scan, ArchiveError> {
    let ZipScan::Complete(members) = production_zip::scan(input, password, validate)? else {
        return Ok(Scan::PasswordRequired);
    };
    let encrypted = members.iter().any(|member| member.encrypted);
    let candidates = members
        .into_iter()
        .map(|member| {
            (
                member.name.clone(),
                member.size,
                member.regular,
                Locator::Zip(member),
            )
        })
        .collect();
    let (entries, unsafe_path) = image_entries(candidates, sort)?;
    Ok(Scan::Complete {
        entries,
        encrypted,
        unsafe_path,
    })
}

fn scan_tar<R: Read + Seek>(input: &mut R, sort: bool) -> Result<Scan, ArchiveError> {
    let candidates = production_tar::scan(input)?
        .into_iter()
        .map(|member| {
            (
                member.name.clone(),
                member.size,
                member.regular,
                Locator::Tar(member),
            )
        })
        .collect();
    let (entries, unsafe_path) = image_entries(candidates, sort)?;
    Ok(Scan::Complete {
        entries,
        encrypted: false,
        unsafe_path,
    })
}

/// The regular members with an image extension, sorted by name when asked,
/// and whether any member name is unsafe.
fn image_entries(
    members: Vec<(String, u64, bool, Locator)>,
    sort: bool,
) -> Result<(Vec<Entry>, bool), ArchiveError> {
    let mut entries = Vec::new();
    let mut unsafe_path = false;
    for (name, size, regular, locator) in members {
        unsafe_path |= is_unsafe_path(&name);
        let Some(extension) = playable_extension(&name).filter(|_| regular) else {
            continue;
        };
        if size == 0 {
            return Err(ArchiveError::EmptyEntry { name });
        }
        if size > MAX_MEMBER_BYTES {
            return Err(ArchiveError::EntryTooLarge { name });
        }
        entries.push(Entry {
            name,
            extension,
            size,
            locator,
        });
    }
    if sort {
        entries.sort_by(|left, right| natural_compare(&left.name, &right.name));
    }
    Ok((entries, unsafe_path))
}
