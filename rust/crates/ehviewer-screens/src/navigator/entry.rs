//! One screen on the back stack.

use ehviewer_domain::destination::Destination;
use ehviewer_net::gallery::list_url_parser::GalleryListUrlState;

use super::model::Model;
use crate::view::Changes;

/// The list query a gallery-list destination carries: the state a gallery
/// list URL describes, which the site's URL parser produces and the list
/// builders consume.
pub type Query = GalleryListUrlState;

/// A destination with its arguments.
pub type Target = Destination<Query>;

/// The identity of one entry of the back stack; no two entries of a stack share
/// one, and a restored entry keeps its own.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct EntryId(u64);

impl EntryId {
    /// The entry numbered `number`.
    #[must_use]
    pub const fn new(number: u64) -> Self {
        Self(number)
    }

    /// The entry's number.
    #[must_use]
    pub const fn number(self) -> u64 {
        self.0
    }
}

/// A destination and the model that serves it. Dropping the entry drops the
/// model and with it the work in flight.
pub struct Entry {
    pub(super) id: EntryId,
    pub(super) destination: Target,
    pub(super) model: Box<dyn Model>,
    pub(super) changes: Changes,
    /// Whether the entry's drawer registration is held in the shell.
    pub(super) drawer: bool,
}

impl Entry {
    /// The entry's identity on the stack.
    #[must_use]
    pub const fn id(&self) -> EntryId {
        self.id
    }

    /// The destination the entry displays.
    #[must_use]
    pub const fn destination(&self) -> &Target {
        &self.destination
    }
}
