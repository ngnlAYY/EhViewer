//! The block structure of a GIF file.

use std::ops::Range;

use anyhow::{Result, ensure};

use super::{Area, MAX_FRAMES};

/// The signature and the logical screen descriptor.
pub(super) const HEADER: usize = 13;

/// What happens to a frame's area before the next frame is drawn.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Dispose {
    Keep,
    Background,
    Previous,
}

/// One image of the file with its graphic control extension.
pub(super) struct Frame {
    pub(super) left: u16,
    pub(super) top: u16,
    pub(super) width: u16,
    pub(super) height: u16,
    pub(super) dispose: Dispose,
    pub(super) delay: u16,
    /// The graphic control extension, empty without one.
    control: Range<usize>,
    /// The image from the flags of its descriptor to the end of its data.
    image: Range<usize>,
}

impl Frame {
    pub(super) fn raster_bytes(&self) -> u64 {
        u64::from(self.width) * u64::from(self.height) * 4
    }

    pub(super) fn area(&self, screen_width: u32, screen_height: u32) -> Area {
        let clip = |at: u16, length: u16, screen: u32| {
            let at = u32::from(at).min(screen);
            (at as usize, u32::from(length).min(screen - at) as usize)
        };
        let (left, width) = clip(self.left, self.width, screen_width);
        let (top, height) = clip(self.top, self.height, screen_height);
        Area {
            left,
            top,
            width,
            height,
        }
    }

    /// The most bytes [`Self::standalone`] appends.
    pub(super) fn standalone_bytes(&self, palette: usize) -> usize {
        // The header, the descriptor up to its flags and the trailer.
        HEADER + palette + self.control.len() + 9 + self.image.len() + 1
    }

    /// Appends to `file` a GIF of this frame alone, on a screen of the frame's
    /// size, with the global color table of `data`.
    pub(super) fn standalone(&self, data: &[u8], palette: usize, file: &mut Vec<u8>) {
        let width = self.width.to_le_bytes();
        let height = self.height.to_le_bytes();
        file.extend_from_slice(&data[..6]);
        file.extend(width);
        file.extend(height);
        file.extend_from_slice(&data[10..HEADER + palette]);
        file.extend_from_slice(&data[self.control.clone()]);
        file.extend([0x2c, 0, 0, 0, 0]);
        file.extend(width);
        file.extend(height);
        file.extend_from_slice(&data[self.image.clone()]);
        file.push(0x3b);
    }
}

/// The screen size and the bytes of the global color table.
pub(super) fn screen(data: &[u8]) -> Result<(u32, u32, usize)> {
    ensure!(
        data.len() >= HEADER && (data.starts_with(b"GIF87a") || data.starts_with(b"GIF89a")),
        "the GIF header is invalid"
    );
    let palette = palette_bytes(data[10]);
    ensure!(data.len() >= HEADER + palette, "the GIF palette is cut");
    let side = |at: usize| u32::from(u16::from_le_bytes([data[at], data[at + 1]]));
    Ok((side(6), side(8), palette))
}

fn palette_bytes(flags: u8) -> usize {
    if flags & 0x80 == 0 {
        0
    } else {
        3 << ((flags & 7) + 1)
    }
}

/// Where the sub-blocks starting at `at` end, after their terminator, and
/// whether the data has it.
fn sub_blocks(data: &[u8], mut at: usize) -> (usize, bool) {
    while let Some(&length) = data.get(at) {
        at += 1 + usize::from(length);
        if length == 0 {
            return (at, true);
        }
    }
    (data.len(), false)
}

/// The frames from `at` on, up to the trailer or the first damage. An image
/// whose data is cut is the last frame, for the codec to judge.
pub(super) fn frames(data: &[u8], mut at: usize) -> Vec<Frame> {
    let mut frames = Vec::new();
    let mut control = 0..0;
    let mut dispose = Dispose::Keep;
    let mut delay = 0;
    while frames.len() < MAX_FRAMES {
        match data.get(at) {
            Some(0x21) => {
                let (end, complete) = sub_blocks(data, at + 2);
                if !complete {
                    break;
                }
                if data[at + 1] == 0xf9
                    && let Some(&[4, flags, low, high, ..]) = data.get(at + 2..end)
                {
                    control = at..end;
                    dispose = match (flags >> 2) & 7 {
                        2 => Dispose::Background,
                        3 => Dispose::Previous,
                        _ => Dispose::Keep,
                    };
                    delay = u16::from_le_bytes([low, high]);
                }
                at = end;
            }
            Some(0x2c) => {
                // The separator, four 16-bit sides of the area and the flags.
                let Some(descriptor) = data.get(at..at + 10) else {
                    break;
                };
                let side = |at: usize| u16::from_le_bytes([descriptor[at], descriptor[at + 1]]);
                let flags = descriptor[9];
                // The minimum code size sits between the color table and the data.
                let codes = at + 10 + palette_bytes(flags);
                if codes >= data.len() {
                    break;
                }
                let (end, complete) = sub_blocks(data, codes + 1);
                frames.push(Frame {
                    left: side(1),
                    top: side(3),
                    width: side(5),
                    height: side(7),
                    dispose: std::mem::replace(&mut dispose, Dispose::Keep),
                    delay: std::mem::take(&mut delay),
                    control: std::mem::replace(&mut control, 0..0),
                    image: at + 9..end,
                });
                if !complete {
                    break;
                }
                at = end;
            }
            _ => break,
        }
    }
    frames
}
