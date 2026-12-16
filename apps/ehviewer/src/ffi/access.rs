//! The convention of a screen's surface: a handle reaches the model of one
//! entry.

use std::sync::Arc;

use ehviewer_data::clock::Clock;
use ehviewer_i18n::{Catalog, Locale};
use ehviewer_screens::navigator::{EntryId, Model};

use super::inner::Inner;

/// How the handle of one screen reaches the model of its entry.
///
/// A screen's surface is a `uniffi::Object` that holds an `Access`. Its
/// `snapshot` reads the model's view data with [`read`](Self::read); each
/// input method calls the model with [`write`](Self::write), which pumps the
/// navigator afterwards and tells the listener what moved. `None` means the
/// entry left the stack or its model is another type.
#[derive(Clone)]
pub struct Access {
    inner: Arc<Inner>,
    entry: EntryId,
}

impl Access {
    pub(super) const fn new(inner: Arc<Inner>, entry: EntryId) -> Self {
        Self { inner, entry }
    }

    /// The entry the handle serves.
    #[must_use]
    pub const fn entry(&self) -> EntryId {
        self.entry
    }

    /// The catalog of the shell's locale, for the texts a snapshot carries.
    #[must_use]
    pub fn catalog(&self) -> Catalog {
        Catalog::new(Locale::resolve(&self.inner.state().locales))
    }

    /// The clock in the device's time zone; `None` until the services run.
    #[must_use]
    pub fn clock(&self) -> Option<Arc<dyn Clock>> {
        let state = self.inner.state();
        state
            .services
            .as_ref()
            .map(|services| Arc::clone(&services.clock))
    }

    /// Reads the model of the entry as an `M`.
    pub fn read<M: Model, R>(&self, read: impl FnOnce(&M) -> R) -> Option<R> {
        let state = self.inner.state();
        state.navigator.as_ref()?.model::<M>(self.entry).map(read)
    }

    /// Sends an input to the model of the entry as an `M`.
    pub fn write<M: Model, R>(&self, write: impl FnOnce(&mut M) -> R) -> Option<R> {
        self.inner
            .act(|navigator| navigator.model_mut::<M>(self.entry).map(write))
            .flatten()
    }
}
