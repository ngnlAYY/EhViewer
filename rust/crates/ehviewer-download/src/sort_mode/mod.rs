//! How the download list is ordered.
//!
//! The mode is stored as one integer: the group bit, the field code and the
//! direction ([`SortMode::encode`]).

pub use ehviewer_domain::display_rules::DownloadSort as SortMode;
pub use ehviewer_domain::download_catalog::{
    DownloadSortField as SortField, DownloadSortOrder as SortOrder,
};

/// The stored flag of [`DEFAULT`].
pub const DEFAULT_FLAG: i32 = 5;

/// Newest first, ungrouped.
pub const DEFAULT: SortMode = SortMode {
    field: SortField::Time,
    order: SortOrder::Descending,
    group: false,
};

/// The modes the sort menu offers, in menu order.
#[must_use]
pub fn menu() -> [SortMode; 8] {
    [
        DEFAULT,
        mode(SortField::Time, SortOrder::Ascending),
        mode(SortField::GalleryId, SortOrder::Descending),
        mode(SortField::GalleryId, SortOrder::Ascending),
        mode(SortField::Title, SortOrder::Ascending),
        mode(SortField::Title, SortOrder::Descending),
        mode(SortField::Pages, SortOrder::Ascending),
        mode(SortField::Pages, SortOrder::Descending),
    ]
}

fn mode(field: SortField, order: SortOrder) -> SortMode {
    SortMode {
        field,
        order,
        group: false,
    }
}

#[cfg(test)]
mod tests;
