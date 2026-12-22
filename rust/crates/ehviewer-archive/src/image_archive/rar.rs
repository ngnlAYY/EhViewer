//! RAR 4 and 5 archives.

use std::fs::File;
use std::io::Write;
use std::os::fd::AsRawFd;
use std::os::unix::net::UnixStream;
use std::thread;

use rars::{Archive, ArchiveReadOptions, ArchiveReader, rar15_40, rar50};

use super::copy::copy_exact;
use super::scan::{Candidate, check_member_count, image_entries};
use super::{
    ContainerCache, ImageArchiveError, Locator, MAX_ARCHIVE_ENTRIES, MAX_IMAGE_BYTES, Scan,
};

/// Indexes the image members and keeps the parsed headers; with `validate`,
/// decodes every member to prove the password.
pub(super) fn scan(
    file: &File,
    password: Option<&[u8]>,
    sort: bool,
    validate: bool,
) -> Result<(Scan, ContainerCache), ImageArchiveError> {
    let options = read_options(password);
    let archive = match ArchiveReader::read_path_with_options(source_path(file), options) {
        Ok(archive) => archive,
        Err(error) => return rejected(error, "Failed to parse RAR archive"),
    };

    let members: Vec<_> = archive.members().take(MAX_ARCHIVE_ENTRIES + 1).collect();
    check_member_count(members.len())?;
    let mut encrypted = false;
    let mut candidates = Vec::new();
    for (position, member) in members.iter().enumerate() {
        encrypted |= member.meta.is_encrypted;
        if member.meta.is_directory {
            continue;
        }
        candidates.push(Candidate {
            name: member.meta.name_lossy(),
            size: member.meta.unpacked_size,
            regular: true,
            locator: Locator::Rar(position),
        });
    }
    let entries = image_entries(candidates, sort)?;

    if validate
        && password.is_some()
        && let Err(error) =
            archive.extract_to_with_options(options, |_| Ok(Box::new(std::io::sink())))
    {
        return rejected(error, "Failed to validate RAR password");
    }

    Ok((
        Scan::Complete { entries, encrypted },
        ContainerCache::Rar(Box::new(archive)),
    ))
}

/// A missing or wrong password is a locked archive; any other failure is an
/// error of the step.
fn rejected(
    cause: rars::Error,
    context: &'static str,
) -> Result<(Scan, ContainerCache), ImageArchiveError> {
    if password_failure(&cause) {
        Ok((Scan::PasswordRequired, ContainerCache::None))
    } else {
        Err(ImageArchiveError::Rar { context, cause })
    }
}

/// Decodes member `position` into `output`. A member that stands alone is
/// decoded without the others. The decoder writes to a socket pair on its own
/// thread while this thread copies, so the output needs no `'static` lifetime
/// and nothing is buffered. Decoding stops at the member after `position`.
pub(super) fn extract(
    archive: &Archive,
    password: Option<&[u8]>,
    position: usize,
    size: u64,
    output: &mut dyn Write,
) -> Result<u64, ImageArchiveError> {
    let options = read_options(password);
    let alone = only_member(archive, position);
    let (archive, position) = alone
        .as_ref()
        .map_or((archive, position), |alone| (alone, 0));
    let (mut read_stream, write_stream) = UnixStream::pair()?;

    thread::scope(|scope| {
        let extraction = scope.spawn(move || {
            let mut write_stream = Some(write_stream);
            let mut current = 0usize;
            let mut stopped = false;
            let result = archive.extract_to_with_options(options, |_| {
                let index = current;
                current += 1;
                // The decoder opens a member only after the one before it is
                // written and verified, and has no other way to be stopped.
                if index > position {
                    stopped = true;
                    return Err(rars::Error::InvalidHeader("the wanted member is decoded"));
                }
                let writer: Box<dyn Write> = if index == position
                    && let Some(stream) = write_stream.take()
                {
                    Box::new(stream)
                } else {
                    Box::new(std::io::sink())
                };
                Ok(writer)
            });
            if stopped { Ok(()) } else { result }
        });
        let copied = copy_exact(&mut read_stream, output, size);
        drop(read_stream);
        let result = extraction
            .join()
            .expect("the RAR extraction thread does not panic");
        let copied = copied?;
        result.map_err(|cause| ImageArchiveError::Rar {
            context: "Failed to extract RAR image entry",
            cause,
        })?;
        Ok(copied)
    })
}

/// The archive holding only member `position`, when that member decodes without
/// the ones before it: the archive is not solid and no member continues in
/// another volume, which fails the extraction of the whole set.
pub(super) fn only_member(archive: &Archive, position: usize) -> Option<Archive> {
    if archive
        .members()
        .any(|member| member.meta.is_split_before || member.meta.is_split_after)
    {
        return None;
    }
    match archive {
        Archive::Rar13(parsed) if !parsed.main.is_solid() => {
            let entry = parsed.entries.get(position)?.clone();
            let mut alone = parsed.clone();
            alone.entries = vec![entry];
            Some(Archive::Rar13(alone))
        }
        Archive::Rar15To40(parsed) if !parsed.main.is_solid() => {
            let block = parsed
                .blocks
                .iter()
                .filter(|block| matches!(block, rar15_40::Block::File(_)))
                .nth(position)?
                .clone();
            let mut alone = parsed.clone();
            alone.blocks = vec![block];
            Some(Archive::Rar15To40(alone))
        }
        Archive::Rar50Plus(parsed) if !parsed.main.is_solid() => {
            let file = parsed.files().nth(position)?;
            if file.decoded_compression_info().ok()?.solid {
                return None;
            }
            let file = file.clone();
            let mut alone = parsed.clone();
            alone.blocks = vec![rar50::Block::File(file)];
            Some(Archive::Rar50Plus(alone))
        }
        _ => None,
    }
}

/// The options both parsing and extraction use: the password and the largest
/// RAR 5 member decoded whole.
fn read_options(password: Option<&[u8]>) -> ArchiveReadOptions<'_> {
    ArchiveReadOptions::with_optional_password(password)
        .with_rar50_buffered_decode_limit(MAX_IMAGE_BYTES)
}

/// A path that opens `file` again, with its own position.
fn source_path(file: &File) -> String {
    format!("/proc/self/fd/{}", file.as_raw_fd())
}

/// Whether a failure means the password is missing or wrong.
fn password_failure(error: &rars::Error) -> bool {
    match error {
        rars::Error::NeedPassword | rars::Error::WrongPasswordOrCorruptData => true,
        rars::Error::AtArchiveOffset { source, .. } | rars::Error::AtEntry { source, .. } => {
            password_failure(source)
        }
        _ => false,
    }
}
