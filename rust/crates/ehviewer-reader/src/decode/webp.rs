//! Still WebP images, decoded by libwebp straight to the layout the image needs.

use ehviewer_image::webp::{self, CodecError, Header, Layout};
use image::metadata::Orientation;

use super::color::Conversion;
use super::sampling::{Channels, buffer};
use super::still::{Raster, Target, turned};
use super::{Error, MAX_DECODE_BYTES};
use crate::picture::{Alpha, Content, Size};

impl From<CodecError> for Error {
    fn from(error: CodecError) -> Self {
        match error {
            CodecError::OutOfMemory => Self::OutOfMemory,
            error => Self::Corrupt(error.to_string()),
        }
    }
}

/// Decodes the still WebP `source` to what `target` asks for, turned as its Exif
/// data says. An image without an alpha channel that is shrunk stays RGB until
/// then; every other image is RGBA.
pub(super) fn decode(source: &[u8], target: &Target<'_>) -> Result<Content, Error> {
    let Header {
        width,
        height,
        alpha,
    } = webp::header(source)?;
    let pixels = u64::from(width) * u64::from(height);
    if pixels * 4 > MAX_DECODE_BYTES {
        return Err(Error::TooLarge { width, height });
    }
    // Damaged Exif data leaves the image as it is stored.
    let orientation = webp::exif(source)
        .and_then(Orientation::from_exif_chunk)
        .unwrap_or(Orientation::NoTransforms);
    let size = Size { width, height };
    let (layout, channels, bytes) = if !alpha && target.shrinks(turned(size, orientation)) {
        (Layout::Rgb, Channels::Rgb, pixels * 3)
    } else {
        (Layout::Rgba, Channels::Rgba, pixels * 4)
    };
    let mut decoded = buffer(bytes)?;
    decoded.resize(usize::try_from(bytes).unwrap_or(usize::MAX), 0);
    webp::decode(source, layout, &mut decoded)?;
    let color = webp::profile(source).and_then(|icc| Conversion::new(icc, channels, false));
    if let Some(color) = color {
        color.apply(&mut decoded)?;
    }
    let raster = Raster {
        pixels: decoded,
        channels,
        size,
    };
    let alpha = if alpha {
        Alpha::Straight
    } else {
        Alpha::Opaque
    };
    target.finish(alpha, raster.upright(orientation)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decode::{DecodeOptions, decode_with};

    #[test]
    fn only_memory_failures_of_the_codec_are_worth_another_try() {
        assert!(Error::from(CodecError::OutOfMemory).is_out_of_memory());
        let damaged = Error::from(CodecError::Damaged);
        assert!(!damaged.is_out_of_memory());
        assert_eq!(
            damaged.to_string(),
            "the image cannot be decoded: the WebP image is damaged"
        );
    }

    #[test]
    fn an_image_over_the_limit_is_refused_by_its_header() {
        // The header of a lossless image of 16383 x 16383 pixels.
        let bits: u32 = 0x3ffe | 0x3ffe << 14;
        let mut file = b"RIFF\x20\0\0\0WEBPVP8L\x14\0\0\0\x2f".to_vec();
        file.extend(bits.to_le_bytes());
        file.resize(40, 0);
        let options = DecodeOptions {
            target_edge: 1000,
            hardware_threshold: 1000,
            hardware_crop_supported: true,
            crop_border: false,
            first_frame_only: false,
        };
        assert!(matches!(
            decode_with(file, &options, None),
            Err(Error::TooLarge {
                width: 16_383,
                height: 16_383
            })
        ));
    }
}
