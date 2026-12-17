//! Download-catalog sorting and filtering.
//!
//! The caller owns database rows, UI state, labels, settings persistence and list
//! mutation. This module receives immutable display snapshots and returns only
//! ordered or visible gallery identifiers.

use std::cmp::Ordering;

/// Immutable display facts for one download row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DownloadCatalogEntry {
    /// Stable gallery identifier used to project the final order.
    pub gallery_id: i64,
    /// Optional primary title.
    pub title: Option<String>,
    /// Optional Japanese title.
    pub title_jpn: Option<String>,
    /// Signed timestamp used by the catalog ordering.
    pub time: i64,
    /// Signed page count used by the catalog ordering.
    pub pages: i32,
    /// Optional custom download label.
    pub label: Option<String>,
    /// Download-state discriminator.
    pub state: i32,
    /// Source-ordered artist values used by artist grouping.
    pub artists: Vec<String>,
    /// Source-ordered simple tags searched by the keyword filter.
    pub simple_tags: Vec<String>,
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

/// How the catalog is ordered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DownloadSort {
    /// Selected primary sort field.
    pub field: DownloadSortField,
    /// Selected primary sort direction.
    pub order: DownloadSortOrder,
    /// Whether optional labels form the first stable grouping key.
    pub group_by_download_label: bool,
    /// Whether a non-empty Japanese title is preferred.
    pub prefer_japanese_title: bool,
}

/// Download grouping mode used by filtering.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DownloadFilterMode {
    /// Match the custom label.
    Custom,
    /// Match an artist value, including the unlabeled sentinel.
    Artist,
}

/// Which catalog rows are visible.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DownloadFilter {
    /// Selected custom-label or artist grouping mode.
    pub mode: DownloadFilterMode,
    /// Selected label; `None` matches unlabeled rows (or artist-less rows) and empty matches all.
    pub label: Option<String>,
    /// Required state, or `-1` to accept every state.
    pub state: i32,
    /// Case-insensitive title and tag search text.
    pub keyword: String,
}

/// Returns the gallery identifiers in one stable complete ordering without
/// mutating the snapshot.
#[must_use]
pub fn sort_download_catalog(entries: &[DownloadCatalogEntry], sort: &DownloadSort) -> Vec<i64> {
    let mut entries: Vec<&DownloadCatalogEntry> = entries.iter().collect();
    entries.sort_by(|left, right| compare_entries(left, right, sort));
    entries.into_iter().map(|entry| entry.gallery_id).collect()
}

/// Returns the visible gallery identifiers in snapshot order without
/// reordering it.
#[must_use]
pub fn filter_download_catalog(
    entries: &[DownloadCatalogEntry],
    filter: &DownloadFilter,
) -> Vec<i64> {
    entries
        .iter()
        .filter(|entry| matches_filter(entry, filter))
        .map(|entry| entry.gallery_id)
        .collect()
}

fn compare_entries(
    left: &DownloadCatalogEntry,
    right: &DownloadCatalogEntry,
    sort: &DownloadSort,
) -> Ordering {
    if sort.group_by_download_label {
        let grouped = compare_optional_utf16(left.label.as_deref(), right.label.as_deref());
        if grouped != Ordering::Equal {
            return grouped;
        }
    }

    let mut primary = match sort.field {
        DownloadSortField::GalleryId => left.gallery_id.cmp(&right.gallery_id),
        DownloadSortField::Title => compare_utf16(
            suitable_title(left, sort.prefer_japanese_title),
            suitable_title(right, sort.prefer_japanese_title),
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

fn suitable_title(entry: &DownloadCatalogEntry, prefer_japanese: bool) -> &str {
    let (preferred, other) = if prefer_japanese {
        (&entry.title_jpn, &entry.title)
    } else {
        (&entry.title, &entry.title_jpn)
    };
    preferred
        .as_deref()
        .filter(|title| !title.is_empty())
        .or(other.as_deref())
        .unwrap_or("")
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

fn matches_filter(entry: &DownloadCatalogEntry, filter: &DownloadFilter) -> bool {
    let group_matches = match filter.mode {
        DownloadFilterMode::Custom => {
            filter.label.as_deref() == Some("") || entry.label == filter.label
        }
        DownloadFilterMode::Artist => match filter.label.as_deref() {
            None => entry.artists.is_empty(),
            Some("") => true,
            Some(label) => entry.artists.iter().any(|artist| artist == label),
        },
    };
    group_matches
        && (filter.state == -1 || entry.state == filter.state)
        && entry_matches_keyword(entry, &filter.keyword)
}

fn entry_matches_keyword(entry: &DownloadCatalogEntry, keyword: &str) -> bool {
    entry
        .title
        .as_deref()
        .is_some_and(|title| contains_ignore_case(title, keyword))
        || entry
            .title_jpn
            .as_deref()
            .is_some_and(|title| contains_ignore_case(title, keyword))
        || entry
            .simple_tags
            .iter()
            .any(|tag| contains_ignore_case(tag, keyword))
}

fn contains_ignore_case(value: &str, keyword: &str) -> bool {
    value.to_lowercase().contains(&keyword.to_lowercase())
}

#[cfg(test)]
mod tests {
    use super::{
        DownloadCatalogEntry, DownloadFilter, DownloadFilterMode, DownloadSort, DownloadSortField,
        DownloadSortOrder, filter_download_catalog, sort_download_catalog,
    };

    #[test]
    fn sorts_pages_with_time_descending_ties_and_optional_label_groups() {
        let entries = vec![
            entry(1, 10, 100, Some("b")),
            entry(2, 10, 200, Some("a")),
            entry(3, 5, 300, None),
            entry(4, 10, 300, Some("a")),
        ];
        let mut sort = DownloadSort {
            field: DownloadSortField::Pages,
            order: DownloadSortOrder::Ascending,
            group_by_download_label: false,
            prefer_japanese_title: false,
        };
        assert_eq!(sort_download_catalog(&entries, &sort), vec![3, 4, 2, 1]);

        sort.group_by_download_label = true;
        assert_eq!(sort_download_catalog(&entries, &sort), vec![3, 4, 2, 1]);
    }

    #[test]
    fn title_sort_uses_the_selected_fallback_and_utf16_order() {
        let mut first = entry(1, 1, 1, None);
        first.title = Some("z".to_owned());
        first.title_jpn = Some("あ".to_owned());
        let mut second = entry(2, 1, 1, None);
        second.title = Some("a".to_owned());
        let entries = vec![first, second];
        let mut sort = DownloadSort {
            field: DownloadSortField::Title,
            order: DownloadSortOrder::Ascending,
            group_by_download_label: false,
            prefer_japanese_title: false,
        };
        assert_eq!(sort_download_catalog(&entries, &sort), vec![2, 1]);
        sort.prefer_japanese_title = true;
        assert_eq!(sort_download_catalog(&entries, &sort), vec![2, 1]);
    }

    #[test]
    fn filters_custom_artist_state_and_keyword_without_reordering() {
        let mut first = entry(1, 1, 1, Some("saved"));
        first.state = 3;
        first.title = Some("Example Title".to_owned());
        first.artists = vec!["alice".to_owned()];
        let mut second = entry(2, 1, 1, None);
        second.state = 4;
        second.simple_tags = vec!["language:Example".to_owned()];
        let entries = vec![first, second];

        let custom = DownloadFilter {
            mode: DownloadFilterMode::Custom,
            label: Some("saved".to_owned()),
            state: 3,
            keyword: "example".to_owned(),
        };
        assert_eq!(filter_download_catalog(&entries, &custom), vec![1]);

        let artist = DownloadFilter {
            mode: DownloadFilterMode::Artist,
            label: None,
            state: -1,
            keyword: "example".to_owned(),
        };
        assert_eq!(filter_download_catalog(&entries, &artist), vec![2]);
    }

    fn entry(gallery_id: i64, pages: i32, time: i64, label: Option<&str>) -> DownloadCatalogEntry {
        DownloadCatalogEntry {
            gallery_id,
            title: None,
            title_jpn: None,
            time,
            pages,
            label: label.map(str::to_owned),
            state: 0,
            artists: Vec::new(),
            simple_tags: Vec::new(),
        }
    }

    #[test]
    fn filters_match_the_artist_label_and_the_japanese_title() {
        let mut first = entry(1, 1, 1, None);
        first.artists = vec!["alice".to_owned(), "bob".to_owned()];
        first.title_jpn = Some("あいう".to_owned());
        let second = entry(2, 1, 1, None);
        let entries = vec![first, second];
        let filter = |label: Option<&str>, keyword: &str| DownloadFilter {
            mode: DownloadFilterMode::Artist,
            label: label.map(str::to_owned),
            state: -1,
            keyword: keyword.to_owned(),
        };
        assert_eq!(
            filter_download_catalog(&entries, &filter(Some("bob"), "")),
            vec![1]
        );
        assert_eq!(
            filter_download_catalog(&entries, &filter(Some("carol"), "")),
            Vec::<i64>::new()
        );
        assert_eq!(
            filter_download_catalog(&entries, &filter(Some(""), "あ")),
            vec![1]
        );
    }
}
