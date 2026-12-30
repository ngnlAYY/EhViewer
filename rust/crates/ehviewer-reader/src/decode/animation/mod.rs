//! Animated GIF and WebP. A damaged frame after the first ends the kept frames
//! before it.

use std::sync::Arc;
use std::time::Duration;

use ehviewer_image::gif::{self, Animation as GifAnimation};
use ehviewer_image::webp::{self, AnimationDecoder as WebpAnimation, frame_length};

use super::sampling::buffer;
use super::{Error, MAX_DIMENSION};
use crate::picture::{Content, Format, Forward, Frame, Playback, Residency, Size};

/// The delay a GIF frame shows for when the file says 10 ms or less, as
/// browsers and the platform's image decoders do. A WebP frame of no duration
/// shows for it too.
const SHORT_DELAY_REPLACEMENT: Duration = Duration::from_millis(100);

/// Whether `source` is a WebP file whose extended header sets the animation
/// flag.
pub(super) fn is_animated_webp(source: &[u8]) -> bool {
    source.get(12..16) == Some(b"VP8X") && source.get(20).is_some_and(|flags| flags & 0b10 != 0)
}

pub(super) struct Animated {
    /// All the frames, or the first one with a `playback`.
    pub(super) frames: Vec<Frame>,
    pub(super) playback: Option<Arc<Playback>>,
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) plays: Option<u32>,
}

impl Animated {
    pub(super) fn content(self, format: Format) -> Content {
        let size = Size {
            width: self.width,
            height: self.height,
        };
        Content {
            width: self.width,
            height: self.height,
            layout: size,
            source: size,
            format,
            residency: Residency::Software,
            frames: self.frames,
            playback: self.playback,
            plays: self.plays,
        }
    }
}

struct Indexed<D> {
    width: u32,
    height: u32,
    durations: Vec<Duration>,
    decoder_bytes: u64,
    decoder: D,
    plays: Option<u32>,
    plan: Plan,
}

/// How the frames of an animation are held.
#[derive(Clone, Copy)]
enum Plan {
    /// All of them are kept.
    Keep,
    /// The first is kept and a playback decodes them as they are shown.
    Play,
}

/// The plan for `frames` frames of `canvas` bytes each, decided before the
/// decoder allocates its buffers; `None` when neither fits.
fn plan(canvas: u64, frames: usize, decoder_bytes: u64, keep: u64, limit: u64) -> Option<Plan> {
    let total = canvas.saturating_mul(frames as u64);
    // The first frame is kept beside the decoder.
    let held = decoder_bytes.saturating_add(canvas);
    let playable = frames > 1 && held <= limit;
    if total <= keep || !playable && total <= limit {
        Some(Plan::Keep)
    } else {
        playable.then_some(Plan::Play)
    }
}

/// The frames of a GIF with their delays and its play count. All frames are
/// kept when they take at most `keep` bytes, and up to `limit` bytes when a
/// playback would hold more than that or the image does not move; a playback
/// holds at most `limit` bytes, and no frame is bigger than that.
pub(super) fn gif(source: Vec<u8>, keep: usize, limit: usize) -> Result<Animated, Error> {
    let plays = gif_plays(&source);
    let index = GifAnimation::index(source)?;
    let (width, height) = index.dimensions();
    let limit = limit as u64;
    if index.canvas_bytes() > limit {
        return Err(Error::TooLarge { width, height });
    }
    let durations: Vec<Duration> = index
        .delays()
        .into_iter()
        .map(|hundredths| match hundredths {
            0 | 1 => SHORT_DELAY_REPLACEMENT,
            _ => Duration::from_millis(u64::from(hundredths) * 10),
        })
        .collect();
    let decoder_bytes = index.decoder_bytes(limit);
    let canvas = index.canvas_bytes();
    let Some(plan) = plan(canvas, durations.len(), decoder_bytes, keep as u64, limit) else {
        return Err(Error::TooLarge { width, height });
    };
    let indexed = Indexed {
        width,
        height,
        durations,
        decoder_bytes,
        decoder: index.into_decoder(limit)?,
        plays,
        plan,
    };
    collect(indexed)
}

/// The first frame of an animated WebP as premultiplied RGBA with its size.
pub(super) fn webp_first(source: Vec<u8>) -> Result<(Vec<u8>, Size), Error> {
    let prepared = WebpAnimation::prepare(source)?;
    let info = prepared.info();
    if info.width > MAX_DIMENSION || info.height > MAX_DIMENSION {
        return Err(Error::TooLarge {
            width: info.width,
            height: info.height,
        });
    }
    let mut decoder = prepared.into_decoder()?;
    decoder.advance()?;
    let size = Size {
        width: info.width,
        height: info.height,
    };
    Ok((copy(decoder.canvas(), Duration::ZERO)?.rgba, size))
}

/// An animated WebP with its frames and their durations, within the same
/// bounds as [`gif`].
pub(super) fn webp(source: Vec<u8>, keep: usize, limit: usize) -> Result<Animated, Error> {
    let prepared = WebpAnimation::prepare(source)?;
    let info = prepared.info();
    let limit = limit as u64;
    let too_large = Error::TooLarge {
        width: info.width,
        height: info.height,
    };
    let canvas = frame_length(info.width, info.height)? as u64;
    if info.width > MAX_DIMENSION || info.height > MAX_DIMENSION || canvas > limit {
        return Err(too_large);
    }
    let durations: Vec<Duration> = prepared
        .durations()
        .map(|millis| match millis {
            0 => SHORT_DELAY_REPLACEMENT,
            _ => Duration::from_millis(u64::from(millis)),
        })
        .collect();
    let decoder_bytes = prepared.decoder_bytes();
    let Some(plan) = plan(canvas, durations.len(), decoder_bytes, keep as u64, limit) else {
        return Err(too_large);
    };
    let indexed = Indexed {
        width: info.width,
        height: info.height,
        durations,
        decoder_bytes,
        decoder: prepared.into_decoder()?,
        plays: (info.loop_count != 0).then_some(info.loop_count),
        plan,
    };
    collect(indexed)
}

fn collect<D: Forward + 'static>(indexed: Indexed<D>) -> Result<Animated, Error> {
    let Indexed {
        width,
        height,
        durations,
        decoder_bytes,
        mut decoder,
        plays,
        plan,
    } = indexed;
    let mut frames = Vec::new();
    let mut playback = None;
    match plan {
        Plan::Keep => {
            for duration in durations {
                match decoder.advance() {
                    Ok(()) => frames.push(copy(decoder.canvas(), duration)?),
                    Err(error) if frames.is_empty() => return Err(error),
                    Err(error) => {
                        log::warn!("animation cut at a damaged frame: {error}");
                        break;
                    }
                }
            }
        }
        Plan::Play => {
            decoder.advance()?;
            frames.push(copy(decoder.canvas(), durations[0])?);
            playback = Some(Arc::new(Playback::new(
                durations,
                decoder_bytes,
                Box::new(decoder),
            )));
        }
    }
    Ok(Animated {
        frames,
        playback,
        width,
        height,
        plays,
    })
}

fn copy(canvas: &[u8], duration: Duration) -> Result<Frame, Error> {
    let mut rgba = buffer(canvas.len() as u64)?;
    rgba.extend_from_slice(canvas);
    Ok(Frame { rgba, duration })
}

impl Forward for gif::Decoder {
    fn rewind(&mut self) {
        gif::Decoder::rewind(self);
    }

    fn advance(&mut self) -> Result<(), Error> {
        Ok(gif::Decoder::advance(self)?)
    }

    fn canvas(&self) -> &[u8] {
        gif::Decoder::canvas(self)
    }
}

impl Forward for webp::AnimationDecoder {
    fn rewind(&mut self) {
        webp::AnimationDecoder::rewind(self);
    }

    fn advance(&mut self) -> Result<(), Error> {
        Ok(self.next_frame(|_, _, _| Ok(()))?)
    }

    fn canvas(&self) -> &[u8] {
        webp::AnimationDecoder::canvas(self)
    }
}

/// The play count of a GIF: one without a NETSCAPE loop extension, forever for
/// a zero repeat count, and the repeat count plus the first play otherwise.
fn gif_plays(source: &[u8]) -> Option<u32> {
    // With the introducer of an application extension, so that the name in a
    // comment is not taken for the extension.
    const MARK: &[u8] = b"\x21\xff\x0bNETSCAPE2.0";
    let tail = source
        .windows(MARK.len())
        .position(|window| window == MARK)
        .map_or(&[][..], |at| &source[at + MARK.len()..]);
    match tail {
        [3, 1, 0, 0, ..] => None,
        [3, 1, low, high, ..] => Some(u32::from(u16::from_le_bytes([*low, *high])) + 1),
        _ => Some(1),
    }
}

#[cfg(test)]
mod tests;
