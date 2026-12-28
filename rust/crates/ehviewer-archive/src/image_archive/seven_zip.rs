use std::fs::File;
use std::io::{self, Write};
use std::ops::Range;

use ehviewer_codec_limits::with_decoder_limits;
use sevenz_rust2::{
    Archive, ArchiveEntry, ArchiveReader, BlockDecoder, EncoderMethod, Error, Password,
};

use super::copy::copy_exact;
use super::scan::{Candidate, check_member_count, image_entries};
use super::{ContainerCache, ImageArchiveError, Locator, MAX_DICTIONARY_BYTES, Scan};
use crate::production_zip::MAX_ENTRIES;

/// One decoding thread. The multithreaded LZMA2 decoder buffers whole segments,
/// for a solid block often all of it, and decodes on threads the dictionary
/// limit does not reach.
const THREADS: u32 = 1;

/// Indexes the image members and keeps the parsed headers; with `validate`,
/// decodes every member to prove the password.
pub(super) fn scan(
    file: &File,
    password: Option<&[u8]>,
    sort: bool,
    validate: bool,
) -> Result<(Scan, ContainerCache), ImageArchiveError> {
    with_decoder_limits(MAX_DICTIONARY_BYTES, MAX_ENTRIES, || {
        scan_limited(file, password, sort, validate)
    })
}

fn scan_limited(
    file: &File,
    password: Option<&[u8]>,
    sort: bool,
    validate: bool,
) -> Result<(Scan, ContainerCache), ImageArchiveError> {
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
            raw_name: entry.name.clone().into_bytes(),
            size: entry.size,
            regular: !is_unix_link(entry),
            locator: Locator::SevenZip(position),
        })
        .collect();
    let entries = image_entries(candidates, sort)?;

    if validate && let Err(error) = validate_password(file.try_clone()?, codec_password) {
        return rejected(error, "Failed to validate 7z password");
    }

    Ok((
        Scan::Complete { entries, encrypted },
        ContainerCache::SevenZip(Box::new(archive)),
    ))
}

/// Whether `entry` is a symbolic link stored as one by 7-Zip on Unix: its data
/// is the path of the target.
fn is_unix_link(entry: &ArchiveEntry) -> bool {
    // The flag under which the high half of the attributes is a Unix file mode.
    const UNIX_EXTENSION: u32 = 0x8000;
    const FILE_TYPE: u32 = 0o170_000;
    const SYMBOLIC_LINK: u32 = 0o120_000;
    entry.has_windows_attributes
        && entry.windows_attributes & UNIX_EXTENSION != 0
        && (entry.windows_attributes >> 16) & FILE_TYPE == SYMBOLIC_LINK
}

/// A missing or wrong password is a locked archive; any other failure is an
/// error of the step.
fn rejected(
    cause: Error,
    context: &'static str,
) -> Result<(Scan, ContainerCache), ImageArchiveError> {
    if password_failure(&cause) {
        Ok((Scan::PasswordRequired, ContainerCache::None))
    } else {
        Err(ImageArchiveError::SevenZip { context, cause })
    }
}

/// Decodes the stream member `position` (counted among the members that have
/// a stream, block by block) into `output`. Only the block holding the member
/// is decoded, up to the member.
pub(super) fn extract(
    file: &File,
    archive: &Archive,
    password: Option<&[u8]>,
    position: usize,
    size: u64,
    output: &mut dyn Write,
) -> Result<u64, ImageArchiveError> {
    const STEP: &str = "Failed to extract 7z image entry";
    with_decoder_limits(MAX_DICTIONARY_BYTES, MAX_ENTRIES, || {
        let mut input = file.try_clone()?;
        let password = codec_password(password)?;
        // The files each block decodes, in block order.
        let blocks: Vec<Range<usize>> = (0..archive.blocks.len())
            .map(|block| {
                let start = archive.stream_map.block_first_file_index[block];
                let decoder = BlockDecoder::new(THREADS, block, archive, &password, &mut input);
                start..start + decoder.entry_count()
            })
            .collect();
        let (block, target) = blocks
            .iter()
            .enumerate()
            .flat_map(|(block, files)| files.clone().map(move |index| (block, index)))
            .filter(|(_, index)| archive.files.get(*index).is_some_and(|e| e.has_stream))
            .nth(position)
            .ok_or(ImageArchiveError::SizeMismatch)?;
        // A member name that climbs out of its directory fails the archive; the
        // members after the wanted one in its block are not looked at.
        let unread = target + 1..blocks[block].end;
        if let Some((_, entry)) = archive
            .files
            .iter()
            .enumerate()
            .find(|(index, entry)| !unread.contains(index) && climbs_out(&entry.name))
        {
            return Err(ImageArchiveError::SevenZip {
                context: STEP,
                cause: unsafe_path(&entry.name),
            });
        }
        let wanted = &archive.files[target];
        let mut copied = None;
        let mut failure = None;
        let result = BlockDecoder::new(THREADS, block, archive, &password, &mut input)
            .for_each_entries(&mut |entry, reader| {
                if !std::ptr::eq(entry, wanted) {
                    io::copy(reader, &mut io::sink())?;
                    return Ok(true);
                }
                match copy_exact(reader, output, size) {
                    Ok(count) => copied = Some(count),
                    Err(error) => {
                        let message = error.to_string();
                        failure = Some(error);
                        return Err(Error::Other(message.into()));
                    }
                }
                Ok(false)
            });
        if let Some(error) = failure {
            return Err(error);
        }
        result.map_err(|cause| ImageArchiveError::SevenZip {
            context: STEP,
            cause,
        })?;
        copied.ok_or(ImageArchiveError::SizeMismatch)
    })
}

fn climbs_out(name: &str) -> bool {
    name.starts_with(['/', '\\']) || name.split(['/', '\\']).any(|part| part == "..")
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

fn unsafe_path(name: &str) -> Error {
    Error::Other(format!("unsafe entry path escapes destination: {name}").into())
}

/// Decodes every member to a sink; a wrong password fails the checksums.
fn validate_password(input: File, password: Password) -> Result<(), Error> {
    let mut reader = ArchiveReader::new(input, password)?;
    reader.set_thread_count(THREADS);
    reader.for_each_entries(|entry, reader| {
        if climbs_out(entry.name()) {
            return Err(unsafe_path(entry.name()));
        }
        io::copy(reader, &mut io::sink())?;
        Ok(true)
    })
}

fn password_failure(error: &Error) -> bool {
    matches!(error, Error::PasswordRequired | Error::MaybeBadPassword(_))
        || error.to_string().to_ascii_lowercase().contains("password")
}
