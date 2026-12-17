//! Strided byte rows of a bitmap as a typed pixel image.
//!
//! Platform adapters lend the locked bytes of a bitmap with its width, height
//! and row stride; the rows are validated and packed into a tight typed
//! buffer, so no pointer cast or alignment assumption reaches the algorithms.

use std::mem::size_of;

use anyhow::{Context as _, Result, ensure};
use image::ImageBuffer;

use super::{CustomPixel, ImageConsumer, Rgb565, Rgba8888, RgbaF16};
use crate::region::ImageLayout;

const BITMAP_RGBA_8888: i32 = 1;
const BITMAP_RGB_565: i32 = 4;
const BITMAP_RGBA_F16: i32 = 9;
const HARDWARE_BUFFER_R8G8B8A8_UNORM: u32 = 1;
const HARDWARE_BUFFER_R5G6B5_UNORM: u32 = 4;
const HARDWARE_BUFFER_R16G16B16A16_FLOAT: u32 = 0x16;

/// The bitmap pixel formats the image algorithms read.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PixelFormat {
    /// Four eight-bit channels.
    Rgba8888,
    /// One packed sixteen-bit value.
    Rgb565,
    /// Four half-float channels in one sixty-four-bit value.
    RgbaF16,
}

impl PixelFormat {
    /// The format of a bitmap format code, or `None` for any other format.
    #[must_use]
    pub const fn from_bitmap_code(code: i32) -> Option<Self> {
        match code {
            BITMAP_RGBA_8888 => Some(Self::Rgba8888),
            BITMAP_RGB_565 => Some(Self::Rgb565),
            BITMAP_RGBA_F16 => Some(Self::RgbaF16),
            _ => None,
        }
    }

    /// The size of one pixel in bytes.
    #[must_use]
    pub const fn bytes_per_pixel(self) -> usize {
        match self {
            Self::Rgba8888 => 4,
            Self::Rgb565 => 2,
            Self::RgbaF16 => 8,
        }
    }

    /// The hardware buffer format code that stores this format unchanged.
    #[must_use]
    pub const fn hardware_buffer_code(self) -> u32 {
        match self {
            Self::Rgba8888 => HARDWARE_BUFFER_R8G8B8A8_UNORM,
            Self::Rgb565 => HARDWARE_BUFFER_R5G6B5_UNORM,
            Self::RgbaF16 => HARDWARE_BUFFER_R16G16B16A16_FLOAT,
        }
    }

    /// Checks that a hardware buffer of format `code` can receive pixels of
    /// this format byte for byte.
    ///
    /// # Errors
    ///
    /// Returns an error when the buffer format differs.
    pub fn ensure_hardware_buffer(self, code: u32) -> Result<()> {
        ensure!(
            code == self.hardware_buffer_code(),
            "source bitmap and hardware buffer formats differ"
        );
        Ok(())
    }
}

/// Applies `consumer` to the pixels of a bitmap stored in padded rows.
///
/// `stride` is the distance between row starts in bytes; padding after each
/// row is skipped. Pixels are read in native byte order.
///
/// # Errors
///
/// Returns an error for zero dimensions, a stride shorter than a row, storage
/// shorter than the layout, a failed allocation, or when the consumer fails.
pub fn apply_rows<R>(
    format: PixelFormat,
    bytes: &[u8],
    width: u32,
    height: u32,
    stride: usize,
    consumer: impl ImageConsumer<R>,
) -> Result<R> {
    match format {
        PixelFormat::Rgba8888 => {
            let row_bytes = usize::try_from(width)?
                .checked_mul(4)
                .context("bitmap row size overflow")?;
            if stride == row_bytes {
                let layout = ImageLayout::new(width, height, stride, 4)?;
                ensure!(
                    bytes.len() >= layout.required_len(),
                    "bitmap storage is shorter than its layout"
                );
                let total = usize::try_from(height)?
                    .checked_mul(row_bytes)
                    .context("bitmap element count overflow")?;
                let image = ImageBuffer::<Rgba8888, _>::from_raw(width, height, &bytes[..total])
                    .context("bitmap dimensions do not match its pixels")?;
                return consumer.apply(&image);
            }
            pack::<Rgba8888, R>(bytes, width, height, stride, consumer, |unit| unit[0])
        }
        PixelFormat::Rgb565 => pack::<Rgb565, R>(bytes, width, height, stride, consumer, |unit| {
            u16::from_ne_bytes([unit[0], unit[1]])
        }),
        PixelFormat::RgbaF16 => {
            pack::<RgbaF16, R>(bytes, width, height, stride, consumer, |unit| {
                u64::from_ne_bytes([
                    unit[0], unit[1], unit[2], unit[3], unit[4], unit[5], unit[6], unit[7],
                ])
            })
        }
    }
}

fn pack<P: CustomPixel, R>(
    bytes: &[u8],
    width: u32,
    height: u32,
    stride: usize,
    consumer: impl ImageConsumer<R>,
    read: fn(&[u8]) -> P::Subpixel,
) -> Result<R> {
    let unit = size_of::<P::Subpixel>();
    let pixel_bytes = unit * usize::from(P::CHANNEL_COUNT);
    let row_bytes = usize::try_from(width)?
        .checked_mul(pixel_bytes)
        .context("bitmap row size overflow")?;
    let layout = ImageLayout::new(width, height, stride, pixel_bytes)?;
    ensure!(
        bytes.len() >= layout.required_len(),
        "bitmap storage is shorter than its layout"
    );
    let rows = usize::try_from(height)?;
    let elements = rows
        .checked_mul(row_bytes / unit)
        .context("bitmap element count overflow")?;
    let mut packed = Vec::new();
    packed
        .try_reserve_exact(elements)
        .context("bitmap pixel allocation failed")?;
    for row in bytes.chunks(stride).take(rows) {
        packed.extend(row[..row_bytes].chunks_exact(unit).map(read));
    }
    let image = ImageBuffer::<P, _>::from_raw(width, height, packed.as_slice())
        .context("bitmap dimensions do not match its pixels")?;
    consumer.apply(&image)
}

#[cfg(test)]
mod tests {
    use half::f16;

    use super::{PixelFormat, apply_rows};
    use crate::border::DetectBorder;

    fn white_with_black_frame(width: u32, height: u32, put: &mut dyn FnMut(u32, u32, bool)) {
        for y in 0..height {
            for x in 0..width {
                put(x, y, x == 0 || y == 0 || x == width - 1 || y == height - 1);
            }
        }
    }

    fn rgba_rows(width: u32, height: u32, stride: usize) -> Vec<u8> {
        let mut bytes = vec![0xaa; stride * usize::try_from(height).unwrap()];
        white_with_black_frame(width, height, &mut |x, y, frame| {
            let at = usize::try_from(y).unwrap() * stride + usize::try_from(x).unwrap() * 4;
            let value = if frame { 0 } else { 255 };
            bytes[at..at + 4].copy_from_slice(&[value, value, value, 255]);
        });
        bytes
    }

    #[test]
    fn padding_does_not_change_the_analysis() {
        let tight = rgba_rows(40, 40, 160);
        let padded = rgba_rows(40, 40, 176);
        let expected = apply_rows(PixelFormat::Rgba8888, &tight, 40, 40, 160, DetectBorder);
        let actual = apply_rows(PixelFormat::Rgba8888, &padded, 40, 40, 176, DetectBorder);
        assert_eq!(actual.unwrap(), expected.unwrap());
    }

    #[test]
    fn reads_rgb565_and_half_float_rows() {
        let mut rgb565 = Vec::new();
        for _ in 0..64 {
            rgb565.extend_from_slice(&u16::MAX.to_ne_bytes());
        }
        let found = apply_rows(PixelFormat::Rgb565, &rgb565, 8, 8, 16, DetectBorder);
        assert_eq!(found.unwrap().len(), 4);

        let one = u64::from(f16::from_f32(1.0).to_bits());
        let pixel = one | one << 16 | one << 32 | one << 48;
        let mut half = Vec::new();
        for _ in 0..64 {
            half.extend_from_slice(&pixel.to_ne_bytes());
        }
        let found = apply_rows(PixelFormat::RgbaF16, &half, 8, 8, 64, DetectBorder);
        assert_eq!(found.unwrap().len(), 4);
    }

    #[test]
    fn rejects_invalid_geometry() {
        let bytes = rgba_rows(4, 4, 16);
        let apply = |width, height, stride, bytes: &[u8]| {
            apply_rows(
                PixelFormat::Rgba8888,
                bytes,
                width,
                height,
                stride,
                DetectBorder,
            )
        };
        assert!(apply(0, 4, 16, &bytes).is_err());
        assert!(apply(4, 0, 16, &bytes).is_err());
        assert!(apply(4, 4, 15, &bytes).is_err());
        assert!(apply(4, 4, 16, &bytes[..bytes.len() - 1]).is_err());
        assert!(apply(u32::MAX, 4, usize::MAX, &bytes).is_err());
        assert!(apply(4, u32::MAX, 16, &bytes).is_err());
    }

    #[test]
    fn maps_format_codes_and_hardware_buffers() {
        for (code, format, bytes, hardware) in [
            (1, PixelFormat::Rgba8888, 4, 1),
            (4, PixelFormat::Rgb565, 2, 4),
            (9, PixelFormat::RgbaF16, 8, 0x16),
        ] {
            assert_eq!(PixelFormat::from_bitmap_code(code), Some(format));
            assert_eq!(format.bytes_per_pixel(), bytes);
            assert_eq!(format.hardware_buffer_code(), hardware);
            assert!(format.ensure_hardware_buffer(hardware).is_ok());
            assert!(format.ensure_hardware_buffer(hardware + 1).is_err());
        }
        assert_eq!(PixelFormat::from_bitmap_code(0), None);
        assert_eq!(PixelFormat::from_bitmap_code(5), None);
    }
}
