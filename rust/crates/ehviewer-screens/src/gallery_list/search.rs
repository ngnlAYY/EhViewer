//! What the list keeps of its search: the bar, the filter's options, the
//! quick searches and the message being shown.

use std::sync::Arc;

use super::bar::{Opened, bar};
use super::quick::Quick;
use super::view::Notice;
use crate::env::{QuickSearch, SearchOptions, Searches};
use crate::scope::Slot;
use crate::search_bar::{Answered, BarHost};

/// The work the search starts, answered.
pub(super) enum SearchMessage {
    /// Work of the bar ended.
    Bar(Answered<Opened>),
    /// The quick searches loaded.
    QuickLoaded(Vec<QuickSearch>),
    /// A quick search was saved with `save_progress`, or the store refused it.
    QuickAdded {
        added: Option<QuickSearch>,
        save_progress: bool,
    },
    /// A write of the quick searches ended.
    Written,
}

impl super::GalleryListModel {
    pub(super) fn search_message(&mut self, message: SearchMessage) {
        match message {
            SearchMessage::Bar(Answered::Suggestions(loaded)) => self.suggestions_loaded(loaded),
            SearchMessage::QuickLoaded(rows) => self.quick_loaded(rows),
            SearchMessage::QuickAdded {
                added,
                save_progress,
            } => self.quick_added(added, save_progress),
            SearchMessage::Bar(Answered::Written) | SearchMessage::Written => {}
        }
    }
}

pub(super) struct Search {
    pub searches: Arc<dyn Searches>,
    pub options: SearchOptions,
    pub bar: BarHost<Opened>,
    pub quick: Quick,
    pub notice: Option<Notice>,
    pub writes: Slot,
    pub quick_load: Slot,
    pub quick_add: Slot,
}

impl Search {
    /// The search whose field starts with `text`.
    pub(super) fn new(searches: Arc<dyn Searches>, options: SearchOptions, text: String) -> Self {
        Self {
            bar: BarHost::new(bar(Arc::clone(&searches)), text),
            searches,
            options,
            quick: Quick::default(),
            notice: None,
            writes: Slot::default(),
            quick_load: Slot::default(),
            quick_add: Slot::default(),
        }
    }
}
