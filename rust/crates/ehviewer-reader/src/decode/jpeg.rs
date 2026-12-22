//! JPEG images. The usual color JPEG is decoded straight to RGBA, so no
//! buffer of another layout stands between the decoder and the image.

use image::metadata::Orientation;
use zune_core::bytestream::ZCursor;
use zune_core::colorspace::ColorSpace;
use zune_core::options::DecoderOptions;
use zune_jpeg::JpegDecoder;
use zune_jpeg::errors::DecodeErrors;

use super::sampling::buffer;
use super::still::opaque;
use super::{Error, MAX_DECODE_BYTES};

impl From<DecodeErrors> for Error {
    fn from(error: DecodeErrors) -> Self {
        Self::Corrupt(error.to_string())
    }
}

/// Decodes the JPEG `source` to opaque RGBA as it is stored, with the turn
/// its Exif data asks for. The decoder writes RGBA for a
/// color image of the usual kind; it writes the levels of a gray image and
/// the RGB of any other, and those are widened.
pub(super) fn decode_rgba(source: &[u8]) -> Result<(Vec<u8>, u32, u32, Orientation), Error> {
    let mut header = decoder(source, ColorSpace::RGB);
    header.decode_headers()?;
    let (width, height) = header.dimensions().unwrap_or_default();
    let width = u32::try_from(width).unwrap_or(u32::MAX);
    let height = u32::try_from(height).unwrap_or(u32::MAX);
    let pixels = u64::from(width) * u64::from(height);
    if pixels * 4 > MAX_DECODE_BYTES {
        return Err(Error::TooLarge { width, height });
    }
    let rgba = match header.input_colorspace() {
        Some(ColorSpace::YCbCr) => read(source, ColorSpace::RGBA, pixels * 4)?,
        Some(ColorSpace::Luma) => opaque::<1>(&read(source, ColorSpace::Luma, pixels)?)?,
        _ => opaque::<3>(&read(source, ColorSpace::RGB, pixels * 3)?)?,
    };
    let orientation = header
        .exif()
        .and_then(|exif| Orientation::from_exif_chunk(exif))
        .unwrap_or(Orientation::NoTransforms);
    Ok((rgba, width, height, orientation))
}

/// A decoder of `source` that writes the `output` layout. The layout is
/// fixed before the decoder reads the headers.
fn decoder(source: &[u8], output: ColorSpace) -> JpegDecoder<ZCursor<&[u8]>> {
    let options = DecoderOptions::default()
        .set_strict_mode(false)
        .set_max_width(usize::MAX)
        .set_max_height(usize::MAX)
        .jpeg_set_out_colorspace(output);
    JpegDecoder::new_with_options(ZCursor::new(source), options)
}

/// The image of `source` in the `output` layout, which takes `bytes` bytes.
fn read(source: &[u8], output: ColorSpace, bytes: u64) -> Result<Vec<u8>, Error> {
    let mut pixels = buffer(bytes)?;
    pixels.resize(usize::try_from(bytes).unwrap_or(usize::MAX), 0);
    decoder(source, output).decode_into(&mut pixels)?;
    Ok(pixels)
}
