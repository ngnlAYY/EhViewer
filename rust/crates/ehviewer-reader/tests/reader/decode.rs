//! Decoding fixtures: formats, limits, residency and options.

use std::io::Write as _;
use std::sync::Arc;
use std::time::Duration;

use ehviewer_reader::decode::{
    DecodeOptions, Decoder, Device, Error, PlatformDecoder, PlatformFormat, PlatformImage,
    PlatformRequest, Rendition, StandardDecoder, decode_with,
};
use ehviewer_reader::picture::{Alpha, Format, Residency, Size};
use flate2::Compression;
use flate2::write::ZlibEncoder;
use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngEncoder;
use image::codecs::webp::WebPEncoder;
use image::{DynamicImage, ExtendedColorType, ImageEncoder, ImageFormat};
use moxcms::ColorProfile;

use crate::fixtures::{bytes, options};

pub fn decode(
    source: Vec<u8>,
    options: &DecodeOptions,
) -> Result<ehviewer_reader::picture::Content, Error> {
    decode_with(source, options, None)
}

pub fn pixel(content: &ehviewer_reader::picture::Content, x: usize, y: usize) -> [u8; 4] {
    let at = (y * content.width as usize + x) * 4;
    content.frames[0].rgba[at..at + 4].try_into().unwrap()
}

#[test]
fn a_png_decodes_to_rgba_pixels_multiplied_by_their_alpha() {
    let content = decode(bytes("page.png"), &options()).unwrap();
    assert_eq!((content.width, content.height), (32, 48));
    assert_eq!(content.format, Format::Png);
    assert_eq!(content.plays, Some(1));
    assert!(!content.is_animated());
    assert_eq!(content.allocation_size(), 32 * 48 * 4);
    assert_eq!(pixel(&content, 0, 0), [200, 30, 30, 255]);
    assert_eq!(pixel(&content, 20, 0), [30, 200, 30, 255]);
    assert_eq!(pixel(&content, 0, 30), [30, 30, 200, 255]);
    assert_eq!(pixel(&content, 31, 47), [110, 110, 20, 128]);
    assert_eq!(content.frames[0].duration, Duration::ZERO);
}

#[test]
fn a_jpeg_bmp_and_static_webp_decode_through_the_same_path() {
    let jpeg = decode(bytes("sample.jpg"), &options()).unwrap();
    assert_eq!(
        (jpeg.format, jpeg.width, jpeg.height),
        (Format::Jpeg, 16, 16)
    );
    assert!(pixel(&jpeg, 0, 0)[0] < 24, "{:?}", pixel(&jpeg, 0, 0));
    let bmp = decode(bytes("sample.bmp"), &options()).unwrap();
    assert_eq!((bmp.format, bmp.width, bmp.height), (Format::Bmp, 6, 4));
    assert_eq!(pixel(&bmp, 1, 2), [40, 120, 90, 255]);
    let webp = decode(bytes("static.webp"), &options()).unwrap();
    assert_eq!((webp.format, webp.width, webp.height), (Format::WebP, 8, 6));
    assert_eq!(pixel(&webp, 0, 0), [0, 0, 78, 100]);
    assert_eq!(pixel(&webp, 3, 2), [90, 80, 200, 255]);
}

/// Noise of `bytes` bytes that is the same on every run.
fn noise(bytes: usize) -> Vec<u8> {
    let mut seed = 0x2545_f491_4f6c_dd1d_u64;
    (0..bytes)
        .map(|_| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed.to_le_bytes()[0]
        })
        .collect()
}

/// A JPEG of noise.
fn jpeg(width: u32, height: u32, color: ExtendedColorType) -> Vec<u8> {
    let pixels = noise((width * height) as usize * usize::from(color.channel_count()));
    let mut file = Vec::new();
    JpegEncoder::new_with_quality(&mut file, 90)
        .write_image(&pixels, width, height, color)
        .unwrap();
    file
}

/// A PNG of noise, and the pixels it is made from.
fn png(width: u32, height: u32, color: ExtendedColorType) -> (Vec<u8>, Vec<u8>) {
    let bytes = usize::from(color.bits_per_pixel()) / 8;
    let pixels = noise((width * height) as usize * bytes);
    let mut file = Vec::new();
    PngEncoder::new(&mut file)
        .write_image(&pixels, width, height, color)
        .unwrap();
    (file, pixels)
}

/// Where the segment `marker` of the JPEG `file` starts.
fn segment(file: &[u8], marker: u8) -> usize {
    let mut at = 2;
    while file[at + 1] != marker {
        at += 2 + usize::from(u16::from_be_bytes([file[at + 2], file[at + 3]]));
    }
    at
}

/// What the codec library alone decodes `file` to.
fn library(file: &[u8]) -> Vec<u8> {
    image::load_from_memory_with_format(file, ImageFormat::Jpeg)
        .unwrap()
        .into_rgba8()
        .into_raw()
}

#[test]
fn a_color_jpeg_decodes_to_the_pixels_of_the_codec_library_with_opaque_alpha() {
    for file in [bytes("sample.jpg"), jpeg(37, 23, ExtendedColorType::Rgb8)] {
        let content = decode(file.clone(), &options()).unwrap();
        assert_eq!(content.format, Format::Jpeg);
        assert_eq!(content.frames[0].rgba, library(&file));
        assert!(
            content.frames[0]
                .rgba
                .chunks(4)
                .all(|pixel| pixel[3] == 255)
        );
    }
}

#[test]
fn a_gray_jpeg_and_one_stored_as_rgb_decode_to_the_pixels_of_the_codec_library() {
    let gray = jpeg(21, 34, ExtendedColorType::L8);
    let content = decode(gray.clone(), &options()).unwrap();
    assert_eq!((content.width, content.height), (21, 34));
    assert_eq!(content.frames[0].rgba, library(&gray));
    let [red, green, blue, alpha] = pixel(&content, 3, 5);
    assert_eq!((red, green, alpha), (blue, blue, 255));

    // A JFIF header would state YCbCr, whatever the components are called.
    let mut rgb = jpeg(16, 16, ExtendedColorType::Rgb8);
    let header = segment(&rgb, 0xE0);
    let end = header + 2 + usize::from(u16::from_be_bytes([rgb[header + 2], rgb[header + 3]]));
    rgb.drain(header..end);
    let (frame, scan) = (segment(&rgb, 0xC0), segment(&rgb, 0xDA));
    for (component, name) in b"RGB".iter().enumerate() {
        rgb[frame + 10 + component * 3] = *name;
        rgb[scan + 5 + component * 2] = *name;
    }
    let stored = decode(rgb.clone(), &options()).unwrap();
    assert_eq!(stored.frames[0].rgba, library(&rgb));
    assert_ne!(
        stored.frames[0].rgba,
        library(&jpeg(16, 16, ExtendedColorType::Rgb8))
    );
}

#[test]
fn a_jpeg_over_the_limits_or_cut_short_fails() {
    let mut huge = jpeg(16, 16, ExtendedColorType::Rgb8);
    let frame = segment(&huge, 0xC0);
    huge[frame + 5..frame + 9].copy_from_slice(&[0x4E, 0x20, 0x4E, 0x20]);
    let error = decode(huge, &options()).unwrap_err();
    assert!(
        matches!(
            error,
            Error::TooLarge {
                width: 20_000,
                height: 20_000
            }
        ),
        "{error}"
    );
    let cut = jpeg(16, 16, ExtendedColorType::Rgb8)[..40].to_vec();
    let error = decode(cut, &options()).unwrap_err();
    assert!(matches!(error, Error::Corrupt(_)), "{error}");
}

#[test]
fn the_part_a_cut_jpeg_lacks_is_gray_and_opaque() {
    let mut cut = jpeg(48, 160, ExtendedColorType::Rgb8);
    cut.truncate(cut.len() / 2);
    let content = decode(cut, &options()).unwrap();
    assert_eq!((content.width, content.height), (48, 160));
    assert_eq!(pixel(&content, 47, 159), [128, 128, 128, 255]);
    let alphas = content.frames[0].rgba.chunks(4).map(|pixel| pixel[3]);
    assert!(alphas.into_iter().all(|alpha| alpha == 255));
}

#[test]
fn a_png_without_an_alpha_channel_is_opaque_whatever_its_depth() {
    let (file, levels) = png(5, 4, ExtendedColorType::L8);
    let gray = decode(file, &options()).unwrap();
    let level = levels[2 * 5 + 3];
    assert_eq!(pixel(&gray, 3, 2), [level, level, level, 255]);

    let (file, colors) = png(5, 4, ExtendedColorType::Rgb8);
    let color = decode(file, &options()).unwrap();
    let at = (2 * 5 + 3) * 3;
    assert_eq!(
        pixel(&color, 3, 2),
        [colors[at], colors[at + 1], colors[at + 2], 255]
    );

    // The upper byte of a deep channel is its level.
    let (file, _) = png(5, 4, ExtendedColorType::Rgb16);
    let deep = decode(file.clone(), &options()).unwrap();
    let stored = image::load_from_memory_with_format(&file, ImageFormat::Png).unwrap();
    let DynamicImage::ImageRgb16(stored) = stored else {
        panic!("{:?}", stored.color());
    };
    for (pixel, colors) in deep.frames[0].rgba.chunks(4).zip(stored.pixels()) {
        let [red, green, blue] = colors.0.map(|level| level.to_be_bytes()[0]);
        assert_eq!(pixel, [red, green, blue, 255]);
    }
}

#[test]
fn a_gray_png_with_an_alpha_channel_is_multiplied_by_it() {
    let (file, pairs) = png(5, 4, ExtendedColorType::La8);
    let content = decode(file, &options()).unwrap();
    for (pixel, pair) in content.frames[0].rgba.chunks(4).zip(pairs.chunks(2)) {
        let level = (u32::from(pair[0]) * u32::from(pair[1]) + 127) / 255;
        assert!(pixel[..3].iter().all(|color| u32::from(*color) == level));
        assert_eq!(pixel[3], pair[1]);
    }
}

/// A PNG of the size, the color type and the interlacing the arguments state,
/// with 8 bits a channel, whose pixel data is `lines`.
fn png_of_lines(width: u32, height: u32, color: u8, interlaced: bool, lines: &[u8]) -> Vec<u8> {
    let mut data = ZlibEncoder::new(Vec::new(), Compression::default());
    data.write_all(lines).unwrap();
    let mut file = png_header(width, height, 8, color, interlaced);
    png_chunk(&mut file, *b"IDAT", &data.finish().unwrap());
    png_chunk(&mut file, *b"IEND", &[]);
    file
}

#[test]
fn an_interlaced_png_shows_its_pixels_in_place() {
    // The pixels of a 3 x 3 image are numbered row by row; Adam7 stores the
    // corners first, then the edges between them, then the middle row.
    let passes = [
        vec![0],
        vec![2],
        vec![6, 8],
        vec![1],
        vec![7],
        vec![3, 4, 5],
    ];
    let lines: Vec<u8> = passes
        .iter()
        .flat_map(|pass| {
            let pixels = pass.iter().flat_map(|at: &u8| [at * 20, 255]);
            [0].into_iter().chain(pixels)
        })
        .collect();
    let content = decode(png_of_lines(3, 3, 4, true, &lines), &options()).unwrap();
    for at in 0..9 {
        let level = u8::try_from(at * 20).unwrap();
        assert_eq!(
            pixel(&content, at % 3, at / 3),
            [level, level, level, 255],
            "{at}"
        );
    }
}

/// An ICO file of `icons`, each with its side and the bits of its pixels.
fn ico(icons: &[(u8, u16, &[u8])]) -> Vec<u8> {
    let mut file = vec![0, 0, 1, 0, u8::try_from(icons.len()).unwrap(), 0];
    let mut start = 6 + 16 * icons.len();
    for (side, depth, icon) in icons {
        file.extend([*side, *side, 0, 0, 1, 0]);
        file.extend(depth.to_le_bytes());
        file.extend(u32::try_from(icon.len()).unwrap().to_le_bytes());
        file.extend(u32::try_from(start).unwrap().to_le_bytes());
        start += icon.len();
    }
    for (.., icon) in icons {
        file.extend(*icon);
    }
    file
}

#[test]
fn an_icon_shows_the_best_image_of_its_file() {
    let (small, _) = png(4, 4, ExtendedColorType::Rgba8);
    let (large, pixels) = png(6, 6, ExtendedColorType::Rgb8);
    let largest = decode(ico(&[(6, 32, &large), (4, 32, &small)]), &options()).unwrap();
    assert_eq!((largest.format, largest.width), (Format::Ico, 6));
    assert_eq!(largest.frames[0].rgba[..3], pixels[..3]);
    let deepest = decode(ico(&[(6, 8, &large), (4, 32, &small)]), &options()).unwrap();
    assert_eq!((deepest.width, deepest.height), (4, 4));
    // An icon that is a bitmap: its header, one row of a pixel and its mask.
    let mut bitmap = vec![40, 0, 0, 0, 1, 0, 0, 0, 2, 0, 0, 0, 1, 0, 32, 0];
    bitmap.resize(40, 0);
    bitmap.extend([30, 20, 10, 255, 0, 0, 0, 0]);
    let stored = decode(ico(&[(1, 32, &bitmap)]), &options()).unwrap();
    assert_eq!(stored.frames[0].rgba, [10, 20, 30, 255]);
    let cut = decode(ico(&[(4, 32, &small)])[..20].to_vec(), &options());
    assert!(matches!(cut, Err(Error::Corrupt(_))));
}

/// The JPEG, PNG and WebP files of a `color` image of the profile `icc` whose
/// every pixel is `pixel`.
fn with_profile(icc: &[u8], color: ExtendedColorType, pixel: &[u8]) -> [Vec<u8>; 3] {
    fn encoded(mut encoder: impl ImageEncoder, icc: &[u8], color: ExtendedColorType, pixel: &[u8]) {
        encoder.set_icc_profile(icc.to_vec()).unwrap();
        let pixels = pixel.repeat(32 * 32);
        encoder.write_image(&pixels, 32, 32, color).unwrap();
    }
    let [mut jpeg, mut png, mut webp] = [Vec::new(), Vec::new(), Vec::new()];
    encoded(
        JpegEncoder::new_with_quality(&mut jpeg, 100),
        icc,
        color,
        pixel,
    );
    encoded(PngEncoder::new(&mut png), icc, color, pixel);
    encoded(WebPEncoder::new_lossless(&mut webp), icc, color, pixel);
    [jpeg, png, webp]
}

#[test]
fn the_colors_of_an_image_with_a_profile_are_shown_in_srgb() {
    let wide = ColorProfile::new_display_p3().encode().unwrap();
    let small = DecodeOptions {
        target_edge: 16,
        ..options()
    };
    for file in with_profile(&wide, ExtendedColorType::Rgb8, &[200, 100, 50]) {
        for options in [options(), small] {
            let content = decode(file.clone(), &options).unwrap();
            let shown = pixel(&content, 3, 3);
            for (value, known) in shown.iter().zip([215_u8, 93, 31, 255]) {
                assert!(value.abs_diff(known) <= 4, "{:?} {shown:?}", content.format);
            }
        }
    }
    let linear = ColorProfile::new_gray_with_gamma(1.0).encode().unwrap();
    let [jpeg, png, _] = with_profile(&linear, ExtendedColorType::L8, &[128]);
    for file in [jpeg, png] {
        for options in [options(), small] {
            let content = decode(file.clone(), &options).unwrap();
            let [red, green, blue, alpha] = pixel(&content, 3, 3);
            assert!(red.abs_diff(188) <= 2, "{:?} {red}", content.format);
            assert_eq!((green, blue, alpha), (red, red, 255));
        }
    }
}

#[test]
fn a_jpeg_that_is_shrunk_shows_the_same_pixels_whatever_its_layout() {
    let small = DecodeOptions {
        target_edge: 20,
        ..options()
    };
    // The middle of the pixels of the whole image, shrunk after it is decoded.
    for color in [ExtendedColorType::Rgb8, ExtendedColorType::L8] {
        let file = jpeg(83, 301, color);
        let whole = decode(file.clone(), &options()).unwrap();
        let shrunk = decode(file.clone(), &small).unwrap();
        assert_eq!((shrunk.width, shrunk.height), (21, 76));
        for (x, y) in [(0, 0), (19, 74), (7, 40)] {
            for channel in 0..4 {
                let sum: u32 = (0..16)
                    .map(|at| pixel(&whole, x * 4 + at % 4, y * 4 + at / 4)[channel])
                    .map(u32::from)
                    .sum();
                assert_eq!(u32::from(pixel(&shrunk, x, y)[channel]), (sum + 8) / 16);
            }
        }
        // What a cut file still holds is shown when it is shrunk, too.
        let cut = decode(file[..file.len() / 2].to_vec(), &small).unwrap();
        assert_eq!(pixel(&cut, 0, 0), pixel(&shrunk, 0, 0));
        assert_eq!(pixel(&cut, 20, 75), [128, 128, 128, 255]);
    }
}

#[test]
fn a_large_opaque_still_is_shrunk_to_the_mean_of_each_block() {
    let file = jpeg(64, 48, ExtendedColorType::Rgb8);
    let whole = decode(file.clone(), &options()).unwrap();
    let mut small = options();
    small.target_edge = 16;
    let content = decode(file, &small).unwrap();
    assert_eq!((content.width, content.height), (32, 24));
    // The size of the file, not of what is left of it.
    assert_eq!(
        content.source,
        Size {
            width: 64,
            height: 48
        }
    );
    for (x, y) in [(0, 0), (31, 23), (7, 19)] {
        for channel in 0..4 {
            let sum: u32 = [(0, 0), (1, 0), (0, 1), (1, 1)]
                .iter()
                .map(|(dx, dy)| u32::from(pixel(&whole, x * 2 + dx, y * 2 + dy)[channel]))
                .sum();
            assert_eq!(u32::from(pixel(&content, x, y)[channel]), (sum + 2) / 4);
        }
    }
}

#[test]
fn an_animated_webp_keeps_its_frames_and_durations() {
    let content = decode(bytes("animated.webp"), &options()).unwrap();
    assert_eq!((content.width, content.height), (6, 4));
    assert_eq!(content.format, Format::WebP);
    assert_eq!(content.residency, Residency::Software);
    assert_eq!(content.plays, Some(3));
    let durations: Vec<u64> = content
        .frames
        .iter()
        .map(|frame| u64::try_from(frame.duration.as_millis()).unwrap())
        .collect();
    // The third frame has no duration in the file.
    assert_eq!(durations, [13, 37, 100, 29, 7, 19]);
    assert!(content.is_animated());
}

/// A 1x1 animated WebP whose only frame has an alpha chunk and a VP8
/// bitstream that declares `width` by `height`.
fn alpha_frame_webp(width: u8, height: u8) -> Vec<u8> {
    let hex = concat!(
        "524946468800000057454250565038580a00000012000000000000000000414e494d",
        "06000000000000000000414e4d465c000000000000000000000000000000",
        "0a000000414c5048020000000000565038203a0000001005009d012a",
    );
    let mut file: Vec<u8> = (0..hex.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&hex[at..at + 2], 16).unwrap())
        .collect();
    file.extend([width, 0, height, 0]);
    file.resize(144, 0);
    file
}

#[test]
fn the_first_frame_of_an_animated_webp_is_that_of_the_animation() {
    let first_frame_only = DecodeOptions {
        first_frame_only: true,
        ..options()
    };
    let first = decode(bytes("animated.webp"), &first_frame_only).unwrap();
    let animation = decode(bytes("animated.webp"), &options()).unwrap();
    assert!(!first.is_animated());
    assert_eq!(first.frames.len(), 1);
    assert_eq!(first.frames[0].rgba, animation.frames[0].rgba);
    let translucent =
        |pixel: &[u8]| (1..255).contains(&pixel[3]) && pixel[..3].iter().any(|color| *color > 0);
    assert!(first.frames[0].rgba.chunks(4).any(translucent));
}

#[test]
fn a_first_frame_whose_bitstream_disagrees_with_its_frame_size_fails() {
    let options = DecodeOptions {
        first_frame_only: true,
        ..options()
    };
    for (width, height) in [(1, 0), (2, 2)] {
        let decoded = decode(alpha_frame_webp(width, height), &options);
        assert!(decoded.is_err(), "{width}x{height}");
    }
}

#[test]
fn an_animated_gif_has_a_frame_per_image_and_the_files_loop_count() {
    let content = decode(bytes("animated.gif"), &options()).unwrap();
    assert_eq!(
        (content.format, content.width, content.height),
        (Format::Gif, 8, 8)
    );
    assert_eq!(content.frames.len(), 3);
    assert_eq!(content.plays, None);
    assert_eq!(content.residency, Residency::Software);
    let delays: Vec<u128> = content
        .frames
        .iter()
        .map(|f| f.duration.as_millis())
        .collect();
    assert_eq!(delays, [100, 100, 500]);
    assert_eq!(&content.frames[0].rgba[..4], [255, 0, 0, 255]);
    assert_eq!(&content.frames[2].rgba[..4], [0, 0, 255, 255]);
}

#[test]
fn a_gif_without_a_loop_extension_plays_once_and_a_count_adds_the_first_play() {
    let mut once = bytes("animated.gif");
    let at = once.windows(11).position(|w| w == b"NETSCAPE2.0").unwrap();
    once[at] = b'X';
    assert_eq!(decode(once, &options()).unwrap().plays, Some(1));
    let mut twice = bytes("animated.gif");
    let at = twice.windows(11).position(|w| w == b"NETSCAPE2.0").unwrap();
    twice[at + 11 + 2] = 2;
    assert_eq!(decode(twice, &options()).unwrap().plays, Some(3));
    let mut cut = bytes("animated.gif");
    let at = cut.windows(11).position(|w| w == b"NETSCAPE2.0").unwrap();
    cut.truncate(at + 11);
    assert!(decode(cut, &options()).is_err());
}

#[test]
fn a_single_frame_gif_is_a_still_image() {
    let mut gif = bytes("animated.gif");
    let second = gif
        .windows(3)
        .enumerate()
        .filter(|(_, w)| *w == [0x21, 0xf9, 0x04])
        .nth(1)
        .unwrap()
        .0;
    gif.truncate(second);
    gif.push(0x3b);
    let content = decode(gif, &options()).unwrap();
    assert!(!content.is_animated());
    assert_eq!(content.format, Format::Gif);
    assert_eq!(content.residency, Residency::Hardware);
    assert_eq!(pixel(&content, 0, 0), [255, 0, 0, 255]);
}

#[test]
fn a_large_still_is_shrunk_by_a_power_of_two() {
    let mut small = options();
    small.target_edge = 16;
    let content = decode(bytes("page.png"), &small).unwrap();
    assert_eq!((content.width, content.height), (16, 24));
    assert_eq!(pixel(&content, 0, 0), [200, 30, 30, 255]);
    assert_eq!(pixel(&content, 15, 23), [192, 192, 35, 223]);
}

#[test]
fn residency_follows_the_threshold() {
    let mut limited = options();
    limited.hardware_threshold = 40;
    assert_eq!(
        decode(bytes("page.png"), &limited).unwrap().residency,
        Residency::Software
    );
    limited.hardware_threshold = 48;
    assert_eq!(
        decode(bytes("page.png"), &limited).unwrap().residency,
        Residency::Hardware
    );
}

#[test]
fn a_uniform_border_is_cropped_and_cropped_images_need_the_hardware_crop() {
    let mut crop = options();
    crop.crop_border = true;
    let content = decode(bytes("bordered.png"), &crop).unwrap();
    assert_eq!((content.width, content.height), (36, 26));
    assert!(content.source.width > 36 && content.source.height > 26);
    assert_eq!(
        content.source.width,
        decode(bytes("bordered.png"), &options()).unwrap().width
    );
    assert_ne!(pixel(&content, 0, 0)[..3], [0, 0, 0]);
    assert_eq!(content.residency, Residency::Hardware);
    crop.hardware_crop_supported = false;
    let content = decode(bytes("bordered.png"), &crop).unwrap();
    assert_eq!(content.residency, Residency::Software);
    crop.crop_border = false;
    let content = decode(bytes("bordered.png"), &crop).unwrap();
    assert_eq!(content.residency, Residency::Hardware);
    crop.crop_border = true;
    // A crop has to keep more than three quarters of each side.
    let plain = decode(bytes("sample.jpg"), &crop).unwrap();
    assert!(plain.width >= 12 && plain.height >= 12);
}

#[test]
fn the_standard_decoder_follows_the_crop_switch() {
    let decoder = StandardDecoder::new(options());
    let plain = decoder
        .decode(bytes("bordered.png"), Rendition::Full)
        .unwrap();
    assert_ne!((plain.width, plain.height), (36, 26));
    decoder.set_crop_border(true);
    let cropped = decoder
        .decode(bytes("bordered.png"), Rendition::Full)
        .unwrap();
    assert_eq!((cropped.width, cropped.height), (36, 26));
    decoder.set_crop_border(false);
    assert_eq!(
        decoder
            .decode(bytes("bordered.png"), Rendition::Full)
            .unwrap()
            .width,
        plain.width
    );
}

#[test]
fn a_decoder_without_the_crop_option_ignores_the_switch() {
    let decoder = crate::fixtures::Scripted::new(4, Vec::new());
    decoder.set_crop_border(true);
    assert!(decoder.decode(Vec::new(), Rendition::Full).is_ok());
}

#[test]
fn declared_sizes_over_the_limits_fail_before_any_buffer_exists() {
    let error = decode(bytes("huge-dimensions.png"), &options()).unwrap_err();
    assert!(
        matches!(
            error,
            Error::TooLarge {
                width: 70_000,
                height: 70_000
            }
        ),
        "{error}"
    );
    assert!(!error.is_out_of_memory());
}

/// Appends the chunk `name` with `data` to the PNG `file`.
fn png_chunk(file: &mut Vec<u8>, name: [u8; 4], data: &[u8]) {
    file.extend(u32::try_from(data.len()).unwrap().to_be_bytes());
    let start = file.len();
    file.extend(name);
    file.extend(data);
    let mut crc = flate2::Crc::new();
    crc.update(&file[start..]);
    file.extend(crc.sum().to_be_bytes());
}

/// The start of a PNG, which states its size and pixel format.
fn png_header(width: u32, height: u32, depth: u8, color: u8, interlaced: bool) -> Vec<u8> {
    let mut file = b"\x89PNG\r\n\x1a\n".to_vec();
    let header = [
        &width.to_be_bytes()[..],
        &height.to_be_bytes(),
        &[depth, color, 0, 0, u8::from(interlaced)],
    ]
    .concat();
    png_chunk(&mut file, *b"IHDR", &header);
    file
}

#[test]
fn a_png_over_the_byte_limit_or_of_huge_sides_is_too_large() {
    // Sixteen bits a channel, and sides whose byte count overflows.
    for (side, depth, color) in [(10_000, 16, 6), (1 << 31, 8, 0)] {
        let mut file = png_header(side, side, depth, color, false);
        png_chunk(&mut file, *b"IDAT", &[0x78, 0x9c]);
        let error = decode(file, &options()).unwrap_err();
        assert!(
            matches!(
                error,
                Error::TooLarge { width, height } if width == side && height == side
            ),
            "{error}"
        );
    }
}

#[test]
fn unknown_and_damaged_bytes_fail_with_a_message() {
    let avif = b"\0\0\0\x1cftypavif\0\0\0\0avifmif1miaf".to_vec();
    assert!(matches!(
        decode(avif, &options()),
        Err(Error::PlatformRequired(PlatformFormat::Avif))
    ));
    let heic = b"\0\0\0\x18ftypheic\0\0\0\0heicmif1".to_vec();
    assert!(matches!(
        decode(heic, &options()),
        Err(Error::PlatformRequired(PlatformFormat::Heic))
    ));
    assert!(matches!(
        decode(Vec::new(), &options()),
        Err(Error::Unsupported)
    ));
    let png = bytes("page.png");
    let error = decode(png[..20].to_vec(), &options()).unwrap_err();
    assert!(matches!(error, Error::Corrupt(_)), "{error}");
    let error = decode(png[..png.len() - 40].to_vec(), &options()).unwrap_err();
    assert!(matches!(error, Error::Corrupt(_)), "{error}");
    let gif = bytes("animated.gif");
    assert!(matches!(
        decode(gif[..10].to_vec(), &options()),
        Err(Error::Corrupt(_))
    ));
    // Cut in the first image.
    assert!(matches!(
        decode(gif[..60].to_vec(), &options()),
        Err(Error::Corrupt(_))
    ));
    // Cut in the second image: the first one shows.
    let first = decode(gif[..90].to_vec(), &options()).unwrap();
    assert!(!first.is_animated());
    let webp = bytes("animated.webp");
    assert!(matches!(
        decode(webp[..120].to_vec(), &options()),
        Err(Error::Corrupt(_))
    ));
}

#[test]
fn options_follow_the_device() {
    let device = |sdk| Device {
        sdk,
        screen_width: 1080,
        screen_height: 2400,
    };
    let oreo = DecodeOptions::for_device(device(26), 16_384, true);
    assert_eq!(oreo.target_edge, 1440);
    assert!(oreo.crop_border);
    assert!(!oreo.hardware_crop_supported && !oreo.first_frame_only);
    let pie = DecodeOptions::for_device(device(28), 4096, false);
    assert!(!pie.hardware_crop_supported);
    assert_eq!(pie.hardware_threshold, 4096);
    let android_10 = DecodeOptions::for_device(device(29), 16_384, false);
    assert!(android_10.hardware_crop_supported);
}

#[test]
fn the_standard_decoder_applies_its_options() {
    let decoder = StandardDecoder::new(options());
    let content = decoder
        .decode(bytes("sample.bmp"), Rendition::Full)
        .unwrap();
    assert_eq!(content.width, 6);
}

fn wbmp(width: &[u8], height: &[u8], rows: &[u8]) -> Vec<u8> {
    [&[0, 0], width, height, rows].concat()
}

#[test]
fn a_wbmp_decodes_to_opaque_black_and_white_pixels() {
    let content = decode(wbmp(&[3], &[2], &[0b1010_0000, 0b0100_0000]), &options()).unwrap();
    assert_eq!((content.width, content.height), (3, 2));
    assert_eq!(content.format, Format::Wbmp);
    assert_eq!(content.residency, Residency::Hardware);
    assert_eq!(pixel(&content, 0, 0), [255, 255, 255, 255]);
    assert_eq!(pixel(&content, 1, 0), [0, 0, 0, 255]);
    assert_eq!(pixel(&content, 1, 1), [255, 255, 255, 255]);
    assert_eq!(pixel(&content, 2, 1), [0, 0, 0, 255]);
}

#[test]
fn a_wbmp_is_shrunk_like_the_other_stills() {
    let small = DecodeOptions {
        target_edge: 8,
        ..options()
    };
    let content = decode(wbmp(&[64], &[64], &[0xff; 512]), &small).unwrap();
    assert_eq!((content.width, content.height), (8, 8));
    assert_eq!(pixel(&content, 7, 7), [255, 255, 255, 255]);
}

#[test]
fn malformed_and_oversized_wbmp_files_fail() {
    assert!(matches!(
        decode(wbmp(&[0], &[4], &[]), &options()),
        Err(Error::Unsupported)
    ));
    assert!(matches!(
        decode(wbmp(&[8], &[2], &[0xff]), &options()),
        Err(Error::Corrupt(_))
    ));
    assert!(matches!(
        decode(wbmp(&[0x84, 0x80, 0x00], &[1], &[]), &options()),
        Err(Error::TooLarge {
            width: 65_536,
            height: 1
        })
    ));
}

#[derive(Debug)]
struct Platform;

impl PlatformDecoder for Platform {
    fn decode(&self, request: &PlatformRequest<'_>) -> Result<PlatformImage, Error> {
        assert_eq!(request.target_edge, options().target_edge);
        if request.format == PlatformFormat::Avif {
            return Err(Error::PlatformRequired(PlatformFormat::Avif));
        }
        Ok(PlatformImage {
            width: 2,
            height: 1,
            source: Size {
                width: 2,
                height: 1,
            },
            rgba: vec![10, 20, 30, 128, 1, 2, 3, 255],
            alpha: Alpha::Premultiplied,
        })
    }
}

#[test]
fn the_platform_decoder_reads_the_formats_the_rust_decoder_cannot() {
    let decoder = StandardDecoder::new(options()).with_platform(Arc::new(Platform));
    let heic = b"\0\0\0\x18ftypheic\0\0\0\0heicmif1".to_vec();
    let content = decoder.decode(heic.clone(), Rendition::Full).unwrap();
    assert_eq!((content.width, content.height), (2, 1));
    assert_eq!(content.format, Format::Heic);
    assert_eq!(content.frames[0].rgba, [10, 20, 30, 128, 1, 2, 3, 255]);
    let avif = b"\0\0\0\x1cftypavif\0\0\0\0avifmif1miaf".to_vec();
    assert!(matches!(
        decoder.decode(avif, Rendition::Full),
        Err(Error::PlatformRequired(PlatformFormat::Avif))
    ));
    assert!(matches!(
        StandardDecoder::new(options()).decode(heic, Rendition::Full),
        Err(Error::PlatformRequired(PlatformFormat::Heic))
    ));
}
