//! The gallery detail body's buttons, chips and rating.
//!
//! Read opens the reader where reading stopped once the page is loaded or
//! the gallery is downloaded. Download starts a download of the loaded
//! gallery, updates the download when the gallery gained pages, or asks to
//! remove the download it has. The category chip lists
//! the category, unless the gallery is private or its category none or
//! unknown; the uploader chip lists the uploader's galleries, and its icon
//! asks to filter the uploader out, then remembers the filter and says so,
//! unless the uploader is missing or disowned. The information card shows
//! the loaded page's sheet. Rating asks a guest to sign in first, else asks
//! for a rating and sends it; a rating that worked keeps and shows the
//! site's answer and says so, one that failed says it failed.
//! [`ehviewer_domain::display_rules::rating_bucket`] picks the rating's text.
//!
//! Nothing is kept between steps: each action carries the facts its step
//! reads. The gallery, the download, the filters, the dialogs and the site's
//! requests stay with the caller.

use ehviewer_domain::gallery_rules::{CATEGORY_PRIVATE, CATEGORY_UNKNOWN};

/// The category the app gives a gallery with none, the home page's.
const CATEGORY_NONE: i32 = -1;
/// The uploader the site names for a gallery whose uploader left.
const DISOWNED: &str = "(Disowned)";

/// Whether the gallery's page has loaded, and what is known of its download.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Page {
    /// The page has not loaded.
    Pending,
    /// The page has loaded.
    Loaded {
        /// Whether the gallery is downloaded.
        downloaded: bool,
        /// Whether the downloaded gallery has fewer pages than the page.
        outdated: bool,
    },
}

/// What happened, or what an effect the caller ran found.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Action {
    /// Read was tapped.
    ReadTapped {
        /// Whether the page is loaded.
        loaded: bool,
        /// Whether the gallery is downloaded.
        downloaded: bool,
    },
    /// Download was tapped.
    DownloadTapped(Page),
    /// The category chip was tapped, with the gallery's category.
    CategoryTapped {
        /// The gallery's category.
        category: i32,
    },
    /// The uploader chip was tapped.
    UploaderTapped {
        /// The gallery's uploader.
        uploader: Option<String>,
    },
    /// The uploader chip's icon was tapped.
    BlockUploaderTapped {
        /// The gallery's uploader.
        uploader: Option<String>,
    },
    /// Filtering the uploader was confirmed.
    FilterConfirmed,
    /// The information card was tapped.
    InfoTapped {
        /// Whether the page is loaded.
        loaded: bool,
    },
    /// The rating was tapped.
    RateTapped {
        /// Whether the user is a guest.
        guest: bool,
    },
    /// A rating was chosen.
    RatingChosen,
    /// The rating was sent.
    RateFinished {
        /// Whether it failed.
        failed: bool,
    },
}

/// What the caller runs, in order.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Effect {
    /// Open the reader where reading stopped.
    OpenReader,
    /// Start downloading the gallery.
    StartDownload,
    /// Ask to remove the gallery's download.
    ConfirmRemoveDownload,
    /// List the gallery's category.
    ListCategory,
    /// List the uploader's galleries.
    ListUploader,
    /// Ask to filter the uploader out; report [`Action::FilterConfirmed`].
    ConfirmFilterUploader,
    /// Remember the uploader filter.
    RememberFilter,
    /// Say the filter was added.
    SayFilterAdded,
    /// Show the page's information sheet.
    ShowInfo,
    /// Say to sign in first.
    SaySignInFirst,
    /// Ask for a rating; report [`Action::RatingChosen`].
    AskRating,
    /// Send the rating; report [`Action::RateFinished`].
    RateGallery,
    /// Keep the site's new rating on the gallery.
    KeepRating,
    /// Show the new rating.
    ShowRating,
    /// Say the rating worked.
    SayRated,
    /// Say the rating failed.
    SayRateFailed,
}

/// Whether the chip lists `category`: not a private gallery, nor one with
/// no or an unknown category.
const fn listed_category(category: i32) -> bool {
    !matches!(
        category,
        CATEGORY_NONE | CATEGORY_PRIVATE | CATEGORY_UNKNOWN
    )
}

/// Whether `uploader` names someone: present, not empty and not disowned.
fn named(uploader: Option<&str>) -> bool {
    uploader.is_some_and(|uploader| !uploader.is_empty() && uploader != DISOWNED)
}

/// The effects to run for one action, in order.
#[must_use]
pub fn update(action: &Action) -> Vec<Effect> {
    use Effect::{
        AskRating, ConfirmFilterUploader, ConfirmRemoveDownload, KeepRating, ListCategory,
        ListUploader, OpenReader, RateGallery, RememberFilter, SayFilterAdded, SayRateFailed,
        SayRated, SaySignInFirst, ShowInfo, ShowRating, StartDownload,
    };
    match action {
        Action::ReadTapped { loaded, downloaded } if *loaded || *downloaded => vec![OpenReader],
        Action::DownloadTapped(
            Page::Loaded {
                downloaded: false, ..
            }
            | Page::Loaded {
                downloaded: true,
                outdated: true,
            },
        ) => vec![StartDownload],
        Action::DownloadTapped(Page::Loaded {
            downloaded: true,
            outdated: false,
        }) => vec![ConfirmRemoveDownload],
        Action::CategoryTapped { category } if listed_category(*category) => vec![ListCategory],
        Action::UploaderTapped { uploader } if named(uploader.as_deref()) => vec![ListUploader],
        Action::BlockUploaderTapped { uploader } if named(uploader.as_deref()) => {
            vec![ConfirmFilterUploader]
        }
        Action::FilterConfirmed => vec![RememberFilter, SayFilterAdded],
        Action::InfoTapped { loaded: true } => vec![ShowInfo],
        Action::RateTapped { guest: true } => vec![SaySignInFirst],
        Action::RateTapped { guest: false } => vec![AskRating],
        Action::RatingChosen => vec![RateGallery],
        Action::RateFinished { failed: true } => vec![SayRateFailed],
        Action::RateFinished { failed: false } => vec![KeepRating, ShowRating, SayRated],
        Action::ReadTapped { .. }
        | Action::DownloadTapped(Page::Pending)
        | Action::CategoryTapped { .. }
        | Action::UploaderTapped { .. }
        | Action::BlockUploaderTapped { .. }
        | Action::InfoTapped { loaded: false } => Vec::new(),
    }
}

#[cfg(test)]
mod tests;
