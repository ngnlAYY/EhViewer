//! Helpers of the settings tests.

use std::sync::Arc;

use ehviewer_effects::event::{Event, Ticket};
use ehviewer_effects::request::Uri;

use super::rows::{Id, Row};
use crate::navigator::{Answer, Context, EntryId};
use crate::testing::Host;
use crate::view::Changes;

pub(super) fn context(host: &Arc<Host>) -> Context {
    Context {
        id: EntryId::new(1),
        env: host.clone(),
        changes: Changes::new(),
    }
}

/// The row `id`.
pub(super) fn find(rows: &[Row], id: Id) -> &Row {
    rows.iter()
        .find(|row| row.id == id)
        .unwrap_or_else(|| panic!("no row {id:?}"))
}

pub(super) fn ids(rows: &[Row]) -> Vec<Id> {
    rows.iter().map(|row| row.id).collect()
}

/// A picker's answer.
pub(super) fn picked(uri: Option<&str>) -> Answer {
    Answer::Event(Event::Picked {
        ticket: Ticket::new(0),
        uri: uri.map(Uri::new),
    })
}
