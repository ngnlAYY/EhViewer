//! Download-catalog sorting and filtering.
//!
//! The caller owns database rows, UI state, labels, settings persistence and
//! list mutation. This module compares and matches borrowed views of those
//! rows, so ordering and filtering a list copies nothing.

use std::cmp::Ordering;

use crate::gallery_rules::suitable_title;

/// Borrowed display facts for one download row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DownloadCatalogEntry<'a> {
    /// Stable gallery identifier.
    pub gallery_id: i64,
    /// Optional primary title.
    pub title: Option<&'a str>,
    /// Optional Japanese title.
    pub title_jpn: Option<&'a str>,
    /// Signed timestamp used by the catalog ordering.
    pub time: i64,
    /// Signed page count used by the catalog ordering.
    pub pages: i32,
    /// Optional custom download label.
    pub label: Option<&'a str>,
    /// Download-state discriminator.
    pub state: i32,
    /// Source-ordered artist values used by artist grouping.
    pub artists: &'a [String],
    /// Source-ordered simple tags searched by the keyword filter.
    pub simple_tags: &'a [String],
}

/// Primary download sort field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DownloadSortField {
    /// Order by gallery identifier.
    GalleryId,
    /// Order by the selected display title.
    Title,
    /// Order by the timestamp.
    Time,
    /// Order by page count, with timestamp as the tie-breaker.
    Pages,
}

/// Primary download sort direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DownloadSortOrder {
    /// Keep the primary comparison in ascending order.
    Ascending,
    /// Reverse only the primary comparison.
    Descending,
}

/// How the catalog is ordered; the settings store it as one integer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DownloadSort {
    /// The primary field.
    pub field: DownloadSortField,
    /// The primary direction.
    pub order: DownloadSortOrder,
    /// Whether download labels group first.
    pub group: bool,
}

impl DownloadSort {
    /// The stored flag: the group bit at bit 4, the field code from bit 1
    /// (gallery id 0, title 1, time 2, pages 4) and the direction at bit 0
    /// (descending 1).
    #[must_use]
    pub const fn encode(self) -> i32 {
        let field = match self.field {
            DownloadSortField::GalleryId => 0,
            DownloadSortField::Title => 1,
            DownloadSortField::Time => 2,
            DownloadSortField::Pages => 4,
        };
        let order = match self.order {
            DownloadSortOrder::Ascending => 0,
            DownloadSortOrder::Descending => 1,
        };
        let group = if self.group { 16 } else { 0 };
        group | field << 1 | order
    }

    /// Reads a stored flag; an unknown field code means time, and the group
    /// bit is set only for flags from 16 to 31.
    #[must_use]
    pub const fn decode(flag: i32) -> Self {
        Self {
            field: match (flag & 0xf) >> 1 {
                0 => DownloadSortField::GalleryId,
                1 => DownloadSortField::Title,
                4 => DownloadSortField::Pages,
                _ => DownloadSortField::Time,
            },
            order: if flag & 1 == 0 {
                DownloadSortOrder::Ascending
            } else {
                DownloadSortOrder::Descending
            },
            group: flag >> 4 == 1,
        }
    }
}

/// The grouping of the download list: by label or by artist. Saved state holds
/// the variant name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
pub enum DownloadFilterMode {
    /// Downloads are grouped by their label.
    Custom,
    /// Downloads are grouped by their artists; rows without one form the
    /// unlabeled group.
    Artist,
}

impl DownloadFilterMode {
    /// The mode a new installation starts with.
    pub const DEFAULT: Self = Self::Artist;

    /// The stored flag.
    #[must_use]
    pub const fn flag(self) -> i32 {
        match self {
            Self::Custom => 0,
            Self::Artist => 1,
        }
    }

    /// The mode of a stored flag; `None` for an unknown flag.
    #[must_use]
    pub const fn from_flag(flag: i32) -> Option<Self> {
        match flag {
            0 => Some(Self::Custom),
            1 => Some(Self::Artist),
            _ => None,
        }
    }
}

/// Which catalog rows are visible.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DownloadFilter<'a> {
    /// Selected custom-label or artist grouping mode.
    pub mode: DownloadFilterMode,
    /// Selected label; `None` matches unlabeled rows (or artist-less rows) and empty matches all.
    pub label: Option<&'a str>,
    /// Required state, or `-1` to accept every state.
    pub state: i32,
    /// Case-insensitive title and tag search text.
    pub keyword: &'a str,
}

/// The order of two rows under `sort`; `prefer_japanese` selects the title
/// that title ordering compares. Equal rows keep their order in a stable sort.
#[must_use]
pub fn compare_downloads(
    left: &DownloadCatalogEntry<'_>,
    right: &DownloadCatalogEntry<'_>,
    sort: DownloadSort,
    prefer_japanese: bool,
) -> Ordering {
    if sort.group {
        let grouped = compare_optional_utf16(left.label, right.label);
        if grouped != Ordering::Equal {
            return grouped;
        }
    }

    let mut primary = match sort.field {
        DownloadSortField::GalleryId => left.gallery_id.cmp(&right.gallery_id),
        DownloadSortField::Title => compare_utf16(
            suitable_title(left.title, left.title_jpn, prefer_japanese),
            suitable_title(right.title, right.title_jpn, prefer_japanese),
        ),
        DownloadSortField::Time => left.time.cmp(&right.time),
        DownloadSortField::Pages => left.pages.cmp(&right.pages),
    };
    if sort.order == DownloadSortOrder::Descending {
        primary = primary.reverse();
    }
    if primary == Ordering::Equal && sort.field == DownloadSortField::Pages {
        right.time.cmp(&left.time)
    } else {
        primary
    }
}

/// The test of whether a row is visible under `filter`. The search text is
/// folded once for all rows.
pub fn download_matcher(filter: DownloadFilter<'_>) -> impl Fn(&DownloadCatalogEntry<'_>) -> bool {
    let keyword = filter.keyword.to_lowercase();
    move |entry| {
        let group_matches = match filter.mode {
            DownloadFilterMode::Custom => filter.label == Some("") || entry.label == filter.label,
            DownloadFilterMode::Artist => match filter.label {
                None => entry.artists.is_empty(),
                Some("") => true,
                Some(label) => entry.artists.iter().any(|artist| artist == label),
            },
        };
        group_matches
            && (filter.state == -1 || entry.state == filter.state)
            && matches_keyword(entry, &keyword)
    }
}

fn compare_optional_utf16(left: Option<&str>, right: Option<&str>) -> Ordering {
    match (left, right) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Less,
        (Some(_), None) => Ordering::Greater,
        (Some(left), Some(right)) => compare_utf16(left, right),
    }
}

fn compare_utf16(left: &str, right: &str) -> Ordering {
    left.encode_utf16().cmp(right.encode_utf16())
}

/// Whether a title or a tag contains the lowercase `keyword`. A row without
/// any title or tag matches no keyword, not even the empty one.
fn matches_keyword(entry: &DownloadCatalogEntry<'_>, keyword: &str) -> bool {
    let tags = entry.simple_tags.iter().map(String::as_str);
    let mut values = entry.title.into_iter().chain(entry.title_jpn).chain(tags);
    if keyword.is_empty() {
        values.next().is_some()
    } else {
        values.any(|value| value.to_lowercase().contains(keyword))
    }
}

#[cfg(test)]
mod tests;
