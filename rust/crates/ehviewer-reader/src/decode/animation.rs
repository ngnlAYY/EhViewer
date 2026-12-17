//! Animated GIF and WebP: every frame decoded to RGBA within a byte budget.

use std::io::Cursor;
use std::time::Duration;

use ehviewer_image::webp::{AnimationDecoder as WebpAnimation, frame_length};
use image::AnimationDecoder as _;
use image::codecs::gif::GifDecoder;

use super::Error;
use crate::picture::{Alpha, Content, Format, Frame, Residency};

/// Whether `source` is a WebP file whose extended header sets the animation
/// flag.
pub(super) fn is_animated_webp(source: &[u8]) -> bool {
    source.get(12..16) == Some(b"VP8X") && source.get(20).is_some_and(|flags| flags & 0b10 != 0)
}

/// The decoded frames of a GIF.
pub(super) struct Gif {
    pub(super) frames: Vec<Frame>,
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) plays: Option<u32>,
}

/// The frames of a GIF with their delays and its play count, within `limit`
/// bytes of pixels.
pub(super) fn gif(source: &[u8], limit: usize) -> Result<Gif, Error> {
    let decoder = GifDecoder::new(Cursor::new(source))?;
    let mut frames = Vec::new();
    let (mut width, mut height, mut bytes) = (0, 0, 0_usize);
    for frame in decoder.into_frames() {
        let frame = frame?;
        let (numerator, denominator) = frame.delay().numer_denom_ms();
        let buffer = frame.into_buffer();
        (width, height) = buffer.dimensions();
        let rgba = buffer.into_raw();
        bytes = bytes.saturating_add(rgba.len());
        if bytes > limit {
            return Err(Error::TooLarge { width, height });
        }
        frames.push(Frame {
            rgba,
            duration: Duration::from_millis(u64::from(numerator / denominator.max(1))),
        });
    }
    if frames.is_empty() {
        return Err(Error::Corrupt("the GIF has no frames".to_owned()));
    }
    Ok(Gif {
        frames,
        width,
        height,
        plays: gif_plays(source),
    })
}

/// The play count of a GIF: one without a NETSCAPE loop extension, forever for
/// a zero repeat count, and the repeat count plus the first play otherwise.
fn gif_plays(source: &[u8]) -> Option<u32> {
    const MARK: &[u8] = b"NETSCAPE2.0";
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

/// An animated WebP with premultiplied frames and their durations, within
/// `limit` bytes of pixels.
pub(super) fn webp(source: Vec<u8>, limit: usize) -> Result<Content, Error> {
    let prepared = WebpAnimation::prepare(source)?;
    let info = prepared.info();
    let canvas = frame_length(info.width, info.height)?;
    if canvas.saturating_mul(info.frame_count as usize) > limit {
        return Err(Error::TooLarge {
            width: info.width,
            height: info.height,
        });
    }
    let mut decoder = prepared.into_decoder()?;
    let mut frames = Vec::with_capacity(info.frame_count as usize);
    let mut shown = 0_i32;
    for _ in 0..info.frame_count {
        let (rgba, timestamp) = decoder.next_frame(false, |canvas, _, timestamp| {
            Ok((canvas.to_vec(), timestamp))
        })?;
        let delta = u64::try_from(timestamp - shown).unwrap_or(0);
        shown = timestamp;
        frames.push(Frame {
            rgba,
            duration: Duration::from_millis(delta),
        });
    }
    Ok(Content {
        width: info.width,
        height: info.height,
        format: Format::WebP,
        alpha: Alpha::Premultiplied,
        residency: Residency::Software,
        frames,
        plays: (info.loop_count != 0).then_some(info.loop_count),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const GIF: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test_data/reader/animated.gif"
    ));
    const WEBP: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test_data/reader/animated.webp"
    ));

    #[test]
    fn animations_over_the_byte_limit_are_too_large() {
        // Three 8x8 frames take 768 bytes.
        assert!(gif(GIF, 768).is_ok());
        assert!(matches!(
            gif(GIF, 767),
            Err(Error::TooLarge {
                width: 8,
                height: 8
            })
        ));
        // Six 6x4 frames take 576 bytes.
        assert!(webp(WEBP.to_vec(), 576).is_ok());
        assert!(matches!(
            webp(WEBP.to_vec(), 575),
            Err(Error::TooLarge {
                width: 6,
                height: 4
            })
        ));
    }

    #[test]
    fn a_gif_without_images_has_no_frames() {
        // The header, the logical screen and its two-color table, then the trailer.
        let mut empty = GIF[..19].to_vec();
        empty.push(0x3b);
        assert!(matches!(gif(&empty, usize::MAX), Err(Error::Corrupt(_))));
    }

    #[test]
    fn the_play_count_reads_the_loop_extension() {
        assert_eq!(gif_plays(b"x"), Some(1));
        assert_eq!(gif_plays(b"NETSCAPE2.0\x03\x01"), Some(1));
        assert_eq!(gif_plays(b"NETSCAPE2.0\x03\x01\x00\x00\x00"), None);
        assert_eq!(gif_plays(b"NETSCAPE2.0\x03\x01\x04\x00\x00"), Some(5));
    }

    #[test]
    fn only_a_webp_with_the_animation_flag_is_animated() {
        assert!(is_animated_webp(WEBP));
        assert!(!is_animated_webp(&WEBP[..20]));
        assert!(!is_animated_webp(b"RIFF"));
    }

    #[test]
    fn animated_webp_budget_is_checked_before_canvas_allocation() {
        assert_eq!(&WEBP[12..16], b"VP8X");
        assert_eq!(&WEBP[30..34], b"ANIM");
        assert_eq!(&WEBP[44..48], b"ANMF");
        let anmf_size = u32::from_le_bytes(WEBP[48..52].try_into().unwrap()) as usize;
        let anmf_end = 52 + anmf_size + (anmf_size & 1);
        let first_anmf = &WEBP[44..anmf_end];

        let mut huge = WEBP[..44].to_vec();
        let width_m1 = (4000_u32 - 1).to_le_bytes();
        let height_m1 = (2000_u32 - 1).to_le_bytes();
        huge[24..27].copy_from_slice(&width_m1[..3]);
        huge[27..30].copy_from_slice(&height_m1[..3]);
        for _ in 0..9 {
            huge.extend_from_slice(first_anmf);
        }
        let riff_len = u32::try_from(huge.len() - 8).unwrap().to_le_bytes();
        huge[4..8].copy_from_slice(&riff_len);

        assert!(matches!(
            webp(huge, crate::decode::MAX_ANIMATION_BYTES),
            Err(Error::TooLarge {
                width: 4000,
                height: 2000
            })
        ));
    }
}
