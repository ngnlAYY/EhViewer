//! Image fixtures from `test_data/reader` and the options they are read with.

use std::path::PathBuf;

use ehviewer_image::decode::DecodeOptions;

pub fn bytes(name: &str) -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test_data/reader")
        .join(name);
    std::fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

pub fn options() -> DecodeOptions {
    DecodeOptions {
        target_edge: 4096,
        hardware_threshold: 16_384,
        hardware_crop_supported: true,
        crop_border: false,
        first_frame_only: false,
    }
}
