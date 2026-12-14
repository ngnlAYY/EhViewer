//! 7z archives.

use std::fs::File;
use std::io::{self, Write};
use std::path::Path;

use ehviewer_codec_limits::with_decoder_limits;
use sevenz_rust2::{
    Archive, EncoderMethod, Error, Password, decompress_with_extract_fn_and_password,
};

use super::copy::copy_exact;
use super::scan::{Candidate, check_member_count, image_entries};
use super::{ImageArchiveError, Locator, Scan};
use crate::production_zip::{MAX_DICTIONARY_BYTES, MAX_ENTRIES};

/// Indexes the image members; with `validate`, decodes every member to prove
/// the password.
pub(super) fn scan(
    file: &File,
    password: Option<&[u8]>,
    sort: bool,
    validate: bool,
) -> Result<Scan, ImageArchiveError> {
    with_decoder_limits(MAX_DICTIONARY_BYTES, MAX_ENTRIES, || {
        scan_limited(file, password, sort, validate)
    })
}

fn scan_limited(
    file: &File,
    password: Option<&[u8]>,
    sort: bool,
    validate: bool,
) -> Result<Scan, ImageArchiveError> {
    let codec_password = codec_password(password)?;
    let mut input = file.try_clone()?;
    let archive = match Archive::read(&mut input, &codec_password) {
        Ok(archive) => archive,
        Err(error) => return rejected(error, "Failed to parse 7z archive"),
    };
    check_member_count(archive.files.len())?;
    let encrypted = archive.blocks.iter().any(|block| {
        block
            .coders
            .iter()
            .any(|coder| coder.encoder_method_id() == EncoderMethod::ID_AES256_SHA256)
    });
    let candidates = archive
        .files
        .iter()
        .filter(|entry| entry.has_stream)
        .enumerate()
        .filter(|(_, entry)| !entry.is_directory)
        .map(|(position, entry)| Candidate {
            name: entry.name.clone(),
            size: entry.size,
            regular: true,
            locator: Locator::SevenZip(position),
        })
        .collect();
    let (entries, unsafe_path) = image_entries(candidates, sort)?;

    if validate && let Err(error) = validate_password(file.try_clone()?, codec_password) {
        return rejected(error, "Failed to validate 7z password");
    }

    Ok(Scan::Complete {
        entries,
        encrypted,
        unsafe_path,
    })
}

/// A missing or wrong password is a locked archive; any other failure is an
/// error of the step.
fn rejected(cause: Error, context: &'static str) -> Result<Scan, ImageArchiveError> {
    if password_failure(&cause) {
        Ok(Scan::PasswordRequired)
    } else {
        Err(ImageArchiveError::SevenZip { context, cause })
    }
}

/// Decodes the stream member `position` (counted among the members that have
/// a stream) into `output`.
pub(super) fn extract(
    file: &File,
    password: Option<&[u8]>,
    position: usize,
    size: u64,
    output: &mut dyn Write,
) -> Result<u64, ImageArchiveError> {
    with_decoder_limits(MAX_DICTIONARY_BYTES, MAX_ENTRIES, || {
        let input = file.try_clone()?;
        let password = codec_password(password)?;
        let mut current = 0usize;
        let mut copied = None;
        let mut failure = None;
        let result = decompress_with_extract_fn_and_password(
            input,
            Path::new("."),
            password,
            |entry, reader, _| {
                let index = current;
                current += usize::from(entry.has_stream);
                if entry.has_stream && index == position {
                    match copy_exact(reader, output, size) {
                        Ok(count) => copied = Some(count),
                        Err(error) => {
                            let message = error.to_string();
                            failure = Some(error);
                            return Err(Error::Other(message.into()));
                        }
                    }
                    Ok(false)
                } else {
                    io::copy(reader, &mut io::sink())?;
                    Ok(true)
                }
            },
        );
        if let Some(error) = failure {
            return Err(error);
        }
        result.map_err(|cause| ImageArchiveError::SevenZip {
            context: "Failed to extract 7z image entry",
            cause,
        })?;
        copied.ok_or(ImageArchiveError::SizeMismatch)
    })
}

/// The 7z key derivation takes the password as text.
fn codec_password(password: Option<&[u8]>) -> Result<Password, ImageArchiveError> {
    password.map_or_else(
        || Ok(Password::empty()),
        |password| {
            let password =
                std::str::from_utf8(password).map_err(|_| ImageArchiveError::PasswordNotUtf8)?;
            Ok(Password::new(password))
        },
    )
}

/// Decodes every member to a sink; a wrong password fails the checksums.
fn validate_password(input: File, password: Password) -> Result<(), Error> {
    decompress_with_extract_fn_and_password(input, Path::new("."), password, |_, reader, _| {
        io::copy(reader, &mut io::sink())?;
        Ok(true)
    })
}

/// Whether a failure means the password is missing or wrong.
fn password_failure(error: &Error) -> bool {
    matches!(error, Error::PasswordRequired | Error::MaybeBadPassword(_))
        || error.to_string().to_ascii_lowercase().contains("password")
}
