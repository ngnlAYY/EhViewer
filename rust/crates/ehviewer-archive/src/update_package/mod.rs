//! Update artifacts: one regular, unencrypted APK, extracted to a caller-owned sink.
//! Member names never become filesystem paths. Installation belongs to the platform.
mod identity;

pub use identity::package_name;

use crate::production_zip::{self, ProductionZipError, ZipMember, ZipScan};
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::os::unix::fs::MetadataExt as _;
use thiserror::Error;

/// Maximum size of the update ZIP and of the extracted APK.
pub const MAX_PACKAGE_BYTES: u64 = 512 * 1024 * 1024;
/// Maximum members of an update ZIP.
pub const MAX_ENTRIES: usize = 256;

/// Fixed update-container errors, never containing names or paths.
#[derive(Debug, Error)]
pub enum UpdatePackageError {
    /// Seek/read/output failed.
    #[error("Update package I/O failed")]
    Io(#[from] io::Error),
    /// The bounded ZIP codec rejected metadata, integrity or compression.
    #[error("Update ZIP is invalid")]
    Archive(#[source] ProductionZipError),
    /// Compressed bytes, extracted bytes or entry count exceeded the update budget.
    #[error("Update package exceeds limit")]
    Limit,
    /// No APK was present.
    #[error("Update ZIP contains no APK")]
    Missing,
    /// More than one APK was present; guessing a variant is forbidden here.
    #[error("Update ZIP contains multiple APKs")]
    Ambiguous,
    /// The source or the output is not a regular file, or both are the same file.
    #[error("Update package files are invalid")]
    Files,
    /// An APK entry is empty, encrypted, non-regular or has an unsafe relative name.
    #[error("Update APK entry is invalid")]
    InvalidEntry,
    /// The APK has no readable manifest with a package name.
    #[error("Update APK manifest is invalid")]
    Manifest,
}

/// An exceeded limit and a failure the system reports, such as a full disk,
/// are not faults of the ZIP.
impl From<ProductionZipError> for UpdatePackageError {
    fn from(error: ProductionZipError) -> Self {
        match error {
            ProductionZipError::Io(error) if error.raw_os_error().is_some() => Self::Io(error),
            ProductionZipError::Limit => Self::Limit,
            error => Self::Archive(error),
        }
    }
}

/// Selects the only APK among `members`.
///
/// # Errors
/// Rejects excessive entries, missing/ambiguous APKs and invalid APK metadata.
pub fn select_apk(members: &[ZipMember]) -> Result<&ZipMember, UpdatePackageError> {
    if members.len() > MAX_ENTRIES {
        return Err(UpdatePackageError::Limit);
    }
    let mut selected = None;
    for member in members {
        if !member
            .name
            .rsplit_once('.')
            .is_some_and(|(_, ext)| ext.eq_ignore_ascii_case("apk"))
        {
            continue;
        }
        if !member.regular
            || member.encrypted
            || member.size == 0
            || member.name.contains(['\\', ':', '\0'])
            || member
                .name
                .split('/')
                .any(|part| matches!(part, "" | "." | ".."))
        {
            return Err(UpdatePackageError::InvalidEntry);
        }
        if member.size > MAX_PACKAGE_BYTES {
            return Err(UpdatePackageError::Limit);
        }
        if selected.replace(member).is_some() {
            return Err(UpdatePackageError::Ambiguous);
        }
    }
    selected.ok_or(UpdatePackageError::Missing)
}

/// Validate and extract a uniquely selected APK.
/// Source position is preserved. The caller owns transactional publication of output.
///
/// # Errors
/// Rejects container budgets, selection failures, changed sources and CRC/I/O failures.
pub fn extract_apk<R: Read + Seek, W: Write>(
    source: &mut R,
    output: &mut W,
) -> Result<u64, UpdatePackageError> {
    let original = source.stream_position()?;
    let size = source.seek(SeekFrom::End(0));
    let restored = source.seek(SeekFrom::Start(original));
    let size = size?;
    restored?;
    if size == 0 || size > MAX_PACKAGE_BYTES {
        return Err(UpdatePackageError::Limit);
    }
    let ZipScan::Complete(members) = production_zip::scan(source, None, false)? else {
        return Err(UpdatePackageError::InvalidEntry);
    };
    let member = select_apk(&members)?;
    Ok(production_zip::extract(source, None, member, output)?)
}

/// Extract the APK of `source` into `output`, a distinct regular file that is
/// emptied first, flushed to disk on success and emptied again on failure.
///
/// # Errors
/// [`UpdatePackageError::Files`] when either file is not regular or both are the
/// same file, otherwise the errors of [`extract_apk`] and of syncing the output.
pub fn extract_apk_to_file(
    source: &mut File,
    output: &mut File,
) -> Result<u64, UpdatePackageError> {
    let (first, second) = (source.metadata()?, output.metadata()?);
    if !first.is_file()
        || !second.is_file()
        || (first.dev(), first.ino()) == (second.dev(), second.ino())
    {
        return Err(UpdatePackageError::Files);
    }
    output.set_len(0)?;
    output.seek(SeekFrom::Start(0))?;
    let extracted = extract_apk(source, output).and_then(|size| {
        output.sync_all()?;
        Ok(size)
    });
    if extracted.is_err() {
        let _emptied = output.set_len(0);
        let _rewound = output.seek(SeekFrom::Start(0));
    }
    extracted
}

#[cfg(test)]
mod tests;
