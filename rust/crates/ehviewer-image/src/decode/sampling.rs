//! The pixels of a decoder: their layouts and buffers, and the shrinking of
//! images larger than the screen needs.

use super::Error;

/// What a pixel of decoded bytes holds.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Channels {
    /// The gray level of an opaque image.
    Gray,
    /// Red, green and blue of an opaque image.
    Rgb,
    /// Red, green, blue and alpha.
    Rgba,
}

impl Channels {
    /// The bytes of a pixel.
    pub(super) const fn bytes(self) -> usize {
        match self {
            Self::Gray => 1,
            Self::Rgb => 3,
            Self::Rgba => 4,
        }
    }
}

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

/// An empty buffer with room for `length` values.
pub(super) fn buffer<T>(length: u64) -> Result<Vec<T>, Error> {
    let mut buffer = Vec::new();
    if buffer
        .try_reserve_exact(usize::try_from(length).unwrap_or(usize::MAX))
        .is_err()
    {
        return Err(Error::OutOfMemory);
    }
    Ok(buffer)
}

/// Makes room for `more` further bytes in `buffer`.
pub(super) fn reserve(buffer: &mut Vec<u8>, more: usize) -> Result<(), Error> {
    buffer.try_reserve(more).map_err(|_| Error::OutOfMemory)
}

/// Whether no pixel of the `rgba` ones lets anything through.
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

/// Appends `pixels` to `rgba`; those without an alpha channel are opaque.
pub(super) fn append(pixels: &[u8], channels: Channels, rgba: &mut Vec<[u8; 4]>) {
    match channels {
        Channels::Gray => {
            rgba.extend(pixels.iter().map(|&level| [level, level, level, u8::MAX]));
        }
        Channels::Rgb => {
            let pixels = pixels.as_chunks::<3>().0.iter();
            rgba.extend(pixels.map(|&[red, green, blue]| [red, green, blue, u8::MAX]));
        }
        Channels::Rgba => rgba.extend_from_slice(pixels.as_chunks::<4>().0),
    }
}

/// `pixels` as RGBA; those without an alpha channel are opaque.
pub(super) fn into_rgba(pixels: Vec<u8>, channels: Channels) -> Result<Vec<u8>, Error> {
    if channels == Channels::Rgba {
        return Ok(pixels);
    }
    let mut rgba = buffer((pixels.len() / channels.bytes()) as u64)?;
    append(&pixels, channels, &mut rgba);
    Ok(rgba.into_flattened())
}

/// Appends the image `rows`, whose lines have `width` pixels, to `out` shrunk
/// by `sample` in each direction: a pixel is the rounded mean of a block, which
/// is smaller at the right and the lower edge. `weighted` says that the pixels
/// are RGBA with straight colors, which count as much as their alpha says.
pub(super) fn shrink(
    rows: &[u8],
    channels: Channels,
    width: u32,
    sample: u32,
    weighted: bool,
    out: &mut Vec<u8>,
) {
    let (width, sample) = (width as usize, sample as usize);
    match channels {
        Channels::Gray => shrink_pixels::<1>(rows, width, sample, weighted, out),
        Channels::Rgb => shrink_pixels::<3>(rows, width, sample, weighted, out),
        Channels::Rgba => shrink_pixels::<4>(rows, width, sample, weighted, out),
    }
}

/// [`shrink`] for pixels of `N` bytes.
fn shrink_pixels<const N: usize>(
    rows: &[u8],
    width: usize,
    sample: usize,
    weighted: bool,
    out: &mut Vec<u8>,
) {
    let stride = width * N;
    for rows in rows.chunks(stride * sample) {
        let start = out.len();
        out.resize(start + width.div_ceil(sample) * N, 0);
        let line = out[start..].as_chunks_mut::<N>().0;
        let whole = if weighted || rows.len() < stride * sample {
            0
        } else {
            match sample {
                2 => whole_blocks::<N, 2>(rows, stride, line),
                4 => whole_blocks::<N, 4>(rows, stride, line),
                _ => 0,
            }
        };
        for (block, mean) in line.iter_mut().enumerate().skip(whole) {
            let columns = block * sample..((block + 1) * sample).min(width);
            let pixels = rows
                .chunks_exact(stride)
                .flat_map(|row| &row.as_chunks::<N>().0[columns.clone()]);
            *mean = if weighted {
                weighted_mean(pixels)
            } else {
                plain_mean(pixels)
            };
        }
    }
}

/// Fills `line` with the means of the whole `S` x `S` blocks of `S` rows, and
/// says how many those are. `S` is 2 or 4, so that a sum fits 16 bits and the
/// compiler unrolls a block.
fn whole_blocks<const N: usize, const S: usize>(
    rows: &[u8],
    stride: usize,
    line: &mut [[u8; N]],
) -> usize {
    let rows: [&[[[u8; N]; S]]; S] = std::array::from_fn(|row| {
        let row = &rows[row * stride..][..stride];
        row.as_chunks::<N>().0.as_chunks::<S>().0
    });
    let shift = 2 * S.trailing_zeros();
    for (block, mean) in line.iter_mut().take(rows[0].len()).enumerate() {
        let mut sums = [0_u16; N];
        for row in rows {
            for pixel in &row[block] {
                for (sum, byte) in sums.iter_mut().zip(pixel) {
                    *sum += u16::from(*byte);
                }
            }
        }
        *mean = sums.map(|sum| ((sum + (1 << (shift - 1))) >> shift).to_le_bytes()[0]);
    }
    rows[0].len()
}

/// The rounded mean of each byte of `pixels`.
fn plain_mean<'pixel, const N: usize>(pixels: impl Iterator<Item = &'pixel [u8; N]>) -> [u8; N] {
    let mut sums = [0_u64; N];
    let mut count = 0;
    for pixel in pixels {
        for (sum, byte) in sums.iter_mut().zip(pixel) {
            *sum += u64::from(*byte);
        }
        count += 1;
    }
    sums.map(|sum| rounded(sum, count))
}

/// The mean of straight `pixels`, whose last byte is the alpha and the weight
/// of the others. Pixels that show nothing make a clear black one.
fn weighted_mean<'pixel, const N: usize>(pixels: impl Iterator<Item = &'pixel [u8; N]>) -> [u8; N] {
    let mut sums = [0_u64; N];
    let (mut total, mut count) = (0, 0);
    for pixel in pixels {
        let weight = u64::from(pixel[N - 1]);
        for (sum, byte) in sums.iter_mut().zip(pixel) {
            *sum += u64::from(*byte) * weight;
        }
        total += weight;
        count += 1;
    }
    let mut mean = sums.map(|sum| rounded(sum, total.max(1)));
    mean[N - 1] = rounded(total, count);
    mean
}

/// The mean `sum` over `count` of bytes, rounded to the nearest whole number.
fn rounded(sum: u64, count: u64) -> u8 {
    u8::try_from((sum + count / 2) / count).unwrap_or(u8::MAX)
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
    fn pixels_without_an_alpha_channel_become_opaque_ones() {
        for (channels, pixels, rgba) in [
            (Channels::Gray, vec![7, 9], vec![7, 7, 7, 255, 9, 9, 9, 255]),
            (Channels::Rgb, vec![1, 2, 3], vec![1, 2, 3, 255]),
            (Channels::Rgba, vec![1, 2, 3, 4], vec![1, 2, 3, 4]),
        ] {
            assert_eq!(pixels.len() % channels.bytes(), 0);
            assert_eq!(into_rgba(pixels.clone(), channels).unwrap(), rgba);
            let mut appended = vec![[5; 4]];
            append(&pixels, channels, &mut appended);
            assert_eq!(appended.as_flattened()[4..], rgba);
        }
    }

    /// `width` x `height` pixels of noise, whose alpha is `alpha`, or noise too
    /// without one.
    fn noise(width: u32, height: u32, channels: Channels, alpha: Option<u8>) -> Vec<u8> {
        let mut seed = 0x2545_f491_4f6c_dd1d_u64;
        let mut pixels = Vec::new();
        for _ in 0..width * height {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            let [red, green, blue, random, ..] = seed.to_le_bytes();
            let pixel = [red, green, blue, alpha.unwrap_or(random)];
            pixels.extend_from_slice(&pixel[..channels.bytes()]);
        }
        pixels
    }

    fn shrunk(
        pixels: &[u8],
        channels: Channels,
        width: u32,
        sample: u32,
        weighted: bool,
    ) -> Vec<u8> {
        let mut out = Vec::new();
        shrink(pixels, channels, width, sample, weighted, &mut out);
        out
    }

    /// The pixels of every block of an image, row of blocks after row of blocks.
    fn blocks(
        pixels: &[u8],
        channels: Channels,
        width: u32,
        sample: u32,
    ) -> impl Iterator<Item = Vec<&[u8]>> {
        let pixels: Vec<&[u8]> = pixels.chunks(channels.bytes()).collect();
        let height = u32::try_from(pixels.len()).unwrap() / width;
        (0..height).step_by(sample as usize).flat_map(move |top| {
            let pixels = pixels.clone();
            (0..width).step_by(sample as usize).map(move |left| {
                (top..height.min(top + sample))
                    .flat_map(|y| (left..width.min(left + sample)).map(move |x| y * width + x))
                    .map(|at| pixels[at as usize])
                    .collect()
            })
        })
    }

    const SIZES: [(u32, u32, u32); 7] = [
        (8, 8, 2),
        (7, 5, 2),
        (8, 8, 4),
        (9, 10, 4),
        (17, 19, 8),
        (5, 3, 8),
        (1, 1, 2),
    ];

    #[test]
    fn a_shrunk_pixel_is_the_rounded_mean_of_its_block() {
        for channels in [Channels::Gray, Channels::Rgb, Channels::Rgba] {
            for (width, height, sample) in SIZES {
                let pixels = noise(width, height, channels, None);
                let expected: Vec<u8> = blocks(&pixels, channels, width, sample)
                    .flat_map(|block| {
                        let count = u32::try_from(block.len()).unwrap();
                        (0..channels.bytes()).map(move |byte| {
                            let sum: u32 = block.iter().map(|pixel| u32::from(pixel[byte])).sum();
                            u8::try_from((sum + count / 2) / count).unwrap()
                        })
                    })
                    .collect();
                assert_eq!(
                    shrunk(&pixels, channels, width, sample, false),
                    expected,
                    "{channels:?} {width}x{height} by {sample}"
                );
            }
        }
    }

    #[test]
    fn straight_colors_shrink_to_the_alpha_weighted_mean_of_each_block() {
        for (width, height, sample) in SIZES {
            let pixels = noise(width, height, Channels::Rgba, None);
            let expected: Vec<u8> = blocks(&pixels, Channels::Rgba, width, sample)
                .flat_map(|block| {
                    let count = u32::try_from(block.len()).unwrap();
                    let total: u32 = block.iter().map(|pixel| u32::from(pixel[3])).sum();
                    let color = |byte: usize| {
                        let sum: u32 = block
                            .iter()
                            .map(|pixel| u32::from(pixel[byte]) * u32::from(pixel[3]))
                            .sum();
                        (sum + total / 2) / total
                    };
                    let alpha = (total + count / 2) / count;
                    [color(0), color(1), color(2), alpha].map(|mean| u8::try_from(mean).unwrap())
                })
                .collect();
            assert_eq!(
                shrunk(&pixels, Channels::Rgba, width, sample, true),
                expected,
                "{width}x{height} by {sample}"
            );
        }
    }

    #[test]
    fn opaque_colors_shrink_to_the_same_bytes_with_and_without_weights() {
        for (width, height, sample) in SIZES {
            let rgba = noise(width, height, Channels::Rgba, Some(u8::MAX));
            assert_eq!(
                shrunk(&rgba, Channels::Rgba, width, sample, false),
                shrunk(&rgba, Channels::Rgba, width, sample, true),
                "{width}x{height} by {sample}"
            );
        }
    }

    #[test]
    fn a_block_that_shows_nothing_becomes_clear_black() {
        let clear = [9, 8, 7, 0].repeat(9);
        assert_eq!(
            shrunk(&clear, Channels::Rgba, 3, 2, true),
            vec![0; 2 * 2 * 4]
        );
    }

    #[test]
    fn an_image_is_opaque_when_no_pixel_lets_anything_through() {
        let mut rgba = noise(80, 80, Channels::Rgba, Some(u8::MAX));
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
        assert!(matches!(buffer::<u8>(u64::MAX), Err(Error::OutOfMemory)));
        assert!(matches!(
            buffer::<[u8; 4]>(u64::MAX / 4),
            Err(Error::OutOfMemory)
        ));
        assert_eq!(buffer::<[u8; 4]>(3).unwrap().capacity(), 3);
        let mut held = vec![1];
        assert!(matches!(
            reserve(&mut held, usize::MAX),
            Err(Error::OutOfMemory)
        ));
        reserve(&mut held, 9).unwrap();
        assert!(held.capacity() >= 10);
    }
}
