//! Catmull-Rom downscaling of a decoded page. Large sources are resampled in two
//! bands on two threads.

use std::ops::Range;
use std::thread;

use fast_image_resize::images::{TypedImage, TypedImageRef};
use fast_image_resize::pixels::{U8x3, U8x4};
use fast_image_resize::{
    FilterType, ImageBufferError, PixelTrait, ResizeAlg, ResizeError, ResizeOptions, Resizer,
};

use super::Error;
use super::sampling::{Channels, buffer};
use super::still::opaque;
use crate::picture::Size;

/// From this many source pixels on, the image is resampled in two bands.
const BANDED_PIXELS: u64 = 4_000_000;

impl From<ImageBufferError> for Error {
    fn from(error: ImageBufferError) -> Self {
        Self::Corrupt(error.to_string())
    }
}

impl From<ResizeError> for Error {
    fn from(error: ResizeError) -> Self {
        Self::Corrupt(error.to_string())
    }
}

/// The `from` sized pixels of `source` resampled to the size `to`, as RGBA.
/// `all_opaque` says that no pixel lets anything through; otherwise the colors
/// are premultiplied, and are kept at or below their alpha.
///
/// # Errors
/// [`Error::OutOfMemory`] when the result cannot be allocated and
/// [`Error::Corrupt`] when `source` does not have the size `from`.
pub(super) fn resample(
    source: &[u8],
    channels: Channels,
    from: Size,
    to: Size,
    all_opaque: bool,
) -> Result<Vec<u8>, Error> {
    let banded = u64::from(from.width) * u64::from(from.height) >= BANDED_PIXELS;
    if channels == Channels::Rgb {
        return opaque::<3>(&filter::<U8x3>(source, from, to, banded)?);
    }
    let mut rgba = filter::<U8x4>(source, from, to, banded)?;
    if !all_opaque {
        // The negative lobes of the kernel can lift a color above its alpha.
        for pixel in rgba.as_chunks_mut::<4>().0 {
            let [red, green, blue, alpha] = *pixel;
            *pixel = [red.min(alpha), green.min(alpha), blue.min(alpha), alpha];
        }
    }
    Ok(rgba)
}

/// Resamples the `P` pixels of `source` to those of `to`, every channel by
/// itself, in two bands when `banded`.
fn filter<P: PixelTrait + Sync>(
    source: &[u8],
    from: Size,
    to: Size,
    banded: bool,
) -> Result<Vec<u8>, Error> {
    // Naming the pixel type leaves the library's code for all others out.
    let source = TypedImageRef::<P>::from_buffer(from.width, from.height, source)?;
    let stride = to.width as usize * size_of::<P>();
    let bytes = stride * to.height as usize;
    let mut out = buffer(bytes as u64)?;
    out.resize(bytes, 0);
    // The source row where an output row starts. The last edge is the height
    // itself: a product that rounds above it would leave the source.
    let edge = |row: u32| {
        if row == to.height {
            f64::from(from.height)
        } else {
            f64::from(row) * f64::from(from.height) / f64::from(to.height)
        }
    };
    let run = |rows: Range<u32>, out: &mut [u8]| -> Result<(), Error> {
        let mut band = TypedImage::<P>::from_buffer(to.width, rows.end - rows.start, out)?;
        let top = edge(rows.start);
        let options = ResizeOptions::new()
            .resize_alg(ResizeAlg::Convolution(FilterType::CatmullRom))
            .crop(0.0, top, f64::from(from.width), edge(rows.end) - top)
            .use_alpha(false);
        Ok(Resizer::new().resize_typed(&source, &mut band, &options)?)
    };
    if !banded || to.height < 2 {
        run(0..to.height, &mut out)?;
        return Ok(out);
    }
    let middle = to.height.div_ceil(2);
    let (top, bottom) = out.split_at_mut(middle as usize * stride);
    let (upper, lower) = thread::scope(|scope| {
        let lower = thread::Builder::new().spawn_scoped(scope, || run(middle..to.height, bottom));
        let upper = run(0..middle, top);
        (upper, lower.ok().and_then(|band| band.join().ok()))
    });
    upper?;
    match lower {
        Some(lower) => lower?,
        // No thread was left for it.
        None => run(middle..to.height, bottom)?,
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn size(width: u32, height: u32) -> Size {
        Size { width, height }
    }

    fn noise(bytes: usize) -> Vec<u8> {
        let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
        std::iter::repeat_with(|| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed.to_le_bytes()[3]
        })
        .take(bytes)
        .collect()
    }

    #[test]
    fn a_constant_image_stays_constant_up_to_its_edges() {
        for pixel in [[200, 100, 50, 255], [90, 40, 3, 128], [255; 4], [0; 4]] {
            let source = pixel.repeat(31 * 23);
            let opaque = pixel[3] == 255;
            let out = resample(&source, Channels::Rgba, size(31, 23), size(13, 9), opaque);
            assert_eq!(out.unwrap(), pixel.repeat(13 * 9), "{pixel:?}");
        }
    }

    #[test]
    fn three_channels_give_the_bytes_of_four_opaque_ones() {
        let (from, to) = (size(97, 61), size(40, 25));
        let rgb = noise(97 * 61 * 3);
        let rgba: Vec<u8> = rgb
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|&[red, green, blue]| [red, green, blue, 255])
            .collect();
        let expected = resample(&rgba, Channels::Rgba, from, to, false).unwrap();
        assert!(
            expected
                .as_chunks::<4>()
                .0
                .iter()
                .all(|pixel| pixel[3] == 255)
        );
        assert_eq!(
            resample(&rgb, Channels::Rgb, from, to, true).unwrap(),
            expected
        );
        assert_eq!(
            resample(&rgba, Channels::Rgba, from, to, true).unwrap(),
            expected
        );
    }

    #[test]
    fn two_bands_give_the_pixels_of_one() {
        let from = size(211, 307);
        let source = noise(211 * 307 * 4);
        for to in [size(100, 145), size(141, 1), size(141, 2), size(60, 87)] {
            let bands = |banded| filter::<U8x4>(&source, from, to, banded).unwrap();
            // The weights are rounded band by band.
            for (one, two) in bands(false).iter().zip(bands(true)) {
                assert!(one.abs_diff(two) <= 1, "{to:?}");
            }
        }
    }

    #[test]
    fn every_height_stays_inside_the_source() {
        let source = vec![9; 20_000 * 3];
        for from in [2, 3, 7, 49, 701, 6000, 19_999] {
            for to in 1..from.min(50) {
                for banded in [false, true] {
                    let rgb = &source[..from as usize * 3];
                    let out = filter::<U8x3>(rgb, size(1, from), size(1, to), banded);
                    assert_eq!(out.unwrap(), vec![9; to as usize * 3], "{from} to {to}");
                }
            }
        }
    }

    #[test]
    fn a_source_of_another_size_is_an_error() {
        let short = resample(&[0; 11], Channels::Rgba, size(2, 2), size(1, 1), true);
        assert!(matches!(short, Err(Error::Corrupt(_))));
        let outside = Error::from(ResizeError::PixelTypesAreDifferent);
        assert!(matches!(outside, Error::Corrupt(_)));
    }

    #[test]
    fn premultiplied_colors_never_exceed_their_alpha() {
        // Hard edges between faint white and opaque black, where the negative
        // lobes of the kernel lift a color above its alpha.
        let source: Vec<u8> = (0..64 * 64)
            .flat_map(|index| {
                if (index % 64 / 5 + index / 64 / 7) % 2 == 0 {
                    [0, 0, 0, 255]
                } else {
                    [40, 40, 40, 40]
                }
            })
            .collect();
        let out = resample(&source, Channels::Rgba, size(64, 64), size(29, 31), false).unwrap();
        for &[red, green, blue, alpha] in out.as_chunks::<4>().0 {
            assert!(red.max(green).max(blue) <= alpha);
        }
    }

    #[test]
    fn detail_finer_than_the_result_averages_out() {
        // A bright column in every four, shrunk four times: each output pixel
        // is the mean of what it covers, wherever the columns fall.
        let source: Vec<u8> = (0..400 * 4)
            .flat_map(|index| [u8::from(index % 4 == 0) * 255; 3])
            .collect();
        let out = resample(&source, Channels::Rgb, size(400, 4), size(100, 4), true).unwrap();
        for pixel in &out.as_chunks::<4>().0[2..98] {
            assert!((62..=66).contains(&pixel[0]), "{pixel:?}");
        }
    }
}
