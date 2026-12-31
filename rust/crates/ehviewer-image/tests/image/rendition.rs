//! The two renditions of a page: what each holds and how the reading one
//! compares with the full one.

use std::sync::Arc;

use ehviewer_domain::reader_navigation::Mode;
use ehviewer_image::decode::{
    DecodeOptions, Decoder, Error, PlatformDecoder, PlatformImage, PlatformRequest, Rendition,
    StandardDecoder, View,
};
use ehviewer_image::picture::{Alpha, Content, Image, Residency, Size};
use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngEncoder;
use image::codecs::webp::WebPEncoder;
use image::imageops::FilterType;
use image::metadata::Orientation;
use image::{DynamicImage, ExtendedColorType, ImageEncoder, RgbImage, RgbaImage};

use crate::fixtures::{bytes, options};

const fn size(width: u32, height: u32) -> Size {
    Size { width, height }
}

fn size_of(content: &Content) -> Size {
    size(content.width, content.height)
}

/// A continuous column `width` pixels wide.
fn column(width: u32) -> View {
    View {
        viewport: Some(size(width, width * 2)),
        mode: Mode::Webtoon,
        scale_type: 1,
        landscape_zoom: false,
    }
}

/// A decoder that fills a target box of 100 for a column of that width.
fn decoder(crop_border: bool) -> StandardDecoder {
    let decoder = StandardDecoder::new(DecodeOptions {
        target_edge: 100,
        crop_border,
        ..options()
    });
    decoder.set_view(column(100));
    decoder
}

fn decode(decoder: &StandardDecoder, file: &[u8], rendition: Rendition) -> Content {
    decoder.decode(file.to_vec(), rendition).unwrap()
}

/// Colors that differ from pixel to pixel and are never black or white all
/// along a line.
fn textured(width: u32, height: u32) -> RgbImage {
    RgbImage::from_fn(width, height, |x, y| {
        let mixed = (x * 37 + y * 91 + x * y * 13) % 151;
        let level = |offset: u32| u8::try_from(40 + (mixed + offset) % 170).unwrap();
        image::Rgb([level(0), level(60), level(120)])
    })
}

fn encoded(encoder: impl ImageEncoder, image: &RgbImage) {
    encoder
        .write_image(
            image,
            image.width(),
            image.height(),
            ExtendedColorType::Rgb8,
        )
        .unwrap();
}

fn png(image: &RgbImage) -> Vec<u8> {
    let mut file = Vec::new();
    encoded(PngEncoder::new(&mut file), image);
    file
}

/// Exif data that asks for a quarter turn.
const QUARTER_TURN: [u8; 26] = *b"MM\0*\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0";

fn turned_jpeg(image: &RgbImage) -> Vec<u8> {
    let mut file = Vec::new();
    let mut encoder = JpegEncoder::new_with_quality(&mut file, 92);
    encoder.set_exif_metadata(QUARTER_TURN.to_vec()).unwrap();
    encoded(encoder, image);
    file
}

fn turned_webp(image: &RgbImage) -> Vec<u8> {
    let mut file = Vec::new();
    let mut encoder = WebPEncoder::new_lossless(&mut file);
    encoder.set_exif_metadata(QUARTER_TURN.to_vec()).unwrap();
    encoded(encoder, image);
    file
}

/// What the codec library reads from `file`, turned by `orientation` and shrunk
/// to the rounded mean of each block of `sample` pixels a side.
fn shrunk(file: &[u8], orientation: Orientation, sample: u32) -> RgbaImage {
    let mut image = image::load_from_memory(file).unwrap();
    image.apply_orientation(orientation);
    let image = image.into_rgba8();
    RgbaImage::from_fn(
        image.width().div_ceil(sample),
        image.height().div_ceil(sample),
        |x, y| {
            let mut sums = [0_u32; 4];
            let mut count = 0;
            for row in y * sample..((y + 1) * sample).min(image.height()) {
                for column in x * sample..((x + 1) * sample).min(image.width()) {
                    for (sum, &value) in sums.iter_mut().zip(&image.get_pixel(column, row).0) {
                        *sum += u32::from(value);
                    }
                    count += 1;
                }
            }
            image::Rgba(sums.map(|sum| u8::try_from((sum + count / 2) / count).unwrap()))
        },
    )
}

#[test]
fn the_reading_rendition_is_the_full_page_resampled_to_what_is_drawn() {
    let file = png(&textured(300, 400));
    let decoder = StandardDecoder::new(DecodeOptions {
        target_edge: 100,
        hardware_threshold: 140,
        ..options()
    });
    decoder.set_view(column(100));
    let full = decode(&decoder, &file, Rendition::Full);
    assert_eq!(
        (size_of(&full), full.layout),
        (size(150, 200), size(150, 200))
    );
    assert_eq!(full.residency, Residency::Software);
    let reading = decode(&decoder, &file, Rendition::Reading);
    assert_eq!(
        (size_of(&reading), reading.layout),
        (size(100, 133), size(150, 200))
    );
    assert_eq!(reading.allocation_size(), 100 * 133 * 4);
    // The smaller rendition fits a texture the full one does not.
    assert_eq!(reading.residency, Residency::Hardware);
    let image = Image::new(reading);
    assert!(image.sharper());
    assert_eq!(
        (image.size(), image.layout()),
        (size(100, 133), size(150, 200))
    );
    assert!(!Image::new(full).sharper());
}

#[test]
fn a_view_counts_from_the_decode_that_follows_it() {
    let file = png(&textured(300, 400));
    let decoder = StandardDecoder::new(DecodeOptions {
        target_edge: 100,
        ..options()
    });
    let full = decode(&decoder, &file, Rendition::Full);
    assert_eq!(decode(&decoder, &file, Rendition::Reading), full);
    decoder.set_view(column(100));
    assert_eq!(
        size_of(&decode(&decoder, &file, Rendition::Reading)),
        size(100, 133)
    );
    decoder.set_view(column(150));
    assert_eq!(decode(&decoder, &file, Rendition::Reading), full);
}

#[test]
fn the_full_rendition_is_the_shrunk_image_for_every_codec_and_turn() {
    let image = textured(421, 302);
    let mut jpeg = Vec::new();
    encoded(JpegEncoder::new_with_quality(&mut jpeg, 92), &image);
    let files = [
        (jpeg, Orientation::NoTransforms),
        (turned_jpeg(&image), Orientation::Rotate90),
        (png(&image), Orientation::NoTransforms),
        (turned_webp(&image), Orientation::Rotate90),
    ];
    for (file, orientation) in files {
        for sample in [1, 2] {
            let decoder = StandardDecoder::new(DecodeOptions {
                target_edge: 302 / sample,
                ..options()
            });
            let full = decode(&decoder, &file, Rendition::Full);
            let expected = shrunk(&file, orientation, sample);
            assert_eq!(size_of(&full), size(expected.width(), expected.height()));
            assert_eq!(full.frames[0].rgba, expected.into_raw(), "{orientation:?}");
        }
    }
}

#[test]
fn a_page_kept_in_three_channels_reads_as_one_in_four() {
    for (width, height) in [(150, 200), (300, 400), (200, 150)] {
        let image = textured(width, height);
        let mut jpeg = Vec::new();
        encoded(JpegEncoder::new_with_quality(&mut jpeg, 92), &image);
        for (file, orientation) in [
            (png(&image), Orientation::NoTransforms),
            (jpeg, Orientation::NoTransforms),
            (turned_jpeg(&image), Orientation::Rotate90),
            (turned_webp(&image), Orientation::Rotate90),
        ] {
            // The same pixels with an alpha channel, which keeps four bytes a
            // pixel all the way.
            let pixels = shrunk(&file, orientation, 1);
            let mut four = Vec::new();
            PngEncoder::new(&mut four)
                .write_image(
                    &pixels,
                    pixels.width(),
                    pixels.height(),
                    ExtendedColorType::Rgba8,
                )
                .unwrap();
            let three = decode(&decoder(false), &file, Rendition::Reading);
            let four = decode(&decoder(false), &four, Rendition::Reading);
            assert_ne!(size_of(&three), three.layout, "{width}x{height}");
            assert_eq!(
                (size_of(&three), three.layout),
                (size_of(&four), four.layout)
            );
            assert_eq!(three.frames, four.frames, "{orientation:?}");
        }
    }
}

/// A white page of `width` x `height` with four colored quadrants inside
/// margins of `margin` pixels.
fn framed(width: u32, height: u32, margin: u32) -> Vec<u8> {
    png(&RgbImage::from_fn(width, height, |x, y| {
        let inside = x >= margin && x < width - margin && y >= margin && y < height - margin;
        if !inside {
            return image::Rgb([255; 3]);
        }
        let red = if x < width / 2 { 200 } else { 30 };
        let green = if y < height / 2 { 200 } else { 30 };
        image::Rgb([red, green, 90])
    }))
}

#[test]
fn the_reading_rendition_of_a_cropped_page_shows_the_cropped_region() {
    // 600 x 800 is shrunk by four to 150 x 200, and the margins leave
    // 130 x 180, which saves too little.
    let decoder = decoder(true);
    let narrow = framed(600, 800, 40);
    let full = decode(&decoder, &narrow, Rendition::Full);
    assert_eq!(size_of(&full), size(130, 180));
    assert_eq!(decode(&decoder, &narrow, Rendition::Reading), full);

    let file = framed(1400, 1800, 100);
    let full = decode(&decoder, &file, Rendition::Full);
    let reading = decode(&decoder, &file, Rendition::Reading);
    // 175 x 225 shrunk by eight, less margins of 12 or 13 pixels.
    assert_eq!(reading.layout, size_of(&full));
    assert_eq!(reading.width, 100);
    assert_eq!(reading.source, size(1400, 1800));
    for content in [full, reading] {
        let (width, height) = (content.width as usize, content.height as usize);
        for (x, y, red, green) in [
            (2, 2, 200, 200),
            (width - 3, 2, 30, 200),
            (2, height - 3, 200, 30),
            (width - 3, height - 3, 30, 30),
        ] {
            let at = (y * width + x) * 4;
            let pixel = &content.frames[0].rgba[at..at + 4];
            assert!(pixel[0].abs_diff(red) < 12, "{pixel:?}");
            assert!(pixel[1].abs_diff(green) < 12, "{pixel:?}");
        }
    }
}

#[test]
fn a_page_that_is_only_cropped_and_resampled_loses_its_border() {
    // 190 x 260 is too small to shrink.
    let decoder = decoder(true);
    let file = framed(190, 260, 20);
    let reading = decode(&decoder, &file, Rendition::Reading);
    assert_eq!(reading.layout, size(150, 220));
    assert_eq!(size_of(&reading), size(100, 147));
    assert!(reading.frames[0].rgba[0] > 180 && reading.frames[0].rgba[2] < 100);
}

#[test]
fn a_page_with_alpha_keeps_its_colors_premultiplied() {
    let image = RgbaImage::from_fn(150, 200, |x, y| {
        image::Rgba([
            250,
            200,
            150,
            if (x / 7 + y / 9) % 2 == 0 { 255 } else { 60 },
        ])
    });
    let mut file = Vec::new();
    PngEncoder::new(&mut file)
        .write_image(&image, 150, 200, ExtendedColorType::Rgba8)
        .unwrap();
    let reading = decode(&decoder(false), &file, Rendition::Reading);
    assert_eq!(size_of(&reading), size(100, 133));
    let pixels = reading.frames[0].rgba.as_chunks::<4>().0;
    assert!(pixels.iter().any(|pixel| pixel[3] < 100));
    for &[red, green, blue, alpha] in pixels {
        assert!(red.max(green).max(blue) <= alpha);
    }
}

#[test]
fn an_animation_is_never_resampled() {
    let decoder = StandardDecoder::new(DecodeOptions {
        target_edge: 1,
        ..options()
    });
    decoder.set_view(column(1));
    for name in ["animated.gif", "animated.webp"] {
        let reading = decode(&decoder, &bytes(name), Rendition::Reading);
        assert!(reading.is_animated());
        assert_eq!(reading.layout, size_of(&reading));
        assert_eq!(reading, decode(&decoder, &bytes(name), Rendition::Full));
    }
}

#[derive(Debug)]
struct Large;

impl PlatformDecoder for Large {
    fn decode(&self, _request: &PlatformRequest<'_>) -> Result<PlatformImage, Error> {
        Ok(PlatformImage {
            width: 150,
            height: 200,
            source: size(300, 400),
            rgba: vec![128; 150 * 200 * 4],
            alpha: Alpha::Premultiplied,
        })
    }
}

#[test]
fn a_page_of_the_platform_decoder_has_a_reading_rendition() {
    let decoder = decoder(false).with_platform(Arc::new(Large));
    let heic = b"\0\0\0\x18ftypheic\0\0\0\0heicmif1".to_vec();
    let reading = decode(&decoder, &heic, Rendition::Reading);
    assert_eq!(
        (size_of(&reading), reading.layout),
        (size(100, 133), size(150, 200))
    );
    assert!(reading.frames[0].rgba.iter().all(|&byte| byte == 128));
}

/// A halftone of dots five pixels apart, turned by an eighth, whose size grows
/// from left to right.
fn halftone(width: u32, height: u32) -> RgbImage {
    RgbImage::from_fn(width, height, |x, y| {
        let turn = std::f64::consts::TAU / 5.0 * std::f64::consts::FRAC_1_SQRT_2;
        let (x, y) = (f64::from(x), f64::from(y));
        let dots = ((x + y) * turn).cos() + ((x - y) * turn).cos();
        let tone = x / f64::from(width) * 2.0 - 1.0;
        image::Rgb([if dots > tone { 235 } else { 25 }; 3])
    })
}

/// The mean squared difference of the colors of two images of one size.
fn error(left: &RgbaImage, right: &RgbaImage) -> u64 {
    assert_eq!(left.dimensions(), right.dimensions());
    let sum: u64 = left
        .iter()
        .zip(right.iter())
        .map(|(&left, &right)| u64::from(left.abs_diff(right)).pow(2))
        .sum();
    sum / left.len() as u64
}

#[test]
fn a_halftone_read_is_no_worse_than_the_full_page_drawn_at_that_size() {
    let source = halftone(280, 400);
    let decoder = StandardDecoder::new(DecodeOptions {
        target_edge: 200,
        ..options()
    });
    decoder.set_view(column(200));
    let file = png(&source);
    let full = decode(&decoder, &file, Rendition::Full);
    let reading = decode(&decoder, &file, Rendition::Reading);
    let (width, height) = (reading.width, reading.height);
    assert_eq!((width, height), (200, 286));
    let reference = image::imageops::resize(
        &DynamicImage::ImageRgb8(source).into_rgba8(),
        width,
        height,
        FilterType::Lanczos3,
    );
    // The viewer draws an image smaller than its pixels with a bilinear
    // filter, which weighs the four nearest of them.
    let full = RgbaImage::from_raw(full.width, full.height, full.frames[0].rgba.clone()).unwrap();
    #[allow(
        clippy::cast_possible_truncation,
        reason = "a coordinate between zero and one"
    )]
    let along = |index: u32, to: u32, from: u32| {
        let at = (f64::from(index) + 0.5) * f64::from(from) / f64::from(to) - 0.5;
        (at / f64::from(from - 1)).clamp(0.0, 1.0) as f32
    };
    let drawn = RgbaImage::from_fn(width, height, |x, y| {
        image::imageops::sample_bilinear(
            &full,
            along(x, width, full.width()),
            along(y, height, full.height()),
        )
        .unwrap()
    });
    let reading = RgbaImage::from_raw(width, height, reading.frames[0].rgba.clone()).unwrap();
    let (read, shrunk) = (error(&reading, &reference), error(&drawn, &reference));
    assert!(read <= shrunk, "{read} against {shrunk}");
}
