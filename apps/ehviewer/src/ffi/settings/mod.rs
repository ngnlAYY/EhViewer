//! The surfaces of the settings screens: the hub and its pages, the filter
//! page and the licenses page.
//!
//! Each is a handle object for one entry of the stack (see
//! [`Access`](super::Access)). The snapshots carry the texts in the
//! locale of the shell; the rows are one record for every page, with their
//! titles, summaries and visibility decided in Rust.

mod dialogs;
mod filter;
mod ids;
mod language;
mod licenses;
mod page;
mod records;
mod text;

#[cfg(test)]
mod tests;

use std::sync::Arc;

use ehviewer_screens::settings::{
    AboutModel, AdvancedModel, DownloadModel, EhModel, PrivacyModel, SettingsModel,
};

pub use filter::FilterPage;
pub use ids::RowId;
pub use licenses::LicensesPage;
pub use records::{
    AddFilterDialog, ChoiceEntry, DeleteFilterDialog, FilterEntry, FilterGroup, FilterMode,
    FilterModeEntry, FilterSnapshot, HelpDialog, LanguageEntry, LibraryEntry, LicensesSnapshot,
    OtherButton, RowControl, SettingsDialog, SettingsKind, SettingsRow, SettingsSnapshot,
    StyleSpan, StyledText, TextStyle,
};

use super::{Access, Shell};
use page::Page;

/// The handle of a settings page's entry: the hub, or the EH, privacy,
/// advanced, download or about page.
#[derive(uniffi::Object)]
pub struct SettingsPage {
    access: Access,
    kind: SettingsKind,
}

impl SettingsPage {
    fn read<R>(&self, read: impl FnOnce(&dyn Page) -> R) -> Option<R> {
        let access = &self.access;
        match self.kind {
            SettingsKind::Hub => access.read::<SettingsModel, _>(|model| read(model)),
            SettingsKind::Eh => access.read::<EhModel, _>(|model| read(model)),
            SettingsKind::Privacy => access.read::<PrivacyModel, _>(|model| read(model)),
            SettingsKind::Advanced => access.read::<AdvancedModel, _>(|model| read(model)),
            SettingsKind::Download => access.read::<DownloadModel, _>(|model| read(model)),
            SettingsKind::About => access.read::<AboutModel, _>(|model| read(model)),
        }
    }

    fn write(&self, input: impl FnOnce(&mut dyn Page)) {
        let access = &self.access;
        match self.kind {
            SettingsKind::Hub => access.write::<SettingsModel, _>(|model| input(model)),
            SettingsKind::Eh => access.write::<EhModel, _>(|model| input(model)),
            SettingsKind::Privacy => access.write::<PrivacyModel, _>(|model| input(model)),
            SettingsKind::Advanced => access.write::<AdvancedModel, _>(|model| input(model)),
            SettingsKind::Download => access.write::<DownloadModel, _>(|model| input(model)),
            SettingsKind::About => access.write::<AboutModel, _>(|model| input(model)),
        };
    }
}

#[uniffi::export]
impl SettingsPage {
    /// The handle of entry `entry`, which shows the page `kind`.
    #[uniffi::constructor]
    #[must_use]
    pub fn open(shell: &Arc<Shell>, entry: u64, kind: SettingsKind) -> Arc<Self> {
        Arc::new(Self {
            access: shell.access(entry),
            kind,
        })
    }

    /// What the page shows; `None` once the entry left the stack.
    #[must_use]
    pub fn snapshot(&self) -> Option<SettingsSnapshot> {
        let catalog = self.access.catalog();
        self.read(|page| page.view(catalog))
    }

    /// A row that opens a page or runs an action was tapped.
    pub fn tap(&self, id: RowId) {
        self.write(|page| page.tap(id));
    }

    /// A link row was tapped: opens `url` in the browser.
    pub fn open_link(&self, url: String) {
        self.write(|page| page.open_link(url));
    }

    /// A switch was set.
    pub fn set_switch(&self, id: RowId, on: bool) {
        self.write(|page| page.set_switch(id, on));
    }

    /// An entry of a choice was picked.
    pub fn choose(&self, id: RowId, value: i32) {
        self.write(|page| page.choose(id, value));
    }

    /// A slider was moved to `value`.
    pub fn slide(&self, id: RowId, value: i32) {
        self.write(|page| page.slide(id, value));
    }

    /// The language `tag` (`system` for the device's) was picked.
    pub fn choose_language(&self, tag: &str) {
        self.write(|page| page.choose_language(tag));
    }

    /// The dialog's confirm button.
    pub fn confirm_dialog(&self) {
        self.write(Page::confirm);
    }

    /// The dialog's other button, when it acts (`OtherButton::acts`).
    pub fn other_dialog(&self) {
        self.write(Page::other);
    }

    /// The dialog was dismissed.
    pub fn dismiss_dialog(&self) {
        self.write(Page::dismiss);
    }

    /// Item `index` of a choice dialog was picked.
    pub fn pick_item(&self, index: i32) {
        self.write(|page| page.pick_item(index));
    }

    /// The time picker returned a time.
    pub fn pick_time(&self, hour: i32, minute: i32) {
        self.write(|page| page.pick_time(hour, minute));
    }

    /// The sign-out dialog's copy button.
    pub fn copy_cookies(&self) {
        self.write(Page::copy_cookies);
    }

    /// The message was shown.
    pub fn dismiss_notice(&self) {
        self.write(Page::dismiss_notice);
    }
}
