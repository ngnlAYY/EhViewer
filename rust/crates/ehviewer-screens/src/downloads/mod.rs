//! The downloads screen's model.
//!
//! [`DownloadsModel`] shows the download list as cards and runs what the
//! screen offers over [`Downloads`]: the filter by
//! group, state and keyword, the sort mode, the selection, the queue commands
//! and the labels. Which effects a tap, a long press or a menu choice has is
//! decided by `ehviewer_screen_rules::list_selection` and
//! `common_operations` (removing and moving several downloads); the order and
//! the visible galleries by the download library over
//! `ehviewer_domain::download_catalog`.
//!
//! - **List.** While the host's download list is not prepared the body is
//!   `Body::Restoring`; the list is read once it is. The manager's events
//!   keep the cards current: a change that keeps a download's place (of its
//!   state too, unless the list filters by it) changes its card in place;
//!   another one (written artists included) or a removal reads the list again.
//!   The events that wait are taken together and read the list at most once.
//!   Only an event that changes what the screen shows moves the revision.
//! - **Groups.** The side sheet lists the labels (or the artists) with their
//!   counts. The sheet and the settings are read with the list and when the
//!   screen resumes. A label name is checked by
//!   `ehviewer_domain::label_rules` against the default group's name (see
//!   [`DownloadsModel::set_reserved_label`]).
//! - **Newer versions.** A card whose gallery is known to have a newer version
//!   that is not itself among the downloads says so; the screen reads that
//!   with the list, when it resumes and on every step of a check.
//!   [`DownloadsModel::check_versions`] checks the downloads shown
//!   (`crate::version_check`). When the screen opens and the last complete
//!   automatic check is a day old, every download is checked quietly; the
//!   menu's check during it shows that one.
//! - **Updates.** While the cards show as a list, the marked ones are judged
//!   one after the other, which says whether the update keeps pages.
//!   [`DownloadsModel::open_update`] opens the update dialog
//!   (`crate::gallery_update`), whose download runs through the gallery action
//!   sheet (`crate::gallery_actions`).
//! - **Search.** The bar (`crate::search_bar`) offers the labels that
//!   `label:` in the field asks for; a tapped label shows its group and a
//!   submitted search filters the list as the keyword.
//!
//! The model keeps the filter across a restart; the list is read again.

mod actions;
mod bar;
mod cards;
mod deliver;
mod labels;
mod list;
mod updates;
mod view;

use std::collections::HashMap;
use std::sync::Arc;

use ehviewer_domain::download::DownloadState;
use ehviewer_domain::gallery_versions::VersionKey;
use ehviewer_screen_rules::list_selection as selection;
use tokio::runtime::Handle;

pub use view::{
    Body, Button, Card, Dialog, Fab, FabAction, Group, Layout, Notice, Pill, Rejection, Search,
    Sheet, Status, Title, View,
};

use crate::base::Base;
use crate::env::{
    CheckScope, Details, DownloadEvent, DownloadFeed, DownloadItem, DownloadOptions, Downloads,
    Failure, FilterMode, ListDisplay, Lists, Versions,
};
use crate::gallery_actions::{GalleryActions, feed_next};
use crate::gallery_update::{self, GalleryUpdate};
use crate::navigator::{Answer, Command, Context, Model, Saved, Tag};
use crate::scope::Slot;
use crate::search_bar::{Answered, BarHost, Searching};
use crate::version_check::{Outcome, Update, VersionCheck};
use crate::view::RowChanges;
use bar::Label;
use updates::{Automatic, Judgements};

/// The prefix that makes the search field ask for a label.
pub const LABEL_PREFIX: &str = "label:";

/// The most labels the search field suggests.
const SUGGESTIONS: usize = 10;

/// What the list shows: the group, the state and the keyword.
#[derive(Clone, Debug, Eq, PartialEq, serde::Deserialize, serde::Serialize)]
pub struct FilterState {
    /// What the groups are: labels or artists.
    pub mode: FilterMode,
    /// The group: the empty text is every download and `None` the downloads
    /// without a group.
    pub label: Option<String>,
    /// The state shown; `None` shows every state.
    pub state: Option<DownloadState>,
    /// The search text.
    pub keyword: String,
}

#[derive(Default)]
struct FabState {
    hidden: bool,
    expanded: bool,
}

enum Message {
    Ready,
    Event(Box<dyn DownloadFeed>, Option<Box<DownloadEvent>>),
    Done(Result<(), Failure>),
    Bar(Answered<Label>),
}

#[derive(Default)]
struct Slots {
    ready: Slot,
    events: Slot,
}

/// The model of the downloads screen.
pub struct DownloadsModel {
    downloads: Arc<dyn Downloads>,
    details: Arc<dyn Details>,
    lists: Arc<dyn Lists>,
    versions: Arc<dyn Versions>,
    check: VersionCheck,
    /// How the running check shows, when it is the automatic one.
    automatic: Option<Automatic>,
    handle: Handle,
    update: GalleryUpdate,
    actions: GalleryActions,
    judgements: Judgements,
    base: Base<Message>,
    slots: Slots,
    options: DownloadOptions,
    filter: FilterState,
    /// The filter the list was last read with.
    shown_filter: FilterState,
    search_bar_resets: u64,
    items: Vec<DownloadItem>,
    shown: Vec<i64>,
    reads: HashMap<i64, i32>,
    /// The newer version of each shown download that has one which is not
    /// among the downloads.
    newer: HashMap<i64, VersionKey>,
    cards: Vec<Card>,
    changes: RowChanges,
    sheet: Arc<Sheet>,
    /// The revision of `changes` at which the sheet last changed.
    sheet_revision: u64,
    restoring: bool,
    selected: Vec<i64>,
    /// The downloads a dialog acts on, taken from the selection.
    pending: Vec<i64>,
    fab: FabState,
    bar: BarHost<Label>,
    dialog: Option<Dialog>,
    notice: Option<Notice>,
    reserved: String,
}

impl DownloadsModel {
    /// The screen, with the filter `saved` kept or else the group the settings
    /// name.
    #[must_use]
    pub fn new(context: &Context, saved: Option<&Saved>) -> Self {
        let downloads = context.env.downloads();
        let options = downloads.options();
        let filter = if let Some(Saved::Downloads(filter)) = saved {
            filter.clone()
        } else {
            FilterState {
                mode: options.grouping,
                label: options.recent_label.clone(),
                state: None,
                keyword: String::new(),
            }
        };
        let bar = bar::bar(context.env.searches(), Arc::clone(&downloads));
        let mut model = Self {
            details: context.env.details(),
            lists: context.env.lists(),
            versions: context.env.versions(),
            check: VersionCheck::new(context),
            automatic: None,
            handle: context.env.handle(),
            update: GalleryUpdate::new(context),
            actions: GalleryActions::new(context),
            judgements: Judgements::default(),
            base: Base::new(context),
            slots: Slots::default(),
            options,
            bar: BarHost::new(bar, filter.keyword.clone()),
            shown_filter: filter.clone(),
            search_bar_resets: 0,
            filter,
            items: Vec::new(),
            shown: Vec::new(),
            reads: HashMap::new(),
            newer: HashMap::new(),
            cards: Vec::new(),
            changes: RowChanges::default(),
            sheet: Arc::default(),
            sheet_revision: 0,
            restoring: false,
            selected: Vec::new(),
            pending: Vec::new(),
            fab: FabState::default(),
            dialog: None,
            notice: None,
            reserved: String::new(),
            downloads,
        };
        let feed = model.downloads.events();
        model.follow(feed);
        if model.downloads.initialized() {
            model.reload();
            model.check_when_due();
            model.pump_updates();
        } else {
            model.restoring = true;
            model.rebuild_sheet();
            let downloads = Arc::clone(&model.downloads);
            model.base.spawn(&model.slots.ready, async move {
                downloads.ready().await;
                Message::Ready
            });
        }
        model
    }

    /// The name of the default group, which no label may take: the catalog
    /// string `default_download_label_name` in the language the platform
    /// shows.
    pub fn set_reserved_label(&mut self, name: &str) {
        name.clone_into(&mut self.reserved);
    }

    /// The visible download cards.
    #[must_use]
    pub fn cards(&self) -> &[Card] {
        &self.cards
    }

    /// Which cards changed.
    #[must_use]
    pub const fn row_changes(&self) -> &RowChanges {
        &self.changes
    }

    /// What the screen shows, apart from the cards.
    #[must_use]
    pub fn view(&self) -> View {
        let body = if self.restoring {
            Body::Restoring
        } else if self.cards.is_empty() {
            Body::Empty
        } else {
            Body::Cards
        };
        let selecting = !self.selected.is_empty();
        let mut fab = Fab {
            hidden: self.fab.hidden && !selecting,
            expanded: self.fab.expanded,
            actions: Vec::new(),
        };
        for effect in selection::update(selection::Action::SelectionShown { selecting }) {
            match effect {
                selection::Effect::PinMenu => fab.expanded = true,
                selection::Effect::OfferSelectionActions => {
                    fab.actions = vec![
                        FabAction::SelectAll,
                        FabAction::Start,
                        FabAction::Stop,
                        FabAction::Delete,
                        FabAction::Move,
                    ];
                }
                selection::Effect::OfferListActions => {
                    fab.actions = vec![FabAction::Shuffle, FabAction::Sort, FabAction::Filter];
                }
                _ => {}
            }
        }
        View {
            title: self.title(),
            layout: self.layout(),
            body,
            search_bar_resets: self.search_bar_resets,
            selecting,
            fab,
            search: Search {
                bar: self.bar.bar.view(),
                text: self.bar.text.clone(),
            },
            sheet: Arc::clone(&self.sheet),
            dialog: self.dialog.clone(),
            update: self.update.view(),
            actions: self.actions.view(),
            check: self
                .check
                .progress()
                .filter(|_| self.automatic != Some(Automatic::Quiet)),
            notice: self.notice.clone(),
        }
    }

    const fn layout(&self) -> Layout {
        if self.options.grid {
            Layout::Grid
        } else {
            Layout::List
        }
    }

    /// Whether the list shows a grid.
    #[must_use]
    pub const fn grid(&self) -> bool {
        self.options.grid
    }

    /// The stored display settings of the lists: the grid's columns and the
    /// size of a thumbnail beside a card.
    #[must_use]
    pub fn display(&self) -> ListDisplay {
        self.lists.display()
    }

    /// Switches between the list and the grid.
    pub fn toggle_grid(&mut self) {
        self.downloads.set_grid(!self.grid());
        self.options = self.downloads.options();
        // The grid draws no check marks, so nothing stays selected unseen.
        if !self.selected.is_empty() {
            self.selected.clear();
            self.fab.expanded = false;
            self.recheck_cards();
        }
        self.base.bump();
    }

    /// The renderer hides or shows the action button as the list scrolls.
    pub fn set_fab_hidden(&mut self, hidden: bool) {
        if self.fab.hidden != hidden {
            self.fab.hidden = hidden;
            self.base.bump();
        }
    }

    /// Closes the dialog.
    pub fn dismiss(&mut self) {
        self.dialog = None;
        self.pending.clear();
        self.base.bump();
    }

    /// Forgets the message shown.
    pub fn dismiss_notice(&mut self) {
        self.notice = None;
        self.base.bump();
    }

    /// Checks the downloads shown for newer versions, unless a check runs or
    /// the list is not read yet.
    pub fn check_versions(&mut self) {
        if self.automatic == Some(Automatic::Quiet) {
            self.automatic = Some(Automatic::Visible);
            self.base.bump();
        }
        if !self.restoring {
            let galleries = self
                .cards
                .iter()
                .map(|card| (card.gallery.gallery_id, card.gallery.token.clone()))
                .collect();
            self.check.start(CheckScope::Galleries(galleries));
        }
    }

    /// Stops the check for newer versions.
    pub fn cancel_version_check(&mut self) {
        self.check.cancel();
        self.automatic = None;
        self.base.bump();
    }

    fn title(&self) -> Title {
        match self.filter.label.as_deref() {
            Some("") => Title::All,
            None => Title::Ungrouped(self.filter.mode),
            Some(label) => Title::Group(self.shown_name(label)),
        }
    }

    /// The name of a group as the screen shows it: an artist is translated
    /// when translations are shown.
    fn shown_name(&self, name: &str) -> String {
        if self.filter.mode != FilterMode::Artist {
            return name.to_owned();
        }
        ["artist", "cosplayer"]
            .iter()
            .filter_map(|namespace| self.lists.translate_tag(&format!("{namespace}:{name}")))
            .map(|(_, tag)| tag)
            .find(|tag| tag != name)
            .unwrap_or_else(|| name.to_owned())
    }

    fn follow(&mut self, feed: Box<dyn DownloadFeed>) {
        let next = feed_next(feed, |feed, event: Option<DownloadEvent>| {
            Message::Event(feed, event.map(Box::new))
        });
        self.base.spawn(&self.slots.events, next);
    }

    /// Runs `work`, which changes the downloads, to its end; a failure becomes
    /// the notice.
    fn run(&mut self, work: crate::env::Work<Result<(), Failure>>) {
        self.base.commit(async move { Message::Done(work.await) });
    }
}

impl Model for DownloadsModel {
    fn saved(&self) -> Saved {
        Saved::Downloads(self.filter.clone())
    }

    fn pump(&mut self) -> Vec<Command> {
        while let Some(message) = self.base.message() {
            if self.deliver(message) {
                self.base.bump();
            }
        }
        if let Some(update) = self.check.pump() {
            self.refresh_marks();
            if let Update::Over(outcome) = update {
                let automatic = self.automatic.take();
                if automatic.is_some() && matches!(outcome, Outcome::Found { .. }) {
                    self.versions.automatic_check_done();
                }
                // A fatal failure is said only here, so it stays until it is
                // dismissed; the marks still show what the check found.
                if automatic != Some(Automatic::Quiet)
                    && !matches!(self.notice, Some(Notice::Fatal(_)))
                {
                    self.notice = Some(Notice::VersionCheck(outcome));
                }
            }
            self.base.bump();
        }
        self.pump_updates();
        let mut commands = self.base.take_commands();
        commands.extend(self.actions.pump());
        commands
    }

    fn answered(&mut self, tag: Tag, answer: Answer) {
        self.actions.answered(tag, &answer);
    }

    fn actions(&mut self) -> Option<&mut GalleryActions> {
        Some(&mut self.actions)
    }

    fn gallery_update(&mut self) -> Option<gallery_update::Inputs<'_>> {
        Some(gallery_update::Inputs {
            dialog: &mut self.update,
            actions: &mut self.actions,
        })
    }

    fn search(&mut self) -> Option<&mut dyn Searching> {
        Some(self)
    }

    fn drawer_wanted(&self) -> bool {
        !self.bar.bar.expanded() && self.selected.is_empty()
    }

    fn on_resume(&mut self) {
        self.options = self.downloads.options();
        if !self.restoring {
            self.refresh_reads();
            self.read_newer();
            self.rebuild_cards();
        }
        self.rebuild_sheet();
    }

    fn on_translations(&mut self) {
        self.rebuild_sheet();
    }
}

#[cfg(test)]
mod label_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod update_tests;
#[cfg(test)]
mod version_tests;
