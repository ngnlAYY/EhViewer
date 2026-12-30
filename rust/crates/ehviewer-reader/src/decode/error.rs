//! Why an image cannot be decoded.

use std::collections::TryReserveError;

use ehviewer_image::webp::CodecError;
use thiserror::Error;

use super::PlatformFormat;

/// A decoding failure; its message is what a failed page shows.
#[derive(Debug, Error)]
pub enum Error {
    /// The bytes are not an image format the decoder reads.
    #[error("unsupported image format")]
    Unsupported,
    /// The format is one only the platform decoder reads.
    #[error("{0} images need the platform decoder")]
    PlatformRequired(PlatformFormat),
    /// The image is larger than the decoding limits.
    #[error("the image is {width}x{height} pixels, over the decoding limits")]
    TooLarge {
        /// Declared width.
        width: u32,
        /// Declared height.
        height: u32,
    },
    /// The pixel buffers could not be allocated.
    #[error("not enough memory to decode the image")]
    OutOfMemory,
    /// The bytes cannot be decoded.
    #[error("the image cannot be decoded: {0}")]
    Corrupt(String),
}

impl From<anyhow::Error> for Error {
    fn from(error: anyhow::Error) -> Self {
        let out_of_memory = error.downcast_ref::<TryReserveError>().is_some()
            || error.downcast_ref::<CodecError>() == Some(&CodecError::OutOfMemory);
        if out_of_memory {
            Self::OutOfMemory
        } else {
            Self::Corrupt(format!("{error:#}"))
        }
    }
}

impl From<image::ImageError> for Error {
    fn from(error: image::ImageError) -> Self {
        Self::Corrupt(error.to_string())
    }
}

impl Error {
    /// Whether freeing cached images and trying again can help.
    #[must_use]
    pub fn is_out_of_memory(&self) -> bool {
        matches!(self, Self::OutOfMemory)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_state_what_failed() {
        assert_eq!(Error::Unsupported.to_string(), "unsupported image format");
        assert_eq!(
            Error::TooLarge {
                width: 7,
                height: 9
            }
            .to_string(),
            "the image is 7x9 pixels, over the decoding limits"
        );
        assert_eq!(
            Error::PlatformRequired(PlatformFormat::Avif).to_string(),
            "AVIF images need the platform decoder"
        );
        assert_eq!(
            Error::OutOfMemory.to_string(),
            "not enough memory to decode the image"
        );
        let corrupt = Error::from(anyhow::anyhow!("bad header").context("frame"));
        assert_eq!(
            corrupt.to_string(),
            "the image cannot be decoded: frame: bad header"
        );
    }

    #[test]
    fn only_allocation_failures_are_memory_failures() {
        assert!(Error::OutOfMemory.is_out_of_memory());
        assert!(!Error::Unsupported.is_out_of_memory());
        let reserve = Vec::<u8>::new().try_reserve_exact(usize::MAX).unwrap_err();
        let reserve = anyhow::Error::from(reserve).context("buffer");
        assert!(Error::from(reserve).is_out_of_memory());
        let codec = anyhow::Error::from(CodecError::OutOfMemory).context("frame");
        assert!(Error::from(codec).is_out_of_memory());
    }
}
