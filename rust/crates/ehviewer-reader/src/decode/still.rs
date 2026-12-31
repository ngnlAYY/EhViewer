//! Still images: format detection, bounded decoding and the post-processing
//! that decides the image shown (down-sampling, border crop, residency).

use std::io::Cursor;

use ehviewer_image::border::content_rect;
use image::metadata::Orientation;
use image::{
    DynamicImage, GrayImage, ImageDecoder as _, ImageFormat, ImageReader, Limits, RgbImage,
    RgbaImage,
};

use super::color::Conversion;
use super::resample::{Region, resample};
use super::sampling::{Channels, buffer, into_rgba, is_opaque, premultiply, sample_size, shrink};
use super::stream::{Plan, Rows, reduce};
use super::{DecodeOptions, Error, MAX_DECODE_BYTES, MAX_DIMENSION, View, jpeg, need, png, webp};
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

    /// The image after the turn `orientation` asks for.
    pub(super) fn upright(self, orientation: Orientation) -> Result<Self, Error> {
        if orientation == Orientation::NoTransforms {
            return Ok(self);
        }
        let Self {
            pixels,
            channels,
            size: Size { width, height },
        } = self;
        let stored = match channels {
            Channels::Gray => {
                GrayImage::from_raw(width, height, pixels).map(DynamicImage::ImageLuma8)
            }
            Channels::Rgb => RgbImage::from_raw(width, height, pixels).map(DynamicImage::ImageRgb8),
            Channels::Rgba => {
                RgbaImage::from_raw(width, height, pixels).map(DynamicImage::ImageRgba8)
            }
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
        Ok(Self {
            pixels: image.into_bytes(),
            channels,
            size,
        })
    }
}

/// An image whose rows a decoder makes one after the other.
pub(super) struct Source {
    pub(super) size: Size,
    /// What the rows hold; RGBA ones have straight colors.
    pub(super) channels: Channels,
    /// Turns the colors into sRGB ones.
    pub(super) color: Option<Conversion>,
}

/// What a still image is decoded for.
#[derive(Clone, Copy)]
pub(super) struct Target<'decode> {
    pub(super) format: Format,
    pub(super) options: &'decode DecodeOptions,
    /// The view of a reading rendition.
    pub(super) reading: Option<&'decode View>,
}

impl Target<'_> {
    fn sample(&self, size: Size) -> u32 {
        sample_size(size.width, size.height, self.options.target_edge)
    }

    /// The size an image, shrunk to the size `full`, is resampled to for the
    /// view.
    fn resampled(&self, full: Size) -> Option<Size> {
        need::reading_size(full, self.options.target_edge, self.reading?)
    }

    /// Whether an image of `size` loses pixels before its border is cropped or
    /// without one.
    pub(super) fn shrinks(&self, size: Size) -> bool {
        self.sample(size) > 1 || !self.options.crop_border && self.resampled(size).is_some()
    }

    /// The image shown for the `rows` of `source`: shrunk to the screen's need
    /// and, for a reading rendition, resampled while they are decoded. Only a
    /// border crop needs the whole shrunk image first.
    pub(super) fn stream(&self, source: Source, rows: &mut dyn Rows) -> Result<Content, Error> {
        let cropping = self.options.crop_border;
        let mut plan = Plan {
            size: source.size,
            channels: source.channels,
            color: source.color,
            sample: self.sample(source.size),
            premultiplied: !cropping,
            resampled: None,
        };
        let shrunk = plan.shrunk();
        if !cropping {
            plan.resampled = self.resampled(shrunk);
        }
        let rgba = reduce(rows, &plan)?;
        if cropping {
            let alpha = if source.channels == Channels::Rgba {
                Alpha::Straight
            } else {
                Alpha::Opaque
            };
            let raster = Raster::rgba(rgba, shrunk.width, shrunk.height);
            return self.arrange(alpha, raster, source.size);
        }
        let size = plan.resampled.unwrap_or(shrunk);
        Ok(self.content(rgba, size, shrunk, source.size, false))
    }

    /// The image shown for decoded pixels of the `alpha` convention: shrunk to
    /// the screen's need, its uniform border cropped when asked, its straight
    /// colors multiplied by the alpha, and resampled to what the view of a
    /// reading rendition draws when that saves a lot.
    pub(super) fn finish(&self, alpha: Alpha, raster: Raster) -> Result<Content, Error> {
        let source = raster.size;
        let alpha = opacity(alpha, &raster.pixels);
        let sample = self.sample(source);
        if sample == 1 {
            return self.arrange(alpha, raster, source);
        }
        let Raster {
            pixels, channels, ..
        } = raster;
        let size = Size {
            width: source.width.div_ceil(sample),
            height: source.height.div_ceil(sample),
        };
        let bytes = u64::from(size.width) * u64::from(size.height) * channels.bytes() as u64;
        let mut shrunk = buffer(bytes)?;
        let weighted = alpha == Alpha::Straight;
        shrink(
            &pixels,
            channels,
            source.width,
            sample,
            weighted,
            &mut shrunk,
        );
        drop(pixels);
        let raster = Raster {
            pixels: shrunk,
            channels,
            size,
        };
        self.arrange(alpha, raster, source)
    }

    /// Crops, multiplies and resamples a shrunk image of the size `source` in
    /// its file.
    fn arrange(&self, alpha: Alpha, raster: Raster, source: Size) -> Result<Content, Error> {
        let Raster {
            mut pixels,
            mut channels,
            size,
        } = raster;
        let rect = if self.options.crop_border {
            pixels = into_rgba(pixels, channels)?;
            channels = Channels::Rgba;
            content_rect(&pixels, size.width, size.height)
        } else {
            None
        };
        let alpha = opacity(alpha, &pixels);
        if alpha == Alpha::Straight {
            premultiply(&mut pixels);
        }
        let [left, top, right, bottom] = rect.unwrap_or([0, 0, size.width, size.height]);
        let region = Region {
            image: size,
            corner: (left, top),
            size: Size {
                width: right - left,
                height: bottom - top,
            },
        };
        let layout = region.size;
        let (rgba, size) = if let Some(size) = self.resampled(layout) {
            let opaque = alpha == Alpha::Opaque;
            (resample(&pixels, channels, region, size, opaque)?, size)
        } else {
            if rect.is_some() {
                crop(&mut pixels, region);
            }
            (into_rgba(pixels, channels)?, layout)
        };
        Ok(self.content(rgba, size, layout, source, rect.is_some()))
    }

    /// The image of the size `size` for `rgba`, which states where it should
    /// live.
    fn content(
        &self,
        rgba: Vec<u8>,
        size: Size,
        layout: Size,
        source: Size,
        cropped: bool,
    ) -> Content {
        let Size { width, height } = size;
        let supported = !cropped || self.options.hardware_crop_supported;
        let residency = if supported && width.max(height) <= self.options.hardware_threshold {
            Residency::Hardware
        } else {
            Residency::Software
        };
        Content {
            width,
            height,
            layout,
            source,
            format: self.format,
            residency,
            frames: vec![Frame {
                rgba,
                duration: std::time::Duration::ZERO,
            }],
            playback: None,
            plays: Some(1),
        }
    }
}

/// `alpha`, or [`Alpha::Opaque`] for straight `rgba` pixels that let nothing
/// through.
fn opacity(alpha: Alpha, rgba: &[u8]) -> Alpha {
    if alpha == Alpha::Straight && is_opaque(rgba) {
        Alpha::Opaque
    } else {
        alpha
    }
}

/// Decodes the first image of `source` to what `target` asks for.
pub(super) fn decode(
    source: &[u8],
    codec: ImageFormat,
    target: &Target<'_>,
) -> Result<Content, Error> {
    match codec {
        ImageFormat::Jpeg => return jpeg::decode(source, target),
        ImageFormat::WebP => return webp::decode(source, target),
        ImageFormat::Png => return png::decode(source, target),
        ImageFormat::Ico => {
            if let Some(image) = png::icon(source) {
                return png::decode(image, target);
            }
        }
        _ => {}
    }
    let mut reader = ImageReader::with_format(Cursor::new(source), codec);
    reader.no_limits();
    let mut decoder = reader.into_decoder()?;
    let (width, height) = decoder.dimensions();
    // The sides are bounded first: the byte count of two `u32` sides can
    // overflow.
    if width > MAX_DIMENSION
        || height > MAX_DIMENSION
        || u64::from(width) * u64::from(height) * 4 > MAX_DECODE_BYTES
    {
        return Err(Error::TooLarge { width, height });
    }
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_DIMENSION);
    limits.max_image_height = Some(MAX_DIMENSION);
    limits.max_alloc = Some(MAX_DECODE_BYTES);
    decoder.set_limits(limits)?;
    let image = DynamicImage::from_decoder(decoder)?;
    let size = Size {
        width: image.width(),
        height: image.height(),
    };
    let (alpha, raster) = match image {
        DynamicImage::ImageRgb8(colors) => {
            let raster = Raster {
                pixels: colors.into_raw(),
                channels: Channels::Rgb,
                size,
            };
            (Alpha::Opaque, raster)
        }
        other => {
            let pixels = other.into_rgba8().into_raw();
            (
                Alpha::Straight,
                Raster::rgba(pixels, size.width, size.height),
            )
        }
    };
    target.finish(alpha, raster)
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

/// Keeps the `region` of the image `rgba`, moving its rows to the front of the
/// buffer and giving the rest of the memory back.
pub(super) fn crop(rgba: &mut Vec<u8>, region: Region) {
    let stride = region.image.width as usize * 4;
    let line = region.size.width as usize * 4;
    let (left, top) = region.corner;
    for row in 0..region.size.height as usize {
        let start = (top as usize + row) * stride + left as usize * 4;
        rgba.copy_within(start..start + line, row * line);
    }
    rgba.truncate(region.size.height as usize * line);
    rgba.shrink_to_fit();
}
