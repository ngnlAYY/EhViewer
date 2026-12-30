//! Still images: format detection, bounded decoding and the post-processing
//! that decides the image shown (down-sampling, border crop, residency).

use std::io::Cursor;

use ehviewer_image::border::content_rect;
use image::metadata::Orientation;
use image::{
    DynamicImage, ImageDecoder as _, ImageFormat, ImageReader, Limits, RgbImage, RgbaImage,
};

use super::sampling::{Channels, buffer, downscale, is_opaque, premultiply, sample_size};
use super::{
    DecodeOptions, Error, MAX_DECODE_BYTES, MAX_DIMENSION, View, jpeg, need, resample, webp,
};
use crate::picture::{Alpha, Content, Format, Frame, Residency, Size};

const FORMATS: [(ImageFormat, Format); 6] = [
    (ImageFormat::Png, Format::Png),
    (ImageFormat::Jpeg, Format::Jpeg),
    (ImageFormat::Gif, Format::Gif),
    (ImageFormat::WebP, Format::WebP),
    (ImageFormat::Bmp, Format::Bmp),
    (ImageFormat::Ico, Format::Ico),
];

/// The format of `source`, when the codec library reads it.
pub(super) fn detect(source: &[u8]) -> Option<(ImageFormat, Format)> {
    let guessed = image::guess_format(source).ok()?;
    FORMATS.into_iter().find(|(codec, _)| *codec == guessed)
}

/// Pixels as a codec hands them over.
pub(super) struct Raster {
    pub(super) pixels: Vec<u8>,
    pub(super) channels: Channels,
    pub(super) size: Size,
}

impl Raster {
    pub(super) fn rgba(pixels: Vec<u8>, width: u32, height: u32) -> Self {
        Self {
            pixels,
            channels: Channels::Rgba,
            size: Size { width, height },
        }
    }
}

/// Whether an opaque RGB image of `size` stays three bytes a pixel until it is
/// processed: it is shrunk, or resampled as it is.
pub(super) fn keeps_rgb(size: Size, options: &DecodeOptions, reading: Option<&View>) -> bool {
    sample_size(size.width, size.height, options.target_edge) >= 2
        || !options.crop_border
            && reading
                .and_then(|view| need::reading_size(size, options.target_edge, view))
                .is_some()
}

/// Decodes the first image of `source` upright, and says whether the image has
/// an alpha channel: [`Alpha::Straight`] with one, [`Alpha::Opaque`] without.
/// An opaque 8-bit RGB image stays RGB when `keep_rgb` says so for its upright
/// size; every other image is RGBA.
pub(super) fn decode(
    source: &[u8],
    codec: ImageFormat,
    keep_rgb: &dyn Fn(Size) -> bool,
) -> Result<(Raster, Alpha), Error> {
    if codec == ImageFormat::Jpeg {
        let (raster, orientation) = jpeg::decode(source, keep_rgb)?;
        return Ok((upright(raster, orientation)?, Alpha::Opaque));
    }
    if codec == ImageFormat::WebP {
        let (raster, alpha, orientation) = webp::decode(source, keep_rgb)?;
        return Ok((upright(raster, orientation)?, alpha));
    }
    let mut reader = ImageReader::with_format(Cursor::new(source), codec);
    reader.no_limits();
    let mut decoder = reader.into_decoder()?;
    let (width, height) = decoder.dimensions();
    // The sides are bounded first: the byte count of two `u32` sides can
    // overflow. A format of 16 bits a channel takes more than four bytes a
    // pixel.
    if width > MAX_DIMENSION
        || height > MAX_DIMENSION
        || (u64::from(width) * u64::from(height) * 4).max(decoder.total_bytes()) > MAX_DECODE_BYTES
    {
        return Err(Error::TooLarge { width, height });
    }
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_DIMENSION);
    limits.max_image_height = Some(MAX_DIMENSION);
    limits.max_alloc = Some(MAX_DECODE_BYTES);
    decoder.set_limits(limits)?;
    let image = DynamicImage::from_decoder(decoder)?;
    let (width, height) = (image.width(), image.height());
    let size = Size { width, height };
    Ok(match image {
        DynamicImage::ImageRgb8(colors) if keep_rgb(size) => {
            let raster = Raster {
                pixels: colors.into_raw(),
                channels: Channels::Rgb,
                size,
            };
            (raster, Alpha::Opaque)
        }
        other => {
            let alpha = if other.color().has_alpha() {
                Alpha::Straight
            } else {
                Alpha::Opaque
            };
            let pixels = match other {
                DynamicImage::ImageRgb8(colors) => opaque::<3>(colors.as_raw())?,
                DynamicImage::ImageLuma8(levels) => opaque::<1>(levels.as_raw())?,
                other => other.into_rgba8().into_raw(),
            };
            (Raster::rgba(pixels, width, height), alpha)
        }
    })
}

/// `size` after the turn `orientation` asks for.
pub(super) fn turned(size: Size, orientation: Orientation) -> Size {
    match orientation {
        Orientation::Rotate90
        | Orientation::Rotate270
        | Orientation::Rotate90FlipH
        | Orientation::Rotate270FlipH => Size {
            width: size.height,
            height: size.width,
        },
        _ => size,
    }
}

fn upright(raster: Raster, orientation: Orientation) -> Result<Raster, Error> {
    if orientation == Orientation::NoTransforms {
        return Ok(raster);
    }
    let Raster {
        pixels,
        channels,
        size: Size { width, height },
    } = raster;
    let stored = match channels {
        Channels::Rgb => RgbImage::from_raw(width, height, pixels).map(DynamicImage::ImageRgb8),
        Channels::Rgba => RgbaImage::from_raw(width, height, pixels).map(DynamicImage::ImageRgba8),
    };
    let Some(mut image) = stored else {
        return Err(Error::Corrupt(
            "the pixels do not match the size".to_owned(),
        ));
    };
    image.apply_orientation(orientation);
    let size = Size {
        width: image.width(),
        height: image.height(),
    };
    Ok(Raster {
        pixels: image.into_bytes(),
        channels,
        size,
    })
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
/// multiplies straight colors by the alpha, resamples it to what the view of
/// `reading` draws when that saves a lot, and states where it should live.
/// Straight colors whose every pixel is opaque are treated as opaque ones. RGB
/// pixels are those [`keeps_rgb`] allows.
pub(super) fn finish(
    format: Format,
    alpha: Alpha,
    raster: Raster,
    options: &DecodeOptions,
    reading: Option<&View>,
) -> Result<Content, Error> {
    let Raster {
        pixels: mut rgba,
        mut channels,
        size: Size {
            mut width,
            mut height,
        },
    } = raster;
    let source = Size { width, height };
    let alpha = if alpha == Alpha::Straight && is_opaque(&rgba) {
        Alpha::Opaque
    } else {
        alpha
    };
    let sample = sample_size(width, height, options.target_edge);
    if sample > 1 {
        (rgba, width, height) = match channels {
            Channels::Rgb => downscale::<3>(&rgba, width, height, sample, alpha)?,
            Channels::Rgba => downscale::<4>(&rgba, width, height, sample, alpha)?,
        };
        channels = Channels::Rgba;
    }
    let mut cropped = false;
    if options.crop_border
        && channels == Channels::Rgba
        && let Some(rect) = content_rect(&rgba, width, height)
    {
        (width, height) = crop(&mut rgba, width, rect);
        cropped = true;
    }
    if alpha == Alpha::Straight {
        premultiply(&mut rgba);
    }
    let layout = Size { width, height };
    if let Some(size) =
        reading.and_then(|view| need::reading_size(layout, options.target_edge, view))
    {
        rgba = resample::resample(&rgba, channels, layout, size, alpha == Alpha::Opaque)?;
        Size { width, height } = size;
    } else if channels == Channels::Rgb {
        rgba = opaque::<3>(&rgba)?;
    }
    let supported = !cropped || options.hardware_crop_supported;
    let residency = if supported && width.max(height) <= options.hardware_threshold {
        Residency::Hardware
    } else {
        Residency::Software
    };
    Ok(Content {
        width,
        height,
        layout,
        source,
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
