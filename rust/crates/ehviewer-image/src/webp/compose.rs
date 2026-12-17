//! WebP frame canvas composition and single-frame RIFF source adapter.

use std::io::{self, Read, Seek, SeekFrom};

use anyhow::Result;

use super::Frame;
use super::container::scan_chunks;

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
    for row in 0..frame.height as usize {
        let target = ((row + frame.y as usize) * width as usize + frame.x as usize) * 4;
        let source = row * frame.width as usize * 4;
        for (src, dst) in raster[source..source + frame.width as usize * 4]
            .as_chunks::<4>()
            .0
            .iter()
            .zip(
                canvas[target..target + frame.width as usize * 4]
                    .as_chunks_mut::<4>()
                    .0
                    .iter_mut(),
            )
        {
            let a = u32::from(src[3]);
            for channel in 0..3 {
                let premultiplied = u32::from(src[channel]) * a / 255;
                let background = if frame.blend && has_previous {
                    u32::from(dst[channel]) * (256 - a) / 256
                } else {
                    0
                };
                dst[channel] = u8::try_from(premultiplied + background)
                    .expect("premultiplied channel is bounded");
            }
            let background = if frame.blend && has_previous {
                u32::from(dst[3]) * (256 - a) / 256
            } else {
                0
            };
            dst[3] = u8::try_from(a + background).expect("premultiplied alpha is bounded");
        }
    }
}

pub(super) struct FrameSource<'a> {
    header: [u8; 30],
    payload: &'a [u8],
    position: u64,
}

impl<'a> FrameSource<'a> {
    pub(super) fn new(payload: &'a [u8], width: u32, height: u32) -> Result<Self> {
        let mut header = [0; 30];
        header[..4].copy_from_slice(b"RIFF");
        header[4..8].copy_from_slice(&u32::try_from(22 + payload.len())?.to_le_bytes());
        header[8..16].copy_from_slice(b"WEBPVP8X");
        header[16] = 10;
        let mut has_alpha = false;
        scan_chunks(payload, 0..payload.len(), |tag, _| {
            if matches!(&tag, b"ALPH" | b"VP8L") {
                has_alpha = true;
                return Ok(false);
            }
            Ok(true)
        })?;
        header[20] = if has_alpha { 0x10 } else { 0 };
        header[24..27].copy_from_slice(&(width - 1).to_le_bytes()[..3]);
        header[27..30].copy_from_slice(&(height - 1).to_le_bytes()[..3]);
        Ok(Self {
            header,
            payload,
            position: 0,
        })
    }
}

impl Read for FrameSource<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let position = usize::try_from(self.position).map_err(|_| io::ErrorKind::InvalidInput)?;
        let bytes = if position < self.header.len() {
            &self.header[position..]
        } else {
            self.payload
                .get(position - self.header.len()..)
                .unwrap_or_default()
        };
        let count = buffer.len().min(bytes.len());
        buffer[..count].copy_from_slice(&bytes[..count]);
        self.position += count as u64;
        Ok(count)
    }
}

impl Seek for FrameSource<'_> {
    fn seek(&mut self, from: SeekFrom) -> io::Result<u64> {
        let length = (self.header.len() + self.payload.len()) as u64;
        let next = match from {
            SeekFrom::Start(n) => Some(n),
            SeekFrom::Current(n) => self.position.checked_add_signed(n),
            SeekFrom::End(n) => length.checked_add_signed(n),
        };
        self.position = next
            .filter(|n| *n <= length)
            .ok_or(io::ErrorKind::InvalidInput)?;
        Ok(self.position)
    }
}
