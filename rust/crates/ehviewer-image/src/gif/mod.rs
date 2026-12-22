//! GIF frames decoded one at a time onto one canvas.
//!
//! Indexing reads the block structure only: it yields the screen size, the
//! frame count and the delays without decoding a pixel. The third-party codec
//! sees one frame at a time, as a file of its own, so decoding holds a canvas
//! and a frame's raster however many frames there are.

mod scan;

use std::fmt;
use std::io::Cursor;

use anyhow::{Context as _, Result, ensure};
use image::ImageDecoder as _;
use image::codecs::gif::GifDecoder;

use scan::{Dispose, Frame};

/// The most frames one animation has.
pub const MAX_FRAMES: usize = 100_000;

/// The block structure of a GIF, ready to size and allocate a [`Decoder`].
pub struct Animation {
    data: Vec<u8>,
    /// The bytes of the global color table.
    palette: usize,
    width: u32,
    height: u32,
    frames: Vec<Frame>,
}

impl Animation {
    /// Indexes the frames of `data`. A damaged or cut tail ends the
    /// animation at the frame before it.
    ///
    /// # Errors
    /// Rejects bytes without a GIF header, an empty screen and a file without
    /// a frame.
    pub fn index(data: Vec<u8>) -> Result<Self> {
        let (width, height, palette) = scan::screen(&data)?;
        ensure!(width > 0 && height > 0, "the GIF screen is empty");
        let frames = scan::frames(&data, scan::HEADER + palette);
        ensure!(!frames.is_empty(), "the GIF has no frames");
        Ok(Self {
            data,
            palette,
            width,
            height,
            frames,
        })
    }

    /// The screen size, which is the size of every composed frame.
    #[must_use]
    pub fn dimensions(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// The bytes of one composed frame.
    #[must_use]
    pub fn canvas_bytes(&self) -> u64 {
        u64::from(self.width) * u64::from(self.height) * 4
    }

    /// How long each frame shows, in hundredths of a second, as the file says.
    #[must_use]
    pub fn delays(&self) -> Vec<u16> {
        self.frames.iter().map(|frame| frame.delay).collect()
    }

    /// The bytes a decoder holds: the file, the canvas and the buffers of the
    /// largest frames of at most `frame_limit` bytes.
    #[must_use]
    pub fn decoder_bytes(&self, frame_limit: u64) -> u64 {
        let sizes = self.buffers(frame_limit);
        (self.data.len() as u64)
            .saturating_add(self.canvas_bytes())
            .saturating_add(sizes.raster)
            .saturating_add(sizes.backup)
            .saturating_add(sizes.single)
    }

    fn buffers(&self, frame_limit: u64) -> Buffers {
        let mut sizes = Buffers::default();
        for frame in &self.frames {
            let raster = frame.raster_bytes();
            if raster > frame_limit {
                continue;
            }
            sizes.raster = sizes.raster.max(raster);
            if frame.dispose == Dispose::Previous {
                let area = frame.area(self.width, self.height);
                sizes.backup = sizes.backup.max(area.bytes());
            }
            let single = frame.standalone_bytes(self.palette);
            sizes.single = sizes.single.max(single as u64);
        }
        sizes
    }

    /// Allocates the canvas and the frame buffers. A frame of more than
    /// `frame_limit` bytes of pixels is refused when its turn comes.
    ///
    /// # Errors
    /// Fails when a buffer cannot be allocated.
    pub fn into_decoder(self, frame_limit: u64) -> Result<Decoder> {
        let sizes = self.buffers(frame_limit);
        let mut canvas = reserved(self.canvas_bytes())?;
        canvas.resize(usize::try_from(self.canvas_bytes())?, 0);
        Ok(Decoder {
            canvas,
            raster: reserved(sizes.raster)?,
            backup: reserved(sizes.backup)?,
            single: reserved(sizes.single)?,
            frame_limit,
            next: 0,
            animation: self,
        })
    }
}

#[derive(Default)]
struct Buffers {
    raster: u64,
    backup: u64,
    single: u64,
}

fn reserved(bytes: u64) -> Result<Vec<u8>> {
    let mut buffer = Vec::new();
    buffer
        .try_reserve_exact(usize::try_from(bytes)?)
        .context("GIF buffer allocation failed")?;
    Ok(buffer)
}

/// The part of a frame inside the screen.
#[derive(Clone, Copy)]
struct Area {
    left: usize,
    top: usize,
    width: usize,
    height: usize,
}

impl Area {
    fn bytes(self) -> u64 {
        self.width as u64 * self.height as u64 * 4
    }

    /// Where each row of the area starts in a canvas `screen` pixels wide.
    fn rows(self, screen: usize) -> impl Iterator<Item = usize> {
        (self.top..self.top + self.height).map(move |row| (row * screen + self.left) * 4)
    }
}

/// Composes the frames of an [`Animation`] in order onto its canvas. A pixel
/// is transparent black or opaque, so its colors need no multiplying by alpha.
pub struct Decoder {
    animation: Animation,
    canvas: Vec<u8>,
    raster: Vec<u8>,
    backup: Vec<u8>,
    single: Vec<u8>,
    frame_limit: u64,
    next: usize,
}

impl fmt::Debug for Decoder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Decoder")
            .field("frames", &self.animation.frames.len())
            .field("next", &self.next)
            .finish_non_exhaustive()
    }
}

impl Decoder {
    /// The canvas: the last frame composed.
    #[must_use]
    pub fn canvas(&self) -> &[u8] {
        &self.canvas
    }

    /// Goes back before the first frame.
    pub fn rewind(&mut self) {
        self.next = 0;
    }

    /// Composes the next frame onto the canvas, the first one after the last.
    /// A frame that fails leaves the canvas as it was.
    ///
    /// # Errors
    /// The frame cannot be decoded or is over the frame limit.
    pub fn advance(&mut self) -> Result<()> {
        if self.next == self.animation.frames.len() {
            self.next = 0;
        }
        self.decode_raster()?;
        let (width, height) = self.animation.dimensions();
        if self.next == 0 {
            self.canvas.fill(0);
        } else {
            self.dispose(self.next - 1);
        }
        let frame = &self.animation.frames[self.next];
        let area = frame.area(width, height);
        let row_bytes = area.width * 4;
        if frame.dispose == Dispose::Previous {
            self.backup.clear();
            for start in area.rows(width as usize) {
                self.backup
                    .extend_from_slice(&self.canvas[start..start + row_bytes]);
            }
        }
        let stride = usize::from(frame.width) * 4;
        for (row, start) in area.rows(width as usize).enumerate() {
            let source = &self.raster[row * stride..row * stride + row_bytes];
            let shown = &mut self.canvas[start..start + row_bytes];
            for (pixel, shown) in source
                .as_chunks::<4>()
                .0
                .iter()
                .zip(shown.as_chunks_mut::<4>().0)
            {
                if pixel[3] != 0 {
                    *shown = *pixel;
                }
            }
        }
        self.next += 1;
        Ok(())
    }

    /// Decodes the pixels of the next frame alone.
    fn decode_raster(&mut self) -> Result<()> {
        let frame = &self.animation.frames[self.next];
        let bytes = frame.raster_bytes();
        ensure!(bytes <= self.frame_limit, "a GIF frame is over the limit");
        self.raster.resize(usize::try_from(bytes)?, 0);
        if bytes > 0 {
            self.single.clear();
            frame.standalone(
                &self.animation.data,
                self.animation.palette,
                &mut self.single,
            );
            GifDecoder::new(Cursor::new(self.single.as_slice()))?.read_image(&mut self.raster)?;
        }
        Ok(())
    }

    /// Clears the area of frame `index` as it asks, before the next one.
    fn dispose(&mut self, index: usize) {
        let (width, height) = self.animation.dimensions();
        let frame = &self.animation.frames[index];
        let area = frame.area(width, height);
        let row_bytes = area.width * 4;
        if row_bytes == 0 {
            return;
        }
        let rows = area.rows(width as usize);
        match frame.dispose {
            Dispose::Keep => {}
            Dispose::Background => {
                for start in rows {
                    self.canvas[start..start + row_bytes].fill(0);
                }
            }
            Dispose::Previous => {
                for (start, saved) in rows.zip(self.backup.chunks(row_bytes)) {
                    self.canvas[start..start + row_bytes].copy_from_slice(saved);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
