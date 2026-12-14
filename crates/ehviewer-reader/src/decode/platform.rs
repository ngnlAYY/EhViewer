//! Image formats only the platform decoder reads.

use std::fmt;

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
        let major = source.get(8..12)?;
        let compatible = source.get(BRANDS_OFFSET..end).unwrap_or_default();
        let brands: Vec<&[u8]> = std::iter::once(major)
            .chain(compatible.chunks_exact(4))
            .collect();
        let has = |wanted: &[&[u8; 4]]| {
            brands
                .iter()
                .any(|brand| wanted.iter().any(|w| w.as_slice() == *brand))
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
    use super::PlatformFormat;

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
}
