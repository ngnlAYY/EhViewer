//! The model of one screen and the factory that builds it.

use std::any::Any;
use std::sync::Arc;

use ehviewer_domain::contracts::GalleryItemSummary;
use ehviewer_effects::event::Event;
use ehviewer_effects::port;
use ehviewer_effects::request::Request;
use ehviewer_screen_rules::history::State as HistoryState;
use ehviewer_screen_rules::progress::State as ProgressState;
use ehviewer_signin::state::LoginParts;

use super::entry::{EntryId, Target};
use crate::account_button::AccountButton;
use crate::downloads::FilterState;
use crate::env::{Env, Failure};
use crate::favorites::FavoritesSaved;
use crate::gallery_actions::GalleryActions;
use crate::gallery_list::ListSaved;
use crate::gallery_update;
use crate::search_bar::Searching;
use crate::view::Changes;

/// A number a model gives a request; the answer returns it.
pub type Tag = u64;

/// How a platform request ended.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Answer {
    /// The request was performed.
    Done,
    /// The platform refused or could not perform it.
    Failed(port::Error),
    /// The user or the platform answered later.
    Event(Event),
}

/// What a model asks the navigator to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    /// Perform a platform effect; the model gets an [`Answer`] with `tag`.
    Platform {
        /// The effect.
        request: Request,
        /// The model's number for the request.
        tag: Tag,
    },
    /// Navigate to a destination.
    Navigate {
        /// The destination.
        destination: Target,
        /// As for [`Navigator::navigate`](super::Navigator::navigate).
        single_top: bool,
    },
    /// Leave the back stack; ignored unless the model's entry is on top. A
    /// command after it is dropped with the entry.
    Pop,
    /// Give the model's place in the back stack to a destination; ignored
    /// unless its entry is on top.
    Replace(Target),
    /// The session signed in (or entered guest mode): the sign-in gate lifts,
    /// the sign-in screens on top leave the stack, and an emptied stack becomes
    /// the start destination.
    SignedIn,
    /// Close the shell's side sheet.
    CloseSideSheet,
}

/// What a model keeps across a restart: the query, the selection, the anchor
/// key and the like, never a dialog or a secret.
#[derive(Clone, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
pub enum Saved {
    /// A screen without saved state.
    Blank,
    /// The sign-in screen's flags; its job, its dialog and its fields are not
    /// kept.
    SignIn(LoginParts),
    /// A gallery list's query with the cursors of its last load, and the
    /// search field's text; its loaded pages are read again.
    GalleryList(ListSaved),
    /// The image search screen's picked image.
    ImageSearch(Option<String>),
    /// The gallery detail screen's load failure and row; the page is read
    /// again.
    GalleryDetail {
        /// The failure, if one is showing.
        error: Option<Failure>,
        /// The gallery shown above the page or the failure, on a screen a row
        /// opened.
        row: Option<Box<GalleryItemSummary>>,
    },
    /// The comments screen: whether the composer is open; the draft is not
    /// kept.
    GalleryComments {
        /// Whether the composer is open.
        commenting: bool,
    },
    /// The progress screen's state: the link and the saved error.
    Progress {
        /// The state of the link's request.
        state: ProgressState,
        /// The failure of the request whose text the state keeps.
        failure: Option<Failure>,
    },
    /// The reader: the gallery (none for an archive) and the page it was on.
    Reader {
        /// The gallery.
        gallery_id: Option<i64>,
        /// The zero-based page.
        page: usize,
    },
    /// The downloads screen's filter: the group, the state and the keyword;
    /// the list is read again.
    Downloads(FilterState),
    /// The favorites screen's category, keyword, cursors and search text; the
    /// list is read again.
    Favorites(FavoritesSaved),
    /// The history screen's applied keyword; the list is read again.
    History(HistoryState),
}

/// A screen's model. The navigator calls it on the thread that drives the
/// screens; the model's work runs in its own [`Scope`](crate::scope::Scope).
/// A renderer reaches the model's view data and inputs with
/// [`Navigator::model`](super::Navigator::model).
pub trait Model: Any + Send {
    /// What to keep of the model.
    fn saved(&self) -> Saved;

    /// Takes the results that arrived and returns what the model asks for.
    fn pump(&mut self) -> Vec<Command>;

    /// Delivers the end of a platform request.
    fn answered(&mut self, _tag: Tag, _answer: Answer) {}

    /// The long-press actions of the screen's galleries, on a screen that has
    /// them.
    fn actions(&mut self) -> Option<&mut GalleryActions> {
        None
    }

    /// The update dialog, on a screen that has it.
    fn gallery_update(&mut self) -> Option<gallery_update::Inputs<'_>> {
        None
    }

    /// The search bar of a list screen.
    fn search(&mut self) -> Option<&mut dyn Searching> {
        None
    }

    /// The account button of a list screen's bar.
    fn account(&mut self) -> Option<&mut AccountButton> {
        None
    }

    /// Whether the screen lets the navigation drawer react to swipes; a
    /// screen that covers the window with its own content says no.
    fn drawer_wanted(&self) -> bool {
        true
    }

    /// Whether the screen has a step back of its own (a page history) before
    /// the stack pops.
    fn handles_back(&self) -> bool {
        false
    }

    /// Takes the step back [`handles_back`](Self::handles_back) announced;
    /// `false` when there was none.
    fn back(&mut self) -> bool {
        false
    }

    /// Called when a new activity attached, for a model that has set something
    /// on the window: the new window needs it again.
    fn on_attached(&mut self) {}

    /// Called on the top entry before a push covers it, for a model that has
    /// set something on the window: it gives that back, and sets nothing
    /// until [`on_resume`](Self::on_resume). A covered entry is called again
    /// when the screen above it is replaced.
    fn on_covered(&mut self) {}

    /// Called on the top entry after a push, a pop or a sign-in.
    fn on_resume(&mut self) {}

    /// Called when the dictionary of tag translations changed, for a model
    /// that keeps translated texts. The screen is read again after the call.
    fn on_translations(&mut self) {}
}

/// What a model needs to be built.
#[derive(Clone)]
pub struct Context {
    /// The entry the model serves.
    pub id: EntryId,
    /// The host.
    pub env: Arc<dyn Env>,
    /// The counter the model bumps when its view data changes.
    pub changes: Changes,
}

/// Builds the model of a destination; `saved` is what the model kept before
/// a restart.
pub trait Factory: Send {
    /// The model of `destination`.
    fn create(
        &self,
        context: Context,
        destination: &Target,
        saved: Option<&Saved>,
    ) -> Box<dyn Model>;
}
