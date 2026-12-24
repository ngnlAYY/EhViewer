//! What the gallery action sheet shows.

use crate::env::Failure;

/// The length a favorite note's counter counts to.
pub const NOTE_LIMIT: usize = 200;

/// An action the sheet offers.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Choice {
    /// Reads the gallery.
    Read,
    /// Adds the gallery to the downloads.
    Download,
    /// Removes the gallery's download.
    DeleteDownload,
    /// Adds the gallery to the favorites.
    Favorite,
    /// Removes the gallery from the favorites.
    Unfavorite,
    /// Moves the gallery's download to another label.
    Move,
}

/// What the sheet asks, one question at a time.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Sheet {
    /// The actions offered for the gallery.
    Actions {
        /// The gallery's title, as the title setting selects it.
        title: String,
        /// The actions, in menu order.
        actions: Vec<Choice>,
    },
    /// The label of a new download.
    DownloadLabel {
        /// The labels; the choice before the first is the default group. The
        /// answer says whether to remember the pick as the default label.
        labels: Vec<String>,
    },
    /// Where to put the gallery among the favorites.
    FavoriteSlot {
        /// The names of the ten cloud categories; the local favorites come
        /// before them.
        names: Vec<String>,
        /// Whether a first row removes the favorite.
        remove_row: bool,
        /// The slot the gallery is a favorite in now: `-2` none, `-1`
        /// local, `0..=9` a cloud category.
        current: i32,
        /// Whether the gallery is among the local favorites.
        local: bool,
        /// The note of the cloud favorite the field starts with.
        note: String,
    },
    /// Whether to remove the gallery's download.
    ConfirmRemove {
        /// The gallery's title.
        title: String,
        /// Whether the box to delete the files too starts checked.
        remove_files: bool,
    },
    /// The label to move the download to.
    MoveLabel {
        /// The labels; the choice before the first is the default group.
        labels: Vec<String>,
    },
    /// Whether to delete the download of an earlier version, with its files,
    /// after the newer one has finished.
    ReplaceEarlier {
        /// The earlier gallery's title, as the title setting selects it.
        title: String,
    },
}

/// A short message the sheet shows and forgets.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Notice {
    /// The gallery was added to the download list.
    Added,
    /// The gallery was added to the favorites.
    Favorited,
    /// It could not be added to the favorites.
    FavoriteFailed,
    /// The gallery was removed from the favorites.
    Unfavorited,
    /// It could not be removed from the favorites.
    UnfavoriteFailed,
    /// A download, a removal or a move failed.
    Failed(Failure),
}

/// What the sheet shows.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct View {
    /// The question being asked.
    pub sheet: Option<Sheet>,
    /// The message being shown.
    pub notice: Option<Notice>,
}
