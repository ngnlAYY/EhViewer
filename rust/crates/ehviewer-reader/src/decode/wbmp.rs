//! WBMP images: type 0, a one-bit bitmap.
//!
//! The file is the type byte and the fixed header byte, both zero, the width
//! and the height as multi-byte integers (seven bits per byte, most
//! significant first, the high bit set on every byte but the last) and the
//! rows, each padded to whole bytes, most significant bit first. A clear bit
//! is black and a set bit is white; every pixel is opaque.

use super::sampling::allocate;
use super::{Error, MAX_DECODE_BYTES, MAX_DIMENSION};

/// The declared size of a WBMP image and where its rows start.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Header {
    pub(super) width: u32,
    pub(super) height: u32,
    rows: usize,
}

/// The header of `source`, when it starts like a type 0 WBMP file with a
/// positive width and height.
pub(super) fn header(source: &[u8]) -> Option<Header> {
    let [0, 0, rest @ ..] = source else {
        return None;
    };
    let (width, rest) = integer(rest)?;
    let (height, rest) = integer(rest)?;
    (width > 0 && height > 0).then_some(Header {
        width,
        height,
        rows: source.len() - rest.len(),
    })
}

/// One multi-byte integer and the bytes after it; `None` when it is cut off
/// or does not fit 32 bits.
fn integer(bytes: &[u8]) -> Option<(u32, &[u8])> {
    let mut value = 0_u32;
    for (index, byte) in bytes.iter().enumerate() {
        if value > u32::MAX >> 7 {
            return None;
        }
        value = value << 7 | u32::from(byte & 0x7f);
        if byte & 0x80 == 0 {
            return Some((value, &bytes[index + 1..]));
        }
    }
    None
}

/// Decodes the image of `header` to RGBA.
pub(super) fn decode_rgba(source: &[u8], header: Header) -> Result<(Vec<u8>, u32, u32), Error> {
    let Header {
        width,
        height,
        rows,
    } = header;
    // The sides are bounded first: the byte count of any two does not fit.
    if width > MAX_DIMENSION
        || height > MAX_DIMENSION
        || u64::from(width) * u64::from(height) * 4 > MAX_DECODE_BYTES
    {
        return Err(Error::TooLarge { width, height });
    }
    let row_bytes = width.div_ceil(8) as usize;
    let data = &source[rows..];
    if data.len() < row_bytes * height as usize {
        return Err(Error::Corrupt(String::from("the WBMP rows are cut off")));
    }
    let mut rgba = allocate(width, height)?;
    for row in data.chunks_exact(row_bytes).take(height as usize) {
        for x in 0..width as usize {
            let level = if row[x / 8] >> (7 - x % 8) & 1 == 1 {
                u8::MAX
            } else {
                0
            };
            rgba.extend_from_slice(&[level, level, level, u8::MAX]);
        }
    }
    Ok((rgba, width, height))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A type 0 file of `rows` after the given header bytes.
    fn file(size: &[u8], rows: &[u8]) -> Vec<u8> {
        let mut bytes = vec![0, 0];
        bytes.extend_from_slice(size);
        bytes.extend_from_slice(rows);
        bytes
    }

    fn decode(bytes: &[u8]) -> Result<(Vec<u8>, u32, u32), Error> {
        decode_rgba(bytes, header(bytes).unwrap())
    }

    #[test]
    fn bits_are_black_and_white_with_rows_padded_to_bytes() {
        let (rgba, width, height) =
            decode(&file(&[10, 2], &[0b1010_0000, 0b1000_0000, 0, 0b1000_0000])).unwrap();
        assert_eq!((width, height), (10, 2));
        let level = |x: usize, y: usize| rgba[(y * 10 + x) * 4..(y * 10 + x) * 4 + 4].to_vec();
        assert_eq!(level(0, 0), [255, 255, 255, 255]);
        assert_eq!(level(1, 0), [0, 0, 0, 255]);
        assert_eq!(level(2, 0), [255, 255, 255, 255]);
        assert_eq!(level(8, 0), [255, 255, 255, 255]);
        assert_eq!(level(9, 0), [0, 0, 0, 255]);
        assert_eq!(level(0, 1), [0, 0, 0, 255]);
        assert_eq!(level(9, 1), [0, 0, 0, 255]);
        assert_eq!(rgba.len(), 10 * 2 * 4);
    }

    #[test]
    fn the_padding_bits_and_trailing_bytes_are_ignored() {
        let (rgba, ..) = decode(&file(&[3, 1], &[0b1011_1111, 9, 9])).unwrap();
        let levels: Vec<u8> = rgba.chunks(4).map(|pixel| pixel[0]).collect();
        assert_eq!(levels, [255, 0, 255]);
    }

    #[test]
    fn sizes_use_multi_byte_integers() {
        let bytes = file(&[0x81, 0x00, 1], &[0xff; 16]);
        let found = header(&bytes).unwrap();
        assert_eq!((found.width, found.height), (128, 1));
        assert_eq!(found.rows, 5);
        let (rgba, width, height) = decode(&bytes).unwrap();
        assert_eq!((width, height, rgba.len()), (128, 1, 128 * 4));
        assert_eq!(
            header(&file(&[0x83, 0xff, 0x7f, 1], &[])).unwrap().width,
            65_535
        );
    }

    #[test]
    fn other_headers_are_not_wbmp() {
        assert_eq!(header(&[]), None);
        assert_eq!(header(&[0]), None);
        assert_eq!(header(&[1, 0, 1, 1, 0x80]), None);
        assert_eq!(header(&[0, 1, 1, 1, 0x80]), None);
        assert_eq!(header(&file(&[0, 1], &[])), None);
        assert_eq!(header(&file(&[1, 0], &[])), None);
        assert_eq!(header(&file(&[0x81], &[])), None);
        assert_eq!(header(&file(&[1], &[])), None);
        assert_eq!(
            header(&file(&[0xff, 0xff, 0xff, 0xff, 0xff, 0x01, 1], &[])),
            None
        );
    }

    #[test]
    fn cut_off_rows_are_corrupt() {
        let bytes = file(&[9, 2], &[0xff, 0xff, 0xff]);
        assert!(matches!(decode(&bytes), Err(Error::Corrupt(_))));
    }

    #[test]
    fn sizes_over_the_limits_fail_before_any_allocation() {
        let wide = file(&[0x84, 0x80, 0x00, 1], &[]);
        assert!(matches!(
            decode(&wide),
            Err(Error::TooLarge {
                width: 65_536,
                height: 1
            })
        ));
        let heavy = file(&[0xff, 0x7f, 0xff, 0x7f], &[]);
        assert!(matches!(decode(&heavy), Err(Error::TooLarge { .. })));
        let both = file(&[0xff, 0xff, 0x03, 0xff, 0xff, 0x03], &[]);
        assert!(matches!(decode(&both), Err(Error::TooLarge { .. })));
        // Sides whose product overflows the byte count.
        let huge = file(
            &[0x89, 0xff, 0xff, 0xff, 0x7f, 0x89, 0xff, 0xff, 0xff, 0x00],
            &[],
        );
        assert!(matches!(decode(&huge), Err(Error::TooLarge { .. })));
    }
}
