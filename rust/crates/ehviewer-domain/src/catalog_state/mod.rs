//! Search controls and cursor transitions.

/// The mode of a gallery list, from the home list to the toplists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GalleryListMode {
    /// Main gallery catalog.
    Normal,
    /// Galleries from one uploader.
    Uploader,
    /// Galleries carrying one tag.
    Tag,
    /// Site-specific popular catalog.
    WhatsHot,
    /// Reverse image-search form.
    ImageSearch,
    /// Watched-tag subscription catalog.
    Subscription,
    /// Public-site toplist.
    Toplist,
}

impl GalleryListMode {
    /// Every mode, at the position of its code.
    const ALL: [Self; 7] = [
        Self::Normal,
        Self::Uploader,
        Self::Tag,
        Self::WhatsHot,
        Self::ImageSearch,
        Self::Subscription,
        Self::Toplist,
    ];

    /// The number that stands for the mode in saved and passed list states.
    #[must_use]
    pub const fn code(self) -> i32 {
        self as i32
    }

    /// The mode of `code`, `None` outside the list modes.
    #[must_use]
    pub fn from_code(code: i32) -> Option<Self> {
        usize::try_from(code)
            .ok()
            .and_then(|index| Self::ALL.get(index).copied())
    }
}

/// Cursor fields shared by gallery and favorites lists.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
pub struct Navigation {
    /// Previous cursor, including empty strings.
    pub previous: Option<String>,
    /// Next cursor, including empty strings.
    pub next: Option<String>,
    /// Date or zero-based page string.
    pub seek: Option<String>,
    /// Random range selector.
    pub range: i32,
}

/// A state transition.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// Replace one cursor and clear range and seek.
    Index {
        /// The new cursor, absent when the list has no further page.
        cursor: Option<String>,
        /// `true` replaces the next cursor, `false` the previous cursor.
        forward: bool,
    },
    /// Clear cursors and seek while replacing the range.
    Range(i32),
    /// Set the next cursor to two and keep the supplied date verbatim.
    Seek(String),
    /// Replace only the seek value with the one-based page, using wrapping
    /// 32-bit arithmetic.
    Page(i32),
}

impl Navigation {
    /// Returns the state after `action`, with no URL building or side effects.
    #[must_use]
    pub fn apply(&self, action: &Action) -> Self {
        let mut state = self.clone();
        match action {
            Action::Index { cursor, forward } => {
                state.next = cursor.clone().filter(|_| *forward);
                state.previous = cursor.clone().filter(|_| !*forward);
                state.seek = None;
                state.range = 0;
            }
            Action::Range(range) => {
                state = Self {
                    range: *range,
                    ..Self::default()
                };
            }
            Action::Seek(date) => {
                state = Self {
                    next: Some("2".to_string()),
                    seek: Some(date.clone()),
                    ..Self::default()
                };
            }
            Action::Page(page) => {
                let page = page.wrapping_sub(1);
                state.seek = (page != 0).then(|| page.to_string());
            }
        }
        state
    }
}

/// How many pages a toplist has.
pub const TOPLIST_PAGES: i32 = 200;

/// Whether `page`, counted from one, is one of a toplist's pages.
#[must_use]
pub const fn valid_toplist_page(page: i32) -> bool {
    page >= 1 && page <= TOPLIST_PAGES
}

/// Toggles `bit` in a flag set: the bitwise exclusive or of both values.
#[must_use]
pub const fn toggle(value: i32, bit: i32) -> i32 {
    value ^ bit
}

/// The rating picker index of a minimum rating: the rating minus one, never
/// below zero, using wrapping 32-bit arithmetic.
#[must_use]
pub const fn rating_index(rating: i32) -> i32 {
    let index = rating.wrapping_sub(1);
    if index < 0 { 0 } else { index }
}

/// The minimum rating of a rating picker index: zero stays zero (no minimum),
/// every other index is one more, using wrapping 32-bit arithmetic.
#[must_use]
pub const fn rating_value(index: i32) -> i32 {
    if index == 0 { 0 } else { index.wrapping_add(1) }
}

/// Clamps an edited minimum page count to `0..=1000`.
#[must_use]
pub fn minimum_pages(value: i32) -> i32 {
    value.clamp(0, 1000)
}

/// Clamps an edited maximum page count to `0..=2000`.
#[must_use]
pub fn maximum_pages(value: i32) -> i32 {
    value.clamp(0, 2000)
}

/// Why an advanced-search page range is not accepted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageRangeError {
    /// A maximum below ten pages is too small to search.
    MaximumTooSmall,
    /// The minimum exceeds half of the maximum, or lies within twenty pages of it.
    MinimumTooLarge,
}

/// Checks an advanced-search page range; a zero maximum means no upper bound
/// and a zero minimum no lower bound, so both are accepted.
#[must_use]
pub fn page_range_error(minimum: i32, maximum: i32) -> Option<PageRangeError> {
    if maximum == 0 {
        None
    } else if minimum == 0 {
        (maximum < 10).then_some(PageRangeError::MaximumTooSmall)
    } else {
        (minimum > (maximum / 2).min(maximum.wrapping_sub(20)))
            .then_some(PageRangeError::MinimumTooLarge)
    }
}

/// The neighbouring pages of a toplist page, counted from one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Neighbors {
    /// The page before, when it exists.
    pub previous: Option<i32>,
    /// The page after, when it exists.
    pub next: Option<i32>,
}

/// Returns the pages around `page` that are real toplist pages, using
/// wrapping 32-bit arithmetic for the neighbours.
#[must_use]
pub const fn toplist_neighbors(page: i32) -> Neighbors {
    let previous = page.wrapping_sub(1);
    let next = page.wrapping_add(1);
    Neighbors {
        previous: if previous > 0 { Some(previous) } else { None },
        next: if next <= TOPLIST_PAGES {
            Some(next)
        } else {
            None
        },
    }
}

/// The one-based page shown for a zero-based page, using wrapping 32-bit
/// arithmetic.
#[must_use]
pub const fn display_page(zero_based: i32) -> i32 {
    zero_based.wrapping_add(1)
}

/// The milliseconds of a day.
const DAY_MILLIS: i64 = 86_400_000;

/// The day the site's first gallery was posted, 2007-03-21, as its UTC
/// midnight in milliseconds since the Unix epoch.
pub const FIRST_DAY: i64 = 1_174_435_200_000;

/// The days a date jump offers at `now_millis`, as UTC midnights in
/// milliseconds since the Unix epoch: from the site's first day to the day
/// before today in UTC.
#[must_use]
pub fn seek_days(now_millis: i64) -> std::ops::RangeInclusive<i64> {
    let today = now_millis.div_euclid(DAY_MILLIS) * DAY_MILLIS;
    FIRST_DAY..=today - DAY_MILLIS
}

#[cfg(test)]
mod tests;
