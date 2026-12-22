//! What the downloads screen needs of the host: the download list and its
//! labels, the queue commands, the settings the screen reads and the events
//! of the manager.

pub use ehviewer_download::{Event, FilterMode, Item, SortMode};

use ehviewer_domain::contracts::GalleryItemSummary;

use super::{Borrowed, Failure, Work};

/// The settings the downloads screen reads, as they are stored now.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Options {
    /// Whether the list shows a grid.
    pub grid: bool,
    /// The order of the download list.
    pub sort: SortMode,
    /// What the list groups by.
    pub grouping: FilterMode,
    /// Whether a finished download shows how far it was read.
    pub show_progress: bool,
    /// Whether the Japanese title is shown where there is one.
    pub japanese_title: bool,
    /// The group the screen showed last: the empty text is every download and
    /// `None` the downloads without a group.
    pub recent_label: Option<String>,
    /// What a new download does about its label.
    pub default_label: DefaultLabel,
}

/// What a new download does about its label.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DefaultLabel {
    /// Ask which label to use.
    Ask,
    /// Use the default group.
    Ungrouped,
    /// Use the label.
    Label(String),
}

/// The events of the download manager from a subscription.
pub trait Feed: Send {
    /// The next event, waiting for it; `None` once none can come.
    fn next(&mut self) -> Borrowed<'_, Option<Event>>;

    /// The next event that already waits; `None` when none does.
    fn try_next(&mut self) -> Option<Event>;
}

/// The downloads screen's side of the host.
pub trait Downloads: Send + Sync {
    /// Whether the download list is prepared for the screens.
    fn initialized(&self) -> bool;

    /// Completes once the download list is prepared.
    fn ready(&self) -> Work<()>;

    /// The settings of the screen.
    fn options(&self) -> Options;

    /// Stores whether the list shows a grid.
    fn set_grid(&self, grid: bool);

    /// Stores what the list groups by.
    fn set_grouping(&self, grouping: FilterMode);

    /// Stores the group the screen shows.
    fn set_recent_label(&self, label: Option<&str>);

    /// Stores what a new download does about its label.
    fn set_default_label(&self, label: DefaultLabel);

    /// Stores the sort mode and orders the list by it.
    ///
    /// # Errors
    /// [`Failure`] when the mode cannot be stored.
    fn sort(&self, mode: SortMode) -> Result<(), Failure>;

    /// Every download, in list order.
    fn items(&self) -> Vec<Item>;

    /// The galleries the list shows for the grouping `mode`, the group
    /// `label` (the empty text for every download, `None` for those without
    /// a group), the state code `state` (`None` for every state) and the
    /// keyword, in list order.
    fn visible(
        &self,
        mode: FilterMode,
        label: Option<&str>,
        state: Option<i32>,
        keyword: &str,
    ) -> Vec<i64>;

    /// The download labels, in position order.
    fn labels(&self) -> Vec<String>;

    /// At most `limit` labels, in position order, that contain `keyword` as
    /// the database's `LIKE '%keyword%'` matches them: case folded, with `%`
    /// and `_` in `keyword` as wildcards.
    fn search_labels(&self, keyword: &str, limit: usize) -> Vec<String>;

    /// Adds a label at the end.
    ///
    /// # Errors
    /// [`Failure`] when the label cannot be stored.
    fn add_label(&self, name: &str) -> Result<(), Failure>;

    /// Renames a label; the downloads that carry it follow.
    ///
    /// # Errors
    /// [`Failure`] when the name cannot be stored.
    fn rename_label(&self, from: &str, to: &str) -> Result<(), Failure>;

    /// Deletes a label; its downloads return to the default group.
    ///
    /// # Errors
    /// [`Failure`] when the label cannot be removed.
    fn delete_label(&self, label: &str) -> Result<(), Failure>;

    /// Moves the label at position `from` to position `to`.
    ///
    /// # Errors
    /// [`Failure`] when the order cannot be stored.
    fn move_label(&self, from: usize, to: usize) -> Result<(), Failure>;

    /// Moves the downloads to `label` (`None` is the default group).
    ///
    /// # Errors
    /// [`Failure`] when the label does not exist or the change cannot be
    /// stored.
    fn change_label(&self, gallery_ids: &[i64], label: Option<&str>) -> Result<(), Failure>;

    /// Starts or retries the gallery's download; a gallery that is not in
    /// the list joins it under `label` (`None` is the default group).
    fn start(
        &self,
        gallery: GalleryItemSummary,
        label: Option<String>,
    ) -> Work<Result<(), Failure>>;

    /// Whether the platform asks for the permission to show the download
    /// notifications.
    fn asks_notifications(&self) -> bool;

    /// Forgets the ended downloads the download service's notification
    /// counts, as the tap on that notification asks.
    fn forget_ended(&self);

    /// Starts the selected downloads that are idle, finished or failed.
    fn start_range(&self, gallery_ids: Vec<i64>) -> Work<Result<(), Failure>>;

    /// Starts every idle or failed download.
    fn start_all(&self) -> Work<Result<(), Failure>>;

    /// Stops a running or waiting download.
    fn stop(&self, gallery_id: i64) -> Work<Result<(), Failure>>;

    /// Stops the selected downloads.
    fn stop_range(&self, gallery_ids: Vec<i64>) -> Work<Result<(), Failure>>;

    /// Stops every download.
    fn stop_all(&self) -> Work<Result<(), Failure>>;

    /// Stops the selected downloads and removes them from the list; their
    /// files stay.
    fn delete_range(&self, gallery_ids: Vec<i64>) -> Work<Result<(), Failure>>;

    /// Deletes the files of removed downloads.
    fn delete_files(&self, items: Vec<Item>) -> Work<Result<(), Failure>>;

    /// Forgets how far every download was read.
    ///
    /// # Errors
    /// [`Failure`] when the reading progress cannot be stored.
    fn reset_reading_progress(&self) -> Result<(), Failure>;

    /// The events of the manager from now on.
    fn events(&self) -> Box<dyn Feed>;
}
