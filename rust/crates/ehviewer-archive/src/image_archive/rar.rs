use std::fs::File;
use std::io::Write;
use std::os::fd::AsRawFd;
use std::os::unix::net::UnixStream;
use std::thread;

use rars::{
    Archive, ArchiveFamily, ArchiveMember, ArchiveReadOptions, ArchiveReader, rar15_40, rar50,
};

use super::copy::copy_exact;
use super::scan::{Candidate, check_member_count, image_entries};
use super::{
    ContainerCache, ImageArchiveError, Locator, MAX_ARCHIVE_ENTRIES, MAX_DICTIONARY_BYTES,
    MAX_IMAGE_BYTES, Scan,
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
    let redirected = redirections(&archive);
    let mut encrypted = false;
    let mut candidates = Vec::new();
    for (position, member) in members.iter().enumerate() {
        encrypted |= member.meta.is_encrypted;
        if member.meta.is_directory {
            continue;
        }
        candidates.push(Candidate {
            name: member.meta.name_lossy(),
            raw_name: member.meta.name_bytes().to_vec(),
            size: member.meta.unpacked_size,
            regular: redirected.get(position) != Some(&true) && !is_unix_link(member),
            locator: Locator::Rar(position),
        });
    }
    let entries = image_entries(candidates, sort)?;

    if validate && password.is_some() {
        check_history(&archive, usize::MAX)?;
        if let Err(error) =
            archive.extract_to_with_options(options, |_| Ok(Box::new(std::io::sink())))
        {
            return rejected(error, "Failed to validate RAR password");
        }
    }

    Ok((
        Scan::Complete { entries, encrypted },
        ContainerCache::Rar(Box::new(archive)),
    ))
}

/// Which members, in the order of `members()`, are RAR 5 redirections:
/// symbolic links, junctions, hard links and file copies. The decoder passes
/// over them without opening a writer. No other generation has any.
fn redirections(archive: &Archive) -> Vec<bool> {
    match archive {
        Archive::Rar50Plus(parsed) => parsed
            .files()
            .map(rar50::FileHeader::is_redirection)
            .collect(),
        _ => Vec::new(),
    }
}

/// Whether `member` is a symbolic link of RAR 1.5 to 4 made on Unix, which is
/// stored as a file holding its target.
fn is_unix_link(member: &ArchiveMember) -> bool {
    const UNIX: u64 = 3;
    const FILE_TYPE: u64 = 0o170_000;
    const SYMBOLIC_LINK: u64 = 0o120_000;
    member.meta.family == ArchiveFamily::Rar15To40
        && member.meta.host_os == Some(UNIX)
        && member.meta.file_attr & FILE_TYPE == SYMBOLIC_LINK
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
/// and no member is collected here. Decoding stops at the member after
/// `position`, which is no redirection.
pub(super) fn extract(
    archive: &Archive,
    password: Option<&[u8]>,
    position: usize,
    size: u64,
    output: &mut dyn Write,
) -> Result<u64, ImageArchiveError> {
    let options = read_options(password);
    let alone = only_member(archive, position);
    let (archive, wanted) = if let Some(alone) = &alone {
        (alone, 0)
    } else {
        // The decoder opens no redirection, so it counts fewer members.
        let skipped = redirections(archive)
            .into_iter()
            .take(position)
            .filter(|&link| link)
            .count();
        check_history(archive, position - skipped + 1)?;
        (archive, position - skipped)
    };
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
                if index > wanted {
                    stopped = true;
                    return Err(rars::Error::InvalidHeader("the wanted member is decoded"));
                }
                let writer: Box<dyn Write> = if index == wanted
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
        // A member that ends short is the decoder's failure when it reports
        // one. Any other failure of the copy is its own, and stops the decoder.
        match (copied, result) {
            (Ok(_) | Err(ImageArchiveError::SizeMismatch), Err(cause)) => {
                Err(ImageArchiveError::Rar {
                    context: "Failed to extract RAR image entry",
                    cause,
                })
            }
            (copied, _) => copied,
        }
    })
}

/// Refuses to give the decoder the first `count` members when its history would
/// outgrow [`history_fits`]. It is given no links. Only RAR 5 and 7 declare
/// their dictionaries; the older formats' histories have fixed sizes.
fn check_history(archive: &Archive, count: usize) -> Result<(), ImageArchiveError> {
    let Archive::Rar50Plus(parsed) = archive else {
        return Ok(());
    };
    // Directories and stored members leave the history alone, and a member
    // whose information cannot be decoded fails the decoder where it stands.
    let compressed = parsed
        .files()
        .filter(|file| file.redirection.is_none())
        .take(count)
        .filter(|file| !file.is_directory() && !file.is_stored() && file.unpacked_size > 0)
        .filter_map(|file| {
            let info = file.decoded_compression_info().ok()?;
            Some((info.solid, info.dictionary_size, file.unpacked_size))
        });
    if history_fits(compressed) {
        Ok(())
    } else {
        Err(ImageArchiveError::DictionaryTooLarge)
    }
}

/// Whether the RAR 5 decoder's history stays within bounds over `members`, each
/// the solid flag, declared dictionary and declared size of a compressed member,
/// in the order they are decoded.
///
/// The bound is [`MAX_DICTIONARY_BYTES`]. A member decodes at most its declared
/// size, and one without the solid flag starts the history anew; such a member
/// of at most [`MAX_IMAGE_BYTES`] may leave up to its own size, as when it is
/// decoded alone.
pub(super) fn history_fits(members: impl IntoIterator<Item = (bool, u64, u64)>) -> bool {
    let mut history = 0_u64;
    members.into_iter().all(|(solid, dictionary, size)| {
        if !solid {
            history = 0;
        }
        // Never less than before: a member whose data ends early leaves the
        // history untrimmed by its own dictionary.
        history = history.max(history.saturating_add(size).min(dictionary));
        history <= MAX_DICTIONARY_BYTES as u64 || (!solid && size <= MAX_IMAGE_BYTES)
    })
}

/// The archive holding only member `position`, when that member decodes without
/// the ones before it: the archive is not solid (nor, in RAR 5, the member), and
/// no member continues in another volume (such a set fails as a whole).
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

fn password_failure(error: &rars::Error) -> bool {
    match error {
        rars::Error::NeedPassword | rars::Error::WrongPasswordOrCorruptData => true,
        rars::Error::AtArchiveOffset { source, .. } | rars::Error::AtEntry { source, .. } => {
            password_failure(source)
        }
        _ => false,
    }
}
