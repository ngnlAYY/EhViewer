//! The records of the downloads screen's surface.

use super::super::appearance::CategoryColor;
use super::super::gallery_list::{ActionsSnapshot, ListLayout};
use super::super::images::ThumbnailKey;
use super::super::list_search::BarSnapshot;
use super::super::rows::RowPatch;
use super::super::update::UpdateDialogSnapshot;
use super::super::version_check::VersionCheckSnapshot;

/// What the card's button does.
#[derive(Clone, Copy, Debug, Eq, PartialEq, uniffi::Enum)]
pub enum DownloadsButton {
    /// Starts the download.
    Start,
    /// Stops the download.
    Stop,
    /// The download is done; the button only shows that.
    Done,
}

/// The progress of a running download.
#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum DownloadsProgress {
    /// The download does not run.
    Idle,
    /// The download runs before its pages are counted.
    Preparing,
    /// The download runs.
    Running {
        /// The pages stored over the pages in all, such as `3/10`.
        counts: String,
        /// The transfer speed, such as `1.5 MiB/S`.
        speed: String,
        /// How far the download has come, from zero to one.
        fraction: f32,
    },
}

/// One download of the list, with every text ready to display.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct DownloadsCard {
    /// The gallery's identifier, the key of the card.
    pub gid: i64,
    /// The title the title setting selects.
    pub title: String,
    /// The uploader; empty for none.
    pub uploader: String,
    /// Whether the gallery is disowned, which dims the uploader.
    pub disowned: bool,
    /// The rating from zero to five; negative when unavailable.
    pub rating: f32,
    /// The category's badge.
    pub badge: CategoryColor,
    /// Whether the gallery is a favorite.
    pub favorite: bool,
    /// The cover.
    pub thumbnail: ThumbnailKey,
    /// The state at the end of the uploader's line, such as `12P` or
    /// `Waiting`; empty while the download runs.
    pub status: String,
    /// The progress line of a running download.
    pub progress: DownloadsProgress,
    /// The page count as the grid's badge shows it, with the page the reader
    /// stopped at when it was read; `None` when the count is not known.
    pub badge_pages: Option<String>,
    /// What the card's button does.
    pub button: DownloadsButton,
    /// Whether the download is selected.
    pub checked: bool,
    /// What the mark of a newer version says to a screen reader; none shows no
    /// mark.
    #[uniffi(default = None)]
    pub newer: Option<String>,
    /// The pill that replaces that mark on a list card and opens the update
    /// dialog; it cannot be tapped while cards select.
    #[uniffi(default = None)]
    pub update: Option<DownloadsPill>,
}

/// What a card's pill says about the update.
#[derive(Clone, Copy, Debug, Eq, PartialEq, uniffi::Enum)]
pub enum DownloadsPillKind {
    /// An update is available and not judged.
    Available,
    /// The update can keep pages.
    Incremental,
    /// Every page has to be downloaded.
    Full,
}

/// The pill of a card whose gallery has a newer version.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct DownloadsPill {
    /// What it says.
    pub kind: DownloadsPillKind,
    /// Its text.
    pub text: String,
}

/// What fills the list's area.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Enum)]
pub enum DownloadsBody {
    /// The download list is not prepared yet.
    Restoring,
    /// No download matches.
    Empty {
        /// What the empty list says.
        message: String,
    },
    /// The cards show.
    Cards,
}

/// An action of the action button.
#[derive(Clone, Copy, Debug, Eq, PartialEq, uniffi::Enum)]
pub enum DownloadsFabAction {
    /// Opens a random download in the reader.
    Shuffle,
    /// Picks the sort mode.
    Sort,
    /// Picks the state to show.
    Filter,
    /// Selects every download shown.
    SelectAll,
    /// Starts the selected downloads.
    Start,
    /// Stops the selected downloads.
    Stop,
    /// Removes the selected downloads.
    Delete,
    /// Moves the selected downloads to a label.
    Move,
}

/// The action button.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct DownloadsFab {
    /// Whether the button is out of sight.
    pub hidden: bool,
    /// Whether its menu is open.
    pub expanded: bool,
    /// What the menu offers, the nearest to the button last.
    pub actions: Vec<DownloadsFabAction>,
}

/// The menu of the search bar.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct DownloadsMenu {
    /// Opens the side sheet of the labels.
    pub labels: String,
    /// Starts every download.
    pub start_all: String,
    /// Stops every download.
    pub stop_all: String,
    /// Forgets how far every download was read.
    pub reset_progress: String,
    /// Starts the unfinished downloads from the end of the list.
    pub start_all_reversed: String,
    /// Checks the downloads shown for newer versions.
    pub check_versions: String,
}

/// Which group a row of the side sheet shows.
#[derive(Clone, Copy, Debug, Eq, PartialEq, uniffi::Enum)]
pub enum DownloadsGroupKind {
    /// Every download.
    All,
    /// The downloads without a group.
    Ungrouped,
    /// A label, or an artist.
    Named,
}

/// A row of the side sheet.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct DownloadsGroupRow {
    /// Which group the row shows.
    pub kind: DownloadsGroupKind,
    /// The label or artist the inputs name; empty for the other kinds.
    pub name: String,
    /// The name the row shows.
    pub label: String,
    /// The count of its downloads, shown after the name.
    pub count: String,
    /// Whether the screen shows the group.
    pub selected: bool,
}

/// The side sheet that lists the groups.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct DownloadsSheet {
    /// The sheet's title.
    pub title: String,
    /// Whether the labels can be added, renamed, deleted and reordered.
    pub editable: bool,
    /// The everything row, the row of the downloads without a group, then the
    /// labels or the artists.
    pub rows: Vec<DownloadsGroupRow>,
}

/// A dialog over the screen.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Enum)]
pub enum DownloadsDialog {
    /// The sort modes with the box that groups by label.
    Sort {
        /// The dialog's title.
        title: String,
        /// The modes.
        rows: Vec<String>,
        /// The mode in use.
        selected: Option<u32>,
        /// The text of the box.
        group_text: String,
        /// Whether labels group first.
        group: bool,
    },
    /// The states to show.
    State {
        /// The dialog's title.
        title: String,
        /// The entry for all states, then one per state.
        rows: Vec<String>,
        /// The state in use.
        selected: u32,
    },
    /// What the list groups by.
    Grouping {
        /// The dialog's title.
        title: String,
        /// The groupings.
        rows: Vec<String>,
    },
    /// Confirms removing the selected downloads.
    Remove {
        /// The dialog's title.
        title: String,
        /// The question.
        message: String,
        /// The text of the box that deletes the files too.
        files_text: String,
        /// Whether the box starts checked.
        files: bool,
    },
    /// Picks the label of the selected downloads; row `0` is the default
    /// group.
    Move {
        /// The dialog's title.
        title: String,
        /// The labels.
        rows: Vec<String>,
    },
    /// The name of a new or renamed label.
    LabelName {
        /// The dialog's title.
        title: String,
        /// The field's hint.
        hint: String,
        /// The text the field starts with.
        text: String,
        /// Why the last input was refused.
        error: Option<String>,
    },
    /// Confirms deleting a label.
    DeleteLabel {
        /// The question.
        message: String,
        /// The text of the button that confirms.
        confirm_text: String,
    },
    /// The label new downloads use.
    DefaultLabel {
        /// The dialog's title.
        title: String,
        /// The choices: to ask, the default group, then the labels.
        rows: Vec<String>,
        /// The choice in use.
        selected: u32,
    },
    /// Confirms forgetting how far every download was read.
    ResetProgress {
        /// The question.
        message: String,
    },
    /// Whether to delete a recorded search, answered with
    /// `EntrySearch::answer_delete`.
    DeleteSearch {
        /// The question.
        message: String,
        /// The delete button's text.
        confirm: String,
    },
}

/// What the downloads screen shows.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct DownloadsSnapshot {
    /// The title of the collapsed search bar.
    pub title: String,
    /// The hint of the search field.
    pub search_hint: String,
    /// How the cards are laid out.
    pub layout: ListLayout,
    /// What fills the list's area.
    pub body: DownloadsBody,
    /// How often the filter changed what the list shows: each change brings
    /// the scrolled-away search bar back.
    pub search_bar_resets: u64,
    /// The downloads shown, in list order: those `patch` places.
    pub cards: Vec<DownloadsCard>,
    /// Where `cards` go in the cards the caller holds.
    pub patch: RowPatch,
    /// Whether any download is selected; a tap then selects.
    pub selecting: bool,
    /// The action button.
    pub fab: DownloadsFab,
    /// The search bar's menu.
    pub menu: DownloadsMenu,
    /// The search bar.
    pub bar: BarSnapshot,
    /// The side sheet; `None` when the revision the caller reads with says
    /// that it holds it.
    pub sheet: Option<DownloadsSheet>,
    /// The dialog over the screen.
    pub dialog: Option<DownloadsDialog>,
    /// The running check for newer versions.
    #[uniffi(default = None)]
    pub check: Option<VersionCheckSnapshot>,
    /// A short message to show and forget.
    pub notice: Option<String>,
    /// The update dialog, answered through `EntryUpdate`.
    #[uniffi(default = None)]
    pub update: Option<UpdateDialogSnapshot>,
    /// The label question and the message of an update's download, answered
    /// through `EntryActions`.
    #[uniffi(default = None)]
    pub actions: Option<ActionsSnapshot>,
}
