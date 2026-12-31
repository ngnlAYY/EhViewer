//! Image formats only the platform decoder reads, and the seam to it.

use std::fmt;

use super::still::{Raster, Target};
use super::{Error, MAX_DECODE_BYTES, MAX_DIMENSION};
use crate::picture::{Alpha, Content, Format, Size};

/// An image format the Rust decoder does not read and Android decodes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PlatformFormat {
    /// HEIC and HEIF, read by Android from API 28.
    Heic,
    /// AVIF, read by Android from API 31.
    Avif,
}

const AVIF_BRANDS: [&[u8; 4]; 2] = [b"avif", b"avis"];
const HEIC_BRANDS: [&[u8; 4]; 8] = [
    b"heic", b"heix", b"hevc", b"hevx", b"heim", b"heis", b"mif1", b"msf1",
];
const BRANDS_OFFSET: usize = 16;

impl PlatformFormat {
    /// The format named by the `ftyp` box that starts `source`, if it is one of
    /// these. AVIF files list `mif1` as a compatible brand, so AVIF brands decide
    /// first.
    #[must_use]
    pub fn detect(source: &[u8]) -> Option<Self> {
        if source.get(4..8) != Some(b"ftyp") {
            return None;
        }
        let declared = source
            .get(..4)
            .and_then(|size| <[u8; 4]>::try_from(size).ok())
            .map_or(0, |size| u32::from_be_bytes(size) as usize);
        let end = declared.min(source.len());
        let major: [u8; 4] = source.get(8..12)?.try_into().ok()?;
        let compatible = source.get(BRANDS_OFFSET..end).unwrap_or_default();
        let has = |wanted: &[&[u8; 4]]| {
            std::iter::once(&major)
                .chain(compatible.as_chunks::<4>().0.iter())
                .any(|brand| wanted.iter().any(|w| **w == *brand))
        };
        if has(&AVIF_BRANDS) {
            Some(Self::Avif)
        } else if has(&HEIC_BRANDS) {
            Some(Self::Heic)
        } else {
            None
        }
    }

    /// The first Android API level that decodes the format.
    #[must_use]
    pub const fn minimum_sdk(self) -> u32 {
        match self {
            Self::Heic => 28,
            Self::Avif => 31,
        }
    }
}

impl From<PlatformFormat> for Format {
    fn from(format: PlatformFormat) -> Self {
        match format {
            PlatformFormat::Heic => Self::Heic,
            PlatformFormat::Avif => Self::Avif,
        }
    }
}

/// What the platform decoder is asked for.
#[derive(Clone, Copy, Debug)]
pub struct PlatformRequest<'a> {
    /// The format of `source`.
    pub format: PlatformFormat,
    /// The bytes of the whole file.
    pub source: &'a [u8],
    /// The [`target_edge`](super::DecodeOptions::target_edge) the decoder shrinks
    /// the image for.
    pub target_edge: u32,
}

/// Pixels the platform decoded.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PlatformImage {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// The size of the image in the file, turned upright, before the
    /// platform shrank it.
    pub source: Size,
    /// Four bytes (red, green, blue, alpha) per pixel in row-major order.
    pub rgba: Vec<u8>,
    /// The alpha convention of `rgba`.
    pub alpha: Alpha,
}

/// A decoder of the formats [`PlatformFormat`] names, set by the host.
pub trait PlatformDecoder: fmt::Debug + Send + Sync {
    /// Decodes the image of `request`.
    ///
    /// # Errors
    /// [`Error::PlatformRequired`] when the platform does not read the
    /// format, [`Error::Corrupt`] for damaged bytes and
    /// [`Error::OutOfMemory`] when the pixels cannot be allocated.
    fn decode(&self, request: &PlatformRequest<'_>) -> Result<PlatformImage, Error>;
}

/// Decodes `source` through `platform` to what `target` asks for; without a
/// platform the format stays [`Error::PlatformRequired`].
pub(super) fn decode(
    format: PlatformFormat,
    source: &[u8],
    platform: Option<&dyn PlatformDecoder>,
    target: &Target<'_>,
) -> Result<Content, Error> {
    let platform = platform.ok_or(Error::PlatformRequired(format))?;
    let PlatformImage {
        width,
        height,
        source: full,
        rgba,
        alpha,
    } = platform.decode(&PlatformRequest {
        format,
        source,
        target_edge: target.options.target_edge,
    })?;
    if width > MAX_DIMENSION
        || height > MAX_DIMENSION
        || u64::from(width) * u64::from(height) * 4 > MAX_DECODE_BYTES
    {
        return Err(Error::TooLarge { width, height });
    }
    if width == 0 || height == 0 || rgba.len() as u64 != u64::from(width) * u64::from(height) * 4 {
        return Err(Error::Corrupt(format!(
            "the {format} decoder returned {} bytes for {width}x{height} pixels",
            rgba.len()
        )));
    }
    let content = target.finish(alpha, Raster::rgba(rgba, width, height))?;
    Ok(Content {
        source: full,
        ..content
    })
}

impl fmt::Display for PlatformFormat {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Heic => "HEIC",
            Self::Avif => "AVIF",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decode::DecodeOptions;
    use crate::picture::{Residency, Size};

    fn file(major: &str, compatible: &[&str]) -> Vec<u8> {
        let size = 16 + 4 * compatible.len();
        let mut bytes = u32::try_from(size).unwrap().to_be_bytes().to_vec();
        bytes.extend_from_slice(b"ftyp");
        bytes.extend_from_slice(major.as_bytes());
        bytes.extend_from_slice(&[0; 4]);
        for brand in compatible {
            bytes.extend_from_slice(brand.as_bytes());
        }
        bytes.extend_from_slice(b"payload");
        bytes
    }

    #[test]
    fn brands_decide_the_format() {
        assert_eq!(
            PlatformFormat::detect(&file("avif", &["mif1", "miaf"])),
            Some(PlatformFormat::Avif)
        );
        assert_eq!(
            PlatformFormat::detect(&file("mif1", &["avis"])),
            Some(PlatformFormat::Avif)
        );
        assert_eq!(
            PlatformFormat::detect(&file("heic", &[])),
            Some(PlatformFormat::Heic)
        );
        assert_eq!(
            PlatformFormat::detect(&file("isom", &["mif1"])),
            Some(PlatformFormat::Heic)
        );
        assert_eq!(PlatformFormat::detect(&file("isom", &["mp41"])), None);
    }

    #[test]
    fn other_and_truncated_input_is_not_a_platform_format() {
        assert_eq!(PlatformFormat::detect(b""), None);
        assert_eq!(PlatformFormat::detect(b"\x89PNG\r\n\x1a\n....."), None);
        assert_eq!(PlatformFormat::detect(b"\0\0\0\x10ftyp"), None);
        let mut oversized = file("isom", &[]);
        oversized[..4].copy_from_slice(&u32::MAX.to_be_bytes());
        assert_eq!(PlatformFormat::detect(&oversized), None);
    }

    #[test]
    fn names_and_levels_are_stated() {
        assert_eq!(PlatformFormat::Heic.to_string(), "HEIC");
        assert_eq!(PlatformFormat::Avif.to_string(), "AVIF");
        assert_eq!(PlatformFormat::Heic.minimum_sdk(), 28);
        assert_eq!(PlatformFormat::Avif.minimum_sdk(), 31);
    }

    #[derive(Debug)]
    struct Fake(Result<PlatformImage, &'static str>);

    impl PlatformDecoder for Fake {
        fn decode(&self, request: &PlatformRequest<'_>) -> Result<PlatformImage, Error> {
            assert_eq!(request.source, b"bytes");
            assert_eq!(request.target_edge, 4);
            self.0.clone().map_err(|message| match message {
                "memory" => Error::OutOfMemory,
                _ => Error::PlatformRequired(request.format),
            })
        }
    }

    fn options() -> DecodeOptions {
        DecodeOptions {
            target_edge: 4,
            hardware_threshold: 16,
            hardware_crop_supported: true,
            crop_border: false,
            first_frame_only: false,
        }
    }

    fn image(width: u32, height: u32, bytes: usize) -> PlatformImage {
        PlatformImage {
            width,
            height,
            source: Size {
                width: width.saturating_mul(2),
                height: height.saturating_mul(2),
            },
            rgba: vec![7; bytes],
            alpha: Alpha::Premultiplied,
        }
    }

    fn run(platform: Option<&Fake>) -> Result<Content, Error> {
        decode(
            PlatformFormat::Avif,
            b"bytes",
            platform.map(|fake| fake as &dyn PlatformDecoder),
            &Target {
                format: Format::Avif,
                options: &options(),
                reading: None,
            },
        )
    }

    #[test]
    fn without_a_platform_decoder_the_format_is_required() {
        assert!(matches!(
            run(None),
            Err(Error::PlatformRequired(PlatformFormat::Avif))
        ));
    }

    #[test]
    fn the_platform_pixels_become_content() {
        let content = run(Some(&Fake(Ok(image(2, 3, 24))))).unwrap();
        assert_eq!(
            (content.width, content.height, content.format),
            (2, 3, Format::Avif)
        );
        assert_eq!(content.residency, Residency::Hardware);
        // The size in the file, not that of the pixels the platform shrank.
        assert_eq!(
            content.source,
            Size {
                width: 4,
                height: 6
            }
        );
        assert_eq!(content.frames[0].rgba, vec![7; 24]);
        assert_eq!(Format::from(PlatformFormat::Heic), Format::Heic);
    }

    #[test]
    fn straight_platform_pixels_are_multiplied_by_their_alpha() {
        let straight = PlatformImage {
            width: 1,
            height: 1,
            source: Size {
                width: 1,
                height: 1,
            },
            rgba: vec![200, 100, 50, 128],
            alpha: Alpha::Straight,
        };
        let content = run(Some(&Fake(Ok(straight)))).unwrap();
        assert_eq!(content.frames[0].rgba, [100, 50, 25, 128]);
    }

    #[test]
    fn platform_failures_and_bad_pixels_are_errors() {
        assert!(matches!(
            run(Some(&Fake(Err("memory")))),
            Err(Error::OutOfMemory)
        ));
        assert!(matches!(
            run(Some(&Fake(Err("missing")))),
            Err(Error::PlatformRequired(PlatformFormat::Avif))
        ));
        for bad in [image(2, 3, 23), image(0, 3, 0), image(2, 0, 0)] {
            assert!(matches!(run(Some(&Fake(Ok(bad)))), Err(Error::Corrupt(_))));
        }
        for (width, height) in [(65_536, 1), (30_000, 30_000)] {
            assert!(matches!(
                run(Some(&Fake(Ok(image(width, height, 4))))),
                Err(Error::TooLarge { .. })
            ));
        }
    }
}
