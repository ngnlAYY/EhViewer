//! Format detection and the member index of each format.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use zip::ZipArchive;

use crate::bounded;
use crate::production_tar;
use crate::production_zip::{self, ZipMember, ZipScan};

use super::names::{apple_double, natural_compare, playable_extension};
use super::{
    ContainerCache, ContainerSource, ImageArchiveError, ImageEntry, Kind, Locator,
    MAX_ARCHIVE_ENTRIES, MAX_IMAGE_BYTES, Member, Scan, filtered, rar, seven_zip,
};

const RAR4_SIGNATURE: &[u8] = b"Rar!\x1a\x07\x00";
const RAR5_SIGNATURE: &[u8] = b"Rar!\x1a\x07\x01\x00";
const SEVEN_ZIP_SIGNATURE: &[u8] = b"7z\xbc\xaf\x27\x1c";

/// The kind of archive in `file`, told by its content (the first bytes, or a
/// ZIP footer), never by its name. The file's position is unchanged.
pub(super) fn detect(file: &mut File) -> Result<Kind, ImageArchiveError> {
    bounded::with_position(file, |file| {
        let mut head = Vec::with_capacity(512);
        file.by_ref().take(512).read_to_end(&mut head)?;
        Ok(
            if head.starts_with(RAR4_SIGNATURE) || head.starts_with(RAR5_SIGNATURE) {
                Kind::Rar
            } else if head.starts_with(SEVEN_ZIP_SIGNATURE) {
                Kind::SevenZip
            } else if head.starts_with(b"\x1f\x8b") || head.starts_with(b"\xfd7zXZ\0") {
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
    })
}

/// Indexes the image members of `file`; with `validate` and a password, a
/// wrong password is `Scan::PasswordRequired`.
pub(super) fn scan(
    file: &File,
    kind: Kind,
    password: Option<&[u8]>,
    sort: bool,
    validate: bool,
    spool: Option<&Path>,
) -> Result<(Scan, ContainerCache), ImageArchiveError> {
    bounded::with_position(&mut &*file, |file| match kind {
        Kind::Zip => scan_zip(
            ContainerSource::File(file.try_clone()?),
            password,
            sort,
            validate,
        ),
        Kind::Tar => scan_tar(ContainerSource::File(file.try_clone()?), sort),
        Kind::Rar => rar::scan(file, password, sort, validate),
        Kind::SevenZip => seven_zip::scan(file, password, sort, validate),
        Kind::Filtered => {
            let mut input = filtered::open(file, spool)?;
            let budget = input.budget();
            let run = || {
                let mut header = Vec::with_capacity(512);
                input.by_ref().take(512).read_to_end(&mut header)?;
                input.seek(SeekFrom::Start(0))?;
                if production_tar::recognizes_header(&header) {
                    scan_tar(input, sort)
                } else {
                    scan_zip(input, password, sort, validate)
                }
            };
            match budget {
                Some(budget) => budget.run(run),
                None => run(),
            }
        }
    })
}

pub(super) fn unlock_zip(
    archive: &mut ZipArchive<ContainerSource>,
    password: &[u8],
    sort: bool,
) -> Result<Scan, ImageArchiveError> {
    let Some(members) = production_zip::unlock_archive(archive, password)? else {
        return Ok(Scan::PasswordRequired);
    };
    zip_scan_from_members(members, sort)
}

fn scan_zip(
    input: ContainerSource,
    password: Option<&[u8]>,
    sort: bool,
    validate: bool,
) -> Result<(Scan, ContainerCache), ImageArchiveError> {
    let budget = input.budget();
    let replay = input.replay_meter();
    let (zip_scan, archive) = production_zip::scan_with_archive(input, password, validate)?;
    let cache = match archive {
        Some(archive) => ContainerCache::Zip {
            archive: Box::new(archive),
            budget,
            replay,
        },
        None => ContainerCache::None,
    };
    let ZipScan::Complete(members) = zip_scan else {
        return Ok((Scan::PasswordRequired, cache));
    };
    Ok((zip_scan_from_members(members, sort)?, cache))
}

fn zip_scan_from_members(members: Vec<ZipMember>, sort: bool) -> Result<Scan, ImageArchiveError> {
    let encrypted = members.iter().any(|member| member.encrypted);
    let candidates = members
        .into_iter()
        .map(|mut member| {
            let name = std::mem::take(&mut member.name);
            let raw_name = std::mem::take(&mut member.raw_name);
            let size = member.size;
            let regular = member.regular;
            Candidate {
                name,
                raw_name,
                size,
                regular,
                locator: Locator::Container(Member::Zip(member)),
            }
        })
        .collect();
    let entries = image_entries(candidates, sort)?;
    Ok(Scan::Complete { entries, encrypted })
}

fn scan_tar(
    mut input: ContainerSource,
    sort: bool,
) -> Result<(Scan, ContainerCache), ImageArchiveError> {
    let members = production_tar::scan(&mut input)?;
    let candidates = members
        .into_iter()
        .map(|mut member| {
            let name = std::mem::take(&mut member.name);
            let raw_name = std::mem::take(&mut member.raw_name);
            let size = member.size;
            let regular = member.regular;
            Candidate {
                name,
                raw_name,
                size,
                regular,
                locator: Locator::Container(Member::Tar(member)),
            }
        })
        .collect();
    let entries = image_entries(candidates, sort)?;
    Ok((
        Scan::Complete {
            entries,
            encrypted: false,
        },
        ContainerCache::Tar(input),
    ))
}

pub(super) fn check_member_count(count: usize) -> Result<(), ImageArchiveError> {
    if count > MAX_ARCHIVE_ENTRIES {
        return Err(ImageArchiveError::TooManyEntries);
    }
    Ok(())
}

/// A member of any format before the image filter.
pub(super) struct Candidate {
    /// The name as text, for the extension and for display.
    pub(super) name: String,
    /// The bytes the archive stores for the name, the sort key.
    pub(super) raw_name: Vec<u8>,
    pub(super) size: u64,
    pub(super) regular: bool,
    pub(super) locator: Locator,
}

/// The regular members with an image extension, `AppleDouble` metadata apart,
/// sorted by the stored bytes of their names when asked.
pub(super) fn image_entries(
    members: Vec<Candidate>,
    sort: bool,
) -> Result<Vec<ImageEntry>, ImageArchiveError> {
    let mut entries = Vec::new();
    for member in members {
        let Some(extension) = playable_extension(&member.name)
            .filter(|_| member.regular && !apple_double(&member.name))
        else {
            continue;
        };
        if member.size == 0 {
            return Err(ImageArchiveError::EmptyEntry);
        }
        if member.size > MAX_IMAGE_BYTES {
            return Err(ImageArchiveError::EntryTooLarge);
        }
        entries.push(ImageEntry {
            name: member.name,
            raw_name: member.raw_name,
            extension,
            size: member.size,
            locator: member.locator,
        });
    }
    sort_entries(&mut entries, sort);
    Ok(entries)
}

pub(super) fn sort_entries(entries: &mut [ImageEntry], sort: bool) {
    if sort {
        entries.sort_by(|left, right| natural_compare(&left.raw_name, &right.raw_name));
    }
}
