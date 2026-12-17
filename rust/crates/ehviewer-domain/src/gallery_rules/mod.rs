//! Canonical gallery category and similar-title rules.
//!
//! The caller owns localized presentation, category colors, settings and
//! navigation. This module owns the category taxonomy used by parsers and URL
//! planners plus the title cleanup used by similar search.

use std::sync::LazyLock;

use regex_lite::Regex;
/// Miscellaneous category bit.
pub const CATEGORY_MISC: i32 = 0x1;
/// Doujinshi category bit.
pub const CATEGORY_DOUJINSHI: i32 = 0x2;
/// Manga category bit.
pub const CATEGORY_MANGA: i32 = 0x4;
/// Artist CG category bit.
pub const CATEGORY_ARTIST_CG: i32 = 0x8;
/// Game CG category bit.
pub const CATEGORY_GAME_CG: i32 = 0x10;
/// Image set category bit.
pub const CATEGORY_IMAGE_SET: i32 = 0x20;
/// Cosplay category bit.
pub const CATEGORY_COSPLAY: i32 = 0x40;
/// Asian pornography category bit.
pub const CATEGORY_ASIAN_PORN: i32 = 0x80;
/// Non-H category bit.
pub const CATEGORY_NON_H: i32 = 0x100;
/// Western category bit.
pub const CATEGORY_WESTERN: i32 = 0x200;
/// Mask of the ten selectable Gallery List categories.
pub const ALL_CATEGORIES: i32 = 0x3ff;
/// Private-gallery category bit.
pub const CATEGORY_PRIVATE: i32 = 0x400;
/// Unknown-category sentinel bit.
pub const CATEGORY_UNKNOWN: i32 = 0x800;

struct CategoryDefinition {
    value: i32,
    names: &'static [&'static str],
}

const CATEGORY_DEFINITIONS: &[CategoryDefinition] = &[
    CategoryDefinition {
        value: CATEGORY_MISC,
        names: &["misc"],
    },
    CategoryDefinition {
        value: CATEGORY_DOUJINSHI,
        names: &["doujinshi"],
    },
    CategoryDefinition {
        value: CATEGORY_MANGA,
        names: &["manga"],
    },
    CategoryDefinition {
        value: CATEGORY_ARTIST_CG,
        names: &["artistcg", "Artist CG Sets", "Artist CG"],
    },
    CategoryDefinition {
        value: CATEGORY_GAME_CG,
        names: &["gamecg", "Game CG Sets", "Game CG"],
    },
    CategoryDefinition {
        value: CATEGORY_IMAGE_SET,
        names: &["imageset", "Image Sets", "Image Set"],
    },
    CategoryDefinition {
        value: CATEGORY_COSPLAY,
        names: &["cosplay"],
    },
    CategoryDefinition {
        value: CATEGORY_ASIAN_PORN,
        names: &["asianporn", "Asian Porn"],
    },
    CategoryDefinition {
        value: CATEGORY_NON_H,
        names: &["non-h"],
    },
    CategoryDefinition {
        value: CATEGORY_WESTERN,
        names: &["western"],
    },
    CategoryDefinition {
        value: CATEGORY_PRIVATE,
        names: &["private"],
    },
    CategoryDefinition {
        value: CATEGORY_UNKNOWN,
        names: &["unknown"],
    },
];

static TITLE_PREFIX: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:\([^)]*\)|\[[^]]*]|\{[^}]*\}|~[^~]*~|\s+)*")
        .expect("source-controlled Gallery title prefix must compile")
});

static TITLE_SUFFIX: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i:(?:\s+ch[^\n\r\u{0085}\u{2028}\u{2029}][\s\d-]+)?(?:\([^)]*\)|\[[^]]*]|\{[^}]*\}|~[^~]*~|\s+)*)(?:\r\n|[\n\r\u{0085}\u{2028}\u{2029}])?\z",
    )
        .expect("source-controlled Gallery title suffix must compile")
});

/// Resolves any canonical or alternate category alias without trimming.
///
/// Matching is ASCII case-insensitive because every defined alias is ASCII.
#[must_use]
pub fn category_from_alias(category: &str) -> Option<i32> {
    CATEGORY_DEFINITIONS.iter().find_map(|definition| {
        definition
            .names
            .iter()
            .any(|name| category.eq_ignore_ascii_case(name))
            .then_some(definition.value)
    })
}

/// Converts a category label to its bit, defaulting to unknown.
///
/// The input is not trimmed; HTML and JSON callers do their own exact
/// preprocessing before entering this shared rule.
#[must_use]
pub fn category_value(category: &str) -> i32 {
    category_from_alias(category).unwrap_or(CATEGORY_UNKNOWN)
}

/// Returns the canonical display label for a category bit.
///
/// Unknown masks and sentinels use the `unknown` label.
#[must_use]
pub fn category_name(category: i32) -> &'static str {
    CATEGORY_DEFINITIONS
        .iter()
        .find(|definition| definition.value == category)
        .map_or("unknown", |definition| definition.names[0])
}

/// Converts a remote exclusion mask to the selectable category mask,
/// or performs the inverse conversion.
#[must_use]
pub const fn invert_category(category: i32) -> i32 {
    !category & ALL_CATEGORIES
}

/// The color of the favorite icon, as `0xAARRGGBB`.
pub const FAVORITE_ICON_COLOR: u32 = 0xFFFF_3040;

/// The badge color of a category, as `0xAARRGGBB`; black for any value that
/// names no single selectable category.
#[must_use]
pub const fn category_color(category: i32) -> u32 {
    match category {
        CATEGORY_DOUJINSHI => 0xFFF4_4336,
        CATEGORY_MANGA => 0xFFFF_9800,
        CATEGORY_ARTIST_CG => 0xFFFB_C02D,
        CATEGORY_GAME_CG => 0xFF4C_AF50,
        CATEGORY_WESTERN => 0xFF8B_C34A,
        CATEGORY_NON_H => 0xFF21_96F3,
        CATEGORY_IMAGE_SET => 0xFF3F_51B5,
        CATEGORY_COSPLAY => 0xFF9C_27B0,
        CATEGORY_ASIAN_PORN => 0xFF95_75CD,
        CATEGORY_MISC => 0xFFF0_6292,
        _ => 0xFF00_0000,
    }
}

/// Applies the similar-gallery title cleanup.
///
/// Prefix and suffix delimiter groups are removed first. The suffix preserves
/// the case-insensitive `ch.` wildcard grammar, then the substring before the
/// final pipe is trimmed. Empty output becomes `None`.
#[must_use]
pub fn extract_gallery_title(full_title: Option<&str>) -> Option<String> {
    let title = full_title?;
    let title = TITLE_PREFIX.replace(title, "");
    let title = TITLE_SUFFIX.replace(&title, "");
    let title = title
        .rsplit_once('|')
        .map_or(title.as_ref(), |(before, _)| before)
        .trim();
    (!title.is_empty()).then(|| title.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn category_bits_labels_and_aliases_are_canonical() {
        let categories = [
            (CATEGORY_MISC, "misc", &["misc"][..]),
            (CATEGORY_DOUJINSHI, "doujinshi", &["doujinshi"][..]),
            (CATEGORY_MANGA, "manga", &["manga"][..]),
            (
                CATEGORY_ARTIST_CG,
                "artistcg",
                &["artistcg", "Artist CG Sets", "Artist CG"][..],
            ),
            (
                CATEGORY_GAME_CG,
                "gamecg",
                &["gamecg", "Game CG Sets", "Game CG"][..],
            ),
            (
                CATEGORY_IMAGE_SET,
                "imageset",
                &["imageset", "Image Sets", "Image Set"][..],
            ),
            (CATEGORY_COSPLAY, "cosplay", &["cosplay"][..]),
            (
                CATEGORY_ASIAN_PORN,
                "asianporn",
                &["asianporn", "Asian Porn"][..],
            ),
            (CATEGORY_NON_H, "non-h", &["non-h"][..]),
            (CATEGORY_WESTERN, "western", &["western"][..]),
            (CATEGORY_PRIVATE, "private", &["private"][..]),
            (CATEGORY_UNKNOWN, "unknown", &["unknown"][..]),
        ];

        assert_eq!(ALL_CATEGORIES, 0x3ff);
        for (value, canonical, aliases) in categories {
            assert_eq!(category_name(value), canonical);
            for alias in aliases {
                assert_eq!(category_from_alias(alias), Some(value));
                assert_eq!(
                    category_from_alias(&alias.to_ascii_uppercase()),
                    Some(value)
                );
                assert_eq!(category_value(alias), value);
            }
        }
        assert_eq!(category_from_alias(" misc "), None);
        assert_eq!(category_value(" misc "), CATEGORY_UNKNOWN);
        assert_eq!(category_from_alias("missing"), None);
        assert_eq!(category_name(-1), "unknown");
    }

    #[test]
    fn category_inversion_masks_every_non_selectable_bit() {
        assert_eq!(invert_category(0), ALL_CATEGORIES);
        assert_eq!(invert_category(ALL_CATEGORIES), 0);
        assert_eq!(invert_category(CATEGORY_MISC), 0x3fe);
        assert_eq!(invert_category(-1), 0);
        assert_eq!(invert_category(CATEGORY_PRIVATE), ALL_CATEGORIES);
    }

    #[test]
    fn title_cleanup_preserves_delimiter_chapter_pipe_and_empty_rules() {
        let cases = [
            (None, None),
            (Some(""), None),
            (Some(" \t\n "), None),
            (Some("Plain title"), Some("Plain title")),
            (Some("[Group] (Event) {Edition} ~Raw~ Title"), Some("Title")),
            (Some("Title CHx 1-23 [Digital] (Complete)"), Some("Title")),
            (Some("Title ch😀 1-2"), Some("Title")),
            (Some("Title ch\r 1-2"), Some("Title ch\r 1-2")),
            (Some("Romaji | English | Other"), Some("Romaji | English")),
            (Some("[Only] {metadata} ~here~"), None),
            (Some("Title [Digital]\u{2028}"), Some("Title")),
            (
                Some("Title [Digital]\u{2028}\u{2028}"),
                Some("Title [Digital]"),
            ),
            (
                Some("\u{2003} Unicode title \u{2003}"),
                Some("Unicode title"),
            ),
        ];
        for (input, expected) in cases {
            assert_eq!(extract_gallery_title(input), expected.map(str::to_owned));
        }
    }

    #[test]
    fn title_cleanup_drops_group_pipe_and_chapter_suffix() {
        assert_eq!(
            extract_gallery_title(Some("[Group] Title | Translation CHx 1-2")).as_deref(),
            Some("Title")
        );
    }

    #[test]
    fn category_colors_are_the_badge_colors() {
        assert_eq!(category_color(CATEGORY_DOUJINSHI), 0xFFF4_4336);
        assert_eq!(category_color(CATEGORY_MISC), 0xFFF0_6292);
        assert_eq!(category_color(CATEGORY_PRIVATE), 0xFF00_0000);
        assert_eq!(category_color(CATEGORY_UNKNOWN), 0xFF00_0000);
        assert_eq!(category_color(-1), 0xFF00_0000);
        assert_eq!(FAVORITE_ICON_COLOR, 0xFFFF_3040);
        let distinct: std::collections::HashSet<u32> =
            (0..10).map(|bit| category_color(1 << bit)).collect();
        assert_eq!(distinct.len(), 10);
    }
}
