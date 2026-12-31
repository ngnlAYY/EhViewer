//! JPEG images. One that is shrunk goes through the [stream](super::stream) row by
//! row, or keeps the bytes of its own colors until then when its Exif data turns
//! it. Any other is decoded straight to RGBA, so no buffer of another layout
//! stands between the decoder and the image.

use image::metadata::Orientation;
use zune_core::bytestream::ZCursor;
use zune_core::colorspace::ColorSpace;
use zune_core::options::DecoderOptions;
use zune_jpeg::errors::DecodeErrors;
use zune_jpeg::{JpegDecoder, ScanlineDecodeSession, ScanlineReadStatus};

use super::color::Conversion;
use super::sampling::{Channels, buffer};
use super::still::{Raster, Source, Target, turned};
use super::stream::Rows;
use super::{Error, MAX_DECODE_BYTES};
use crate::picture::{Alpha, Content, Size};

type Decoder<'source> = JpegDecoder<ZCursor<&'source [u8]>>;

impl From<DecodeErrors> for Error {
    fn from(error: DecodeErrors) -> Self {
        Self::Corrupt(error.to_string())
    }
}

/// Decodes the JPEG `source` to what `target` asks for, turned as its Exif data
/// says.
pub(super) fn decode(source: &[u8], target: &Target<'_>) -> Result<Content, Error> {
    let mut header = decoder(source, ColorSpace::RGB);
    header.decode_headers()?;
    let (width, height) = header.dimensions().unwrap_or_default();
    let width = u32::try_from(width).unwrap_or(u32::MAX);
    let height = u32::try_from(height).unwrap_or(u32::MAX);
    let pixels = u64::from(width) * u64::from(height);
    if pixels * 4 > MAX_DECODE_BYTES {
        return Err(Error::TooLarge { width, height });
    }
    let size = Size { width, height };
    let orientation = header
        .exif()
        .and_then(|exif| Orientation::from_exif_chunk(exif))
        .unwrap_or(Orientation::NoTransforms);
    let input = header.input_colorspace();
    let gray = input == Some(ColorSpace::Luma);
    // The decoder makes the colors of an image in four inks itself, so a profile
    // says nothing of them.
    let icc = match input {
        Some(ColorSpace::CMYK | ColorSpace::YCCK) => None,
        _ => header.icc_profile(),
    };
    let conversion = |channels| {
        icc.as_deref()
            .and_then(|icc| Conversion::new(icc, channels, gray))
    };
    drop(header);
    let (output, channels) = if gray {
        (ColorSpace::Luma, Channels::Gray)
    } else {
        (ColorSpace::RGB, Channels::Rgb)
    };
    let shrinks = target.shrinks(turned(size, orientation));
    if shrinks && orientation == Orientation::NoTransforms {
        let color = conversion(channels);
        let stream = Source {
            size,
            channels,
            color,
        };
        let mut decoder = decoder(source, output);
        let mut lines = Lines {
            session: decoder.scanline_output(),
            stride: width as usize * channels.bytes(),
        };
        match target.stream(stream, &mut lines) {
            // The whole decode shows what a damaged file still holds.
            Err(error) if !error.is_out_of_memory() => {}
            done => return done,
        }
    }
    let (output, channels) = if shrinks || input == Some(ColorSpace::RGB) {
        (output, channels)
    } else {
        (ColorSpace::RGBA, Channels::Rgba)
    };
    let mut pixels = read(source, output, pixels * channels.bytes() as u64)?;
    // The decoder grays what a cut file leaves out, the alpha included and
    // always up to the last pixel.
    if channels == Channels::Rgba && pixels.last() != Some(&u8::MAX) {
        for pixel in pixels.as_chunks_mut::<4>().0 {
            pixel[3] = u8::MAX;
        }
    }
    if let Some(color) = conversion(channels) {
        color.apply(&mut pixels)?;
    }
    let raster = Raster {
        pixels,
        channels,
        size,
    };
    target.finish(Alpha::Opaque, raster.upright(orientation)?)
}

/// A decoder of `source` that writes the `output` layout. The layout is
/// fixed before the decoder reads the headers.
fn decoder(source: &[u8], output: ColorSpace) -> Decoder<'_> {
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

/// The rows of a JPEG image.
struct Lines<'decoder, 'source> {
    session: ScanlineDecodeSession<'decoder, ZCursor<&'source [u8]>>,
    stride: usize,
}

impl Rows for Lines<'_, '_> {
    fn read(&mut self, rows: &mut [u8]) -> Result<(), Error> {
        let mut read = 0;
        while read < rows.len() {
            let status = self
                .session
                .read_scanlines(&mut rows[read..], self.stride)?;
            let ScanlineReadStatus::RowsProcessed { rows } = status else {
                return Err(Error::Corrupt("the JPEG image is cut off".to_owned()));
            };
            read += rows * self.stride;
        }
        Ok(())
    }
}
