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
//!   keep the cards current: a download whose place in the list stays the same
//!   changes its card in place, any other event (the written artists of a
//!   download included) reads the list again. The events that wait are taken
//!   together and read the list at most once. Only an event that changes what
//!   the screen shows moves the revision.
//! - **Selection.** A long press selects, a tap selects or deselects while
//!   anything is selected and otherwise opens the reader. The action button
//!   offers the selection's actions (select all, start, stop, remove, move)
//!   while anything is selected, else shuffle, sort and the state filter.
//! - **Queue.** A card's button starts or stops its download; the menu starts
//!   every download, the unfinished ones from the end of the list, or stops
//!   them all; the selected downloads start, stop or are removed (with their
//!   files when the box says so, remembered for the next removal) together.
//! - **Groups.** The side sheet lists the labels (or the artists) with their
//!   counts. Labels are added, renamed, deleted and reordered; the default
//!   label of new downloads is chosen there. The sheet and the settings are
//!   read with the list and when the screen resumes. A label name is checked by
//!   `ehviewer_domain::label_rules` against the default group's name, which
//!   the renderer gives with [`DownloadsModel::set_reserved_label`]: it is the
//!   text of the catalog string `default_download_label_name` in the language
//!   the platform shows.
//! - **Search.** The bar (`crate::search_bar`) suggests the labels that
//!   `label:` in the field asks for, then the recorded searches that start
//!   with the text and the tags of its last word; a tapped label shows its
//!   group. A submitted search collapses the bar, is recorded unless it is
//!   empty and filters the list as the keyword.
//!
//! The model keeps the filter across a restart; the list is read again.

mod actions;
mod bar;
mod cards;
mod deliver;
mod labels;
mod view;

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use ehviewer_domain::download::DownloadState;
use ehviewer_download::item::state_code;
use ehviewer_screen_rules::list_selection as selection;

pub use view::{
    Body, Button, Card, Dialog, Fab, FabAction, Group, Layout, Notice, Rejection, Search, Sheet,
    Status, Title, View,
};

use crate::base::Base;
use crate::env::{
    Details, DownloadEvent, DownloadFeed, DownloadItem, DownloadOptions, Downloads, Failure,
    FilterMode, ListDisplay, Lists,
};
use crate::gallery_actions::feed_next;
use crate::navigator::{Command, Context, Model, Saved};
use crate::scope::Slot;
use crate::search_bar::{Answered, BarHost, Searching};
use crate::view::RowChanges;
use bar::Label;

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

/// Whether the action button is out of sight and whether its menu is open.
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
    base: Base<Message>,
    slots: Slots,
    /// The settings, as last read.
    options: DownloadOptions,
    filter: FilterState,
    items: Vec<DownloadItem>,
    shown: Vec<i64>,
    reads: HashMap<i64, i32>,
    cards: Vec<Card>,
    changes: RowChanges,
    /// The side sheet of the list as last read.
    sheet: Sheet,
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
            base: Base::new(context),
            slots: Slots::default(),
            options,
            bar: BarHost::new(bar, filter.keyword.clone()),
            filter,
            items: Vec::new(),
            shown: Vec::new(),
            reads: HashMap::new(),
            cards: Vec::new(),
            changes: RowChanges::default(),
            sheet: Sheet::default(),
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

    /// The name of the default group, which no label may take.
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
            layout: if self.options.grid {
                Layout::Grid
            } else {
                Layout::List
            },
            body,
            selecting,
            fab,
            search: Search {
                bar: self.bar.bar.view(),
                text: self.bar.text.clone(),
            },
            sheet: self.sheet.clone(),
            dialog: self.dialog.clone(),
            notice: self.notice.clone(),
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

    /// Reads the list again: the downloads, the ones the filter shows and how
    /// far they were read.
    fn reload(&mut self) {
        self.restoring = false;
        self.options = self.downloads.options();
        self.items = self.downloads.items();
        self.shown = self.downloads.visible(
            self.filter.mode,
            self.filter.label.as_deref(),
            self.filter.state.map(state_code),
            &self.filter.keyword,
        );
        let shown: HashSet<i64> = self.shown.iter().copied().collect();
        self.selected.retain(|gid| shown.contains(gid));
        self.refresh_reads();
        self.rebuild_cards();
        self.rebuild_sheet();
    }

    fn rebuild_sheet(&mut self) {
        self.sheet = self.read_sheet();
    }

    fn refresh_reads(&mut self) {
        self.reads.clear();
        if self.options.show_progress {
            let shown: HashSet<i64> = self.shown.iter().copied().collect();
            let gids: Vec<i64> = self
                .items
                .iter()
                .filter(|item| item.state == DownloadState::Finished && shown.contains(&item.gid()))
                .map(DownloadItem::gid)
                .collect();
            if !gids.is_empty() {
                self.reads = self.details.read_pages(&gids);
            }
        }
    }

    pub(super) fn rebuild_cards(&mut self) {
        let ex_hentai = self.lists.ex_hentai();
        let by_gid: HashMap<i64, &DownloadItem> =
            self.items.iter().map(|item| (item.gid(), item)).collect();
        let selected: HashSet<i64> = self.selected.iter().copied().collect();
        let cards: Vec<Card> = self
            .shown
            .iter()
            .filter_map(|gid| by_gid.get(gid).copied())
            .map(|item| {
                cards::card(
                    item,
                    self.options.japanese_title,
                    ex_hentai,
                    selected.contains(&item.gid()),
                    &self.reads,
                )
            })
            .collect();
        self.set_cards(cards);
    }

    /// Sets the check marks to the selection and marks the cards that flipped;
    /// nothing else of a card depends on it, so no card is built anew.
    fn recheck_cards(&mut self) {
        let selected: HashSet<i64> = self.selected.iter().copied().collect();
        for (index, card) in self.cards.iter_mut().enumerate() {
            let checked = selected.contains(&card.gallery.gallery_id);
            if card.checked != checked {
                card.checked = checked;
                self.changes.changed(index);
            }
        }
    }

    /// Takes `cards` as the list and marks what reads differently.
    fn set_cards(&mut self, cards: Vec<Card>) {
        let appended = self.cards.len() <= cards.len()
            && self
                .cards
                .iter()
                .zip(&cards)
                .all(|(old, new)| old.gallery.gallery_id == new.gallery.gallery_id);
        if appended {
            for (index, (old, new)) in self.cards.iter().zip(&cards).enumerate() {
                if old != new {
                    self.changes.changed(index);
                }
            }
            if cards.len() > self.cards.len() {
                self.changes.grown(cards.len());
            }
        } else {
            self.changes.replaced(cards.len());
        }
        self.cards = cards;
    }

    /// Waits for the next event of `feed`.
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
        self.base.take_commands()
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
