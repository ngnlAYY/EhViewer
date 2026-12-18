//! The decoder options and the pixel format of a request.

use ehviewer_reader::decode::DecodeOptions;
use ehviewer_reader::picture::{Content, Format};

use super::{Config, PixelFormat};
use crate::request::Request;

/// The longest side a cover decoded from a first page keeps.
const FIRST_PAGE_COVER_EDGE: u32 = 512;

/// The options the reader's decoder gets for `request`: the original size,
/// no frame delay rewriting, and the residency and border switches of the
/// request. An image whose request allows hardware is hardware-resident
/// whatever its size where the device has hardware bitmaps; otherwise the
/// request's threshold decides.
pub(super) fn options(config: &Config, request: &Request) -> DecodeOptions {
    let mut options = DecodeOptions::for_device(
        config.device,
        request.hardware_threshold,
        request.crop_border,
    );
    options.target_edge = if request
        .download
        .as_ref()
        .is_some_and(|download| download.first_page)
    {
        FIRST_PAGE_COVER_EDGE
    } else {
        u32::MAX
    };
    options.gif_delay_workaround = false;
    if request.allow_hardware {
        options.hardware_threshold = u32::MAX;
    }
    options
}

/// The pixel format of `content`: 16 bits for a still image of a format
/// without alpha when the loader allows it.
pub(super) fn pixel_format(content: &Content, allow_rgb565: bool) -> PixelFormat {
    let opaque = matches!(content.format, Format::Jpeg | Format::Wbmp);
    if allow_rgb565 && opaque && !content.is_animated() {
        PixelFormat::Rgb565
    } else {
        PixelFormat::Rgba8888
    }
}

/// The bytes `content` occupies in `pixels`.
pub(super) fn entry_size(content: &Content, pixels: PixelFormat) -> u64 {
    match pixels {
        PixelFormat::Rgba8888 => content.allocation_size(),
        PixelFormat::Rgb565 => u64::from(content.width) * u64::from(content.height) * 2,
    }
}

#[cfg(test)]
mod tests;
