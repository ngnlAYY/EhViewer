use std::collections::{BTreeMap, HashMap};
use std::fs::File;
use std::io::{self, Read, Seek, Write};
use std::ops::Range;
use std::path::Path;

use ehviewer_codec_limits::with_decoder_limits;
use sevenz_rust2::{Archive, ArchiveEntry, Block, BlockDecoder, EncoderMethod, Error, Password};

use super::copy::copy_exact;
use super::filtered::Positioned;
use super::scan::{Candidate, check_member_count, image_entries};
use super::solid::{self, Decoding, Keeper};
use super::{
    CHECKED_BYTES, ContainerCache, ImageArchiveError, ImageEntry, Locator, MAX_DICTIONARY_BYTES,
    Scan,
};
use crate::production_zip::MAX_ENTRIES;

/// One decoding thread. The multithreaded LZMA2 decoder buffers whole segments,
/// for a solid block often all of it, and decodes on threads the dictionary
/// limit does not reach.
const THREADS: u32 = 1;

/// Indexes the image members and keeps the parsed headers; with `validate`,
/// decodes one encrypted stream to prove the password.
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
    let encrypted = archive.blocks.iter().any(is_encrypted);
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

    if validate && let Err(error) = validate_password(file, &archive, &codec_password) {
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
        let blocks = block_files(archive, &password, &mut input);
        let (block, target) = streams(archive, &blocks)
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

/// The files each block decodes, in block order.
fn block_files<R: Read + Seek>(
    archive: &Archive,
    password: &Password,
    input: &mut R,
) -> Vec<Range<usize>> {
    (0..archive.blocks.len())
        .map(|block| {
            let start = archive.stream_map.block_first_file_index[block];
            let decoder = BlockDecoder::new(THREADS, block, archive, password, input);
            start..start + decoder.entry_count()
        })
        .collect()
}

/// The block and file of each member that has a stream, in decoding order.
fn streams<'a>(
    archive: &'a Archive,
    blocks: &'a [Range<usize>],
) -> impl Iterator<Item = (usize, usize)> + 'a {
    blocks
        .iter()
        .enumerate()
        .flat_map(|(block, files)| files.clone().map(move |index| (block, index)))
        .filter(move |(_, index)| archive.files.get(*index).is_some_and(|e| e.has_stream))
}

/// Keeps the images of the blocks that hold several members, where a page
/// costs the decoding of those before it. An archive with a member name that
/// climbs out is left to [`extract`], which refuses it.
pub(super) fn keep(
    file: &File,
    archive: &Archive,
    password: Option<&[u8]>,
    entries: &[ImageEntry],
    directory: Option<&Path>,
) -> Option<Keeper> {
    directory?;
    if archive.files.iter().any(|entry| climbs_out(&entry.name)) {
        return None;
    }
    let password = codec_password(password).ok()?;
    let mut input = Positioned::new(file.try_clone().ok()?);
    let blocks = block_files(archive, &password, &mut input);
    let members: Vec<_> = streams(archive, &blocks).collect();
    // By block, the image each of its files is.
    let mut images = BTreeMap::<usize, HashMap<usize, usize>>::new();
    for (slot, entry) in entries.iter().enumerate() {
        if let Locator::SevenZip(position) = entry.locator
            && let Some(&(block, index)) = members.get(position)
            && blocks[block].len() > 1
        {
            images.entry(block).or_default().insert(index, slot);
        }
    }
    let images: Vec<_> = images.into_iter().collect();
    let groups = images
        .iter()
        .map(|(_, slots)| slots.values().copied().collect())
        .collect();
    let archive = archive.clone();
    solid::start(directory, entries, groups, move |group, decoding| {
        let (block, slots) = &images[group];
        with_decoder_limits(MAX_DICTIONARY_BYTES, MAX_ENTRIES, || {
            keep_block(&archive, *block, &password, &mut input, slots, decoding);
        });
    })
}

/// Decodes `block` up to its last image. A failure ends the block: the images
/// from there on are extracted one by one, which reports it.
fn keep_block(
    archive: &Archive,
    block: usize,
    password: &Password,
    input: &mut Positioned,
    slots: &HashMap<usize, usize>,
    decoding: &Decoding,
) {
    let mut index = archive.stream_map.block_first_file_index[block];
    let mut left = slots.len();
    let _ = BlockDecoder::new(THREADS, block, archive, password, input).for_each_entries(
        &mut |_, reader| {
            let (mut writer, ticket) = decoding.member(slots.get(&index).copied());
            index += 1;
            io::copy(reader, &mut writer)?;
            if let Some(ticket) = ticket {
                decoding.keep(&ticket);
                left -= 1;
            }
            Ok(left > 0)
        },
    );
}

fn is_encrypted(block: &Block) -> bool {
    block
        .coders
        .iter()
        .any(|coder| coder.encoder_method_id() == EncoderMethod::ID_AES256_SHA256)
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

/// Decodes the start of one encrypted block, the one whose first stream is the
/// smallest with a checksum, until checksums have covered [`CHECKED_BYTES`] or
/// the block ends, which a wrong password fails. A member under another
/// password fails at its own extraction.
fn validate_password(file: &File, archive: &Archive, password: &Password) -> Result<(), Error> {
    if let Some(entry) = archive.files.iter().find(|e| climbs_out(&e.name)) {
        return Err(unsafe_path(&entry.name));
    }
    let mut input = file.try_clone()?;
    let blocks = block_files(archive, password, &mut input);
    let unit = blocks
        .iter()
        .enumerate()
        .filter(|&(block, _)| is_encrypted(&archive.blocks[block]))
        .filter_map(|(block, files)| {
            let first = files
                .clone()
                .filter_map(|index| archive.files.get(index))
                .find(|entry| entry.has_stream && entry.size > 0)?;
            let unchecked = !(first.has_crc || archive.blocks[block].has_crc);
            Some((unchecked, first.size < CHECKED_BYTES, first.size, block))
        })
        .min();
    let Some((_, _, _, block)) = unit else {
        return Ok(());
    };
    let mut checked = 0;
    BlockDecoder::new(THREADS, block, archive, password, &mut input).for_each_entries(
        &mut |entry, reader| {
            let read = io::copy(reader, &mut io::sink())?;
            if entry.has_crc {
                checked += read;
            }
            Ok(checked < CHECKED_BYTES)
        },
    )?;
    Ok(())
}

fn password_failure(error: &Error) -> bool {
    matches!(error, Error::PasswordRequired | Error::MaybeBadPassword(_))
}
