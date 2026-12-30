//! JPEG images. The usual color JPEG is decoded straight to the layout the
//! image needs, so no buffer of another one stands between the decoder and the
//! image.

use image::metadata::Orientation;
use zune_core::bytestream::ZCursor;
use zune_core::colorspace::ColorSpace;
use zune_core::options::DecoderOptions;
use zune_jpeg::JpegDecoder;
use zune_jpeg::errors::DecodeErrors;

use super::sampling::{Channels, buffer};
use super::still::{Raster, opaque, turned};
use super::{Error, MAX_DECODE_BYTES};
use crate::picture::Size;

impl From<DecodeErrors> for Error {
    fn from(error: DecodeErrors) -> Self {
        Self::Corrupt(error.to_string())
    }
}

/// Decodes the JPEG `source` as it is stored, with the turn its Exif data
/// asks for. A color image is RGB when `keep_rgb` says so for its upright size;
/// every other image is opaque RGBA.
pub(super) fn decode(
    source: &[u8],
    keep_rgb: &dyn Fn(Size) -> bool,
) -> Result<(Raster, Orientation), Error> {
    let mut header = decoder(source, ColorSpace::RGB);
    header.decode_headers()?;
    let (width, height) = header.dimensions().unwrap_or_default();
    let width = u32::try_from(width).unwrap_or(u32::MAX);
    let height = u32::try_from(height).unwrap_or(u32::MAX);
    let pixels = u64::from(width) * u64::from(height);
    if pixels * 4 > MAX_DECODE_BYTES {
        return Err(Error::TooLarge { width, height });
    }
    let orientation = header
        .exif()
        .and_then(|exif| Orientation::from_exif_chunk(exif))
        .unwrap_or(Orientation::NoTransforms);
    let input = header.input_colorspace();
    let raster = if input != Some(ColorSpace::Luma)
        && keep_rgb(turned(Size { width, height }, orientation))
    {
        Raster {
            pixels: read(source, ColorSpace::RGB, pixels * 3)?,
            channels: Channels::Rgb,
            size: Size { width, height },
        }
    } else {
        let rgba = match input {
            Some(ColorSpace::YCbCr) => color(source, pixels)?,
            Some(ColorSpace::Luma) => opaque::<1>(&read(source, ColorSpace::Luma, pixels)?)?,
            _ => opaque::<3>(&read(source, ColorSpace::RGB, pixels * 3)?)?,
        };
        Raster::rgba(rgba, width, height)
    };
    Ok((raster, orientation))
}

/// The `pixels` pixels of the color JPEG `source` as opaque RGBA.
fn color(source: &[u8], pixels: u64) -> Result<Vec<u8>, Error> {
    let mut rgba = read(source, ColorSpace::RGBA, pixels * 4)?;
    // The decoder grays what a cut file leaves out, the alpha included and
    // always up to the last pixel.
    if rgba.last() != Some(&u8::MAX) {
        for pixel in rgba.as_chunks_mut::<4>().0 {
            pixel[3] = u8::MAX;
        }
    }
    Ok(rgba)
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

fn read(source: &[u8], output: ColorSpace, bytes: u64) -> Result<Vec<u8>, Error> {
    let mut pixels = buffer(bytes)?;
    pixels.resize(usize::try_from(bytes).unwrap_or(usize::MAX), 0);
    decoder(source, output).decode_into(&mut pixels)?;
    Ok(pixels)
}
