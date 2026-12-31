//! Which uniform black or white border of a reader page is cropped away.

use image::{Pixel as _, Rgba};

const FILLED_RATIO_DENOMINATOR: usize = 800;
const FILLED_RATIO_ROUNDING: usize = FILLED_RATIO_DENOMINATOR / 2;
// 75% and 25% of 255, truncated.
const BLACK_THRESHOLD: u8 = 191;
const WHITE_THRESHOLD: u8 = 63;

/// The content rectangle `[left, top, right, bottom]`, in pixels, of an RGBA
/// image whose uniform black or white border is cropped away.
///
/// `None` keeps the whole image: it has no border to remove, one side is at
/// least twice the other (so no pixel is read), the rectangle would not keep
/// more than three quarters of each side, or `rgba` does not hold `width` x
/// `height` pixels.
#[must_use]
pub fn content_rect(rgba: &[u8], width: u32, height: u32) -> Option<[u32; 4]> {
    if width == 0 || height == 0 || width.max(height) / width.min(height) >= 2 {
        return None;
    }
    let length = (width as usize)
        .checked_mul(height as usize)?
        .checked_mul(4)?;
    detect(rgba.get(..length)?, width, height).filter(|rect| accepted(*rect, width, height))
}

#[allow(
    clippy::cast_precision_loss,
    reason = "the threshold is computed in `f32`"
)]
fn accepted(rect: [u32; 4], width: u32, height: u32) -> bool {
    let [left, top, right, bottom] = rect;
    rect != [0, 0, width, height]
        && right.saturating_sub(left) as f32 > width as f32 * 0.75
        && bottom.saturating_sub(top) as f32 > height as f32 * 0.75
}

/// The rectangle left after the border lines of each side, or `None` when one
/// of them takes a quarter of the image, which is more than may be cropped.
/// `pixels` holds exactly `width` x `height` RGBA pixels, both sides non-zero.
/// A side without a clear border keeps the image's edge.
fn detect(pixels: &[u8], width: u32, height: u32) -> Option<[u32; 4]> {
    let pixels = pixels.as_chunks::<4>().0;
    let rows = pixels.chunks_exact(width as usize).map(<[_]>::iter);
    let top = border_lines(rows.clone(), width)?;
    let bottom = border_lines(rows.rev(), width)?;
    let columns = (0..width as usize).map(|column| pixels[column..].iter().step_by(width as usize));
    let left = border_lines(columns.clone(), height)?;
    let right = border_lines(columns.rev(), height)?;
    Some([left, top, width - right, height - bottom])
}

fn luminance(pixel: [u8; 4]) -> u8 {
    Rgba(pixel).to_luma().0[0]
}

fn is_black(luminance: u8) -> bool {
    luminance < BLACK_THRESHOLD
}

fn is_white(luminance: u8) -> bool {
    luminance > WHITE_THRESHOLD
}

/// How many of the `lines`, starting with the first, belong to a border: zero
/// when the first is not clearly black or white, and `None` for a quarter of all
/// lines or more. Every second pixel of a line is looked at.
fn border_lines<'pixel, L: Iterator<Item = &'pixel [u8; 4]>>(
    mut lines: impl ExactSizeIterator<Item = L>,
    line_length: u32,
) -> Option<u32> {
    let limit = lines.len().div_ceil(4);
    let filled_limit =
        (line_length as usize).saturating_add(FILLED_RATIO_ROUNDING) / FILLED_RATIO_DENOMINATOR;
    let (mut black, mut white) = (0_usize, 0_usize);
    for pixel in lines.next()?.step_by(2) {
        let luminance = luminance(*pixel);
        if is_black(luminance) {
            black += 1;
        } else if is_white(luminance) {
            white += 1;
        }
    }
    // The first line is one of the border's.
    let more = match (black > filled_limit, white > filled_limit) {
        (true, false) => uniform_lines(lines, is_white, filled_limit, limit - 1),
        (false, true) => uniform_lines(lines, is_black, filled_limit, limit - 1),
        _ => return Some(0),
    };
    (more + 1 < limit).then(|| u32::try_from(more + 1).unwrap_or(u32::MAX))
}

/// How many of the first `most` lines come before one with more than `allowed`
/// pixels whose luminance is `content`.
fn uniform_lines<'pixel>(
    lines: impl Iterator<Item = impl Iterator<Item = &'pixel [u8; 4]>>,
    content: impl Fn(u8) -> bool,
    allowed: usize,
    most: usize,
) -> usize {
    let mut count = 0;
    for line in lines.take(most) {
        let filled = line
            .step_by(2)
            .filter(|pixel| content(luminance(**pixel)))
            .nth(allowed);
        if filled.is_some() {
            break;
        }
        count += 1;
    }
    count
}

#[cfg(test)]
mod tests;
