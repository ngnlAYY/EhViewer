use std::io::{Read, Write};

use super::ImageArchiveError;
use crate::bounded::{self, CopyError};

/// [`bounded::copy_exact`] with the image archive's errors. The scan bounds
/// `expected_size` by the image size limit.
pub(super) fn copy_exact(
    reader: &mut dyn Read,
    output: &mut dyn Write,
    expected_size: u64,
) -> Result<u64, ImageArchiveError> {
    bounded::copy_exact(reader, output, expected_size).map_err(|error| match error {
        CopyError::Read(error) => ImageArchiveError::Decode(error),
        CopyError::Write(error) => ImageArchiveError::Write(error),
        CopyError::Exceeded => ImageArchiveError::SizeExceeded,
        CopyError::Mismatch => ImageArchiveError::SizeMismatch,
    })
}
