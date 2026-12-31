//! Catmull-Rom downscaling of a page: of its decoded pixels, in two bands on two
//! threads when there are many, or of its rows as a decoder makes them.

use std::ops::Range;
use std::thread;

use fast_image_resize::images::{TypedCroppedImage, TypedImage, TypedImageRef};
use fast_image_resize::pixels::{U8, U8x3, U8x4};
use fast_image_resize::{
    CropBoxError, FilterType, ImageBufferError, PixelTrait, ResizeAlg, ResizeError, ResizeOptions,
    Resizer,
};

use super::Error;
use super::sampling::{Channels, append, buffer, into_rgba, reserve};
use crate::picture::Size;

/// From this many source pixels on, the image is resampled in two bands.
const BANDED_PIXELS: u64 = 4_000_000;

impl From<ImageBufferError> for Error {
    fn from(error: ImageBufferError) -> Self {
        Self::Corrupt(error.to_string())
    }
}

impl From<CropBoxError> for Error {
    fn from(error: CropBoxError) -> Self {
        Self::Corrupt(error.to_string())
    }
}

impl From<ResizeError> for Error {
    fn from(error: ResizeError) -> Self {
        Self::Corrupt(error.to_string())
    }
}

/// The part of an image that is resampled. The library's code exists once for
/// every type of view, so there is one.
type Part<'image, P> = TypedCroppedImage<'image, TypedImageRef<'image, P>>;

/// Which source rows the rows of a result come from.
#[derive(Clone, Copy, Debug)]
struct Grid {
    from: Size,
    to: Size,
}

impl Grid {
    /// The source row where the result row `row` starts. The last edge is the
    /// height itself: a product that rounds above it would leave the source.
    fn edge(self, row: u32) -> f64 {
        if row == self.to.height {
            f64::from(self.from.height)
        } else {
            f64::from(row) * f64::from(self.from.height) / f64::from(self.to.height)
        }
    }

    /// How far the kernel reaches to each side of the center of a result row,
    /// two rows of the source or of the result, whichever are larger, in source
    /// rows times twice the height of the result.
    fn reach(self) -> u64 {
        4 * u64::from(self.from.height.max(self.to.height))
    }

    /// The first source row the result rows from `row` on read, with one to
    /// spare for the rounding of the resampler.
    fn first(self, row: u32) -> u32 {
        let center = (2 * u64::from(row) + 1) * u64::from(self.from.height);
        let start = center.saturating_sub(self.reach()) / (2 * u64::from(self.to.height));
        u32::try_from(start).unwrap_or(u32::MAX).saturating_sub(1)
    }

    /// How many result rows the first `rows` source rows complete, with one
    /// source row to spare for the rounding of the resampler.
    fn complete(self, rows: u32) -> u32 {
        if rows >= self.from.height {
            return self.to.height;
        }
        let end = 2 * u64::from(self.to.height) * u64::from(rows.saturating_sub(1));
        let Some(centers) = end.checked_sub(self.reach()) else {
            return 0;
        };
        let rows = (centers / u64::from(self.from.height)).div_ceil(2);
        u32::try_from(rows).map_or(self.to.height, |rows| rows.min(self.to.height))
    }

    /// Resamples the result rows `rows` to `out` from `source`, which holds the
    /// source rows from `top` on that they read.
    fn band<P: PixelTrait>(
        self,
        resizer: &mut Resizer,
        source: &Part<'_, P>,
        top: u32,
        rows: Range<u32>,
        out: &mut [u8],
    ) -> Result<(), Error> {
        let mut band = TypedImage::<P>::from_buffer(self.to.width, rows.end - rows.start, out)?;
        let top = f64::from(top);
        let start = self.edge(rows.start) - top;
        let options = ResizeOptions::new()
            .resize_alg(ResizeAlg::Convolution(FilterType::CatmullRom))
            .crop(
                0.0,
                start,
                f64::from(self.from.width),
                self.edge(rows.end) - top - start,
            )
            .use_alpha(false);
        Ok(resizer.resize_typed(source, &mut band, &options)?)
    }
}

/// Keeps the premultiplied colors of `rgba` at or below their alpha, above which
/// the negative lobes of the kernel can lift them.
fn clamp(rgba: &mut [u8]) {
    for pixel in rgba.as_chunks_mut::<4>().0 {
        let [red, green, blue, alpha] = *pixel;
        *pixel = [red.min(alpha), green.min(alpha), blue.min(alpha), alpha];
    }
}

/// The part of a decoded image that is resampled.
#[derive(Clone, Copy, Debug)]
pub(super) struct Region {
    /// The size of the image.
    pub(super) image: Size,
    /// The left and the upper edge of the part.
    pub(super) corner: (u32, u32),
    /// The size of the part.
    pub(super) size: Size,
}

/// The `region` of the image `source` resampled to the size `to`, as RGBA.
/// `all_opaque` says that no pixel lets anything through; otherwise the colors
/// are premultiplied, and are kept at or below their alpha.
///
/// # Errors
/// [`Error::OutOfMemory`] when the result cannot be allocated and
/// [`Error::Corrupt`] when `source` does not have the size of the image.
pub(super) fn resample(
    source: &[u8],
    channels: Channels,
    region: Region,
    to: Size,
    all_opaque: bool,
) -> Result<Vec<u8>, Error> {
    let size = region.size;
    let banded = u64::from(size.width) * u64::from(size.height) >= BANDED_PIXELS;
    let mut pixels = match channels {
        Channels::Gray => filter::<U8>(source, region, to, banded)?,
        Channels::Rgb => filter::<U8x3>(source, region, to, banded)?,
        Channels::Rgba => filter::<U8x4>(source, region, to, banded)?,
    };
    if channels == Channels::Rgba && !all_opaque {
        clamp(&mut pixels);
    }
    into_rgba(pixels, channels)
}

/// Resamples the `P` pixels of the `region` of `source` to those of `to`, every
/// channel by itself, in two bands when `banded`.
fn filter<P: PixelTrait + Sync>(
    source: &[u8],
    region: Region,
    to: Size,
    banded: bool,
) -> Result<Vec<u8>, Error> {
    // Naming the pixel type leaves the library's code for all others out.
    let image = TypedImageRef::<P>::from_buffer(region.image.width, region.image.height, source)?;
    let (left, top) = region.corner;
    let from = region.size;
    let part = Part::from_ref(&image, left, top, from.width, from.height)?;
    let grid = Grid { from, to };
    let stride = to.width as usize * size_of::<P>();
    let bytes = stride * to.height as usize;
    let mut out = buffer(bytes as u64)?;
    out.resize(bytes, 0);
    let run =
        |rows: Range<u32>, out: &mut [u8]| grid.band(&mut Resizer::new(), &part, 0, rows, out);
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

/// Resamples an image whose rows come from the top down, and keeps only the
/// source rows that later result rows read.
#[derive(Debug)]
pub(super) struct Rolling {
    grid: Grid,
    channels: Channels,
    resizer: Resizer,
    /// The source rows from `top` on.
    source: Vec<u8>,
    top: u32,
    /// The result rows made so far.
    done: u32,
    /// The result rows that were made last.
    band: Vec<u8>,
}

impl Rolling {
    /// A resampling of an image of the size `from` to the size `to`.
    pub(super) fn new(from: Size, to: Size, channels: Channels) -> Self {
        Self {
            grid: Grid { from, to },
            channels,
            resizer: Resizer::new(),
            source: Vec::new(),
            top: 0,
            done: 0,
            band: Vec::new(),
        }
    }

    /// Takes the next `rows` of the image and appends the result rows they
    /// complete to `rgba`. The colors of RGBA rows are premultiplied, and those
    /// of the result are kept at or below their alpha.
    pub(super) fn push(&mut self, rows: &[u8], rgba: &mut Vec<[u8; 4]>) -> Result<(), Error> {
        reserve(&mut self.source, rows.len())?;
        self.source.extend_from_slice(rows);
        let bytes = self.channels.bytes();
        let stride = self.grid.from.width as usize * bytes;
        let held = u32::try_from(self.source.len() / stride).unwrap_or(u32::MAX);
        let complete = self.grid.complete(self.top + held);
        if complete <= self.done {
            return Ok(());
        }
        let count = (complete - self.done) as usize;
        let length = self.grid.to.width as usize * count * bytes;
        let more = length.saturating_sub(self.band.len());
        reserve(&mut self.band, more)?;
        self.band.resize(length, 0);
        match self.channels {
            Channels::Gray => self.fill::<U8>(held, complete)?,
            Channels::Rgb => self.fill::<U8x3>(held, complete)?,
            Channels::Rgba => {
                self.fill::<U8x4>(held, complete)?;
                clamp(&mut self.band);
            }
        }
        append(&self.band, self.channels, rgba);
        self.done = complete;
        let top = self.grid.first(complete).clamp(self.top, self.top + held);
        self.source.drain(..(top - self.top) as usize * stride);
        self.top = top;
        Ok(())
    }

    /// Makes the result rows up to `end` of the `held` source rows.
    fn fill<P: PixelTrait>(&mut self, held: u32, end: u32) -> Result<(), Error> {
        let width = self.grid.from.width;
        let source = TypedImageRef::<P>::from_buffer(width, held, self.source.as_slice())?;
        let source = Part::from_ref(&source, 0, 0, width, held)?;
        let rows = self.done..end;
        self.grid
            .band(&mut self.resizer, &source, self.top, rows, &mut self.band)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn size(width: u32, height: u32) -> Size {
        Size { width, height }
    }

    /// The whole of an image of the size `image`.
    const fn whole(image: Size) -> Region {
        Region {
            image,
            corner: (0, 0),
            size: image,
        }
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
            let out = resample(
                &source,
                Channels::Rgba,
                whole(size(31, 23)),
                size(13, 9),
                opaque,
            );
            assert_eq!(out.unwrap(), pixel.repeat(13 * 9), "{pixel:?}");
        }
    }

    #[test]
    fn three_channels_give_the_bytes_of_four_opaque_ones() {
        let (from, to) = (whole(size(97, 61)), size(40, 25));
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
            let bands = |banded| filter::<U8x4>(&source, whole(from), to, banded).unwrap();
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
                    let out = filter::<U8x3>(rgb, whole(size(1, from)), size(1, to), banded);
                    assert_eq!(out.unwrap(), vec![9; to as usize * 3], "{from} to {to}");
                }
            }
        }
    }

    #[test]
    fn a_source_of_another_size_is_an_error() {
        let image = whole(size(2, 2));
        let short = resample(&[0; 11], Channels::Rgba, image, size(1, 1), true);
        assert!(matches!(short, Err(Error::Corrupt(_))));
        let beyond = Region {
            corner: (1, 0),
            ..image
        };
        let beyond = resample(&[0; 16], Channels::Rgba, beyond, size(1, 1), true);
        assert!(matches!(beyond, Err(Error::Corrupt(_))));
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
        let out = resample(
            &source,
            Channels::Rgba,
            whole(size(64, 64)),
            size(29, 31),
            false,
        )
        .unwrap();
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
        let out = resample(
            &source,
            Channels::Rgb,
            whole(size(400, 4)),
            size(100, 4),
            true,
        )
        .unwrap();
        for pixel in &out.as_chunks::<4>().0[2..98] {
            assert!((62..=66).contains(&pixel[0]), "{pixel:?}");
        }
    }

    #[test]
    fn a_part_of_an_image_resamples_as_if_it_were_alone() {
        let image = size(90, 80);
        let source = noise(90 * 80 * 3);
        let region = Region {
            image,
            corner: (7, 11),
            size: size(71, 60),
        };
        let alone: Vec<u8> = (11..71)
            .flat_map(|row| &source[(row * 90 + 7) * 3..][..71 * 3])
            .copied()
            .collect();
        let to = size(40, 34);
        assert_eq!(
            resample(&source, Channels::Rgb, region, to, true).unwrap(),
            resample(&alone, Channels::Rgb, whole(region.size), to, true).unwrap()
        );
    }

    #[test]
    fn rows_that_come_in_windows_give_the_pixels_of_the_whole_image() {
        for (from, to) in [
            (size(40, 307), size(20, 145)),
            (size(40, 307), size(33, 255)),
            (size(40, 307), size(20, 1)),
            (size(9, 5), size(3, 2)),
            (size(9, 40), size(9, 80)),
        ] {
            for (channels, bytes) in [(Channels::Gray, 1), (Channels::Rgb, 3), (Channels::Rgba, 4)]
            {
                let stride = from.width as usize * bytes;
                let source = noise(stride * from.height as usize);
                let whole = resample(&source, channels, whole(from), to, false).unwrap();
                for window in [1, 7, 128, 400] {
                    let mut resampler = Rolling::new(from, to, channels);
                    let mut rgba = Vec::new();
                    for rows in source.chunks(stride * window) {
                        resampler.push(rows, &mut rgba).unwrap();
                        // Rows no later result row reads are let go.
                        assert!(resampler.source.len() <= rows.len() + stride * 16 * 80);
                    }
                    assert_eq!(rgba.len(), (to.width * to.height) as usize, "{to:?}");
                    // The weights are rounded window by window.
                    let bytes = rgba.as_flattened().iter().zip(&whole);
                    for (one, two) in bytes {
                        assert!(one.abs_diff(*two) <= 1, "{from:?} {to:?} by {window}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_result_row_waits_for_the_last_source_row_it_reads() {
        let grid = Grid {
            from: size(1, 4000),
            to: size(1, 2743),
        };
        for have in 0..=4000 {
            let complete = grid.complete(have);
            if complete < 2743 {
                let scale = 4000.0 / 2743.0;
                let end = (f64::from(complete) - 0.5) * scale + 2.0 * scale;
                assert!(complete == 0 || end.ceil() < f64::from(have), "{have}");
                let start = (f64::from(complete) + 0.5) * scale - 2.0 * scale;
                assert!(f64::from(grid.first(complete)) <= start.max(0.0), "{have}");
            }
        }
        assert_eq!(grid.complete(4000), 2743);
        assert_eq!(grid.first(0), 0);
    }
}
