//! Which uniform black or white border of a reader page is cropped away.

use image::{Pixel as _, Rgba};

const FILLED_RATIO_DENOMINATOR: usize = 800;
const FILLED_RATIO_ROUNDING: usize = FILLED_RATIO_DENOMINATOR / 2;
// The 75% threshold after its float-to-u8 conversion.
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
    let rect = detect(rgba.get(..length)?, width, height);
    accepted(rect, width, height).then_some(rect)
}

/// Whether cropping to `rect` removes something and leaves enough.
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

/// The rectangle left after the border lines of each side. `pixels` holds
/// exactly `width` x `height` RGBA pixels, both sides non-zero. A side without
/// a clear border keeps the image's edge.
fn detect(pixels: &[u8], width: u32, height: u32) -> [u32; 4] {
    let rows = pixels
        .chunks_exact(width as usize * 4)
        .map(|row| row.as_chunks::<4>().0.iter());
    let top = border_lines(rows.clone(), width);
    let bottom = border_lines(rows.rev(), width);
    let all = pixels.as_chunks::<4>().0;
    let columns = (0..width as usize).map(|column| all.iter().skip(column).step_by(width as usize));
    let left = border_lines(columns.clone(), height);
    let right = border_lines(columns.rev(), height);
    [left, top, width - right, height - bottom]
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

/// How many lines, starting with the first, belong to a border; zero when the
/// first line is not clearly black or white. Every second pixel of a line is
/// looked at.
fn border_lines<'pixel, L: Iterator<Item = &'pixel [u8; 4]>>(
    mut lines: impl Iterator<Item = L>,
    line_length: u32,
) -> u32 {
    let Some(first_line) = lines.next() else {
        return 0;
    };
    let filled_limit =
        (line_length as usize).saturating_add(FILLED_RATIO_ROUNDING) / FILLED_RATIO_DENOMINATOR;
    let (mut black, mut white) = (0_usize, 0_usize);
    for pixel in first_line.step_by(2) {
        let luminance = luminance(*pixel);
        if is_black(luminance) {
            black += 1;
        } else if is_white(luminance) {
            white += 1;
        }
    }
    let differs_from_border: fn(u8) -> bool = match (black > filled_limit, white > filled_limit) {
        (true, false) => is_white,
        (false, true) => is_black,
        _ => return 0,
    };
    let mut count = 1_u32;
    for line in lines {
        let has_content = line
            .step_by(2)
            .filter(|pixel| differs_from_border(luminance(**pixel)))
            .nth(filled_limit)
            .is_some();
        if has_content {
            break;
        }
        count = count.saturating_add(1);
    }
    count
}

#[cfg(test)]
mod tests;
