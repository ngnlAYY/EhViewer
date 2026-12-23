//! What the search filter and the quick searches show.

pub use ehviewer_domain::catalog_state::PageRangeError;

/// One category chip of the search filter.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CategoryChip {
    /// The category's bit.
    pub category: i32,
    /// Whether searches include it.
    pub selected: bool,
}

/// An advanced search option that is a switch.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AdvancedFlag {
    /// Include the galleries the site expunged.
    ShowExpunged,
    /// Only the galleries that have a torrent.
    OnlyWithTorrents,
    /// Do not apply the language filter.
    DisableLanguageFilter,
    /// Do not apply the uploader filter.
    DisableUploaderFilter,
    /// Do not apply the tag filter.
    DisableTagFilter,
}

impl AdvancedFlag {
    /// Every switch, in the order the filter shows them.
    pub const ALL: [Self; 5] = [
        Self::ShowExpunged,
        Self::OnlyWithTorrents,
        Self::DisableLanguageFilter,
        Self::DisableUploaderFilter,
        Self::DisableTagFilter,
    ];

    /// The switch's bit in the stored option set.
    #[must_use]
    pub const fn bit(self) -> i32 {
        match self {
            Self::ShowExpunged => 0x1,
            Self::OnlyWithTorrents => 0x2,
            Self::DisableLanguageFilter => 0x4,
            Self::DisableUploaderFilter => 0x8,
            Self::DisableTagFilter => 0x10,
        }
    }
}

/// The search filter: what a new search starts with.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SearchFilter {
    /// The ten categories with the selected ones first.
    pub categories: Vec<CategoryChip>,
    /// The language filter: an index of the language table, -1 for any.
    pub language: i32,
    /// The index of the minimum rating in the rating picker.
    pub rating_index: i32,
    /// The minimum page count, 0 for none.
    pub page_from: i32,
    /// The maximum page count, 0 for none.
    pub page_to: i32,
    /// The switches that are on.
    pub flags: Vec<AdvancedFlag>,
}

/// One quick search of the sheet.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct QuickRow {
    /// The store's id, which keys the row.
    pub id: i64,
    /// The name, with the progress it ends with.
    pub name: String,
}

/// The quick search sheet.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct QuickSheet {
    /// The saved quick searches, in order.
    pub rows: Vec<QuickRow>,
    /// Whether they loaded, so an empty sheet shows its tip.
    pub loaded: bool,
    /// Whether the add button works: no load is running or has failed.
    pub add_enabled: bool,
}

/// Why the name dialog keeps its input.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NameRejection {
    /// The name is empty.
    Empty,
    /// A saved quick search has the name.
    Taken,
}

/// A short message the screen shows and forgets.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Notice {
    /// An image search cannot be saved as a quick search.
    ImageSearchNotQuickSearch,
    /// The list is already saved, under the name.
    DuplicateQuickSearch(String),
}
