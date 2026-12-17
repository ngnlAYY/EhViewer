//! The bounded copy of one decoded member.

use std::io::{Read, Write};

use super::{ImageArchiveError, MAX_IMAGE_BYTES};

const COPY_BUFFER_BYTES: usize = 64 * 1024;

/// Copies `reader` to `output` and checks that it holds exactly
/// `expected_size` bytes, within the image size limit.
pub(super) fn copy_exact(
    reader: &mut dyn Read,
    output: &mut dyn Write,
    expected_size: u64,
) -> Result<u64, ImageArchiveError> {
    let mut buffer = vec![0u8; COPY_BUFFER_BYTES];
    let mut total = 0u64;
    loop {
        let read = reader
            .read(&mut buffer)
            .map_err(ImageArchiveError::Decode)?;
        if read == 0 {
            break;
        }
        total += read as u64;
        if total > expected_size || total > MAX_IMAGE_BYTES {
            return Err(ImageArchiveError::SizeExceeded);
        }
        output
            .write_all(&buffer[..read])
            .map_err(ImageArchiveError::Write)?;
    }
    if total != expected_size {
        return Err(ImageArchiveError::SizeMismatch);
    }
    Ok(total)
}
