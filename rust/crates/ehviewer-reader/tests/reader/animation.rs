//! Animated pages over the keep budget, hostile GIF headers and orientation.

use std::io::Cursor;
use std::time::Duration;

use ehviewer_reader::decode::{DecodeOptions, Device, Error};
use image::codecs::jpeg::JpegEncoder;
use image::codecs::webp::WebPEncoder;
use image::{ExtendedColorType, ImageEncoder as _};

use crate::decode::{decode, pixel};
use crate::fixtures::{bytes, options};

/// A GIF with a `screen` wide and high screen and a two-color table (red,
/// blue), looping forever, with a frame of one pixel at the left top for each
/// of `colors`.
fn gif(screen: u16, colors: &[u8]) -> Vec<u8> {
    let mut gif = b"GIF89a".to_vec();
    gif.extend(screen.to_le_bytes());
    gif.extend(screen.to_le_bytes());
    gif.extend([0x80, 0, 0, 255, 0, 0, 0, 0, 255]);
    gif.extend(b"\x21\xff\x0bNETSCAPE2.0\x03\x01\0\0\0");
    for &color in colors {
        gif.extend([0x21, 0xf9, 4, 0, 5, 0, 0, 0]);
        gif.extend([0x2c, 0, 0, 0, 0, 1, 0, 1, 0, 0]);
        // Clear, the color, end: three-bit codes.
        gif.extend([2, 2, 0x44 | (color << 3), 0x01, 0]);
    }
    gif.push(0x3b);
    gif
}

/// The fixture's first WebP frame `frames` times on a canvas of
/// `edge` by `edge` pixels.
fn webp(edge: u32, frames: usize) -> Vec<u8> {
    let source = bytes("animated.webp");
    let size = u32::from_le_bytes(source[48..52].try_into().unwrap()) as usize;
    let first = &source[44..52 + size + (size & 1)];
    let mut webp = source[..44].to_vec();
    webp[24..27].copy_from_slice(&(edge - 1).to_le_bytes()[..3]);
    webp[27..30].copy_from_slice(&(edge - 1).to_le_bytes()[..3]);
    for _ in 0..frames {
        webp.extend_from_slice(first);
    }
    let length = u32::try_from(webp.len() - 8).unwrap().to_le_bytes();
    webp[4..8].copy_from_slice(&length);
    webp
}

#[test]
fn a_gif_screen_over_the_limits_is_refused_before_anything_is_allocated() {
    assert!(matches!(
        decode(gif(u16::MAX, &[0, 1]), &options()),
        Err(Error::TooLarge {
            width: 65_535,
            height: 65_535
        })
    ));
}

#[test]
fn a_long_animation_over_the_frame_budget_still_loads() {
    // 70 frames of 1000x1000 pixels are 280 MB when all are kept.
    let content = decode(gif(1000, &[0; 70]), &options()).unwrap();
    assert!(content.is_animated());
    let content = decode(webp(1024, 70), &options()).unwrap();
    assert!(content.is_animated());
}

#[test]
fn short_gif_delays_are_slowed_on_every_android_release() {
    let device = Device {
        sdk: 34,
        screen_width: 1080,
        screen_height: 2400,
    };
    let options = DecodeOptions::for_device(device, 16_384, false);
    let content = decode(bytes("animated.gif"), &options).unwrap();
    let delays: Vec<Duration> = content.frames.iter().map(|f| f.duration).collect();
    assert_eq!(delays, [100, 100, 500].map(Duration::from_millis));
}

/// Exif data, from the TIFF header on, that states `orientation`.
fn exif(orientation: u8) -> Vec<u8> {
    let mut tiff = b"II\x2a\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0".to_vec();
    tiff.extend([orientation, 0, 0, 0, 0, 0, 0, 0]);
    tiff
}

/// Sixteen by eight pixels, the left half red and the right half blue.
fn halves() -> Vec<u8> {
    (0..16 * 8)
        .flat_map(|at| {
            if at % 16 < 8 {
                [255, 0, 0]
            } else {
                [0, 0, 255]
            }
        })
        .collect()
}

#[test]
fn a_jpeg_is_turned_as_its_exif_orientation_says() {
    let mut jpeg = Vec::new();
    JpegEncoder::new_with_quality(&mut jpeg, 100)
        .encode(&halves(), 16, 8, ExtendedColorType::Rgb8)
        .unwrap();
    let data = exif(6);
    let mut segment = vec![0xff, 0xe1];
    segment.extend(u16::try_from(data.len() + 8).unwrap().to_be_bytes());
    segment.extend(b"Exif\0\0");
    segment.extend(data);
    jpeg.splice(2..2, segment);
    let content = decode(jpeg, &options()).unwrap();
    // A quarter turn clockwise: the left half is on top.
    assert_eq!((content.width, content.height), (8, 16));
    assert!(pixel(&content, 4, 2)[0] > 200);
    assert!(pixel(&content, 4, 13)[2] > 200);
}

#[test]
fn a_webp_is_turned_as_its_exif_orientation_says() {
    let mut webp = Cursor::new(Vec::new());
    let mut encoder = WebPEncoder::new_lossless(&mut webp);
    encoder.set_exif_metadata(exif(8)).unwrap();
    encoder
        .write_image(&halves(), 16, 8, ExtendedColorType::Rgb8)
        .unwrap();
    let content = decode(webp.into_inner(), &options()).unwrap();
    // A quarter turn counterclockwise: the left half is at the bottom.
    assert_eq!((content.width, content.height), (8, 16));
    assert_eq!(pixel(&content, 4, 13), [255, 0, 0, 255]);
    assert_eq!(pixel(&content, 4, 2), [0, 0, 255, 255]);
}
