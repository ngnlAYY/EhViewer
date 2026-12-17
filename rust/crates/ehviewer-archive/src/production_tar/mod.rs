//! Bounded TAR indexing and extraction: V7/USTAR, GNU, PAX and sparse 0.x/1.0.
//! Header helpers come from tar-rs; no paths are unpacked and no links are followed.

mod pax;
mod sparse;

use std::io::{self, Read, Seek, SeekFrom, Write};
use tar::Header;
use thiserror::Error;

use pax::Extensions;
#[cfg(test)]
use pax::{decimal, parse_pax};
#[cfg(test)]
use sparse::{read_decimal_line, sun_sparse_map};
use sparse::{sparse_layout, validate_map};

const BLOCK: u64 = 512;
/// Maximum visible TAR members and sparse map records.
pub const MAX_ENTRIES: usize = 100_000;
/// Maximum one extended metadata record or in-band sparse map.
pub const MAX_EXTENSION_BYTES: u64 = 512 * 1024;
/// Maximum accumulated extended metadata, names and sparse-map storage.
pub const MAX_METADATA_BYTES: u64 = 32 * 1024 * 1024;
const MAX_HEADERS: usize = 1_000_000;
const BUFFER: usize = 64 * 1024;
static ZEROS: [u8; BUFFER] = [0; BUFFER];

/// Physical TAR member identity and optional sparse data layout.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TarMember {
    /// Stable visible-member position; extension records do not become pages.
    pub index: usize,
    /// UTF-8 pathname with GNU/PAX overrides and C-style NUL termination.
    pub name: String,
    /// Logical decoded size, including sparse holes.
    pub size: u64,
    /// Regular or contiguous file, not a directory/link/device.
    pub regular: bool,
    data_offset: u64,
    stored_size: u64,
    sparse: Option<Vec<(u64, u64)>>,
    inplace_sparse: bool,
}

/// TAR structure, I/O or resource failure; no member names enter diagnostics.
#[derive(Debug, Error)]
pub enum TarError {
    /// Reading, seeking, truncation or writing failed.
    #[error("TAR source or output operation failed")]
    Io(#[from] io::Error),
    /// Header, metadata, sparse layout or length is invalid.
    #[error("TAR structure or sparse layout is invalid")]
    Invalid,
    /// Resource bounds would be exceeded before allocation/copy.
    #[error("TAR resource limit exceeded")]
    Limit,
    /// Unrecognized sparse format cannot be treated as an image payload.
    #[error("TAR sparse format is unsupported")]
    UnsupportedSparse,
    /// Header identity does not match the scanned view.
    #[error("TAR member changed between scan and extraction")]
    ChangedMember,
}

/// Recognize a complete checksummed TAR header, including signed checksums.
#[must_use]
pub fn recognizes_header(bytes: &[u8]) -> bool {
    if bytes.len() != 512 {
        return false;
    }
    let header = Header::from_byte_slice(bytes);
    let Ok(checksum) = header.cksum() else {
        return false;
    };
    let data = bytes[..148].iter().chain(&bytes[156..]);
    let unsigned = data
        .clone()
        .fold(256_u32, |sum, byte| sum + u32::from(*byte));
    let signed = data.fold(256_i64, |sum, byte| {
        sum + i64::from(i8::from_ne_bytes([*byte]))
    });
    checksum == unsigned || i64::from(checksum) == signed
}

/// Inspect extended and sparse metadata without retaining member payloads.
///
/// # Errors
/// Rejects invalid checksums, truncated bodies, metadata limits and sparse maps.
pub fn scan<R: Read + Seek>(source: &mut R) -> Result<Vec<TarMember>, TarError> {
    with_position(source, |source| scan_inner(source))
}

/// Copy one member, reconstructing holes with a fixed zero buffer.
///
/// # Errors
/// Rejects changed identity, oversized output, corrupt/truncated data and output failure.
pub fn extract<R: Read + Seek, W: Write + ?Sized>(
    source: &mut R,
    member: &TarMember,
    output: &mut W,
) -> Result<u64, TarError> {
    with_position(source, |source| {
        if !member.regular || member.size > crate::production_zip::MAX_MEMBER_BYTES {
            return Err(TarError::Limit);
        }
        let members = scan_inner(source)?;
        if members.get(member.index) != Some(member) {
            return Err(TarError::ChangedMember);
        }
        extract_member_body(source, member, output)
    })
}

/// Copy a member whose header and layout have already been validated for `source`.
pub(crate) fn extract_validated<R: Read + Seek, W: Write + ?Sized>(
    source: &mut R,
    member: &TarMember,
    output: &mut W,
) -> Result<u64, TarError> {
    with_position(source, |source| {
        if !member.regular || member.size > crate::production_zip::MAX_MEMBER_BYTES {
            return Err(TarError::Limit);
        }
        extract_member_body(source, member, output)
    })
}

fn extract_member_body<R: Read + Seek, W: Write + ?Sized>(
    source: &mut R,
    member: &TarMember,
    output: &mut W,
) -> Result<u64, TarError> {
    source.seek(SeekFrom::Start(member.data_offset))?;
    if let Some(map) = &member.sparse {
        let mut position = 0;
        for &(offset, size) in map {
            fill_zeros(output, offset - position, &ZEROS)?;
            if member.inplace_sparse {
                source.seek(SeekFrom::Start(member.data_offset + offset))?;
            }
            copy_bytes(source, output, size)?;
            position = offset + size;
        }
        fill_zeros(output, member.size - position, &ZEROS)?;
    } else {
        copy_bytes(source, output, member.size)?;
    }
    Ok(member.size)
}

fn scan_inner<R: Read + Seek>(source: &mut R) -> Result<Vec<TarMember>, TarError> {
    let length = source.seek(SeekFrom::End(0))?;
    source.seek(SeekFrom::Start(0))?;
    let mut members = Vec::new();
    let mut metadata_bytes = 0;
    let mut extensions = Extensions::default();
    for _ in 0..MAX_HEADERS {
        let position = source.stream_position()?;
        if position == length {
            if extensions.pending {
                return Err(TarError::Invalid);
            }
            return Ok(members);
        }
        let mut bytes = [0; 512];
        source.read_exact(&mut bytes)?;
        if bytes.iter().all(|byte| *byte == 0) {
            if extensions.pending {
                return Err(TarError::Invalid);
            }
            return Ok(members);
        }
        if !recognizes_header(&bytes) {
            return Err(TarError::Invalid);
        }
        let header = Header::from_byte_slice(&bytes);
        let tag = bytes[156];
        let extension = matches!(tag, b'x' | b'g' | b'L' | b'K' | b'X');
        let stored = if extension {
            header.entry_size()?
        } else {
            match extensions.stored_size()? {
                Some(size) => size,
                None => header.entry_size()?,
            }
        };
        let mut data_offset = source.stream_position()?;
        if extension {
            account(&mut metadata_bytes, stored)?;
            if stored > MAX_EXTENSION_BYTES {
                return Err(TarError::Limit);
            }
            let end = bounded_end(data_offset, stored, length)?;
            let mut data = vec![0; usize::try_from(stored).map_err(|_| TarError::Limit)?];
            source.read_exact(&mut data)?;
            extensions.apply(tag, data, &mut metadata_bytes)?;
            source.seek(SeekFrom::Start(end))?;
            continue;
        }
        if members.len() == MAX_ENTRIES {
            return Err(TarError::Limit);
        }
        let (logical_size, data_start, sparse, inplace_sparse) = sparse_layout(
            source,
            header,
            tag,
            &extensions,
            stored,
            &mut metadata_bytes,
        )?;
        data_offset = data_start;
        let header_data_start = position + BLOCK;
        // Old-GNU extension blocks precede the declared stored body; PAX-1 map is inside it.
        let body_start = if tag == b'S' {
            data_offset
        } else {
            header_data_start
        };
        let end = bounded_end(body_start, stored, length)?;
        let map_bytes = data_offset - body_start;
        let stored_size = stored.checked_sub(map_bytes).ok_or(TarError::Invalid)?;
        if let Some(map) = &sparse {
            let expected = if inplace_sparse {
                if stored_size != logical_size {
                    return Err(TarError::Invalid);
                }
                map.iter().map(|(_, size)| *size).sum()
            } else {
                stored_size
            };
            validate_map(map, logical_size, expected)?;
            account(&mut metadata_bytes, (map.len() as u64) * 16)?;
        }
        let name = member_name(header, &extensions);
        account(&mut metadata_bytes, name.len() as u64)?;
        members.push(TarMember {
            index: members.len(),
            name,
            size: logical_size,
            regular: matches!(tag, 0 | b'0' | b'7' | b'S'),
            data_offset,
            stored_size,
            sparse,
            inplace_sparse,
        });
        extensions.reset_local();
        source.seek(SeekFrom::Start(end))?;
    }
    Err(TarError::Limit)
}

fn member_name(header: &Header, extensions: &Extensions) -> String {
    if let Some(path) = extensions
        .value("GNU.sparse.name")
        .or(extensions.value("path"))
        .or(extensions.long_name.as_deref())
    {
        return String::from_utf8_lossy(path.split(|byte| *byte == 0).next().unwrap_or_default())
            .into_owned();
    }
    let bytes = header.as_bytes();
    let filename = bytes[..100]
        .split(|byte| *byte == 0)
        .next()
        .unwrap_or_default();
    let mut path = Vec::new();
    if header.as_gnu().is_none() && bytes[257..262] == *b"ustar" {
        let prefix = bytes[345..500]
            .split(|byte| *byte == 0)
            .next()
            .unwrap_or_default();
        if !prefix.is_empty() {
            path.extend(prefix);
            path.push(b'/');
        }
    }
    path.extend(filename);
    String::from_utf8_lossy(&path).into_owned()
}

fn padded(size: u64) -> Result<u64, TarError> {
    size.checked_add(BLOCK - 1)
        .map(|size| size / BLOCK * BLOCK)
        .ok_or(TarError::Invalid)
}

fn bounded_end(offset: u64, size: u64, length: u64) -> Result<u64, TarError> {
    let end = offset
        .checked_add(padded(size)?)
        .filter(|end| *end <= length)
        .ok_or(TarError::Invalid)?;
    Ok(end)
}

fn account(total: &mut u64, amount: u64) -> Result<(), TarError> {
    *total = total
        .checked_add(amount)
        .filter(|total| *total <= MAX_METADATA_BYTES)
        .ok_or(TarError::Limit)?;
    Ok(())
}

fn copy_bytes<R: Read, W: Write + ?Sized>(
    source: &mut R,
    output: &mut W,
    count: u64,
) -> Result<(), TarError> {
    let copied = io::copy(&mut source.take(count), output)?;
    if copied != count {
        return Err(TarError::Invalid);
    }
    Ok(())
}

fn fill_zeros<W: Write + ?Sized>(
    output: &mut W,
    mut count: u64,
    zeros: &[u8],
) -> Result<(), TarError> {
    while count > 0 {
        let length = usize::try_from(count.min(zeros.len() as u64)).expect("bounded zero count");
        output.write_all(&zeros[..length])?;
        count -= length as u64;
    }
    Ok(())
}

fn with_position<R: Read + Seek, T>(
    source: &mut R,
    operation: impl FnOnce(&mut R) -> Result<T, TarError>,
) -> Result<T, TarError> {
    let position = source.stream_position()?;
    source.seek(SeekFrom::Start(0))?;
    let result = operation(source);
    let restore = source.seek(SeekFrom::Start(position));
    match result {
        Err(error) => Err(error),
        Ok(value) => {
            restore?;
            Ok(value)
        }
    }
}

#[cfg(test)]
mod tests;
