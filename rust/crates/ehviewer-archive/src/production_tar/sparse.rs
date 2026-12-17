//! GNU and PAX sparse-file layout parsing and validation for TAR members.

use std::io::{Read, Seek};

use tar::{GnuExtSparseHeader, GnuSparseHeader, Header};

use super::pax::{Extensions, decimal};
use super::{BLOCK, MAX_ENTRIES, MAX_EXTENSION_BYTES, TarError, account, padded};

pub(super) type SparseLayout = (u64, u64, Option<Vec<(u64, u64)>>, bool);

pub(super) fn sparse_layout<R: Read + Seek>(
    source: &mut R,
    header: &Header,
    tag: u8,
    extensions: &Extensions,
    stored: u64,
    metadata_bytes: &mut u64,
) -> Result<SparseLayout, TarError> {
    let mut sparse = None;
    let mut inplace_sparse = false;
    let mut data_offset = source.stream_position()?;
    let mut logical_size = stored;
    if tag == b'S' {
        let gnu = header.as_gnu().ok_or(TarError::Invalid)?;
        logical_size = gnu.real_size()?;
        let mut map = Vec::new();
        append_gnu_map(&mut map, &gnu.sparse)?;
        let mut extended = gnu.is_extended();
        while extended {
            account(metadata_bytes, BLOCK)?;
            let mut extra = GnuExtSparseHeader::new();
            source.read_exact(extra.as_mut_bytes())?;
            append_gnu_map(&mut map, extra.sparse())?;
            extended = extra.is_extended();
        }
        data_offset = source.stream_position()?;
        sparse = Some(map);
    } else if extensions.value("GNU.sparse.size").is_some()
        || extensions.value("GNU.sparse.realsize").is_some()
        || extensions.value("GNU.sparse.major").is_some()
    {
        logical_size = extensions
            .number("GNU.sparse.realsize")?
            .or(extensions.number("GNU.sparse.size")?)
            .ok_or(TarError::Invalid)?;
        let major = extensions.number("GNU.sparse.major")?.unwrap_or(0);
        let minor = extensions.number("GNU.sparse.minor")?.unwrap_or(0);
        let map = match (major, minor) {
            (1, 0) => {
                let start = source.stream_position()?;
                let count = read_decimal_line(source, start)?;
                if count > MAX_ENTRIES as u64 {
                    return Err(TarError::Limit);
                }
                let mut map = Vec::new();
                for _ in 0..count {
                    let offset = read_decimal_line(source, start)?;
                    let size = read_decimal_line(source, start)?;
                    map.push((offset, size));
                }
                let consumed = source.stream_position()? - start;
                let padded = padded(consumed)?;
                if padded > stored {
                    return Err(TarError::Invalid);
                }
                account(metadata_bytes, padded)?;
                let mut padding =
                    vec![0; usize::try_from(padded - consumed).map_err(|_| TarError::Limit)?];
                source.read_exact(&mut padding)?;
                if padding.iter().any(|byte| *byte != 0) {
                    return Err(TarError::Invalid);
                }
                data_offset = source.stream_position()?;
                map
            }
            (0, 0 | 1) => pax_sparse_map(extensions)?,
            _ => return Err(TarError::UnsupportedSparse),
        };
        sparse = Some(map);
    }
    if let Some(holes) = extensions.value("SUN.holesdata") {
        if sparse.is_some() {
            return Err(TarError::Invalid);
        }
        logical_size = extensions.number("SCHILY.realsize")?.unwrap_or(stored);
        sparse = Some(sun_sparse_map(holes, logical_size)?);
        inplace_sparse = true;
    } else if sparse.is_none()
        && let Some(real) = extensions.number("SCHILY.realsize")?
    {
        logical_size = real;
        sparse = Some(vec![(0, stored)]);
    }
    Ok((logical_size, data_offset, sparse, inplace_sparse))
}

pub(super) fn sun_sparse_map(value: &[u8], logical: u64) -> Result<Vec<(u64, u64)>, TarError> {
    let rest = value.strip_prefix(b" ").ok_or(TarError::Invalid)?;
    let mut map = Vec::new();
    let mut previous = 0;
    for (index, number) in rest.split(|byte| *byte == b' ').enumerate() {
        if index >= MAX_ENTRIES * 2 {
            return Err(TarError::Limit);
        }
        let end = decimal(number)?;
        if end < previous || end > logical {
            return Err(TarError::Invalid);
        }
        if index % 2 == 1 && end > previous {
            map.push((previous, end - previous));
        }
        previous = end;
    }
    if previous != logical {
        return Err(TarError::Invalid);
    }
    Ok(map)
}

fn pax_sparse_map(extensions: &Extensions) -> Result<Vec<(u64, u64)>, TarError> {
    let mut map = Vec::new();
    if let Some(values) = extensions.value("GNU.sparse.map") {
        let mut numbers = values.split(|byte| *byte == b',');
        while let Some(offset) = numbers.next() {
            let size = numbers.next().ok_or(TarError::Invalid)?;
            if map.len() == MAX_ENTRIES {
                return Err(TarError::Limit);
            }
            map.push((decimal(offset)?, decimal(size)?));
        }
    } else {
        let mut offset = None;
        for (key, value) in &extensions.local {
            match key.as_str() {
                "GNU.sparse.offset" => {
                    if offset.is_some() {
                        return Err(TarError::Invalid);
                    }
                    offset = Some(decimal(value)?);
                }
                "GNU.sparse.numbytes" => {
                    if map.len() == MAX_ENTRIES {
                        return Err(TarError::Limit);
                    }
                    map.push((offset.take().ok_or(TarError::Invalid)?, decimal(value)?));
                }
                _ => {}
            }
        }
        if offset.is_some() {
            return Err(TarError::Invalid);
        }
    }
    if extensions
        .number("GNU.sparse.numblocks")?
        .is_some_and(|count| count != map.len() as u64)
    {
        return Err(TarError::Invalid);
    }
    Ok(map)
}

fn append_gnu_map(map: &mut Vec<(u64, u64)>, records: &[GnuSparseHeader]) -> Result<(), TarError> {
    for record in records {
        if record.is_empty() {
            continue;
        }
        if map.len() == MAX_ENTRIES {
            return Err(TarError::Limit);
        }
        map.push((record.offset()?, record.length()?));
    }
    Ok(())
}

pub(super) fn validate_map(map: &[(u64, u64)], logical: u64, stored: u64) -> Result<(), TarError> {
    let mut previous = 0;
    let mut total = 0_u64;
    for &(offset, size) in map {
        let end = offset.checked_add(size).ok_or(TarError::Invalid)?;
        if offset < previous || end > logical {
            return Err(TarError::Invalid);
        }
        total = total.checked_add(size).ok_or(TarError::Invalid)?;
        previous = end;
    }
    if total != stored {
        return Err(TarError::Invalid);
    }
    Ok(())
}

pub(super) fn read_decimal_line<R: Read + Seek>(
    source: &mut R,
    start: u64,
) -> Result<u64, TarError> {
    let mut bytes = Vec::new();
    loop {
        if bytes.len() == 32
            || source.stream_position()?.saturating_sub(start) >= MAX_EXTENSION_BYTES
        {
            return Err(TarError::Limit);
        }
        let mut byte = [0];
        source.read_exact(&mut byte)?;
        if byte[0] == b'\n' {
            return decimal(&bytes);
        }
        bytes.push(byte[0]);
    }
}
