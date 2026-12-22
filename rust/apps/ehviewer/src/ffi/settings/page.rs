//! The pages' models behind one interface: each shows its rows and takes the
//! inputs it has.

use ehviewer_effects::request::Uri;
use ehviewer_i18n::{Catalog, Str};
use ehviewer_screens::navigator::Model;
use ehviewer_screens::settings::{
    AboutModel, AdvancedModel, DownloadModel, EhModel, PrivacyModel, Row, SettingsModel, StoredRows,
};

use super::dialogs::{
    about_dialog, about_notice, advanced_notice, download_dialog, download_notice, eh_dialog,
    eh_notice, privacy_dialog, privacy_notice,
};
use super::ids::RowId;
use super::records::SettingsSnapshot;
use super::text;
use crate::ffi::access::text as plain;

/// What a settings model shows and takes; an input a page does not have does
/// nothing.
pub(super) trait Page: Model {
    /// What the page shows.
    fn view(&self, catalog: Catalog) -> SettingsSnapshot;

    fn tap(&mut self, id: RowId);
    fn open_link(&mut self, _url: String) {}
    fn set_switch(&mut self, _id: RowId, _on: bool) {}
    fn choose(&mut self, _id: RowId, _value: i32) {}
    fn slide(&mut self, _id: RowId, _value: i32) {}
    fn choose_language(&mut self, _tag: &str) {}
    fn confirm(&mut self) {}
    fn other(&mut self) {}
    fn dismiss(&mut self) {}
    fn pick_item(&mut self, _index: i32) {}
    fn pick_time(&mut self, _hour: i32, _minute: i32) {}
    fn copy_cookies(&mut self) {}
    fn dismiss_notice(&mut self) {}
}

fn snapshot(catalog: Catalog, rows: &[Row], favorites: &[String]) -> SettingsSnapshot {
    SettingsSnapshot {
        rows: rows
            .iter()
            .map(|row| text::row(catalog, row, favorites))
            .collect(),
        busy: None,
        dialog: None,
        notice: None,
    }
}

/// The path a document is shown as.
pub(super) fn display_path(uri: &Uri) -> String {
    let text = uri.as_str();
    if let Some(path) = text.strip_prefix("file://") {
        return decode(path);
    }
    let decoded = decode(text);
    match decoded.split_once("/document/primary:") {
        Some((_, path)) => format!("/storage/emulated/0/{path}"),
        None => decoded,
    }
}

pub(super) fn decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        let escaped = (bytes[index] == b'%')
            .then(|| text.get(index + 1..index + 3))
            .flatten()
            .and_then(|digits| u8::from_str_radix(digits, 16).ok());
        if let Some(byte) = escaped {
            out.push(byte);
            index += 3;
        } else {
            out.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

impl Page for SettingsModel {
    fn view(&self, catalog: Catalog) -> SettingsSnapshot {
        snapshot(catalog, &self.rows(), &[])
    }

    fn tap(&mut self, id: RowId) {
        self.open(id.into());
    }
}

impl Page for EhModel {
    fn view(&self, catalog: Catalog) -> SettingsSnapshot {
        let view = self.view();
        let mut shown = snapshot(catalog, &view.rows, &view.favorites);
        if let Some(dialog) = view.dialog {
            shown.dialog = Some(eh_dialog(catalog, dialog));
        }
        if let Some(notice) = &view.notice {
            shown.notice = Some(eh_notice(catalog, notice));
        }
        shown
    }

    fn tap(&mut self, id: RowId) {
        Self::tap(self, id.into());
    }

    fn open_link(&mut self, url: String) {
        Self::open_link(self, url);
    }

    fn set_switch(&mut self, id: RowId, on: bool) {
        StoredRows::set_switch(self, id.into(), on);
    }

    fn choose(&mut self, id: RowId, value: i32) {
        StoredRows::choose(self, id.into(), value);
    }

    fn slide(&mut self, id: RowId, value: i32) {
        StoredRows::slide(self, id.into(), value);
    }

    fn confirm(&mut self) {
        self.confirm_sign_out();
    }

    fn other(&mut self) {
        self.clear_igneous();
    }

    fn dismiss(&mut self) {
        Self::dismiss(self);
    }

    fn pick_item(&mut self, index: i32) {
        self.pick_favorite_slot(index);
    }

    fn pick_time(&mut self, hour: i32, minute: i32) {
        self.pick_news_time(hour, minute);
    }

    fn copy_cookies(&mut self) {
        Self::copy_cookies(self);
    }

    fn dismiss_notice(&mut self) {
        StoredRows::dismiss_notice(self);
    }
}

impl Page for PrivacyModel {
    fn view(&self, catalog: Catalog) -> SettingsSnapshot {
        let view = self.view();
        let mut shown = snapshot(catalog, &view.rows, &[]);
        if let Some(dialog) = view.dialog {
            shown.dialog = Some(privacy_dialog(catalog, dialog));
        }
        if let Some(notice) = &view.notice {
            shown.notice = Some(privacy_notice(catalog, notice));
        }
        shown
    }

    fn tap(&mut self, id: RowId) {
        Self::tap(self, id.into());
    }

    fn set_switch(&mut self, id: RowId, on: bool) {
        StoredRows::set_switch(self, id.into(), on);
    }

    fn slide(&mut self, id: RowId, value: i32) {
        StoredRows::slide(self, id.into(), value);
    }

    fn confirm(&mut self) {
        self.confirm_clear();
    }

    fn dismiss(&mut self) {
        Self::dismiss(self);
    }

    fn dismiss_notice(&mut self) {
        StoredRows::dismiss_notice(self);
    }
}

impl Page for AdvancedModel {
    fn view(&self, catalog: Catalog) -> SettingsSnapshot {
        let view = self.view();
        let mut shown = snapshot(catalog, &view.rows, &[]);
        shown.busy = view.busy.then(|| plain(catalog, Str::PleaseWait));
        if let Some(notice) = &view.notice {
            shown.notice = Some(advanced_notice(catalog, notice));
        }
        shown
    }

    fn tap(&mut self, id: RowId) {
        Self::tap(self, id.into());
    }

    fn set_switch(&mut self, id: RowId, on: bool) {
        StoredRows::set_switch(self, id.into(), on);
    }

    fn choose(&mut self, id: RowId, value: i32) {
        StoredRows::choose(self, id.into(), value);
    }

    fn slide(&mut self, id: RowId, value: i32) {
        StoredRows::slide(self, id.into(), value);
    }

    fn choose_language(&mut self, tag: &str) {
        Self::choose_language(self, tag);
    }

    fn dismiss_notice(&mut self) {
        StoredRows::dismiss_notice(self);
    }
}

impl Page for DownloadModel {
    fn view(&self, catalog: Catalog) -> SettingsSnapshot {
        let view = self.view();
        let mut shown = snapshot(catalog, &view.rows, &[]);
        if let Some(dialog) = view.dialog {
            shown.dialog = Some(download_dialog(catalog, dialog));
        }
        if let Some(notice) = &view.notice {
            shown.notice = Some(download_notice(catalog, notice));
        }
        shown
    }

    fn tap(&mut self, id: RowId) {
        Self::tap(self, id.into());
    }

    fn set_switch(&mut self, id: RowId, on: bool) {
        StoredRows::set_switch(self, id.into(), on);
    }

    fn choose(&mut self, id: RowId, value: i32) {
        StoredRows::choose(self, id.into(), value);
    }

    fn slide(&mut self, id: RowId, value: i32) {
        StoredRows::slide(self, id.into(), value);
    }

    fn confirm(&mut self) {
        self.choose_new_location();
    }

    fn other(&mut self) {
        self.cancel_warning();
    }

    fn dismiss(&mut self) {
        Self::dismiss(self);
    }

    fn dismiss_notice(&mut self) {
        StoredRows::dismiss_notice(self);
    }
}

impl Page for AboutModel {
    fn view(&self, catalog: Catalog) -> SettingsSnapshot {
        let view = self.view();
        let mut shown = snapshot(catalog, &view.rows, &[]);
        shown.busy = view.busy.then(|| plain(catalog, Str::PleaseWait));
        if let Some(dialog) = view.dialog {
            shown.dialog = Some(about_dialog(catalog, dialog));
        }
        if let Some(notice) = &view.notice {
            shown.notice = Some(about_notice(catalog, notice));
        }
        shown
    }

    fn tap(&mut self, id: RowId) {
        Self::tap(self, id.into());
    }

    fn open_link(&mut self, url: String) {
        Self::open_link(self, url);
    }

    fn set_switch(&mut self, id: RowId, on: bool) {
        StoredRows::set_switch(self, id.into(), on);
    }

    fn choose(&mut self, id: RowId, value: i32) {
        StoredRows::choose(self, id.into(), value);
    }

    fn confirm(&mut self) {
        self.confirm_update();
    }

    fn dismiss(&mut self) {
        Self::dismiss(self);
    }

    fn dismiss_notice(&mut self) {
        StoredRows::dismiss_notice(self);
    }
}
