//! WebP frame canvas composition.

use super::Frame;

pub(super) fn clear_rect(canvas: &mut [u8], width: u32, frame: &Frame) {
    for row in frame.y..frame.y + frame.height {
        let start = (row as usize * width as usize + frame.x as usize) * 4;
        canvas[start..start + frame.width as usize * 4].fill(0);
    }
}

pub(super) fn composite(
    canvas: &mut [u8],
    width: u32,
    raster: &[u8],
    frame: &Frame,
    has_previous: bool,
) {
    let row_bytes = frame.width as usize * 4;
    let blend = frame.blend && has_previous;
    for row in 0..frame.height as usize {
        let target = ((row + frame.y as usize) * width as usize + frame.x as usize) * 4;
        let source = row * row_bytes;
        let pixels = raster[source..source + row_bytes].as_chunks::<4>().0;
        let shown = canvas[target..target + row_bytes].as_chunks_mut::<4>().0;
        if blend {
            for (src, dst) in pixels.iter().zip(shown) {
                let through = 256 - u32::from(src[3]);
                let over = premultiplied(*src);
                for (byte, color) in dst.iter_mut().zip(over) {
                    // The sum stays within a byte: the color is at most the
                    // alpha, and the background at most what it lets through.
                    *byte = (u32::from(color) + u32::from(*byte) * through / 256).to_le_bytes()[0];
                }
            }
        } else {
            for (src, dst) in pixels.iter().zip(shown) {
                *dst = premultiplied(*src);
            }
        }
    }
}

/// `pixel` with its colors multiplied by its alpha, rounding down.
fn premultiplied([red, green, blue, alpha]: [u8; 4]) -> [u8; 4] {
    let scale = |color: u8| (u32::from(color) * u32::from(alpha) / 255).to_le_bytes()[0];
    [scale(red), scale(green), scale(blue), alpha]
}
