//! The bounded copy of a decoded member, and reads that leave a source where
//! it was.

use std::io::{self, Read, Seek, SeekFrom, Write};

const COPY_BUFFER_BYTES: usize = 64 * 1024;

/// Why a member was not copied whole.
pub(crate) enum CopyError {
    Read(io::Error),
    Write(io::Error),
    Exceeded,
    /// The member holds fewer bytes than expected.
    Mismatch,
}

/// Copies `reader` to `output` and checks that it holds exactly `expected`
/// bytes; no byte past `expected` is written.
pub(crate) fn copy_exact<W: Write + ?Sized>(
    reader: &mut dyn Read,
    output: &mut W,
    expected: u64,
) -> Result<u64, CopyError> {
    let mut buffer = vec![0; COPY_BUFFER_BYTES];
    let mut total = 0_u64;
    loop {
        let count = match reader.read(&mut buffer) {
            Ok(count) => count,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(CopyError::Read(error)),
        };
        if count == 0 {
            break;
        }
        total = total.saturating_add(count as u64);
        if total > expected {
            return Err(CopyError::Exceeded);
        }
        output
            .write_all(&buffer[..count])
            .map_err(CopyError::Write)?;
    }
    if total != expected {
        return Err(CopyError::Mismatch);
    }
    Ok(total)
}

/// Runs `operation` with `source` positioned at its start and restores the
/// position afterwards. A failure of the operation takes precedence over one
/// of the restore.
pub(crate) fn with_position<S: Seek, T, E: From<io::Error>>(
    source: &mut S,
    operation: impl FnOnce(&mut S) -> Result<T, E>,
) -> Result<T, E> {
    let position = source.stream_position()?;
    source.seek(SeekFrom::Start(0))?;
    let result = operation(source);
    let restored = source.seek(SeekFrom::Start(position));
    let value = result?;
    restored?;
    Ok(value)
}

#[cfg(test)]
mod tests;
