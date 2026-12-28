//! Down-sampling of images larger than the screen needs.

use super::Error;
use crate::picture::Alpha;

/// The largest power of two that keeps both sides at or above `target`: the
/// factor by which a decoder may shrink an image whose result only has to
/// fill a `target` x `target` box.
pub(super) fn sample_size(width: u32, height: u32, target: u32) -> u32 {
    let target = target.max(1);
    let factor = |edge: u32| match edge / target {
        0 => 1,
        ratio => 1 << ratio.ilog2(),
    };
    factor(width).min(factor(height))
}

/// An empty buffer with room for a `width` x `height` RGBA image.
pub(super) fn allocate(width: u32, height: u32) -> Result<Vec<u8>, Error> {
    buffer(
        u64::from(width)
            .saturating_mul(u64::from(height))
            .saturating_mul(4),
    )
}

pub(super) fn buffer(bytes: u64) -> Result<Vec<u8>, Error> {
    let mut buffer = Vec::new();
    if buffer
        .try_reserve_exact(usize::try_from(bytes).unwrap_or(usize::MAX))
        .is_err()
    {
        return Err(Error::OutOfMemory);
    }
    Ok(buffer)
}

pub(super) fn is_opaque(rgba: &[u8]) -> bool {
    rgba.chunks(OPAQUE_BLOCK).all(|block| {
        let pixels = block.as_chunks::<4>().0;
        pixels.iter().fold(u8::MAX, |all, pixel| all & pixel[3]) == u8::MAX
    })
}

/// The bytes [`is_opaque`] reads between two looks at what it found.
const OPAQUE_BLOCK: usize = 16 * 1024;

/// Multiplies the colors of the straight `rgba` pixels by their alpha,
/// rounding to the nearest value. Opaque pixels keep their bytes. Every pixel
/// takes the same path, so the loop vectorizes.
pub(super) fn premultiply(rgba: &mut [u8]) {
    for pixel in rgba.as_chunks_mut::<4>().0 {
        let [red, green, blue, alpha] = *pixel;
        // At most (255 * 255 + 127) / 255, which is one byte.
        let scale =
            |color: u8| ((u16::from(color) * u16::from(alpha) + 127) / 255).to_le_bytes()[0];
        *pixel = [scale(red), scale(green), scale(blue), alpha];
    }
}

/// What a pixel of decoded bytes holds.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Channels {
    /// Red, green and blue of an opaque image.
    Rgb,
    /// Red, green, blue and alpha.
    Rgba,
}

/// Shrinks an image of `N` bytes a pixel, RGB or RGBA, by `sample` in each
/// direction to RGBA, averaging each block. Straight colors are weighted by
/// their alpha; premultiplied colors already are, and opaque ones need no
/// weight. RGB pixels are opaque. A block is at most 32768 rows high, so a
/// column sum of weighted bytes fits 32 bits.
pub(super) fn downscale<const N: usize>(
    pixels: &[u8],
    width: u32,
    height: u32,
    sample: u32,
    alpha: Alpha,
) -> Result<(Vec<u8>, u32, u32), Error> {
    let weighted = N == 4 && alpha == Alpha::Straight;
    let (out_width, out_height) = (width.div_ceil(sample), height.div_ceil(sample));
    let mut out = allocate(out_width, out_height)?;
    let stride = width as usize * N;
    let block = sample as usize * N;
    out.resize(out_width as usize * out_height as usize * 4, 0);
    let mut columns = vec![0_u32; stride];
    let blocks = pixels.chunks(stride.saturating_mul(sample as usize).max(1));
    for (line, rows) in out.chunks_exact_mut(out_width as usize * 4).zip(blocks) {
        columns.fill(0);
        for row in rows.chunks_exact(stride) {
            if weighted {
                add_weighted(&mut columns, row);
            } else {
                for (sum, byte) in columns.iter_mut().zip(row) {
                    *sum += u32::from(*byte);
                }
            }
        }
        let lines = (rows.len() / stride) as u64;
        for (mean, columns) in line
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(columns.chunks(block))
        {
            let mut sums = [0_u64; 4];
            for pixel in columns.as_chunks::<N>().0 {
                for (sum, column) in sums.iter_mut().zip(pixel) {
                    *sum += u64::from(*column);
                }
            }
            let count = lines * (columns.len() / N) as u64;
            *mean = if weighted {
                weighted_mean(sums, count)
            } else {
                let mut mean = sums.map(|sum| byte(rounded(sum, count)));
                if N == 3 {
                    mean[3] = u8::MAX;
                }
                mean
            };
        }
    }
    Ok((out, out_width, out_height))
}

/// Adds the straight pixels of `row` to `columns`: each color times its
/// alpha, and the alpha itself.
fn add_weighted(columns: &mut [u32], row: &[u8]) {
    let sums = columns.as_chunks_mut::<4>().0;
    for (sum, &[red, green, blue, alpha]) in sums.iter_mut().zip(row.as_chunks::<4>().0) {
        let weight = u32::from(alpha);
        sum[0] += u32::from(red) * weight;
        sum[1] += u32::from(green) * weight;
        sum[2] += u32::from(blue) * weight;
        sum[3] += weight;
    }
}

/// The pixel of a block of `count` straight pixels, from the sums
/// [`add_weighted`] makes. A block that shows nothing is clear black.
fn weighted_mean([red, green, blue, total]: [u64; 4], count: u64) -> [u8; 4] {
    if total == 0 {
        return [0; 4];
    }
    let color = |sum: u64| byte((sum + total / 2) / total);
    [
        color(red),
        color(green),
        color(blue),
        byte(rounded(total, count)),
    ]
}

fn byte(mean: u64) -> u8 {
    u8::try_from(mean).unwrap_or(u8::MAX)
}

/// `sum` over `count`, rounded to the nearest whole number. A count that is
/// a power of two, as that of every whole block is, divides by a shift.
const fn rounded(sum: u64, count: u64) -> u64 {
    if count.is_power_of_two() {
        (sum + count / 2) >> count.trailing_zeros()
    } else {
        (sum + count / 2) / count
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_size_is_the_largest_power_of_two_that_fills_the_target() {
        assert_eq!(sample_size(100, 100, 200), 1);
        assert_eq!(sample_size(1000, 1000, 100), 8);
        assert_eq!(sample_size(2000, 450, 100), 4);
        assert_eq!(sample_size(64, 64, 0), 64);
    }

    #[test]
    fn straight_colors_are_multiplied_by_their_alpha_and_rounded() {
        let mut rgba = [200, 100, 50, 128, 9, 8, 7, 255, 255, 255, 255, 0];
        premultiply(&mut rgba);
        assert_eq!(rgba, [100, 50, 25, 128, 9, 8, 7, 255, 0, 0, 0, 0]);
    }

    #[test]
    fn downscale_weights_color_by_alpha() {
        let mut rgba = Vec::new();
        for (color, alpha) in [(200, 255), (0, 0), (100, 255), (50, 255)] {
            rgba.extend_from_slice(&[color, color, color, alpha]);
        }
        let (out, width, height) = downscale::<4>(&rgba, 2, 2, 2, Alpha::Straight).unwrap();
        assert_eq!((width, height), (1, 1));
        assert_eq!(out, [117, 117, 117, 191]);
    }

    /// A `width` x `height` image of noise whose alpha is `alpha`, or noise
    /// too without one.
    fn noise(width: u32, height: u32, alpha: Option<u8>) -> Vec<u8> {
        let mut seed = 0x2545_f491_4f6c_dd1d_u64;
        let mut rgba = Vec::new();
        for _ in 0..width * height {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            let [red, green, blue, random, ..] = seed.to_le_bytes();
            rgba.extend_from_slice(&[red, green, blue, alpha.unwrap_or(random)]);
        }
        rgba
    }

    #[test]
    fn opaque_colors_shrink_to_the_same_bytes_with_and_without_weights() {
        for (width, height, sample) in [(8, 8, 2), (7, 5, 2), (9, 10, 4), (5, 3, 8), (1, 1, 2)] {
            let rgba = noise(width, height, Some(u8::MAX));
            assert_eq!(
                downscale::<4>(&rgba, width, height, sample, Alpha::Opaque).unwrap(),
                downscale::<4>(&rgba, width, height, sample, Alpha::Straight).unwrap(),
                "{width}x{height} by {sample}"
            );
        }
    }

    #[test]
    fn rgb_colors_shrink_to_the_bytes_of_opaque_rgba_ones() {
        for (width, height, sample) in [(8, 8, 2), (7, 5, 2), (9, 10, 4), (1, 1, 2)] {
            let rgba = noise(width, height, Some(u8::MAX));
            let rgb: Vec<u8> = rgba
                .as_chunks::<4>()
                .0
                .iter()
                .flat_map(|&[red, green, blue, _]| [red, green, blue])
                .collect();
            assert_eq!(
                downscale::<3>(&rgb, width, height, sample, Alpha::Opaque).unwrap(),
                downscale::<4>(&rgba, width, height, sample, Alpha::Opaque).unwrap(),
                "{width}x{height} by {sample}"
            );
        }
    }

    #[test]
    fn premultiplied_colors_shrink_to_the_rounded_mean_of_each_block() {
        let (width, height, sample) = (7, 5, 2);
        let rgba = noise(width, height, None);
        let (out, out_width, out_height) =
            downscale::<4>(&rgba, width, height, sample, Alpha::Premultiplied).unwrap();
        assert_eq!((out_width, out_height), (4, 3));
        for block_y in 0..out_height {
            for block_x in 0..out_width {
                for channel in 0..4 {
                    let mut sum = 0;
                    let mut count = 0;
                    for y in (block_y * sample)..((block_y + 1) * sample).min(height) {
                        for x in (block_x * sample)..((block_x + 1) * sample).min(width) {
                            sum += u32::from(rgba[((y * width + x) * 4 + channel) as usize]);
                            count += 1;
                        }
                    }
                    assert_eq!(
                        u32::from(out[((block_y * out_width + block_x) * 4 + channel) as usize]),
                        (sum + count / 2) / count
                    );
                }
            }
        }
    }

    #[test]
    fn straight_colors_shrink_to_the_alpha_weighted_mean_of_each_block() {
        let (width, height, sample) = (7, 5, 2);
        let rgba = noise(width, height, None);
        let (out, out_width, out_height) =
            downscale::<4>(&rgba, width, height, sample, Alpha::Straight).unwrap();
        for block_y in 0..out_height {
            for block_x in 0..out_width {
                let mut sums = [0_u32; 4];
                let mut count = 0;
                for y in (block_y * sample)..((block_y + 1) * sample).min(height) {
                    for x in (block_x * sample)..((block_x + 1) * sample).min(width) {
                        let at = ((y * width + x) * 4) as usize;
                        let weight = u32::from(rgba[at + 3]);
                        for channel in 0..3 {
                            sums[channel] += u32::from(rgba[at + channel]) * weight;
                        }
                        sums[3] += weight;
                        count += 1;
                    }
                }
                let total = sums[3];
                let mut mean = sums.map(|sum| (sum + total / 2) / total);
                mean[3] = (total + count / 2) / count;
                let at = ((block_y * out_width + block_x) * 4) as usize;
                let shrunk: [u8; 4] = out[at..at + 4].try_into().unwrap();
                assert_eq!(shrunk.map(u32::from), mean);
            }
        }
    }

    #[test]
    fn an_image_is_opaque_when_no_pixel_lets_anything_through() {
        let mut rgba = noise(80, 80, Some(u8::MAX));
        assert!(is_opaque(&rgba));
        assert!(is_opaque(&[]));
        let last = rgba.len() - 1;
        rgba[last] = 254;
        assert!(!is_opaque(&rgba));
        rgba[last] = u8::MAX;
        rgba[3] = 0;
        assert!(!is_opaque(&rgba));
    }

    #[test]
    fn a_buffer_that_cannot_be_allocated_is_an_out_of_memory_failure() {
        assert!(matches!(
            downscale::<4>(&[], u32::MAX, u32::MAX, 1, Alpha::Straight),
            Err(Error::OutOfMemory)
        ));
        assert!(matches!(
            downscale::<4>(&[], u32::MAX, u32::MAX, 1, Alpha::Opaque),
            Err(Error::OutOfMemory)
        ));
        assert!(matches!(buffer(u64::MAX), Err(Error::OutOfMemory)));
        assert_eq!(allocate(2, 2).unwrap().capacity(), 16);
    }

    #[test]
    fn downscale_averages_premultiplied_colors_as_they_are() {
        let mut rgba = Vec::new();
        for (color, alpha) in [(100, 200), (0, 0), (50, 50), (50, 50)] {
            rgba.extend_from_slice(&[color, color, color, alpha]);
        }
        let (out, width, height) = downscale::<4>(&rgba, 2, 2, 2, Alpha::Premultiplied).unwrap();
        assert_eq!((width, height), (1, 1));
        assert_eq!(out, [50, 50, 50, 75]);
        let (out, ..) = downscale::<4>(&[0; 16], 2, 2, 2, Alpha::Premultiplied).unwrap();
        assert_eq!(out, [0; 4]);
    }

    #[test]
    fn downscale_keeps_fully_transparent_blocks_clear_and_rounds_sizes_up() {
        let rgba = vec![9; 3 * 3 * 4];
        let clear = vec![0; 3 * 3 * 4];
        let (out, width, height) = downscale::<4>(&rgba, 3, 3, 2, Alpha::Straight).unwrap();
        assert_eq!((width, height, out.len()), (2, 2, 16));
        assert_eq!(&out[..4], [9, 9, 9, 9]);
        let (out, ..) = downscale::<4>(&clear, 3, 3, 2, Alpha::Straight).unwrap();
        assert_eq!(out, vec![0; 16]);
    }
}
