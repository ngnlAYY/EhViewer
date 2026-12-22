//! The licenses page's handle.

use std::sync::Arc;

use ehviewer_screens::settings::LicensesModel;

use super::records::{LibraryEntry, LicensesSnapshot};
use crate::ffi::access::widen;
use crate::ffi::{Access, Shell};

/// The handle of the licenses page's entry.
#[derive(uniffi::Object)]
pub struct LicensesPage {
    access: Access,
}

#[uniffi::export]
impl LicensesPage {
    /// The handle of entry `entry`.
    #[uniffi::constructor]
    #[must_use]
    pub fn open(shell: &Arc<Shell>, entry: u64) -> Arc<Self> {
        Arc::new(Self {
            access: shell.access(entry),
        })
    }

    /// The libraries; `None` once the entry left the stack.
    #[must_use]
    pub fn snapshot(&self) -> Option<LicensesSnapshot> {
        self.access
            .snapshot_with(|model: &LicensesModel, catalog, _| LicensesSnapshot {
                notice: model.notice().map(|failure| failure.text(catalog)),
                libraries: model
                    .libraries()
                    .iter()
                    .map(|library| LibraryEntry {
                        name: library.name.clone(),
                        version: library.version.clone(),
                        licenses: library.licenses.clone(),
                        has_website: library.website.is_some(),
                    })
                    .collect(),
            })
    }

    /// The message was shown.
    pub fn dismiss_notice(&self) {
        self.access
            .write::<LicensesModel, _>(LicensesModel::dismiss_notice);
    }

    /// The library at `index` was tapped: opens its web page.
    pub fn open_library(&self, index: u32) {
        self.access.write::<LicensesModel, _>(|model| {
            model.open(widen(index));
        });
    }
}
