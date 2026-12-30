//! The calls into libwebp, which decodes every WebP image.

use std::ffi::c_int;

use libwebp_sys::{
    VP8StatusCode, WEBP_CSP_MODE, WebPDecode, WebPDecoderConfig, WebPGetFeatures, WebPRGBABuffer,
};
use thiserror::Error;

use super::container::image;

/// The value of `WebPBitstreamFeatures::format` for a lossless image.
const LOSSLESS: c_int = 2;

/// Why libwebp did not decode an image.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
pub enum CodecError {
    /// libwebp could not allocate its working memory.
    #[error("not enough memory to decode the WebP image")]
    OutOfMemory,
    /// The bytes end before the image does.
    #[error("the WebP image is truncated")]
    Truncated,
    /// The bytes are not a WebP image, or a damaged one.
    #[error("the WebP image is damaged")]
    Damaged,
    /// The image is an animation, uses a feature libwebp does not read, or asks
    /// for more memory than its size explains.
    #[error("the WebP image is not a still image libwebp reads")]
    Unsupported,
    /// The pixel buffer does not have the size of the image.
    #[error("the pixel buffer does not fit the WebP image")]
    Buffer,
}

/// What the header of a WebP image states.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Header {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Whether the image has an alpha channel.
    pub alpha: bool,
}

/// The bytes of a decoded pixel.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Layout {
    /// Red, green and blue.
    Rgb,
    /// Red, green, blue and alpha, the colors independent of the alpha.
    Rgba,
}

impl Layout {
    const fn bytes(self) -> usize {
        match self {
            Self::Rgb => 3,
            Self::Rgba => 4,
        }
    }
}

/// Reads the header of the WebP image `data`: a RIFF file, or the image chunks
/// of an animation frame.
///
/// # Errors
/// [`CodecError`] when the header is damaged or cut off.
pub fn header(data: &[u8]) -> Result<Header, CodecError> {
    configured(image(data)).map(|config| stated(&config))
}

/// Decodes the still WebP image `data` into `pixels`, which holds exactly its
/// rows without gaps. The pixels of an image without an alpha channel are
/// opaque. A lossy image is decoded with a second thread when it is wide and a
/// thread can be had.
///
/// # Errors
/// [`CodecError`] when the image cannot be decoded or `pixels` has another
/// size; the pixels are then unspecified.
pub fn decode(data: &[u8], layout: Layout, pixels: &mut [u8]) -> Result<(), CodecError> {
    let data = image(data);
    let mut config = configured(data)?;
    let Header {
        width,
        height,
        alpha,
    } = stated(&config);
    let stride = width as usize * layout.bytes();
    if stride.checked_mul(height as usize) != Some(pixels.len()) {
        return Err(CodecError::Buffer);
    }
    config.output.colorspace = match layout {
        Layout::Rgb => WEBP_CSP_MODE::MODE_RGB,
        Layout::Rgba => WEBP_CSP_MODE::MODE_RGBA,
    };
    config.output.is_external_memory = 1;
    config.output.u.RGBA = WebPRGBABuffer {
        rgba: pixels.as_mut_ptr(),
        stride: c_int::try_from(stride).map_err(|_| CodecError::Buffer)?,
        size: pixels.len(),
    };
    let lossless = config.input.format == LOSSLESS;
    let mut run = |threads| {
        config.options.use_threads = threads;
        #[allow(unsafe_code, reason = "decodes through libwebp")]
        // SAFETY: `data` is readable for its length, `config` was initialized by
        // libwebp, and its output is `pixels`, writable for `size` bytes that hold
        // `height` rows of `stride` bytes. libwebp keeps no pointer to either and
        // joins its thread before it returns.
        unsafe {
            WebPDecode(data.as_ptr(), data.len(), &raw mut config)
        }
    };
    let status = match run(1) {
        // libwebp says the same of a thread it cannot start.
        VP8StatusCode::VP8_STATUS_OUT_OF_MEMORY => run(0),
        status => status,
    };
    checked(status)?;
    // A lossless image carries alpha values also when its header disowns them.
    if lossless && !alpha && layout == Layout::Rgba {
        for pixel in pixels.as_chunks_mut::<4>().0 {
            pixel[3] = u8::MAX;
        }
    }
    Ok(())
}

/// libwebp's default options with the features of `data`.
fn configured(data: &[u8]) -> Result<WebPDecoderConfig, CodecError> {
    let mut config = WebPDecoderConfig::new()
        .ok()
        .ok_or(CodecError::Unsupported)?;
    #[allow(unsafe_code, reason = "reads a header through libwebp")]
    // SAFETY: `data` is readable for its length and `input` is writable.
    let status = unsafe { WebPGetFeatures(data.as_ptr(), data.len(), &raw mut config.input) };
    checked(status)?;
    Ok(config)
}

fn stated(config: &WebPDecoderConfig) -> Header {
    // libwebp states sides of 1 to 16383, or to 16777216 for a canvas.
    Header {
        width: config.input.width.unsigned_abs(),
        height: config.input.height.unsigned_abs(),
        alpha: config.input.has_alpha != 0,
    }
}

const fn checked(status: VP8StatusCode) -> Result<(), CodecError> {
    match status {
        VP8StatusCode::VP8_STATUS_OK => Ok(()),
        VP8StatusCode::VP8_STATUS_OUT_OF_MEMORY => Err(CodecError::OutOfMemory),
        VP8StatusCode::VP8_STATUS_SUSPENDED | VP8StatusCode::VP8_STATUS_NOT_ENOUGH_DATA => {
            Err(CodecError::Truncated)
        }
        VP8StatusCode::VP8_STATUS_UNSUPPORTED_FEATURE => Err(CodecError::Unsupported),
        VP8StatusCode::VP8_STATUS_INVALID_PARAM
        | VP8StatusCode::VP8_STATUS_BITSTREAM_ERROR
        | VP8StatusCode::VP8_STATUS_USER_ABORT => Err(CodecError::Damaged),
    }
}

#[cfg(test)]
mod tests;
