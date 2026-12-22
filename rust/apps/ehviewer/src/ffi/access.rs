//! The convention of a screen's surface: a handle reaches the model of one
//! entry.

use std::sync::Arc;

use ehviewer_data::clock::Clock;
use ehviewer_i18n::{Arg, Catalog, Str};
use ehviewer_screens::navigator::{EntryId, Model};

use super::inner::Inner;
use super::rows::Held;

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
        Catalog::new(self.inner.state().locale)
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

    /// The Android API level of the device; 0 on another platform and until
    /// the services run.
    #[must_use]
    pub fn sdk(&self) -> u32 {
        let state = self.inner.state();
        state.services.as_ref().map_or(0, |services| services.sdk)
    }

    /// Reads the model of the entry as an `M`.
    pub fn read<M: Model, R>(&self, read: impl FnOnce(&M) -> R) -> Option<R> {
        let state = self.inner.state();
        state.navigator.as_ref()?.model::<M>(self.entry).map(read)
    }

    /// Reads the model of the entry together with the cached [`Catalog`] and
    /// [`Clock`] under a single state lock.
    pub fn snapshot_with<M: Model, R>(
        &self,
        read: impl FnOnce(&M, Catalog, Option<&Arc<dyn Clock>>) -> R,
    ) -> Option<R> {
        let state = self.inner.state();
        let catalog = Catalog::new(state.locale);
        let clock = state.services.as_ref().map(|services| &services.clock);
        let model = state.navigator.as_ref()?.model::<M>(self.entry)?;
        Some(read(model, catalog, clock))
    }

    /// [`snapshot_with`](Self::snapshot_with) for a snapshot that lists rows:
    /// `held` is the revision of the rows its caller has.
    pub fn snapshot_rows<M: Model, R>(
        &self,
        held: u64,
        read: impl FnOnce(&M, Catalog, Option<&Arc<dyn Clock>>, Held) -> R,
    ) -> Option<R> {
        let state = self.inner.state();
        let held = Held::new(held, state.locale_changes);
        let catalog = Catalog::new(state.locale);
        let clock = state.services.as_ref().map(|services| &services.clock);
        let model = state.navigator.as_ref()?.model::<M>(self.entry)?;
        Some(read(model, catalog, clock, held))
    }

    /// Sends an input to the model of the entry through a part several
    /// screens share.
    pub(super) fn write_model(&self, write: impl FnOnce(&mut dyn Model)) {
        self.inner.act(|navigator| {
            if let Some(model) = navigator.entry_model_mut(self.entry) {
                write(model);
            }
        });
    }

    /// Sends an input to the model of the entry as an `M`.
    pub fn write<M: Model, R>(&self, write: impl FnOnce(&mut M) -> R) -> Option<R> {
        self.inner
            .act(|navigator| navigator.model_mut::<M>(self.entry).map(write))
            .flatten()
    }
}

/// Widens a 32-bit FFI row index; values beyond `usize` map to `usize::MAX`.
pub(super) fn widen(index: u32) -> usize {
    usize::try_from(index).unwrap_or(usize::MAX)
}

/// Narrows a row count or index to the 32 bits the surface carries; values
/// beyond them map to `u32::MAX`.
pub(super) fn narrow(index: usize) -> u32 {
    u32::try_from(index).unwrap_or(u32::MAX)
}

/// Reads an owned string from `catalog`.
pub(super) fn text(catalog: Catalog, key: Str) -> String {
    catalog.text(key).to_owned()
}

/// Formats a single-argument string from `catalog`.
pub(super) fn format_one(catalog: Catalog, key: Str, argument: Arg<'_>) -> String {
    catalog.format(key, &[argument]).unwrap_or_default()
}
