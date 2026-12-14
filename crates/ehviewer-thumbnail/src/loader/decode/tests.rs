use ehviewer_reader::decode::Device;
use ehviewer_reader::picture::{Alpha, Frame, Residency};

use super::*;
use crate::memory::MemoryBudget;

fn config(sdk: u32) -> Config {
    Config::new(
        Device {
            sdk,
            screen_width: 1080,
            screen_height: 2400,
        },
        MemoryBudget { bytes: 1 << 20 },
    )
}

fn content(format: Format, frames: usize) -> Content {
    Content {
        width: 10,
        height: 5,
        format,
        alpha: Alpha::Straight,
        residency: Residency::Software,
        frames: (0..frames)
            .map(|_| Frame {
                rgba: vec![0; 200],
                duration: std::time::Duration::ZERO,
            })
            .collect(),
        plays: Some(1),
    }
}

#[test]
fn images_load_at_their_original_size_without_frame_delay_rewriting() {
    let options = options(&config(34), &Request::url("u"));
    assert_eq!(options.target_edge, u32::MAX);
    assert!(!options.gif_delay_workaround);
    assert!(!options.crop_border);
}

#[test]
fn an_image_that_allows_hardware_is_hardware_resident_at_any_size() {
    let request = Request::url("u");
    assert_eq!(options(&config(34), &request).hardware_threshold, u32::MAX);
    assert!(options(&config(34), &request).hardware_supported);
}

#[test]
fn a_request_that_disallows_hardware_uses_its_threshold_and_border_switch() {
    let mut request = Request::url("u");
    request.allow_hardware = false;
    request.hardware_threshold = 4096;
    request.crop_border = true;
    let options = options(&config(34), &request);
    assert_eq!(options.hardware_threshold, 4096);
    assert!(options.crop_border);
}

#[test]
fn devices_before_api_26_have_no_hardware_and_allow_rgb565() {
    assert!(!options(&config(25), &Request::url("u")).hardware_supported);
    assert!(config(25).allow_rgb565());
    assert!(!config(26).allow_rgb565());
}

#[test]
fn only_opaque_still_formats_use_16_bits_where_allowed() {
    assert_eq!(
        pixel_format(&content(Format::Jpeg, 1), true),
        PixelFormat::Rgb565
    );
    assert_eq!(
        pixel_format(&content(Format::Wbmp, 1), true),
        PixelFormat::Rgb565
    );
    assert_eq!(
        pixel_format(&content(Format::Png, 1), true),
        PixelFormat::Rgba8888
    );
    assert_eq!(
        pixel_format(&content(Format::Jpeg, 1), false),
        PixelFormat::Rgba8888
    );
    assert_eq!(
        pixel_format(&content(Format::Jpeg, 2), true),
        PixelFormat::Rgba8888
    );
}

#[test]
fn an_entry_counts_its_pixel_bytes() {
    let content = content(Format::Png, 2);
    assert_eq!(entry_size(&content, PixelFormat::Rgba8888), 400);
    assert_eq!(entry_size(&content, PixelFormat::Rgb565), 100);
}
