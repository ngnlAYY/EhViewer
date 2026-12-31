//! The decoder options of a request.

use ehviewer_reader::decode::{DecodeOptions, Device};

use crate::request::Request;

/// The box a cover is shrunk to fill when its download may take it from the
/// first page ([`DecodeOptions::target_edge`]).
const FIRST_PAGE_COVER_EDGE: u32 = 512;

/// The options the reader's decoder gets for `request`: the original size,
/// unless the request names a box or its download may take the cover from the
/// first page (`FIRST_PAGE_COVER_EDGE`); the first frame of an animation, no
/// border crop, and hardware residency at any size.
pub(super) fn options(device: Device, request: &Request) -> DecodeOptions {
    let mut options = DecodeOptions::for_device(device, u32::MAX, false);
    options.target_edge = if request
        .download
        .as_ref()
        .is_some_and(|download| download.first_page)
    {
        FIRST_PAGE_COVER_EDGE
    } else {
        request.target_edge.unwrap_or(u32::MAX)
    };
    options.first_frame_only = true;
    options
}

#[cfg(test)]
mod tests;
