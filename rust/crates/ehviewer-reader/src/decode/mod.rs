//! Decoding page images into [`Content`].
//!
//! The decoder reads PNG, JPEG, GIF, WebP, BMP, ICO and WBMP. HEIC, HEIF and
//! AVIF go to the [`PlatformDecoder`] the host sets, and fail with
//! [`Error::PlatformRequired`] without one. Images are bounded
//! by [`MAX_DIMENSION`], [`MAX_DECODE_BYTES`] and, for animations,
//! [`MAX_ANIMATION_BYTES`]; larger ones fail with
//! [`Error::TooLarge`] before any pixel buffer is allocated. A still image
//! is shrunk by the power of two that still fills the display's target box,
//! its uniform border is cropped when asked, and
//! [`Residency`] states whether a renderer may
//! keep it in a GPU texture. Animations keep their native size and stay in
//! CPU memory. The colors of every decoded frame are multiplied by its alpha,
//! so a renderer uploads the pixels as they are.

mod animation;
mod error;
mod jpeg;
mod platform;
mod sampling;
mod still;
mod wbmp;

use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use ehviewer_image::gif::{is_gif, rewrite_short_frame_delays};
pub use error::Error;
pub use platform::{PlatformDecoder, PlatformFormat, PlatformImage, PlatformRequest};

use crate::picture::{Alpha, Content, Format, Frame, Residency};

/// The largest width or height of an image, in pixels.
pub const MAX_DIMENSION: u32 = 65_535;

/// The most bytes of RGBA pixels one still image may declare.
pub const MAX_DECODE_BYTES: u64 = 512 * 1024 * 1024;

/// The most bytes all frames of one animation may occupy.
pub const MAX_ANIMATION_BYTES: usize = 256 * 1024 * 1024;

/// First Android release with hardware bitmaps.
const SDK_HARDWARE: u32 = 26;
/// First Android release that crops into hardware buffers.
const SDK_HARDWARE_CROP: u32 = 29;
/// First Android release with the short GIF frame delay behaviour.
const SDK_GIF_SHORT_DELAY: u32 = 28;
/// First Android release without it.
const SDK_GIF_FIXED: u32 = 34;

/// The device facts the decoding decisions read.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Device {
    /// The Android API level.
    pub sdk: u32,
    /// The display width in pixels.
    pub screen_width: u32,
    /// The display height in pixels.
    pub screen_height: u32,
}

/// What decoding decides, as data.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "each switch is an independent device capability or setting"
)]
pub struct DecodeOptions {
    /// The edge of the box a still image has to fill; larger images are
    /// shrunk by the largest power of two that keeps both sides at or above
    /// it.
    pub target_edge: u32,
    /// The longest side, in pixels, up to which an image may be
    /// [`Hardware`](crate::picture::Residency::Hardware) resident.
    pub hardware_threshold: u32,
    /// Whether the device has hardware bitmaps.
    pub hardware_supported: bool,
    /// Whether the device copies cropped regions into hardware buffers.
    pub hardware_crop_supported: bool,
    /// Whether a uniform black or white border is cropped away.
    pub crop_border: bool,
    /// Whether the short frame delays of GIFs are rewritten first.
    pub gif_delay_workaround: bool,
}

impl DecodeOptions {
    /// The options of `device`: the target box is four thirds of the shorter
    /// display side, hardware bitmaps need API 26 (cropped ones API 29), and
    /// API 28 up to 33 rewrites short GIF delays.
    #[must_use]
    pub fn for_device(device: Device, hardware_threshold: u32, crop_border: bool) -> Self {
        Self {
            target_edge: device.screen_width.min(device.screen_height) * 4 / 3,
            hardware_threshold,
            hardware_supported: device.sdk >= SDK_HARDWARE,
            hardware_crop_supported: device.sdk >= SDK_HARDWARE_CROP,
            crop_border,
            gif_delay_workaround: (SDK_GIF_SHORT_DELAY..SDK_GIF_FIXED).contains(&device.sdk),
        }
    }
}

/// Turns the bytes of a page into decoded content.
pub trait Decoder: fmt::Debug + Send + Sync {
    /// Decodes `source`.
    ///
    /// # Errors
    /// [`Error`] when the bytes are not a supported image or exceed the limits.
    fn decode(&self, source: Vec<u8>) -> Result<Content, Error>;

    /// Sets whether the next decodes crop a uniform border. A decoder
    /// without the option ignores it.
    fn set_crop_border(&self, _crop: bool) {}
}

/// The decoder of the application: [`decode_with`] with its options and the
/// platform decoder of the host, if it has one. The border crop can change
/// while pages decode ([`Decoder::set_crop_border`]); every other option is
/// fixed.
#[derive(Debug)]
pub struct StandardDecoder {
    options: DecodeOptions,
    crop_border: AtomicBool,
    platform: Option<Arc<dyn PlatformDecoder>>,
}

impl Clone for StandardDecoder {
    fn clone(&self) -> Self {
        Self {
            options: self.options,
            crop_border: AtomicBool::new(self.crop_border.load(Ordering::Acquire)),
            platform: self.platform.clone(),
        }
    }
}

impl StandardDecoder {
    /// A decoder with `options` and no platform decoder.
    #[must_use]
    pub const fn new(options: DecodeOptions) -> Self {
        Self {
            options,
            crop_border: AtomicBool::new(options.crop_border),
            platform: None,
        }
    }

    /// This decoder with `platform` reading the formats [`PlatformFormat`]
    /// names.
    #[must_use]
    pub fn with_platform(mut self, platform: Arc<dyn PlatformDecoder>) -> Self {
        self.platform = Some(platform);
        self
    }
}

impl Decoder for StandardDecoder {
    fn decode(&self, source: Vec<u8>) -> Result<Content, Error> {
        let options = DecodeOptions {
            crop_border: self.crop_border.load(Ordering::Acquire),
            ..self.options
        };
        decode_with(source, &options, self.platform.as_deref())
    }

    fn set_crop_border(&self, crop: bool) {
        self.crop_border.store(crop, Ordering::Release);
    }
}

/// Decodes one page image without a platform decoder.
///
/// # Errors
/// As [`decode_with`].
pub fn decode(source: Vec<u8>, options: &DecodeOptions) -> Result<Content, Error> {
    decode_with(source, options, None)
}

/// Decodes one page image; `platform` reads HEIC, HEIF and AVIF.
///
/// # Errors
/// [`Error::PlatformRequired`] for AVIF and HEIC without a platform decoder
/// that reads them, [`Error::Unsupported`] for other formats,
/// [`Error::TooLarge`] over the limits, [`Error::Corrupt`] for damaged
/// bytes and [`Error::OutOfMemory`] when a pixel buffer cannot be allocated.
pub fn decode_with(
    mut source: Vec<u8>,
    options: &DecodeOptions,
    platform: Option<&dyn PlatformDecoder>,
) -> Result<Content, Error> {
    if options.gif_delay_workaround && is_gif(&source) {
        let _rewritten = rewrite_short_frame_delays(&mut source);
    }
    let Some((codec, format)) = still::detect(&source) else {
        if let Some(header) = wbmp::header(&source) {
            let (rgba, width, height) = wbmp::decode_rgba(&source, header)?;
            return still::finish(Format::Wbmp, Alpha::Opaque, rgba, width, height, options);
        }
        return match PlatformFormat::detect(&source) {
            Some(format) => platform::decode(format, &source, platform, options),
            None => Err(Error::Unsupported),
        };
    };
    match format {
        Format::WebP if animation::is_animated_webp(&source) => {
            animation::webp(source, MAX_ANIMATION_BYTES)
        }
        Format::Gif => {
            let animation::Gif {
                frames,
                width,
                height,
                plays,
            } = animation::gif(&source, MAX_ANIMATION_BYTES)?;
            match <[Frame; 1]>::try_from(frames) {
                Ok([frame]) => {
                    still::finish(format, Alpha::Straight, frame.rgba, width, height, options)
                }
                Err(mut frames) => {
                    for frame in &mut frames {
                        sampling::premultiply(&mut frame.rgba);
                    }
                    Ok(Content {
                        width,
                        height,
                        format,
                        residency: Residency::Software,
                        frames,
                        plays,
                    })
                }
            }
        }
        _ => {
            let (rgba, width, height, alpha) = still::decode_rgba(&source, codec)?;
            still::finish(format, alpha, rgba, width, height, options)
        }
    }
}
