//! ZIP decoding over seekable readers.
//! Central-directory limits are checked before the codec builds its metadata table.
//! Every member index, including duplicate names, remains stable.

use std::io::{self, Read, Seek, SeekFrom, Write};

use rawzip::{MAX_CENTRAL_DIRECTORY_RECORD_SIZE, ZipArchive as RawZipArchive};
use thiserror::Error;
use zip::ZipArchive;
use zip::read::{Config, ZipFile};
use zip::result::ZipError;

use crate::bounded::{self, CopyError, with_position};

/// Maximum number of physical central-directory records.
pub const MAX_ENTRIES: u64 = 100_000;
/// Bound on central-directory and ZIP64 auxiliary metadata before allocation.
pub const MAX_DIRECTORY_BYTES: u64 = 32 * 1024 * 1024;
/// Maximum uncompressed size of an extracted member.
pub const MAX_MEMBER_BYTES: u64 = 512 * 1024 * 1024;
/// Maximum per-decoder LZMA/XZ dictionary or `PPMd` model allocation.
pub const MAX_DICTIONARY_BYTES: usize = 64 * 1024 * 1024;

/// Header-only observation; no member payload is retained.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ZipMember {
    /// Physical central-directory position, not a deduplicated name lookup.
    pub index: usize,
    /// The name up to its first NUL, decoded as UTF-8 with invalid bytes replaced.
    pub name: String,
    /// The bytes of the name up to its first NUL.
    pub raw_name: Vec<u8>,
    /// Declared uncompressed size.
    pub size: u64,
    /// Regular file, excluding directories, links and special Unix types.
    pub regular: bool,
    /// Encryption bit observed without trying to decrypt the member.
    pub encrypted: bool,
}

/// Result of header inspection and optional password validation.
#[derive(Debug)]
pub enum ZipScan {
    /// Header scan completed; caller owns image/metadata filtering and ordering.
    Complete(Vec<ZipMember>),
    /// Password verification failed; no partially scanned plan is exposed.
    PasswordRequired,
}

/// Stable codec/resource failures with no archive names or passwords in messages.
#[derive(Debug, Error)]
pub enum ProductionZipError {
    /// Source access, entry decoding, integrity verification or output failed.
    #[error("ZIP source, integrity or output operation failed")]
    Io(#[from] io::Error),
    /// Footer or directory failed structural validation.
    #[error("ZIP directory is invalid")]
    Directory(#[from] rawzip::Error),
    /// ZIP codec reported a structural, encryption or compression failure.
    #[error("ZIP codec operation failed")]
    Codec(#[from] ZipError),
    /// Metadata or decoded bytes exceed application resource limits.
    #[error("ZIP resource limit exceeded")]
    Limit,
    /// The member does not match the scanned identity.
    #[error("ZIP member changed between scan and extraction")]
    ChangedMember,
    /// Actual decoded length differs from its header.
    #[error("ZIP decoded length does not match metadata")]
    SizeMismatch,
}

/// Recognize a seekable ZIP footer, including self-extracting prefixes.
/// Source position is preserved even when recognition fails.
///
/// # Errors
/// Returns source seek errors; an absent or invalid ZIP footer returns `false`.
pub fn recognizes<R: Read + Seek>(source: &mut R) -> Result<bool, ProductionZipError> {
    with_position(source, |source| {
        let mut buffer = vec![0; MAX_CENTRAL_DIRECTORY_RECORD_SIZE];
        Ok(RawZipArchive::from_seekable(source, &mut buffer).is_ok())
    })
}

/// Inspect all ZIP members without extracting files or buffering payloads.
/// Optional password validation reads one encrypted regular member fully,
/// through its CRC or authentication check.
///
/// # Errors
/// Rejects malformed directories, unsupported codecs/encryption and resource limits.
pub fn scan<R: Read + Seek>(
    source: &mut R,
    password: Option<&[u8]>,
    validate_password: bool,
) -> Result<ZipScan, ProductionZipError> {
    with_position(source, |source| {
        let (scan, _) = scan_with_archive(source, password, validate_password)?;
        Ok(scan)
    })
}

pub(crate) fn scan_with_archive<R: Read + Seek>(
    mut source: R,
    password: Option<&[u8]>,
    validate_password: bool,
) -> Result<(ZipScan, Option<ZipArchive<R>>), ProductionZipError> {
    lzma_rust2::limits::with_decoder_limits(MAX_DICTIONARY_BYTES, MAX_ENTRIES, || {
        source.seek(SeekFrom::Start(0))?;
        let count = preflight(&mut source)?;
        if count == 0 {
            return Ok((ZipScan::Complete(Vec::new()), None));
        }
        let mut archive = open_indexed(source)?;
        if archive.len() as u64 != count {
            return Err(ProductionZipError::ChangedMember);
        }
        let mut members = Vec::with_capacity(archive.len());
        for index in 0..archive.len() {
            let member = observe(&archive.by_index_raw(index)?, index);
            members.push(member);
        }
        if validate_password && !verify_archive_password(&mut archive, &members, password)? {
            return Ok((ZipScan::PasswordRequired, Some(archive)));
        }
        Ok((ZipScan::Complete(members), Some(archive)))
    })
}

pub(crate) fn unlock_archive<R: Read + Seek>(
    archive: &mut ZipArchive<R>,
    password: &[u8],
) -> Result<Option<Vec<ZipMember>>, ProductionZipError> {
    lzma_rust2::limits::with_decoder_limits(MAX_DICTIONARY_BYTES, MAX_ENTRIES, || {
        let mut members = Vec::with_capacity(archive.len());
        for index in 0..archive.len() {
            let member = observe(&archive.by_index_raw(index)?, index);
            members.push(member);
        }
        if !verify_archive_password(archive, &members, Some(password))? {
            return Ok(None);
        }
        Ok(Some(members))
    })
}

fn verify_archive_password<R: Read + Seek>(
    archive: &mut ZipArchive<R>,
    members: &[ZipMember],
    password: Option<&[u8]>,
) -> Result<bool, ProductionZipError> {
    let Some(member) = members
        .iter()
        .find(|member| member.regular && member.encrypted)
    else {
        return Ok(true);
    };
    let Some(password) = password else {
        return Ok(false);
    };
    let mut file = match archive.by_index_decrypt(member.index, password) {
        Ok(file) => file,
        Err(ZipError::InvalidPassword) => return Ok(false),
        Err(error) => return Err(error.into()),
    };
    match copy_exact(&mut file, &mut io::sink(), member.size) {
        Ok(_) => Ok(true),
        // A failure the system reports says nothing about the password.
        Err(ProductionZipError::Io(error))
            if error.kind() != io::ErrorKind::OutOfMemory && error.raw_os_error().is_none() =>
        {
            Ok(false)
        }
        Err(error) => Err(error),
    }
}

/// An unencrypted ZIP opened once, for extracting several of its members
/// without checking and indexing the central directory for each.
pub struct OpenZip<R> {
    members: Vec<ZipMember>,
    /// `None` for an archive without members.
    archive: Option<ZipArchive<R>>,
}

impl<R: Read + Seek> OpenZip<R> {
    /// Checks the central directory of `source` against the resource limits
    /// and observes every member.
    ///
    /// # Errors
    /// As [`scan`].
    pub fn new(source: R) -> Result<Self, ProductionZipError> {
        let (scan, archive) = scan_with_archive(source, None, false)?;
        let ZipScan::Complete(members) = scan else {
            return Err(ProductionZipError::Limit);
        };
        Ok(Self { members, archive })
    }

    /// The members in central-directory order.
    #[must_use]
    pub fn members(&self) -> &[ZipMember] {
        &self.members
    }

    /// Extracts `member`, one of [`OpenZip::members`], with the checks of
    /// [`extract`].
    ///
    /// # Errors
    /// As [`extract`].
    pub fn extract<W: Write + ?Sized>(
        &mut self,
        member: &ZipMember,
        output: &mut W,
    ) -> Result<u64, ProductionZipError> {
        let Some(archive) = &mut self.archive else {
            return Err(ProductionZipError::ChangedMember);
        };
        extract_from_archive(archive, None, member, &member.name, output)
    }
}

/// Decode a scanned regular member, checking identity, length, CRC and AES MAC.
/// Copying uses a fixed buffer; source position is always restored.
///
/// # Errors
/// Rejects changed members, wrong/missing passwords, unsupported codecs, corrupted
/// payloads, output failures and application resource limits.
pub fn extract<R: Read + Seek, W: Write + ?Sized>(
    source: &mut R,
    password: Option<&[u8]>,
    member: &ZipMember,
    output: &mut W,
) -> Result<u64, ProductionZipError> {
    with_position(source, |source| {
        lzma_rust2::limits::with_decoder_limits(MAX_DICTIONARY_BYTES, MAX_ENTRIES, || {
            preflight(source)?;
            let mut archive = open_indexed(source)?;
            extract_from_archive(&mut archive, password, member, &member.name, output)
        })
    })
}

pub(crate) fn extract_from_archive<R: Read + Seek, W: Write + ?Sized>(
    archive: &mut ZipArchive<R>,
    password: Option<&[u8]>,
    member: &ZipMember,
    expected_name: &str,
    output: &mut W,
) -> Result<u64, ProductionZipError> {
    lzma_rust2::limits::with_decoder_limits(MAX_DICTIONARY_BYTES, MAX_ENTRIES, || {
        let mut file = match password {
            Some(password) => archive.by_index_decrypt(member.index, password)?,
            None => archive.by_index(member.index)?,
        };
        if !member.regular
            || !file.is_file()
            || file
                .unix_mode()
                .is_some_and(|mode| !matches!(mode & 0o170_000, 0 | 0o100_000))
            || file.size() != member.size
            || file.encrypted() != member.encrypted
            || text_name(name_bytes(&file)) != expected_name
        {
            return Err(ProductionZipError::ChangedMember);
        }
        copy_exact(&mut file, output, member.size)
    })
}

fn preflight<R: Read + Seek>(source: &mut R) -> Result<u64, ProductionZipError> {
    let mut buffer = vec![0; MAX_CENTRAL_DIRECTORY_RECORD_SIZE];
    let archive = RawZipArchive::from_seekable(source, &mut buffer)?;
    if archive.entries_hint() > MAX_ENTRIES {
        return Err(ProductionZipError::Limit);
    }
    let mut entries = archive.entries(&mut buffer);
    let mut count = 0;
    while let Some(entry) = entries.next_entry()? {
        count += 1;
        if count > MAX_ENTRIES
            || archive
                .eocd_offset()
                .saturating_sub(entry.central_directory_offset())
                > MAX_DIRECTORY_BYTES
        {
            return Err(ProductionZipError::Limit);
        }
    }
    if count != archive.entries_hint() {
        return Err(ProductionZipError::ChangedMember);
    }
    Ok(count)
}

fn open_indexed<R: Read + Seek>(source: R) -> Result<ZipArchive<R>, ProductionZipError> {
    Ok(ZipArchive::with_config(
        Config {
            indexed_entries: true,
            ..Config::default()
        },
        source,
    )?)
}

fn name_bytes<'a, R: Read>(file: &'a ZipFile<'_, R>) -> &'a [u8] {
    let bytes = file.name_raw();
    let end = bytes
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(bytes.len());
    &bytes[..end]
}

fn text_name(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn observe<R: Read>(file: &ZipFile<'_, R>, index: usize) -> ZipMember {
    let raw_name = name_bytes(file);
    ZipMember {
        index,
        name: text_name(raw_name),
        raw_name: raw_name.to_vec(),
        size: file.size(),
        regular: file.is_file()
            && file.unix_mode().is_none_or(|mode| {
                let kind = mode & 0o170_000;
                kind == 0 || kind == 0o100_000
            }),
        encrypted: file.encrypted(),
    }
}

fn copy_exact<W: Write + ?Sized>(
    reader: &mut dyn Read,
    output: &mut W,
    expected: u64,
) -> Result<u64, ProductionZipError> {
    if expected > MAX_MEMBER_BYTES {
        return Err(ProductionZipError::Limit);
    }
    bounded::copy_exact(reader, output, expected).map_err(|error| match error {
        CopyError::Read(error) | CopyError::Write(error) => ProductionZipError::Io(error),
        CopyError::Exceeded | CopyError::Mismatch => ProductionZipError::SizeMismatch,
    })
}

#[cfg(test)]
mod tests;
