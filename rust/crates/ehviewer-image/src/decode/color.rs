//! The colors of images that carry an ICC profile, turned into the sRGB ones a
//! renderer shows.

use std::fmt;
use std::sync::Arc;

use moxcms::{
    CmsError, ColorProfile, DataColorSpace, Layout, ParsingOptions, Transform8BitExecutor,
    TransformOptions,
};

use super::Error;
use super::sampling::Channels;

/// How far a color may move before its conversion is worth the time. Profiles
/// of sRGB itself, which most images with a profile carry, move none further.
const TOLERANCE: u8 = 2;

/// The bytes converted at a time: a whole number of pixels of every layout.
const BLOCK: usize = 48 * 1024;

/// The steps between the levels of a channel [`Conversion::new`] tries.
const PROBE_STEP: usize = 51;

/// The most bytes of a profile that is read.
const MAX_PROFILE_BYTES: usize = 4 * 1024 * 1024;

/// The bytes of a profile before its tag table, whose last four count the tags.
const HEADER: usize = 132;

/// The tags that say what the colors of an image are.
const TAGS: [&[u8; 4]; 13] = [
    b"rXYZ", b"gXYZ", b"bXYZ", b"rTRC", b"gTRC", b"bTRC", b"kTRC", b"wtpt", b"chad", b"cicp",
    b"A2B0", b"A2B1", b"A2B2",
];

impl From<CmsError> for Error {
    fn from(error: CmsError) -> Self {
        Self::Corrupt(error.to_string())
    }
}

/// Turns the colors of an image into sRGB ones.
pub(super) enum Conversion {
    /// The level each level of a gray image becomes.
    Levels(Box<[u8; 256]>, Channels),
    /// For the colors of any other image.
    Colors(Arc<Transform8BitExecutor>),
}

impl Conversion {
    /// The conversion of an image with the ICC profile `icc` whose pixels hold
    /// `channels`; `gray` says that the image itself has none but gray levels.
    /// `None` when the colors are close to sRGB ones as they are, or when the
    /// profile is damaged or for another kind of image.
    pub(super) fn new(icc: &[u8], channels: Channels, gray: bool) -> Option<Self> {
        let options = ParsingOptions {
            max_profile_size: MAX_PROFILE_BYTES,
            ..ParsingOptions::default()
        };
        let profile = ColorProfile::new_from_slice_with_options(&color_tags(icc)?, options).ok()?;
        match (profile.color_space, gray) {
            (DataColorSpace::Gray, true) => Self::levels(&profile, Layout::Gray, 1, channels),
            (DataColorSpace::Rgb, true) => Self::levels(&profile, Layout::Rgb, 3, channels),
            (DataColorSpace::Rgb, false) => Self::colors(&profile, channels),
            _ => None,
        }
    }

    /// A table of what `profile`, for pixels of `bytes` bytes in the `layout`,
    /// makes of each gray level.
    fn levels(
        profile: &ColorProfile,
        layout: Layout,
        bytes: usize,
        channels: Channels,
    ) -> Option<Self> {
        let levels: Vec<u8> = (0..=u8::MAX)
            .flat_map(|level| std::iter::repeat_n(level, bytes))
            .collect();
        let mut converted = [[0; 3]; 256];
        to_srgb(profile, layout, Layout::Rgb)?
            .transform(&levels, converted.as_flattened_mut())
            .ok()?;
        let table = converted.map(|[_, green, _]| green);
        let levels: Vec<u8> = (0..=u8::MAX).collect();
        moves(&levels, &table).then(|| Self::Levels(Box::new(table), channels))
    }

    fn colors(profile: &ColorProfile, channels: Channels) -> Option<Self> {
        let layout = if channels == Channels::Rgba {
            Layout::Rgba
        } else {
            Layout::Rgb
        };
        // Every gray level, for the curves, and a grid of colors, for the primaries.
        let mut colors = Vec::new();
        let mut probe = |[red, green, blue]: [u8; 3]| {
            colors.extend_from_slice(&[red, green, blue, u8::MAX][..channels.bytes()]);
        };
        (0..=u8::MAX).for_each(|level| probe([level; 3]));
        let steps = || (0..=u8::MAX).step_by(PROBE_STEP);
        for red in steps() {
            for green in steps() {
                steps().for_each(|blue| probe([red, green, blue]));
            }
        }
        let mut converted = vec![0; colors.len()];
        let transform = to_srgb(profile, layout, layout)?;
        transform.transform(&colors, &mut converted).ok()?;
        moves(&colors, &converted).then_some(Self::Colors(transform))
    }

    /// Converts the colors of `pixels` and leaves their alpha.
    pub(super) fn apply(&self, pixels: &mut [u8]) -> Result<(), Error> {
        match self {
            Self::Levels(table, Channels::Rgba) => {
                for [colors @ .., _] in pixels.as_chunks_mut::<4>().0 {
                    *colors = colors.map(|level| table[usize::from(level)]);
                }
            }
            Self::Levels(table, _) => {
                for level in pixels {
                    *level = table[usize::from(*level)];
                }
            }
            Self::Colors(transform) => {
                let mut colors = Vec::with_capacity(BLOCK.min(pixels.len()));
                for block in pixels.chunks_mut(BLOCK) {
                    colors.clear();
                    colors.extend_from_slice(block);
                    transform.transform(&colors, block)?;
                }
            }
        }
        Ok(())
    }
}

/// The profile `icc` with the first tag of each kind in [`TAGS`] and no other.
/// The parser copies what every entry of the table names, so a small profile of
/// many entries, or of a text in many languages, would take any amount of memory.
fn color_tags(icc: &[u8]) -> Option<Vec<u8>> {
    if icc.len() >= MAX_PROFILE_BYTES {
        return None;
    }
    let (header, rest) = icc.split_at_checked(HEADER)?;
    let count = u32::from_be_bytes(*header.last_chunk()?);
    let entries = rest.as_chunks::<12>().0.get(..count as usize)?;
    let mut profile = icc.to_vec();
    let mut kept = 0_u32;
    let slots = profile[HEADER..].as_chunks_mut::<12>().0.iter_mut();
    let found = TAGS
        .iter()
        .filter_map(|tag| entries.iter().find(|entry| entry.starts_with(*tag)));
    for (slot, entry) in slots.zip(found) {
        *slot = *entry;
        kept += 1;
    }
    profile[HEADER - 4..HEADER].copy_from_slice(&kept.to_be_bytes());
    Some(profile)
}

fn to_srgb(profile: &ColorProfile, from: Layout, to: Layout) -> Option<Arc<Transform8BitExecutor>> {
    let srgb = ColorProfile::new_srgb();
    profile
        .create_transform_8bit(from, &srgb, to, TransformOptions::default())
        .ok()
}

/// Whether `converted` differs visibly from `colors`.
fn moves(colors: &[u8], converted: &[u8]) -> bool {
    colors
        .iter()
        .zip(converted)
        .any(|(from, to)| from.abs_diff(*to) > TOLERANCE)
}

impl fmt::Debug for Conversion {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Levels(..) => "Conversion::Levels",
            Self::Colors(_) => "Conversion::Colors",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn converted(icc: &[u8], channels: Channels, gray: bool, pixels: &[u8]) -> Vec<u8> {
        let mut pixels = pixels.to_vec();
        let conversion = Conversion::new(icc, channels, gray).unwrap();
        conversion.apply(&mut pixels).unwrap();
        pixels
    }

    #[test]
    fn the_colors_of_a_wide_profile_grow_in_srgb() {
        let icc = ColorProfile::new_display_p3().encode().unwrap();
        // The sRGB color the primaries and the curve of Display P3 give.
        let rgb = converted(&icc, Channels::Rgb, false, &[200, 100, 50, 128, 128, 128]);
        for (value, known) in rgb.iter().zip([215_u8, 93, 31, 128, 128, 128]) {
            assert!(value.abs_diff(known) <= 1, "{rgb:?}");
        }
        let rgba = converted(&icc, Channels::Rgba, false, &[200, 100, 50, 77]);
        assert_eq!(rgba[..3], rgb[..3]);
        assert_eq!(rgba[3], 77);
    }

    #[test]
    fn a_gray_image_takes_the_curve_of_its_profile() {
        let icc = ColorProfile::new_gray_with_gamma(1.0).encode().unwrap();
        // Half of the light is 188 in sRGB.
        let levels = converted(&icc, Channels::Gray, true, &[0, 128, 255]);
        assert_eq!((levels[0], levels[2]), (0, 255));
        assert!(levels[1].abs_diff(188) <= 1, "{levels:?}");
        let rgba = converted(&icc, Channels::Rgba, true, &[128, 128, 128, 9]);
        assert_eq!(rgba, [levels[1], levels[1], levels[1], 9]);
        let mut linear = ColorProfile::new_srgb();
        for curve in [
            &mut linear.red_trc,
            &mut linear.green_trc,
            &mut linear.blue_trc,
        ] {
            *curve = Some(moxcms::ToneReprCurve::Parametric(vec![1.0]));
        }
        linear.cicp = None;
        let icc = linear.encode().unwrap();
        let of_rgb = converted(&icc, Channels::Gray, true, &[128]);
        assert!(of_rgb[0].abs_diff(188) <= 1, "{of_rgb:?}");
    }

    #[test]
    fn profiles_of_srgb_of_other_images_and_damaged_ones_change_nothing() {
        let srgb = ColorProfile::new_srgb().encode().unwrap();
        let gray = ColorProfile::new_gray_with_gamma(1.0).encode().unwrap();
        for (icc, channels, is_gray) in [
            (&srgb, Channels::Rgb, false),
            (&srgb, Channels::Rgba, false),
            (&srgb, Channels::Gray, true),
            (&gray, Channels::Rgb, false),
            (&gray[..100].to_vec(), Channels::Gray, true),
            (&Vec::new(), Channels::Rgb, false),
        ] {
            assert!(Conversion::new(icc, channels, is_gray).is_none());
        }
    }

    /// The profile `icc` with the tags `first` before its own and `last` after them.
    fn with_tags(icc: &[u8], first: &[[u8; 12]], last: &[[u8; 12]]) -> Vec<u8> {
        let (header, rest) = icc.split_at(HEADER);
        let count = u32::from_be_bytes(*header.last_chunk().unwrap());
        let (entries, data) = rest.split_at(count as usize * 12);
        let added = u32::try_from(first.len() + last.len()).unwrap();
        let mut profile = header[..HEADER - 4].to_vec();
        profile.extend((count + added).to_be_bytes());
        profile.extend(first.as_flattened());
        for entry in entries.as_chunks::<12>().0 {
            let mut entry = *entry;
            let offset = u32::from_be_bytes([entry[4], entry[5], entry[6], entry[7]]);
            entry[4..8].copy_from_slice(&(offset + added * 12).to_be_bytes());
            profile.extend(entry);
        }
        profile.extend(last.as_flattened());
        profile.extend(data);
        profile
    }

    #[test]
    fn only_the_first_color_tag_of_each_kind_is_read() {
        let icc = ColorProfile::new_display_p3().encode().unwrap();
        // A tag beyond the end of the profile, which the parser refuses.
        let lost = |name: &[u8; 4]| {
            let mut tag = [u8::MAX; 12];
            tag[..4].copy_from_slice(name);
            tag
        };
        let texts = [lost(b"desc"), lost(b"cprt"), lost(b"B2A0")];
        let repeated = with_tags(&icc, &texts, &vec![lost(b"rTRC"); 1000]);
        let pixel = [200, 100, 50];
        assert_eq!(
            converted(&repeated, Channels::Rgb, false, &pixel),
            converted(&icc, Channels::Rgb, false, &pixel)
        );
        let mut counted = icc.clone();
        counted[HEADER - 4..HEADER].fill(u8::MAX);
        let mut long = icc.clone();
        long.resize(MAX_PROFILE_BYTES, 0);
        for damaged in [with_tags(&icc, &[lost(b"rTRC")], &[]), counted, long] {
            assert!(Conversion::new(&damaged, Channels::Rgb, false).is_none());
        }
    }

    #[test]
    fn a_profile_that_moves_dark_grays_alone_is_applied() {
        let mut darker = ColorProfile::new_srgb();
        for curve in [
            &mut darker.red_trc,
            &mut darker.green_trc,
            &mut darker.blue_trc,
        ] {
            *curve = Some(moxcms::ToneReprCurve::Parametric(vec![2.171]));
        }
        darker.cicp = None;
        let icc = darker.encode().unwrap();
        let levels = converted(&icc, Channels::Rgb, false, &[10, 10, 10, 200, 200, 200]);
        assert!(levels[0] < 8 && levels[3].abs_diff(200) <= 2, "{levels:?}");
    }

    #[test]
    fn a_large_image_converts_in_blocks() {
        let icc = ColorProfile::new_display_p3().encode().unwrap();
        let pixels = [200, 100, 50].repeat(BLOCK);
        let one = converted(&icc, Channels::Rgb, false, &[200, 100, 50]);
        assert_eq!(
            converted(&icc, Channels::Rgb, false, &pixels),
            one.repeat(BLOCK)
        );
        let error = Error::from(CmsError::LaneSizeMismatch);
        assert!(matches!(error, Error::Corrupt(_)));
        let conversion = Conversion::new(&icc, Channels::Rgb, false).unwrap();
        assert_eq!(format!("{conversion:?}"), "Conversion::Colors");
        let icc = ColorProfile::new_gray_with_gamma(1.0).encode().unwrap();
        let conversion = Conversion::new(&icc, Channels::Gray, true).unwrap();
        assert_eq!(format!("{conversion:?}"), "Conversion::Levels");
    }
}
