use std::collections::HashMap;
use std::fs::File;
use std::io::{self, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::sync::Arc;
use std::thread;

use rars::{
    Archive, ArchiveFamily, ArchiveMember, ArchiveReadOptions, ArchiveReader, ErrorKind,
    ExtractionDecision, ReadCancellation,
};
use zeroize::Zeroizing;

use super::copy::copy_exact;
use super::filtered::Positioned;
use super::scan::{Candidate, check_member_count, image_entries};
use super::solid::{self, Decoding, Keeper, Ticket};
use super::{
    CHECKED_BYTES, ContainerCache, ImageArchiveError, ImageEntry, Locator, MAX_ARCHIVE_ENTRIES,
    MAX_DICTIONARY_BYTES, MAX_IMAGE_BYTES, Scan,
};

/// Indexes the image members and keeps the parsed headers; with `validate`,
/// decodes one encrypted member to prove the password.
pub(super) fn scan(
    file: &File,
    password: Option<&[u8]>,
    sort: bool,
    validate: bool,
) -> Result<(Scan, ContainerCache), ImageArchiveError> {
    // The archive and its clones read through a descriptor of their own, at a
    // position of their own.
    let source = Positioned::new(file.try_clone()?);
    let archive = match ArchiveReader::read_reader_with_options(source, read_options(password)) {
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
            raw_name: member.meta.name_bytes().to_vec(),
            size: member.meta.unpacked_size,
            regular: !member.meta.is_redirection && !is_unix_link(member),
            locator: Locator::Rar(position),
        });
    }
    let entries = image_entries(candidates, sort)?;

    if validate && password.is_some() {
        // A solid archive decodes every member before the one checked, so the
        // first encrypted one costs least; otherwise the smallest one does.
        // One too short to prove the password is the last resort.
        let solid = archive.is_solid();
        let unit = members
            .iter()
            .enumerate()
            .filter(|(_, member)| {
                member.meta.is_encrypted
                    && !member.meta.is_directory
                    && !member.meta.is_redirection
                    && member.meta.unpacked_size > 0
            })
            .min_by_key(|(_, member)| {
                let size = member.meta.unpacked_size;
                (size < CHECKED_BYTES, if solid { 0 } else { size })
            });
        if let Some((position, member)) = unit {
            let size = member.meta.unpacked_size;
            match extract(&archive, password, position, size, &mut io::sink()) {
                Ok(_) => {}
                Err(ImageArchiveError::Rar { cause, .. }) => {
                    return rejected(cause, "Failed to validate RAR password");
                }
                Err(error) => return Err(error),
            }
        }
    }

    Ok((
        Scan::Complete { entries, encrypted },
        ContainerCache::Rar(Arc::new(archive)),
    ))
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
    if matches!(
        cause.kind(),
        ErrorKind::PasswordRequired | ErrorKind::BadPassword
    ) {
        Ok((Scan::PasswordRequired, ContainerCache::None))
    } else {
        Err(ImageArchiveError::Rar { context, cause })
    }
}

/// Decodes member `position` into `output`. The decoder writes to a socket pair
/// on its own thread while this thread copies, so the output needs no
/// `'static` lifetime. Of the members before this one only those of a solid
/// archive are decoded, and none after it is read.
pub(super) fn extract(
    archive: &Archive,
    password: Option<&[u8]>,
    position: usize,
    size: u64,
    output: &mut dyn Write,
) -> Result<u64, ImageArchiveError> {
    check_history(archive, position)?;
    let options = read_options(password);
    let (mut read_stream, write_stream) = UnixStream::pair()?;

    thread::scope(|scope| {
        let extraction = scope.spawn(move || {
            let mut write_stream = Some(write_stream);
            let mut next = 0;
            archive.extract_with_control(options, |_| {
                let current = next;
                next += 1;
                if current < position {
                    // A solid archive decodes what is skipped, for its history.
                    return Ok(ExtractionDecision::Skip);
                }
                // The member after the wanted one finds the stream taken.
                Ok(match write_stream.take() {
                    Some(stream) => ExtractionDecision::Extract(Box::new(stream)),
                    None => ExtractionDecision::Stop,
                })
            })
        });
        let copied = copy_exact(&mut read_stream, output, size);
        // A decoder still writing fails at its next write.
        drop(read_stream);
        let result = extraction
            .join()
            .expect("the RAR extraction thread does not panic");
        // A member that ends short is the decoder's failure when it reports
        // one. Any other failure of the copy is its own.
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

/// Keeps the images of a solid archive, when one of them is decoded after
/// another member.
pub(super) fn keep(
    archive: &Arc<Archive>,
    password: Option<&[u8]>,
    entries: &[ImageEntry],
    directory: Option<&Path>,
) -> Option<Keeper> {
    directory?;
    if !archive.is_solid() {
        return None;
    }
    let slots: HashMap<usize, usize> = entries
        .iter()
        .enumerate()
        .filter_map(|(slot, entry)| match entry.locator {
            Locator::Rar(position) => Some((position, slot)),
            _ => None,
        })
        .collect();
    let last = *slots.keys().max()?;
    if last == 0 || check_history(archive, last).is_err() {
        return None;
    }
    let archive = Arc::clone(archive);
    let password = password.map(|password| Zeroizing::new(password.to_vec()));
    let group = slots.values().copied().collect();
    solid::start(directory, entries, vec![group], move |_, decoding| {
        let password = password.as_ref().map(|password| password.as_slice());
        keep_members(&archive, password, &slots, last, decoding);
    })
}

/// Decodes the members up to `last`. A member is kept once the decoder has
/// verified it, which it has when it asks about the next one or ends well. A
/// failure ends the pass: the images from there on are extracted one by one,
/// which reports it.
fn keep_members(
    archive: &Archive,
    password: Option<&[u8]>,
    slots: &HashMap<usize, usize>,
    last: usize,
    decoding: &Decoding,
) {
    // Stops the decoder inside a member, not only where it writes.
    let cancellation = ReadCancellation::from(decoding.stop_flag());
    let options = read_options(password).with_cancellation(&cancellation);
    let mut next = 0;
    let mut open: Option<Ticket> = None;
    let result = archive.extract_with_control(options, |_| {
        if let Some(ticket) = open.take() {
            decoding.keep(&ticket);
        }
        let current = next;
        next += 1;
        if current > last {
            return Ok(ExtractionDecision::Stop);
        }
        let Some(&slot) = slots.get(&current) else {
            return Ok(ExtractionDecision::Skip);
        };
        let (writer, ticket) = decoding.member(Some(slot));
        open = ticket;
        Ok(ExtractionDecision::Extract(Box::new(writer)))
    });
    if result.is_ok()
        && let Some(ticket) = open
    {
        decoding.keep(&ticket);
    }
}

/// Refuses to decode member `position` when the decoder's history would outgrow
/// [`history_fits`]. A solid archive decodes every member before it, any other
/// one it alone. Only RAR 5 and 7 declare their dictionaries; the older
/// formats' histories have fixed sizes.
fn check_history(archive: &Archive, position: usize) -> Result<(), ImageArchiveError> {
    let Archive::Rar50Plus(parsed) = archive else {
        return Ok(());
    };
    let first = if archive.is_solid() { 0 } else { position };
    // Links are not decoded, directories and stored members leave the history
    // alone, and a member whose information cannot be decoded fails the decoder
    // where it stands.
    let compressed = parsed
        .files()
        .take(position.saturating_add(1))
        .skip(first)
        .filter(|file| !file.is_redirection() && !file.is_directory())
        .filter(|file| !file.is_stored() && file.unpacked_size > 0)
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
/// decoded alone. The decoder's buffer for the history may be a quarter larger
/// than the declared dictionary, and a long solid stream fills it.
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

/// The options parsing and extraction use: the password, the largest RAR 5
/// member decoded whole (a streamed one cannot take every filter), the RAR 3
/// filter programs beyond the standard ones, which the decoder sandboxes under
/// an instruction budget, and no bound on the solid members decoded only for
/// their history.
fn read_options(password: Option<&[u8]>) -> ArchiveReadOptions<'_> {
    ArchiveReadOptions::with_optional_password(password)
        .with_max_rar50_buffered_member_bytes(MAX_IMAGE_BYTES)
        .with_rar3_vm_programs(true)
        .with_solid_skip_budget(u64::MAX)
}
