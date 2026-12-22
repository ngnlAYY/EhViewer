//! Still images: format detection, bounded decoding and the post-processing
//! that decides the image shown (down-sampling, border crop, residency).

use std::io::Cursor;

use ehviewer_image::border::content_rect;
use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder as _, ImageFormat, ImageReader, Limits, RgbaImage};

use super::sampling::{buffer, downscale, is_opaque, premultiply, sample_size};
use super::{DecodeOptions, Error, MAX_DECODE_BYTES, MAX_DIMENSION, jpeg};
use crate::picture::{Alpha, Content, Format, Frame, Residency};

/// The formats the decoder reads, as the codec library names them.
const FORMATS: [(ImageFormat, Format); 6] = [
    (ImageFormat::Png, Format::Png),
    (ImageFormat::Jpeg, Format::Jpeg),
    (ImageFormat::Gif, Format::Gif),
    (ImageFormat::WebP, Format::WebP),
    (ImageFormat::Bmp, Format::Bmp),
    (ImageFormat::Ico, Format::Ico),
];

/// The format of `source`, when the decoder reads it.
pub(super) fn detect(source: &[u8]) -> Option<(ImageFormat, Format)> {
    let guessed = image::guess_format(source).ok()?;
    FORMATS.into_iter().find(|(codec, _)| *codec == guessed)
}

/// Decodes the first image of `source` to upright RGBA, and says whether the image
/// has an alpha channel: [`Alpha::Straight`] with one, [`Alpha::Opaque`]
/// without.
pub(super) fn decode_rgba(
    source: &[u8],
    codec: ImageFormat,
) -> Result<(Vec<u8>, u32, u32, Alpha), Error> {
    if codec == ImageFormat::Jpeg {
        let (rgba, width, height, orientation) = jpeg::decode_rgba(source)?;
        let (rgba, width, height) = upright(rgba, width, height, orientation)?;
        return Ok((rgba, width, height, Alpha::Opaque));
    }
    let mut reader = ImageReader::with_format(Cursor::new(source), codec);
    reader.no_limits();
    let mut decoder = reader.into_decoder()?;
    let (width, height) = decoder.dimensions();
    let bytes = u64::from(width) * u64::from(height) * 4;
    if width > MAX_DIMENSION || height > MAX_DIMENSION || bytes > MAX_DECODE_BYTES {
        return Err(Error::TooLarge { width, height });
    }
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_DIMENSION);
    limits.max_image_height = Some(MAX_DIMENSION);
    limits.max_alloc = Some(MAX_DECODE_BYTES);
    decoder.set_limits(limits)?;
    let orientation = match codec {
        // A damaged Exif chunk leaves the image as it is stored.
        ImageFormat::WebP => decoder.orientation().unwrap_or(Orientation::NoTransforms),
        _ => Orientation::NoTransforms,
    };
    let image = DynamicImage::from_decoder(decoder)?;
    let (width, height) = (image.width(), image.height());
    let (rgba, alpha) = match image {
        DynamicImage::ImageRgb8(colors) => (opaque::<3>(colors.as_raw())?, Alpha::Opaque),
        DynamicImage::ImageLuma8(levels) => (opaque::<1>(levels.as_raw())?, Alpha::Opaque),
        other if other.color().has_alpha() => (other.into_rgba8().into_raw(), Alpha::Straight),
        other => (other.into_rgba8().into_raw(), Alpha::Opaque),
    };
    let (rgba, width, height) = upright(rgba, width, height, orientation)?;
    Ok((rgba, width, height, alpha))
}

/// The pixels and size of the image turned and mirrored as `orientation` says.
fn upright(
    rgba: Vec<u8>,
    width: u32,
    height: u32,
    orientation: Orientation,
) -> Result<(Vec<u8>, u32, u32), Error> {
    if orientation == Orientation::NoTransforms {
        return Ok((rgba, width, height));
    }
    let Some(stored) = RgbaImage::from_raw(width, height, rgba) else {
        return Err(Error::Corrupt(
            "the pixels do not match the size".to_owned(),
        ));
    };
    let mut image = DynamicImage::ImageRgba8(stored);
    image.apply_orientation(orientation);
    let (width, height) = (image.width(), image.height());
    Ok((image.into_rgba8().into_raw(), width, height))
}

/// The pixels of `colors` as opaque RGBA. A pixel of `colors` is `N` bytes:
/// one gray level, or its red, green and blue.
pub(super) fn opaque<const N: usize>(colors: &[u8]) -> Result<Vec<u8>, Error> {
    let pixels = colors.as_chunks::<N>().0;
    let mut rgba = buffer(pixels.len() as u64 * 4)?;
    rgba.resize(pixels.len() * 4, u8::MAX);
    for (pixel, color) in rgba.as_chunks_mut::<4>().0.iter_mut().zip(pixels) {
        pixel[0] = color[0];
        pixel[1] = color[N / 2];
        pixel[2] = color[N - 1];
    }
    Ok(rgba)
}

/// Turns decoded pixels of the `alpha` convention into the image shown:
/// shrinks it to the screen's need, crops a uniform border when asked,
/// multiplies straight colors by the alpha, and states where it should live.
/// Straight colors whose every pixel is opaque are treated as opaque ones.
pub(super) fn finish(
    format: Format,
    alpha: Alpha,
    mut rgba: Vec<u8>,
    mut width: u32,
    mut height: u32,
    options: &DecodeOptions,
) -> Result<Content, Error> {
    let alpha = if alpha == Alpha::Straight && is_opaque(&rgba) {
        Alpha::Opaque
    } else {
        alpha
    };
    let sample = sample_size(width, height, options.target_edge);
    if sample > 1 {
        (rgba, width, height) = downscale(&rgba, width, height, sample, alpha)?;
    }
    let mut cropped = false;
    if options.crop_border
        && let Some(rect) = content_rect(&rgba, width, height)
    {
        (width, height) = crop(&mut rgba, width, rect);
        cropped = true;
    }
    if alpha == Alpha::Straight {
        premultiply(&mut rgba);
    }
    let supported = if cropped {
        options.hardware_crop_supported
    } else {
        options.hardware_supported
    };
    let residency = if supported && width.max(height) <= options.hardware_threshold {
        Residency::Hardware
    } else {
        Residency::Software
    };
    Ok(Content {
        width,
        height,
        format,
        residency,
        frames: vec![Frame {
            rgba,
            duration: std::time::Duration::ZERO,
        }],
        playback: None,
        plays: Some(1),
    })
}

/// Keeps the `[left, top, right, bottom]` region of the image, moving its rows
/// to the front of the buffer and giving the rest of the memory back.
pub(super) fn crop(rgba: &mut Vec<u8>, width: u32, rect: [u32; 4]) -> (u32, u32) {
    let [left, top, right, bottom] = rect;
    let (out_width, out_height) = (right - left, bottom - top);
    let stride = width as usize * 4;
    let line = out_width as usize * 4;
    for row in 0..out_height as usize {
        let start = (top as usize + row) * stride + left as usize * 4;
        rgba.copy_within(start..start + line, row * line);
    }
    rgba.truncate(out_height as usize * line);
    rgba.shrink_to_fit();
    (out_width, out_height)
}
