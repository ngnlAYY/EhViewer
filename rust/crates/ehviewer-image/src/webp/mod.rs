//! Pure-Rust WebP frame decoding and libwebp-compatible premultiplied animation.
//! The third-party codec only sees bounded static frames, never an animation canvas.

mod compose;
mod container;

use std::io::BufReader;
use std::ops::Range;

use anyhow::{Context as _, Result, ensure};
use ehviewer_codec_limits::AllocationBudget;
use image_webp::WebPDecoder;

use compose::{FrameSource, clear_rect, composite};
use container::index;
#[cfg(test)]
use container::{codec_dimensions, payload_dimensions, validate_payload};
#[cfg(test)]
use std::io::{Read, Seek, SeekFrom};

/// Maximum owned encoded input, including ignored metadata chunks.
pub const MAX_INPUT_BYTES: usize = 64 * 1024 * 1024;
/// Maximum RGBA canvas or frame size (8 megapixels).
pub const MAX_CANVAS_BYTES: usize = 32 * 1024 * 1024;
/// Maximum animation frame/chunk metadata records.
pub const MAX_FRAMES: usize = 100_000;
/// Conservative cumulative third-party decode allocation budget, excluding caller buffers.
pub const MAX_CODEC_BYTES: usize = 64 * 1024 * 1024;

/// Image metadata in the ranges the platform bitmap APIs use.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ImageInfo {
    /// Canvas width in pixels.
    pub width: u32,
    /// Canvas height in pixels.
    pub height: u32,
    /// WebP loop count; zero means infinite.
    pub loop_count: u32,
    /// Frames in one loop.
    pub frame_count: u32,
}

#[derive(Clone, Debug)]
struct Frame {
    x: u32,
    y: u32,
    width: u32,
    height: u32,
    duration: u32,
    blend: bool,
    dispose: bool,
    payload: Range<usize>,
}

/// Validated and indexed WebP container ready to allocate its canvas.
pub struct PreparedAnimation {
    data: Vec<u8>,
    info: ImageInfo,
    frames: Vec<Frame>,
}

impl PreparedAnimation {
    /// Return checked metadata before allocating any pixel canvas.
    #[must_use]
    pub fn info(&self) -> ImageInfo {
        self.info
    }

    /// How long each frame shows, in milliseconds.
    pub fn durations(&self) -> impl Iterator<Item = u32> {
        self.frames.iter().map(|frame| frame.duration)
    }

    /// The bytes a decoder of this animation holds: the input, the canvas and
    /// the raster of the largest frame.
    #[must_use]
    pub fn decoder_bytes(&self) -> u64 {
        let pixels = |width: u32, height: u32| u64::from(width) * u64::from(height) * 4;
        let raster = self
            .frames
            .iter()
            .map(|frame| pixels(frame.width, frame.height))
            .max()
            .unwrap_or(0);
        self.data.len() as u64 + pixels(self.info.width, self.info.height) + raster
    }

    /// Allocate the canvas and enter frame-by-frame decoding.
    ///
    /// # Errors
    /// Rejects canvas sizes that overflow or fail allocation.
    pub fn into_decoder(self) -> Result<AnimationDecoder> {
        let size = frame_length(self.info.width, self.info.height)?;
        let mut canvas = Vec::new();
        canvas
            .try_reserve_exact(size)
            .context("WebP canvas allocation failed")?;
        canvas.resize(size, 0);
        Ok(AnimationDecoder {
            data: self.data,
            info: self.info,
            frames: self.frames,
            canvas,
            raster: Vec::new(),
            next: 0,
            timestamp: 0,
        })
    }
}

impl std::fmt::Debug for AnimationDecoder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AnimationDecoder")
            .field("info", &self.info)
            .field("next", &self.next)
            .finish_non_exhaustive()
    }
}

/// Owning animation, with one premultiplied canvas and one reusable decoded raster.
pub struct AnimationDecoder {
    data: Vec<u8>,
    info: ImageInfo,
    frames: Vec<Frame>,
    canvas: Vec<u8>,
    raster: Vec<u8>,
    next: usize,
    timestamp: i32,
}

impl AnimationDecoder {
    /// Validate RIFF/frame headers and resource bounds before retaining input/canvases.
    ///
    /// # Errors
    /// Rejects malformed containers, mismatched codec dimensions and resource limits.
    pub fn prepare(data: Vec<u8>) -> Result<PreparedAnimation> {
        ensure!(!data.is_empty(), "WebP input is empty");
        ensure!(
            data.len() <= MAX_INPUT_BYTES,
            "WebP input exceeds memory limit"
        );
        let (info, frames) = index(&data)?;
        frame_length(info.width, info.height)?;
        Ok(PreparedAnimation { data, info, frames })
    }

    /// Return checked metadata without decoding a frame.
    #[must_use]
    pub fn info(&self) -> ImageInfo {
        self.info
    }

    /// The canvas: the last frame decoded.
    #[must_use]
    pub fn canvas(&self) -> &[u8] {
        &self.canvas
    }

    /// Goes back before the first frame.
    pub fn rewind(&mut self) {
        // The next decode starts over once the frames are used up.
        self.next = self.frames.len();
    }

    /// Decode the next frame; restart on explicit reset or exhaustion.
    /// Callback failure keeps the consumed frame's state, so a later call continues from it.
    ///
    /// # Errors
    /// Returns codec, memory, timestamp or callback errors.
    pub fn next_frame<R>(
        &mut self,
        reset: bool,
        consume: impl FnOnce(&[u8], ImageInfo, i32) -> Result<R>,
    ) -> Result<R> {
        if reset || self.next == self.frames.len() {
            self.canvas.fill(0);
            self.next = 0;
            self.timestamp = 0;
        }
        let frame = &self.frames[self.next];
        let size = frame_length(frame.width, frame.height)?;
        if self.raster.capacity() < size {
            self.raster
                .try_reserve_exact(size.saturating_sub(self.raster.len()))
                .context("WebP raster allocation failed")?;
        }
        self.raster.resize(size, 0);
        let payload = &self.data[frame.payload.clone()];
        AllocationBudget::new(MAX_CODEC_BYTES).run(|| {
            let source = FrameSource::new(payload, frame.width, frame.height)?;
            let mut decoder = WebPDecoder::new(BufReader::new(source))
                .context("Rust WebP codec rejected frame")?;
            decoder.set_memory_limit(MAX_CODEC_BYTES);
            decoder
                .read_rgba(&mut self.raster[..size])
                .context("Rust WebP frame decode failed")?;
            anyhow::Ok(())
        })?;
        if self.next > 0 && self.frames[self.next - 1].dispose {
            clear_rect(
                &mut self.canvas,
                self.info.width,
                &self.frames[self.next - 1],
            );
        }
        composite(
            &mut self.canvas,
            self.info.width,
            &self.raster,
            frame,
            self.next > 0,
        );
        self.timestamp = self
            .timestamp
            .checked_add(i32::try_from(frame.duration)?)
            .context("WebP timestamp exceeds the i32 range")?;
        self.next += 1;
        ensure!(self.timestamp > 0, "WebP frame timestamp must be positive");
        consume(&self.canvas, self.info, self.timestamp)
    }
}

/// Checked RGBA buffer length with an application-level pixel bound.
///
/// # Errors
/// Rejects zero, arithmetic overflow and oversized dimensions before allocating.
pub fn frame_length(width: u32, height: u32) -> Result<usize> {
    ensure!(width > 0 && height > 0, "WebP dimensions must be positive");
    let bytes = usize::try_from(width)?
        .checked_mul(usize::try_from(height)?)
        .and_then(|size| size.checked_mul(4))
        .context("WebP frame size overflow")?;
    ensure!(
        bytes <= MAX_CANVAS_BYTES,
        "WebP canvas exceeds memory limit"
    );
    Ok(bytes)
}

#[cfg(test)]
mod tests;
