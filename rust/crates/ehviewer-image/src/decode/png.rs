//! PNG images, row by row: the whole image is only held when its rows come
//! interlaced.

use std::io::Cursor;

use png::{ColorType, Decoder, DecodingError, Reader, Transformations};

use super::color::Conversion;
use super::sampling::{Channels, buffer};
use super::still::{Source, Target};
use super::stream::Rows;
use super::{Error, MAX_DECODE_BYTES, MAX_DIMENSION};
use crate::picture::{Content, Size};

/// What every PNG file starts with.
const SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

/// The bytes before the directory of an ICO file.
const ICO_HEADER: usize = 6;

impl From<DecodingError> for Error {
    fn from(error: DecodingError) -> Self {
        Self::Corrupt(error.to_string())
    }
}

/// Decodes the PNG `source` to what `target` asks for. Every image becomes one
/// of 8 bits a channel, of gray levels, RGB or RGBA.
pub(super) fn decode(source: &[u8], target: &Target<'_>) -> Result<Content, Error> {
    let mut decoder = Decoder::new(Cursor::new(source));
    decoder.set_ignore_text_chunk(true);
    decoder.set_transformations(Transformations::EXPAND | Transformations::STRIP_16);
    let header = decoder.read_header_info()?;
    let (width, height) = header.size();
    // The sides are bounded first: the byte count of two `u32` sides can
    // overflow. An image of 16 bits a channel takes more than four bytes a
    // pixel.
    if width > MAX_DIMENSION
        || height > MAX_DIMENSION
        || u64::from(width) * u64::from(height) * header.bytes_per_pixel().max(4) as u64
            > MAX_DECODE_BYTES
    {
        return Err(Error::TooLarge { width, height });
    }
    let mut reader = decoder.read_info()?;
    let color = reader.output_color_type().0;
    let channels = match color {
        ColorType::Grayscale => Channels::Gray,
        ColorType::GrayscaleAlpha | ColorType::Rgba => Channels::Rgba,
        ColorType::Rgb | ColorType::Indexed => Channels::Rgb,
    };
    let gray = matches!(color, ColorType::Grayscale | ColorType::GrayscaleAlpha);
    let icc = reader.info().icc_profile.as_deref();
    let source = Source {
        size: Size { width, height },
        channels,
        color: icc.and_then(|icc| Conversion::new(icc, channels, gray)),
    };
    let whole = if reader.info().interlaced {
        let bytes = reader.output_buffer_size().unwrap_or(usize::MAX);
        let mut whole = buffer(bytes as u64)?;
        whole.resize(bytes, 0);
        reader.next_frame(&mut whole)?;
        whole
    } else {
        Vec::new()
    };
    let mut lines = Lines {
        reader,
        whole,
        read: 0,
        stride: width as usize * channels.bytes(),
        pairs: match color {
            ColorType::GrayscaleAlpha => vec![0; width as usize * 2],
            _ => Vec::new(),
        },
    };
    target.stream(source, &mut lines)
}

/// The rows of a PNG image.
struct Lines<'source> {
    reader: Reader<Cursor<&'source [u8]>>,
    /// The pixels of an interlaced image, and how many bytes of them are read.
    whole: Vec<u8>,
    read: usize,
    /// The bytes of a row handed over.
    stride: usize,
    /// A row of gray levels and their alpha, for an image of those.
    pairs: Vec<u8>,
}

impl Lines<'_> {
    /// Fills `row` with the next one as the image holds it.
    fn next(&mut self, row: &mut [u8]) -> Result<(), Error> {
        if self.whole.is_empty() {
            self.reader.read_row(row)?;
        } else {
            let end = self.read + row.len();
            row.copy_from_slice(&self.whole[self.read..end]);
            self.read = end;
        }
        Ok(())
    }
}

impl Rows for Lines<'_> {
    fn read(&mut self, rows: &mut [u8]) -> Result<(), Error> {
        let mut pairs = std::mem::take(&mut self.pairs);
        for row in rows.chunks_exact_mut(self.stride) {
            if pairs.is_empty() {
                self.next(row)?;
                continue;
            }
            self.next(&mut pairs)?;
            let pixels = row.as_chunks_mut::<4>().0;
            for (pixel, &[level, alpha]) in pixels.iter_mut().zip(pairs.as_chunks::<2>().0) {
                *pixel = [level, level, level, alpha];
            }
        }
        self.pairs = pairs;
        Ok(())
    }
}

/// The PNG file inside the ICO file `source`, when its best icon, the one of
/// the most colors and then of the most pixels, is one.
pub(super) fn icon(source: &[u8]) -> Option<&[u8]> {
    let (header, entries) = source.split_at_checked(ICO_HEADER)?;
    let count = usize::from(u16::from_le_bytes([header[4], header[5]]));
    let entries = entries.as_chunks::<16>().0;
    let (last, others) = entries.get(..count)?.split_last()?;
    let score = |entry: &[u8; 16]| {
        let side = |edge: u8| if edge == 0 { 256 } else { u32::from(edge) };
        let depth = u16::from_le_bytes([entry[6], entry[7]]);
        (depth, side(entry[0]) * side(entry[1]))
    };
    let best = others.iter().fold(last, |best, entry| {
        if score(entry) > score(best) {
            entry
        } else {
            best
        }
    });
    let start = u32::from_le_bytes([best[12], best[13], best[14], best[15]]);
    let image = source.get(usize::try_from(start).ok()?..)?;
    image.starts_with(SIGNATURE).then_some(image)
}
