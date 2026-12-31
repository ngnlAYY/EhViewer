//! What the downloads screen shows.

use std::sync::Arc;

use ehviewer_domain::contracts::GalleryItemSummary;
use ehviewer_domain::download::DownloadState;
use ehviewer_thumbnail::request::Request;

use crate::env::{Failure, FilterMode, SortMode};
use crate::search_bar::SearchBar;
use crate::version_check::{Outcome, Progress};
use crate::{gallery_actions, gallery_update};

/// How the list lays its downloads out.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Layout {
    /// One card per row.
    List,
    /// Covers in a grid.
    Grid,
}

/// The title of the screen: the group it shows.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Title {
    /// Every download.
    All,
    /// The downloads without a group: those without a label, or without
    /// artists.
    Ungrouped(FilterMode),
    /// A label, or an artist translated when translations are shown.
    Group(String),
}

/// What the body shows.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Body {
    /// The download list is not prepared yet.
    Restoring,
    /// No download matches.
    Empty,
    /// The cards.
    Cards,
}

/// How far a download has come.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Status {
    /// The download is in a state that cannot be shown.
    Invalid,
    /// Not started.
    NotStarted,
    /// Waiting for its turn.
    Waiting,
    /// Failed.
    Failed {
        /// The pages that are not stored.
        legacy: i32,
    },
    /// Finished.
    Finished {
        /// The number of pages.
        pages: i32,
    },
    /// Running, before the pages are counted.
    Preparing,
    /// Running.
    Transferring {
        /// The pages stored.
        finished: i32,
        /// The number of pages.
        total: i32,
        /// The transfer speed in bytes per second; not negative.
        speed: i64,
    },
}

/// What the card's button does.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Button {
    /// Starts the download.
    Start,
    /// Stops the download.
    Stop,
    /// The download is done; the button does nothing.
    Done,
}

/// One download of the list.
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    /// The gallery.
    pub gallery: GalleryItemSummary,
    /// The request for the gallery's cover.
    pub thumbnail: Request,
    /// The title the setting selects.
    pub title: String,
    /// The lifecycle state.
    pub state: DownloadState,
    /// How far the download has come.
    pub status: Status,
    /// The page the reader stopped at, counted from one, when progress shows
    /// and the gallery was read.
    pub read: Option<i32>,
    /// What the card's button does.
    pub button: Button,
    /// Whether the download is selected.
    pub checked: bool,
    /// What the card says of a newer version that is not among the downloads;
    /// `None` without one.
    pub newer: Option<Pill>,
}

/// What a card with a newer version says about updating.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Pill {
    /// An update is available and not judged.
    Available,
    /// The update can keep pages.
    Incremental,
    /// Every page has to be downloaded.
    Full,
}

/// An action of the action button.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FabAction {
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
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Fab {
    /// Whether the button is out of sight.
    pub hidden: bool,
    /// Whether its menu is open.
    pub expanded: bool,
    /// What the menu offers.
    pub actions: Vec<FabAction>,
}

/// The search bar.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Search {
    /// Whether the bar is expanded, and its suggestions.
    pub bar: SearchBar,
    /// The text of the field.
    pub text: String,
}

/// A group of the side sheet.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Group {
    /// The label or artist.
    pub name: String,
    /// The text shown: the artist translated when translations are shown.
    pub shown: String,
    /// How many downloads belong to it.
    pub count: usize,
    /// Whether the screen shows it.
    pub selected: bool,
}

/// The side sheet that lists the groups.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Sheet {
    /// Whether the labels can be added, renamed, deleted and reordered.
    pub editable: bool,
    /// How many downloads there are.
    pub total: usize,
    /// Whether every download shows.
    pub all_selected: bool,
    /// How many downloads have no group.
    pub ungrouped: usize,
    /// Whether the downloads without a group show.
    pub ungrouped_selected: bool,
    /// The labels, or the artists.
    pub groups: Vec<Group>,
}

/// Why the label dialog keeps its input.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Rejection {
    /// The name is blank.
    Blank,
    /// The name is the default group's.
    Reserved,
    /// A label has the name.
    Duplicate,
}

/// A dialog over the screen.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Dialog {
    /// The sort modes.
    Sort {
        /// The modes, in menu order.
        modes: Vec<SortMode>,
        /// The mode in use, as an index of `modes`.
        selected: Option<usize>,
        /// Whether labels group first.
        group: bool,
    },
    /// The states to show.
    State {
        /// `None`, which shows every state, then each state.
        states: Vec<Option<DownloadState>>,
        /// The state in use, as an index of `states`.
        selected: usize,
    },
    /// What the list groups by.
    Grouping,
    /// Confirms removing the selected downloads.
    RemoveSelected {
        /// How many downloads are selected.
        count: usize,
        /// Whether the files go too.
        remove_files: bool,
    },
    /// Picks the label of the selected downloads.
    MoveSelected {
        /// The labels; the choice before the first is the default group.
        labels: Vec<String>,
    },
    /// The name of a new or renamed label.
    LabelName {
        /// The label being renamed.
        renaming: Option<String>,
        /// The text typed.
        text: String,
        /// Why the text is not accepted.
        rejection: Option<Rejection>,
    },
    /// Confirms deleting a label.
    DeleteLabel(String),
    /// The label new downloads use.
    DefaultLabel {
        /// The labels; the first two choices are to ask and the default
        /// group.
        labels: Vec<String>,
        /// The choice in use.
        selected: usize,
    },
    /// Confirms forgetting how far every download was read.
    ResetProgress,
    /// Confirms deleting the recorded search `keyword`.
    DeleteSearch {
        /// The recorded search.
        keyword: String,
    },
}

/// A short message the screen shows and forgets.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Notice {
    /// A command of the queue or a label change failed.
    Failed(Failure),
    /// A failure the user must act on stopped the downloads.
    Fatal(Failure),
    /// A check for newer versions is over.
    VersionCheck(Outcome),
}

/// What the screen shows.
#[derive(Clone, Debug, PartialEq)]
pub struct View {
    /// The group shown.
    pub title: Title,
    /// How the cards are laid out.
    pub layout: Layout,
    /// What the body shows.
    pub body: Body,
    /// How often the list was read with another filter. Each time brings the
    /// scrolled-away search bar back: the new list may be too short to scroll
    /// it back.
    pub search_bar_resets: u64,
    /// Whether any download is selected; the cards then select on a tap.
    pub selecting: bool,
    /// The action button.
    pub fab: Fab,
    /// The search bar.
    pub search: Search,
    /// The side sheet.
    pub sheet: Arc<Sheet>,
    /// The dialog over the screen.
    pub dialog: Option<Dialog>,
    /// The update dialog.
    pub update: Option<gallery_update::View>,
    /// The label question and the message of an update's download.
    pub actions: gallery_actions::View,
    /// The running check for newer versions.
    pub check: Option<Progress>,
    /// The message being shown.
    pub notice: Option<Notice>,
}
