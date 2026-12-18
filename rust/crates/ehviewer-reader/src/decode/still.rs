//! Still images: format detection, bounded decoding and the post-processing
//! that decides the image shown (down-sampling, border crop, residency).

use std::io::Cursor;

use anyhow::Context as _;
use ehviewer_image::border::DetectBorder;
use ehviewer_image::crop_policy::plan_crop;
use ehviewer_image::pixel::{ImageConsumer, Rgba8888};
use image::{DynamicImage, ImageBuffer, ImageDecoder as _, ImageFormat, ImageReader, Limits};

use super::sampling::{allocate, downscale, premultiply, sample_size};
use super::{DecodeOptions, Error, MAX_DECODE_BYTES, MAX_DIMENSION};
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

/// Decodes the first image of `source` to straight RGBA.
pub(super) fn decode_rgba(source: &[u8], codec: ImageFormat) -> Result<(Vec<u8>, u32, u32), Error> {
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
    let rgba = DynamicImage::from_decoder(decoder)?.into_rgba8();
    let (width, height) = rgba.dimensions();
    Ok((rgba.into_raw(), width, height))
}

/// Turns decoded pixels of the `alpha` convention into the image shown:
/// shrinks it to the screen's need, crops a uniform border when asked,
/// multiplies straight colors by the alpha, and states where it should live.
pub(super) fn finish(
    format: Format,
    alpha: Alpha,
    mut rgba: Vec<u8>,
    mut width: u32,
    mut height: u32,
    options: &DecodeOptions,
) -> Result<Content, Error> {
    let sample = sample_size(width, height, options.target_edge);
    if sample > 1 {
        (rgba, width, height) = downscale(&rgba, width, height, sample, alpha)?;
    }
    let mut cropped = false;
    if options.crop_border
        && let Some(rect) = border_crop(&rgba, width, height)
    {
        (rgba, width, height) = crop(&rgba, width, height, rect)?;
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
        plays: Some(1),
    })
}

/// The content rectangle `[left, top, right, bottom]` when the border
/// detection accepts a crop.
fn border_crop(rgba: &[u8], width: u32, height: u32) -> Option<[i32; 4]> {
    let size = (i32::try_from(width).ok()?, i32::try_from(height).ok()?);
    let rect = plan_crop(
        || Ok(size),
        || {
            let buffer = ImageBuffer::<Rgba8888, &[u8]>::from_raw(width, height, rgba)
                .context("pixel buffer does not match its size")?;
            DetectBorder.apply(&buffer)
        },
    )
    .ok()??;
    let inside = (rect[0]..=size.0).contains(&rect[2]) && (rect[1]..=size.1).contains(&rect[3]);
    (rect[0] >= 0 && rect[1] >= 0 && inside && rect != [0, 0, size.0, size.1]).then_some(rect)
}

/// Copies the `rect` region of the image into a new buffer.
fn crop(
    rgba: &[u8],
    width: u32,
    _height: u32,
    rect: [i32; 4],
) -> Result<(Vec<u8>, u32, u32), Error> {
    let [left, top, right, bottom] = rect.map(|value| u32::try_from(value).unwrap_or(0));
    let (out_width, out_height) = (right - left, bottom - top);
    let mut out = allocate(out_width, out_height)?;
    let src_stride = width as usize * 4;
    let dst_row = out_width as usize * 4;
    let x_off = left as usize * 4;
    for row in top as usize..bottom as usize {
        let start = row * src_stride + x_off;
        out.extend_from_slice(&rgba[start..start + dst_row]);
    }
    Ok((out, out_width, out_height))
}
