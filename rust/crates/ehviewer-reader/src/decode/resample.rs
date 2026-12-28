//! Catmull-Rom downscaling of a decoded page: a horizontal pass into a ring of
//! rows with six fraction bits, then a vertical pass over the ring. Large
//! sources are resampled in two bands on two threads.

use std::thread;

use super::Error;
use super::sampling::{Channels, allocate};
use crate::picture::Size;

/// The fraction bits of a filter weight.
const WEIGHT_BITS: u32 = 14;
/// The weight of a whole pixel.
const ONE: i32 = 1 << WEIGHT_BITS;
/// The fraction bits of a sample between the passes.
const ROW_BITS: u32 = 6;
/// The half width of the Catmull-Rom kernel.
const SUPPORT: f64 = 2.0;
/// From this many source pixels on, the image is resampled in two bands.
const BANDED_PIXELS: u64 = 4_000_000;

/// The source pixels one output pixel is made from along an axis.
struct Span {
    first: usize,
    weights: Vec<i16>,
}

/// The Catmull-Rom kernel, `a = -0.5`.
fn kernel(distance: f64) -> f64 {
    let x = distance.abs();
    if x < 1.0 {
        (1.5 * x - 2.5) * x * x + 1.0
    } else if x < SUPPORT {
        ((-0.5 * x + 2.5) * x - 4.0) * x + 2.0
    } else {
        0.0
    }
}

/// The spans that map `input` pixels to `output` pixels: the kernel stretched by
/// the ratio, clipped at the edges and renormalised, so the weights of every
/// span sum to [`ONE`].
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "sides are at most 65535 and weights at most ONE"
)]
fn spans(input: u32, output: u32) -> Vec<Span> {
    let ratio = f64::from(input) / f64::from(output);
    let stretch = ratio.max(1.0);
    let reach = SUPPORT * stretch;
    (0..output)
        .map(|index| {
            let center = (f64::from(index) + 0.5) * ratio;
            let first = (center - reach).floor().max(0.0) as usize;
            let end = ((center + reach).ceil() as usize).min(input as usize);
            let raw: Vec<f64> = (first..end)
                .map(|source| kernel((source as f64 + 0.5 - center) / stretch))
                .collect();
            let sum: f64 = raw.iter().sum();
            let mut weights: Vec<i16> = raw
                .iter()
                .map(|weight| (weight / sum * f64::from(ONE)).round() as i16)
                .collect();
            let rest = ONE - weights.iter().map(|&weight| i32::from(weight)).sum::<i32>();
            if let Some(largest) = weights.iter_mut().max() {
                *largest += rest as i16;
            }
            Span { first, weights }
        })
        .collect()
}

/// Filters one source row of `IN` bytes a pixel into `out`, four samples a
/// pixel of which the first `C` come from the source; a fourth that does not is
/// opaque.
#[allow(
    clippy::cast_possible_truncation,
    reason = "a filtered byte with six fraction bits stays well inside 16 bits"
)]
fn horizontal<const IN: usize, const C: usize>(row: &[u8], spans: &[Span], out: &mut [i16]) {
    let pixels = row.as_chunks::<IN>().0;
    for (filtered, span) in out.as_chunks_mut::<4>().0.iter_mut().zip(spans) {
        let mut sums = [1_i32 << (WEIGHT_BITS - ROW_BITS - 1); C];
        for (pixel, &weight) in pixels[span.first..][..span.weights.len()]
            .iter()
            .zip(&span.weights)
        {
            for (sum, &value) in sums.iter_mut().zip(pixel) {
                *sum += i32::from(value) * i32::from(weight);
            }
        }
        *filtered = [255 << ROW_BITS; 4];
        for (sample, sum) in filtered.iter_mut().zip(sums) {
            *sample = (sum >> (WEIGHT_BITS - ROW_BITS)) as i16;
        }
    }
}

/// Writes the output rows of `vertical` to `out` as RGBA. With four filtered
/// channels the colors are premultiplied, and are kept at or below their alpha.
fn band<const IN: usize, const C: usize>(
    source: &[u8],
    source_width: usize,
    across: &[Span],
    down: &[Span],
    out: &mut [u8],
) {
    let stride = across.len() * 4;
    let taps = down
        .iter()
        .map(|span| span.weights.len())
        .max()
        .unwrap_or(0);
    let mut ring = vec![0_i16; stride * taps];
    let mut sums = vec![0_i32; stride];
    let mut next = 0;
    for (line, span) in out.chunks_exact_mut(stride).zip(down) {
        next = next.max(span.first);
        while next < span.first + span.weights.len() {
            let row = &source[next * source_width * IN..][..source_width * IN];
            let filtered = &mut ring[(next % taps) * stride..][..stride];
            horizontal::<IN, C>(row, across, filtered);
            next += 1;
        }
        sums.fill(1 << (WEIGHT_BITS + ROW_BITS - 1));
        for (row, &weight) in (span.first..).zip(&span.weights) {
            let filtered = &ring[(row % taps) * stride..][..stride];
            for (sum, &sample) in sums.iter_mut().zip(filtered) {
                *sum += i32::from(sample) * i32::from(weight);
            }
        }
        for (byte, &sum) in line.iter_mut().zip(&sums) {
            *byte = (sum >> (WEIGHT_BITS + ROW_BITS))
                .clamp(0, 255)
                .to_le_bytes()[0];
        }
        if C == 4 {
            for pixel in line.as_chunks_mut::<4>().0 {
                let alpha = pixel[3];
                for color in &mut pixel[..3] {
                    *color = (*color).min(alpha);
                }
            }
        }
    }
}

/// Resamples `source` of the size `from` to `to`, in two bands when `banded`.
/// The bytes are the same either way.
fn filter<const IN: usize, const C: usize>(
    source: &[u8],
    from: Size,
    to: Size,
    banded: bool,
) -> Result<Vec<u8>, Error> {
    let across = spans(from.width, to.width);
    let down = spans(from.height, to.height);
    let mut out = allocate(to.width, to.height)?;
    let stride = to.width as usize * 4;
    out.resize(stride * to.height as usize, 0);
    let run = |rows: &[Span], out: &mut [u8]| {
        band::<IN, C>(source, from.width as usize, &across, rows, out);
    };
    if !banded {
        run(&down, &mut out);
        return Ok(out);
    }
    let middle = down.len().div_ceil(2);
    let (upper, lower) = down.split_at(middle);
    let (top, bottom) = out.split_at_mut(middle * stride);
    let spawned = thread::scope(|scope| {
        let spawned = thread::Builder::new()
            .spawn_scoped(scope, || run(lower, bottom))
            .is_ok();
        run(upper, top);
        spawned
    });
    if !spawned {
        run(lower, bottom);
    }
    Ok(out)
}

/// The `from` sized pixels of `source` resampled to the size `to`, as RGBA.
/// `opaque` says that no pixel lets anything through; otherwise the colors are
/// premultiplied.
///
/// # Errors
/// [`Error::OutOfMemory`] when the result cannot be allocated.
pub(super) fn resample(
    source: &[u8],
    channels: Channels,
    from: Size,
    to: Size,
    opaque: bool,
) -> Result<Vec<u8>, Error> {
    let banded = u64::from(from.width) * u64::from(from.height) >= BANDED_PIXELS;
    match channels {
        Channels::Rgb => filter::<3, 3>(source, from, to, banded),
        Channels::Rgba if opaque => filter::<4, 3>(source, from, to, banded),
        Channels::Rgba => filter::<4, 4>(source, from, to, banded),
    }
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
    fn the_weights_of_every_span_sum_to_one() {
        for (input, output) in [(2800, 1440), (4000, 2743), (7, 3), (65_535, 1441), (5, 1)] {
            let spans = spans(input, output);
            assert_eq!(spans.len(), output as usize);
            for span in spans {
                let sum: i32 = span.weights.iter().map(|&weight| i32::from(weight)).sum();
                assert_eq!(sum, ONE, "{input} to {output}");
                assert!(span.first + span.weights.len() <= input as usize);
            }
        }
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
    fn two_bands_give_the_bytes_of_one() {
        let source = noise(211 * 307 * 4);
        for to in [size(100, 145), size(141, 1), size(60, 87)] {
            assert_eq!(
                filter::<4, 4>(&source, size(211, 307), to, true).unwrap(),
                filter::<4, 4>(&source, size(211, 307), to, false).unwrap(),
                "{to:?}"
            );
        }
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
    fn a_window_cut_off_by_an_edge_is_renormalised() {
        // The first of four pixels made from eight reaches the five pixels
        // whose distances to its center, in output pixels, are 1/4, 1/4, 3/4,
        // 5/4 and 7/4.
        let first = &spans(8, 4)[0];
        let ideal = [0.25, 0.25, 0.75, 1.25, 1.75].map(kernel);
        let sum: f64 = ideal.iter().sum();
        assert_eq!((first.first, first.weights.len()), (0, 5));
        for (&weight, ideal) in first.weights.iter().zip(ideal) {
            let expected = ideal / sum * f64::from(ONE);
            assert!((f64::from(weight) - expected).abs() <= 1.0, "{weight}");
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
