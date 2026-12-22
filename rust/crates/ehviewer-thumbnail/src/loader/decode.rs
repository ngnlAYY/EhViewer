//! The decoder options of a request.

use ehviewer_reader::decode::{DecodeOptions, Device};

use crate::request::Request;

/// The longest side a cover decoded from a first page keeps.
const FIRST_PAGE_COVER_EDGE: u32 = 512;

/// The options the reader's decoder gets for `request`: the original size (a
/// first-page cover is shrunk), the first frame of an animation, no border
/// crop, and hardware residency at any size where the device has hardware
/// bitmaps.
pub(super) fn options(device: Device, request: &Request) -> DecodeOptions {
    let mut options = DecodeOptions::for_device(device, u32::MAX, false);
    options.target_edge = if request
        .download
        .as_ref()
        .is_some_and(|download| download.first_page)
    {
        FIRST_PAGE_COVER_EDGE
    } else {
        u32::MAX
    };
    options.first_frame_only = true;
    options
}

#[cfg(test)]
mod tests;
