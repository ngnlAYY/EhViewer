//! The platform image decoder behind the reader's HEIC, HEIF and AVIF.
//!
//! [`PlatformImages`] is the reader's [`PlatformDecoder`]: it checks the
//! API level of the format, asks a [`BitmapDecoder`] for pixels and states
//! them as the premultiplied RGBA of an `ARGB_8888` bitmap. On Android the
//! bitmap decoder is `android.graphics.ImageDecoder` (`AndroidImages`).

#[cfg(target_os = "android")]
mod calls;
#[cfg(test)]
mod tests;

use std::fmt;

use ehviewer_reader::decode::{
    Error, PlatformDecoder, PlatformFormat, PlatformImage, PlatformRequest,
};
use ehviewer_reader::picture::{Alpha, Size};

/// Decoded bitmap pixels.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Bitmap {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// The size of the image in the file, before it was shrunk.
    pub source: Size,
    /// Four bytes (red, green, blue, alpha) per pixel, colors multiplied by
    /// alpha, in row-major order.
    pub rgba: Vec<u8>,
}

/// Why a bitmap could not be decoded.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Failure {
    /// The platform rejected the bytes.
    Corrupt(String),
    /// The platform ran out of memory.
    OutOfMemory,
}

/// Decodes an image to a bitmap.
pub trait BitmapDecoder: fmt::Debug + Send + Sync {
    /// Decodes `source`, shrunk by the largest power of two that keeps both
    /// sides at or above `target_edge`.
    ///
    /// # Errors
    /// [`Failure`] when the platform cannot decode the bytes.
    fn decode(&self, source: &[u8], target_edge: u32) -> Result<Bitmap, Failure>;
}

/// The reader's platform decoder over a [`BitmapDecoder`] of a device with
/// API level `sdk`.
#[derive(Clone, Copy, Debug)]
pub struct PlatformImages<D> {
    sdk: u32,
    decoder: D,
}

impl<D: BitmapDecoder> PlatformImages<D> {
    /// The decoder of a device with API level `sdk`.
    #[must_use]
    pub const fn new(sdk: u32, decoder: D) -> Self {
        Self { sdk, decoder }
    }

    /// Whether the device decodes `format`: HEIC and HEIF from API 28, AVIF
    /// from API 31.
    #[must_use]
    pub const fn supports(&self, format: PlatformFormat) -> bool {
        self.sdk >= format.minimum_sdk()
    }
}

impl<D: BitmapDecoder> PlatformDecoder for PlatformImages<D> {
    fn decode(&self, request: &PlatformRequest<'_>) -> Result<PlatformImage, Error> {
        if !self.supports(request.format) {
            return Err(Error::PlatformRequired(request.format));
        }
        match self.decoder.decode(request.source, request.target_edge) {
            Ok(Bitmap {
                width,
                height,
                source,
                rgba,
            }) => Ok(PlatformImage {
                width,
                height,
                source,
                rgba,
                alpha: Alpha::Premultiplied,
            }),
            Err(Failure::Corrupt(message)) => Err(Error::Corrupt(message)),
            Err(Failure::OutOfMemory) => Err(Error::OutOfMemory),
        }
    }
}

/// The platform decoder of an Android device.
#[cfg(target_os = "android")]
pub type AndroidImages = PlatformImages<calls::ImageDecoderCalls>;

/// The platform decoder of the installed runtime on a device with API level
/// `sdk`.
#[cfg(target_os = "android")]
#[must_use]
pub const fn android_images(runtime: &'static crate::runtime::Runtime, sdk: u32) -> AndroidImages {
    PlatformImages::new(sdk, calls::ImageDecoderCalls::new(runtime))
}
