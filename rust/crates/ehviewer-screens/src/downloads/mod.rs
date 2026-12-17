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
//!   keep the cards current: progress changes a card in place, any other event
//!   (the written artists of a download included) reads the list again.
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
//!   label of new downloads is chosen there. A label name is checked by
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
mod labels;
mod view;

use std::collections::HashMap;
use std::sync::Arc;

use ehviewer_domain::download::DownloadState;
use ehviewer_download::item::state_code;
use ehviewer_screen_rules::list_selection as selection;

pub use cards::byte_count;
pub use view::{
    Body, Button, Card, Dialog, Fab, FabAction, Group, Layout, Notice, Rejection, Search, Sheet,
    Status, Title, View,
};

use crate::env::{
    Details, DownloadEvent, DownloadFeed, DownloadItem, Downloads, Failure, FilterMode,
    ListDisplay, Lists,
};
use crate::navigator::{Answer, Command, Context, Model, Saved, Tag};
use crate::scope::{Scope, Slot};
use crate::search_bar::{Bar, Loaded};
use crate::view::Changes;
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
    Suggestions(Loaded<Label>),
    Written,
}

#[derive(Default)]
struct Slots {
    ready: Slot,
    events: Slot,
    suggestions: Slot,
    writes: Slot,
}

/// The model of the downloads screen.
pub struct DownloadsModel {
    downloads: Arc<dyn Downloads>,
    details: Arc<dyn Details>,
    lists: Arc<dyn Lists>,
    scope: Scope<Message>,
    slots: Slots,
    changes: Changes,
    commands: Vec<Command>,
    filter: FilterState,
    items: Vec<DownloadItem>,
    shown: Vec<i64>,
    reads: HashMap<i64, i32>,
    cards: Vec<Card>,
    restoring: bool,
    selected: Vec<i64>,
    /// The downloads a dialog acts on, taken from the selection.
    pending: Vec<i64>,
    fab: FabState,
    bar: Bar<Label>,
    search_text: String,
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
        let filter = if let Some(Saved::Downloads(filter)) = saved {
            filter.clone()
        } else {
            let options = downloads.options();
            FilterState {
                mode: options.grouping,
                label: options.recent_label,
                state: None,
                keyword: String::new(),
            }
        };
        let mut model = Self {
            details: context.env.details(),
            lists: context.env.lists(),
            scope: Scope::new(context.env.handle()),
            slots: Slots::default(),
            changes: context.changes.clone(),
            commands: Vec::new(),
            search_text: filter.keyword.clone(),
            filter,
            items: Vec::new(),
            shown: Vec::new(),
            reads: HashMap::new(),
            cards: Vec::new(),
            restoring: false,
            selected: Vec::new(),
            pending: Vec::new(),
            fab: FabState::default(),
            bar: bar::bar(context.env.searches(), Arc::clone(&downloads)),
            dialog: None,
            notice: None,
            reserved: String::new(),
            downloads,
        };
        let feed = model.downloads.events();
        model.scope.spawn(&model.slots.events, feed_next(feed));
        if model.downloads.initialized() {
            model.reload();
        } else {
            model.restoring = true;
            let downloads = Arc::clone(&model.downloads);
            model.scope.spawn(&model.slots.ready, async move {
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

    /// What the screen shows.
    #[must_use]
    pub fn view(&self) -> View {
        self.build_view(true)
    }

    /// Screen metadata without cloning `cards` (callers read [`Self::cards`]).
    #[must_use]
    pub fn meta_view(&self) -> View {
        self.build_view(false)
    }

    /// The visible download cards.
    #[must_use]
    pub fn cards(&self) -> &[Card] {
        &self.cards
    }

    fn build_view(&self, include_cards: bool) -> View {
        let options = self.downloads.options();
        let cards = if include_cards {
            self.cards.clone()
        } else {
            Vec::new()
        };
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
        let mut drawer_swipe = !self.bar.expanded();
        for effect in selection::plan(selection::Action::SelectionShown { selecting }) {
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
                selection::Effect::LockDrawer => drawer_swipe = false,
                _ => {}
            }
        }
        View {
            title: self.title(),
            layout: if options.grid {
                Layout::Grid
            } else {
                Layout::List
            },
            body,
            cards,
            selecting,
            fab,
            drawer_swipe,
            search: Search {
                bar: self.bar.view(&self.search_text),
                text: self.search_text.clone(),
            },
            sheet: self.sheet(),
            dialog: self.dialog.clone(),
            notice: self.notice.clone(),
        }
    }

    /// Whether the list shows a grid.
    #[must_use]
    pub fn grid(&self) -> bool {
        self.downloads.options().grid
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
        self.changes.bump();
    }

    /// The renderer hides or shows the action button as the list scrolls.
    pub fn set_fab_hidden(&mut self, hidden: bool) {
        self.fab.hidden = hidden;
        self.changes.bump();
    }

    /// Closes the dialog.
    pub fn dismiss(&mut self) {
        self.dialog = None;
        self.pending.clear();
        self.changes.bump();
    }

    /// Forgets the message shown.
    pub fn dismiss_notice(&mut self) {
        self.notice = None;
        self.changes.bump();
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
        self.items = self.downloads.items();
        self.shown = self.downloads.visible(
            self.filter.mode,
            self.filter.label.as_deref(),
            self.filter.state.map(state_code),
            &self.filter.keyword,
        );
        self.selected.retain(|gid| self.shown.contains(gid));
        self.refresh_reads();
        self.rebuild_cards();
    }

    fn refresh_reads(&mut self) {
        self.reads.clear();
        if self.downloads.options().show_progress {
            let gids: Vec<i64> = self
                .items
                .iter()
                .filter(|item| {
                    item.state == DownloadState::Finished && self.shown.contains(&item.gid())
                })
                .map(DownloadItem::gid)
                .collect();
            if !gids.is_empty() {
                self.reads = self.details.read_pages(&gids);
            }
        }
    }

    pub(super) fn rebuild_cards(&mut self) {
        let options = self.downloads.options();
        let ex_hentai = self.lists.ex_hentai();
        let by_gid: HashMap<i64, &DownloadItem> =
            self.items.iter().map(|item| (item.gid(), item)).collect();
        self.cards = self
            .shown
            .iter()
            .filter_map(|gid| by_gid.get(gid).copied())
            .map(|item| {
                cards::card(
                    item,
                    options.japanese_title,
                    ex_hentai,
                    self.selected.contains(&item.gid()),
                    &self.reads,
                )
            })
            .collect();
    }

    fn deliver(&mut self, message: Message) {
        match message {
            Message::Ready => self.reload(),
            Message::Event(feed, event) => {
                let Some(event) = event else { return };
                self.event(*event);
                self.scope.spawn(&self.slots.events, feed_next(feed));
            }
            Message::Done(result) => {
                if let Err(failure) = result {
                    self.notice = Some(Notice::Failed(failure));
                }
            }
            Message::Suggestions(loaded) => self.suggestions_loaded(loaded),
            Message::Written => {}
        }
    }

    fn event(&mut self, event: DownloadEvent) {
        match event {
            DownloadEvent::Fatal(fatal) => {
                self.notice = Some(Notice::Fatal(Failure::of(fatal.key(), fatal.to_string())));
            }
            DownloadEvent::Progress(item) => {
                let gid = item.gid();
                if let Some(shown) = self.items.iter_mut().find(|shown| shown.gid() == gid) {
                    *shown = item;
                    let options = self.downloads.options();
                    let ex_hentai = self.lists.ex_hentai();
                    let checked = self.selected.contains(&gid);
                    if let Some(card) = self
                        .cards
                        .iter_mut()
                        .find(|card| card.gallery.gallery_id == gid)
                    {
                        *card = cards::card(
                            shown,
                            options.japanese_title,
                            ex_hentai,
                            checked,
                            &self.reads,
                        );
                    }
                }
            }
            DownloadEvent::Started(_)
            | DownloadEvent::Finished(_)
            | DownloadEvent::Cancelled(_)
            | DownloadEvent::Changed(_)
            | DownloadEvent::Removed(_) => self.reload(),
        }
    }

    /// Runs `work`; a failure becomes the notice.
    fn run(&mut self, work: crate::env::Work<Result<(), Failure>>) {
        self.scope
            .spawn(&Slot::default(), async move { Message::Done(work.await) });
    }
}

/// Waits for the next event; the feed goes on with the message.
async fn feed_next(mut feed: Box<dyn DownloadFeed>) -> Message {
    let event = feed.next().await.map(Box::new);
    Message::Event(feed, event)
}

impl Model for DownloadsModel {
    fn saved(&self) -> Saved {
        Saved::Downloads(self.filter.clone())
    }

    fn pump(&mut self) -> Vec<Command> {
        while let Some(message) = self.scope.try_next() {
            self.deliver(message);
            self.changes.bump();
        }
        std::mem::take(&mut self.commands)
    }

    fn answered(&mut self, _tag: Tag, _answer: Answer) {}

    fn drawer_wanted(&self) -> bool {
        !self.bar.expanded() && self.selected.is_empty()
    }

    fn on_resume(&mut self) {
        if !self.restoring {
            self.refresh_reads();
            self.rebuild_cards();
        }
    }
}

#[cfg(test)]
mod label_tests;
#[cfg(test)]
mod tests;
