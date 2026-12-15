//! What the list keeps of its search: the bar, the filter's options, the
//! quick searches and the message being shown.

use std::sync::Arc;

use ehviewer_domain::screen::search_bar::LoadedTag;

use super::bar::Bar;
use super::quick::Quick;
use super::view::Notice;
use crate::env::{QuickSearch, SearchOptions, Searches};
use crate::navigator::Target;
use crate::scope::Slot;

/// The work the search starts, answered.
pub(super) enum SearchMessage {
    /// The suggestions for `text` loaded.
    Suggestions {
        text: String,
        provided: Vec<Target>,
        history: Vec<String>,
        tags: Vec<LoadedTag>,
    },
    /// The quick searches loaded.
    QuickLoaded(Vec<QuickSearch>),
    /// A quick search was saved with `save_progress`, or the store refused it.
    QuickAdded {
        added: Option<QuickSearch>,
        save_progress: bool,
    },
    /// A write of the history or the quick searches ended.
    Written,
}

impl super::GalleryListModel {
    pub(super) fn search_message(&mut self, message: SearchMessage) {
        match message {
            SearchMessage::Suggestions {
                text,
                provided,
                history,
                tags,
            } => self.suggestions_loaded(text, &provided, history, tags),
            SearchMessage::QuickLoaded(rows) => self.quick_loaded(rows),
            SearchMessage::QuickAdded {
                added,
                save_progress,
            } => self.quick_added(added, save_progress),
            SearchMessage::Written => {}
        }
    }
}

pub(super) struct Search {
    pub searches: Arc<dyn Searches>,
    pub options: SearchOptions,
    pub bar: Bar,
    pub quick: Quick,
    pub notice: Option<Notice>,
    pub suggestions: Slot,
    pub writes: Slot,
    pub quick_load: Slot,
    pub quick_add: Slot,
}

impl Search {
    pub(super) fn new(searches: Arc<dyn Searches>, options: SearchOptions) -> Self {
        Self {
            searches,
            options,
            bar: Bar::new(),
            quick: Quick::default(),
            notice: None,
            suggestions: Slot::default(),
            writes: Slot::default(),
            quick_load: Slot::default(),
            quick_add: Slot::default(),
        }
    }
}
