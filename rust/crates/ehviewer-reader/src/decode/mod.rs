//! Decoding page images into [`Content`].
//!
//! The decoder reads PNG, JPEG, GIF, WebP, BMP, ICO and WBMP. HEIC, HEIF and
//! AVIF go to the [`PlatformDecoder`] the host sets, and fail with
//! [`Error::PlatformRequired`] without one. Images are bounded by
//! [`MAX_DIMENSION`], [`MAX_DECODE_BYTES`] and, for animations,
//! [`MAX_ANIMATION_BYTES`]; larger ones fail with [`Error::TooLarge`] before
//! the decoder allocates a pixel buffer, or once the platform decoder returns
//! its pixels.
//!
//! A still JPEG or WebP image is turned as its Exif orientation says, and the
//! colors of a still JPEG, PNG or WebP image with an ICC profile become sRGB ones.
//! A still image is shrunk by the power of two that still fills the display's
//! target box, its uniform border is cropped when asked, and
//! [`Residency`](crate::picture::Residency) states whether a renderer may keep
//! it in a GPU texture. That is the [full rendition](Rendition::Full). The
//! [reading rendition](Rendition::Reading) is the full one resampled with
//! Catmull-Rom to what the viewer draws at rest ([`View`]), when the page has
//! enough more pixels than that; its
//! [`layout`](crate::picture::Content::layout) stays the full size. A PNG image
//! without interlacing, and an upright JPEG image that is shrunk or resampled, is
//! decoded row by row: it is only held whole in its own size when that is the size
//! of the result or of what the border crop looks at. From a million pixels on, a
//! second thread processes the rows while the next ones are decoded.
//!
//! Animations keep their native size and stay in CPU memory; see
//! [`KEPT_ANIMATION_BYTES`]. The colors of every decoded frame are multiplied
//! by its alpha, so a renderer uploads the pixels as they are.

mod animation;
mod color;
mod error;
mod jpeg;
mod need;
mod platform;
mod png;
mod resample;
mod sampling;
mod still;
mod stream;
#[cfg(test)]
mod tests;
mod wbmp;
mod webp;

use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use ehviewer_locks::Locked;

pub use error::Error;
pub use need::View;
pub use platform::{PlatformDecoder, PlatformFormat, PlatformImage, PlatformRequest};

use crate::picture::{Alpha, Content, Format, Size};
use still::{Raster, Target};

/// The largest width or height of an image, in pixels.
pub const MAX_DIMENSION: u32 = 65_535;

/// The most bytes of pixels one still image may declare, counted as RGBA or,
/// when that is more, as its format decodes them.
pub const MAX_DECODE_BYTES: u64 = 512 * 1024 * 1024;

/// The most bytes the frames of one animation and what decodes them may
/// occupy.
pub const MAX_ANIMATION_BYTES: usize = 256 * 1024 * 1024;

/// An animation whose frames take more bytes than this decodes them as they
/// are shown, when its [`Playback`](crate::picture::Playback) fits
/// [`MAX_ANIMATION_BYTES`].
pub const KEPT_ANIMATION_BYTES: usize = 32 * 1024 * 1024;

/// First Android release that crops into hardware buffers.
const SDK_HARDWARE_CROP: u32 = 29;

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
pub struct DecodeOptions {
    /// The edge of the box a still image has to fill; larger images are
    /// shrunk by the largest power of two that keeps both sides at or above
    /// it.
    pub target_edge: u32,
    /// The longest side, in pixels, up to which an image may be
    /// [`Hardware`](crate::picture::Residency::Hardware) resident.
    pub hardware_threshold: u32,
    /// Whether the device copies cropped regions into hardware buffers.
    pub hardware_crop_supported: bool,
    /// Whether a uniform black or white border is cropped away.
    pub crop_border: bool,
    /// Whether an animation is read as a still image of its first frame.
    pub first_frame_only: bool,
}

impl DecodeOptions {
    /// The options of `device`: the target box is four thirds of the shorter
    /// display side, cropped hardware bitmaps need API 29, and animations
    /// play.
    #[must_use]
    pub fn for_device(device: Device, hardware_threshold: u32, crop_border: bool) -> Self {
        Self {
            target_edge: device.screen_width.min(device.screen_height) * 4 / 3,
            hardware_threshold,
            hardware_crop_supported: device.sdk >= SDK_HARDWARE_CROP,
            crop_border,
            first_frame_only: false,
        }
    }
}

/// Which of the two images of a page to decode.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Rendition {
    /// What the viewer draws at rest: the full image, or that image resampled
    /// down when this saves a lot.
    Reading,
    /// Every pixel the screen's need keeps, for a zoomed page.
    Full,
}

/// Turns the bytes of a page into decoded content.
pub trait Decoder: fmt::Debug + Send + Sync {
    /// Decodes the `rendition` of `source`.
    ///
    /// # Errors
    /// [`Error`] when the bytes are not a supported image or exceed the limits.
    fn decode(&self, source: Vec<u8>, rendition: Rendition) -> Result<Content, Error>;

    /// Sets how the viewer shows pages, which the next reading renditions are
    /// decoded for. A decoder without reading renditions ignores it.
    fn set_view(&self, _view: View) {}

    /// Sets whether the next decodes crop a uniform border. A decoder
    /// without the option ignores it.
    fn set_crop_border(&self, _crop: bool) {}
}

/// The decoder of the application: its options and the platform decoder of the
/// host, if it has one. The border crop and the view can change while pages
/// decode ([`Decoder::set_crop_border`], [`Decoder::set_view`]); every other
/// option is fixed. Until a view is set the reading rendition is the full one.
#[derive(Debug)]
pub struct StandardDecoder {
    options: DecodeOptions,
    crop_border: AtomicBool,
    view: Mutex<View>,
    platform: Option<Arc<dyn PlatformDecoder>>,
}

impl StandardDecoder {
    /// A decoder with `options` and no platform decoder.
    #[must_use]
    pub fn new(options: DecodeOptions) -> Self {
        Self {
            options,
            crop_border: AtomicBool::new(options.crop_border),
            view: Mutex::new(View::default()),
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
    fn decode(&self, source: Vec<u8>, rendition: Rendition) -> Result<Content, Error> {
        let options = DecodeOptions {
            crop_border: self.crop_border.load(Ordering::Acquire),
            ..self.options
        };
        let reading = match rendition {
            Rendition::Reading => Some(*self.view.locked()),
            Rendition::Full => None,
        };
        decode_image(source, &options, self.platform.as_deref(), reading.as_ref())
    }

    fn set_view(&self, view: View) {
        *self.view.locked() = view;
    }

    fn set_crop_border(&self, crop: bool) {
        self.crop_border.store(crop, Ordering::Release);
    }
}

/// Decodes the [full rendition](Rendition::Full) of one page image;
/// `platform` reads HEIC, HEIF and AVIF.
///
/// # Errors
/// [`Error::PlatformRequired`] for AVIF and HEIC without a platform decoder
/// that reads them, [`Error::Unsupported`] for other formats,
/// [`Error::TooLarge`] over the limits, [`Error::Corrupt`] for damaged
/// bytes and [`Error::OutOfMemory`] when a pixel buffer cannot be allocated.
pub fn decode_with(
    source: Vec<u8>,
    options: &DecodeOptions,
    platform: Option<&dyn PlatformDecoder>,
) -> Result<Content, Error> {
    decode_image(source, options, platform, None)
}

/// Decodes one page image, resampled for the view of `reading` if there is one.
fn decode_image(
    source: Vec<u8>,
    options: &DecodeOptions,
    platform: Option<&dyn PlatformDecoder>,
    reading: Option<&View>,
) -> Result<Content, Error> {
    let target = |format| Target {
        format,
        options,
        reading,
    };
    let Some((codec, format)) = still::detect(&source) else {
        if let Some(header) = wbmp::header(&source) {
            let (rgba, width, height) = wbmp::decode_rgba(&source, header)?;
            let raster = Raster::rgba(rgba, width, height);
            return target(Format::Wbmp).finish(Alpha::Opaque, raster);
        }
        return match PlatformFormat::detect(&source) {
            Some(format) => platform::decode(format, &source, platform, &target(format.into())),
            None => Err(Error::Unsupported),
        };
    };
    let target = target(format);
    match format {
        Format::WebP if animation::is_animated_webp(&source) => {
            if options.first_frame_only {
                let (rgba, Size { width, height }) = animation::webp_first(source)?;
                let raster = Raster::rgba(rgba, width, height);
                return target.finish(Alpha::Premultiplied, raster);
            }
            let animated = animation::webp(source, KEPT_ANIMATION_BYTES, MAX_ANIMATION_BYTES)?;
            Ok(animated.content(format))
        }
        Format::Gif if !options.first_frame_only => {
            let mut animated = animation::gif(source, KEPT_ANIMATION_BYTES, MAX_ANIMATION_BYTES)?;
            if animated.playback.is_none()
                && animated.frames.len() == 1
                && let Some(frame) = animated.frames.pop()
            {
                let raster = Raster::rgba(frame.rgba, animated.width, animated.height);
                return target.finish(Alpha::Straight, raster);
            }
            Ok(animated.content(format))
        }
        _ => still::decode(&source, codec, &target),
    }
}
