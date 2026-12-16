//! The filter page's handle.

use std::sync::Arc;

use ehviewer_domain::screen::filter::{AddError, Mode};
use ehviewer_i18n::{Arg, Catalog, Str};
use ehviewer_screens::settings::FilterModel;
use ehviewer_screens::settings::filter::Notice;

use super::records::{
    AddFilterDialog, DeleteFilterDialog, FilterEntry, FilterGroup, FilterMode, FilterModeEntry,
    FilterSnapshot, HelpDialog,
};
use super::text::{format, plain};
use crate::ffi::{Access, Shell};

impl From<Mode> for FilterMode {
    fn from(mode: Mode) -> Self {
        match mode {
            Mode::Title => Self::Title,
            Mode::Uploader => Self::Uploader,
            Mode::Tag => Self::Tag,
            Mode::TagNamespace => Self::TagNamespace,
            Mode::Commenter => Self::Commenter,
            Mode::Comment => Self::Comment,
        }
    }
}

impl From<FilterMode> for Mode {
    fn from(mode: FilterMode) -> Self {
        match mode {
            FilterMode::Title => Self::Title,
            FilterMode::Uploader => Self::Uploader,
            FilterMode::Tag => Self::Tag,
            FilterMode::TagNamespace => Self::TagNamespace,
            FilterMode::Commenter => Self::Commenter,
            FilterMode::Comment => Self::Comment,
        }
    }
}

const fn mode_key(mode: Mode) -> Str {
    match mode {
        Mode::Title => Str::FilterTitle,
        Mode::Uploader => Str::FilterUploader,
        Mode::Tag => Str::FilterTag,
        Mode::TagNamespace => Str::FilterTagNamespace,
        Mode::Commenter => Str::FilterCommenter,
        Mode::Comment => Str::FilterComment,
    }
}

/// The modes the add dialog offers, in the order of the page's groups.
const MODES: [Mode; 6] = [
    Mode::Title,
    Mode::Uploader,
    Mode::Tag,
    Mode::TagNamespace,
    Mode::Commenter,
    Mode::Comment,
];

fn snapshot(catalog: Catalog, model: &FilterModel) -> FilterSnapshot {
    let view = model.view();
    FilterSnapshot {
        loaded: view.loaded,
        groups: view
            .groups
            .into_iter()
            .map(|group| FilterGroup {
                mode: group.mode.into(),
                title: plain(catalog, mode_key(group.mode)),
                filters: group
                    .filters
                    .into_iter()
                    .map(|filter| FilterEntry {
                        id: filter.id,
                        text: filter.text,
                        enable: filter.enable,
                    })
                    .collect(),
            })
            .collect(),
        show_tip: view.show_tip,
        animate_items: view.animate_items,
        add: view.add.map(|add| AddFilterDialog {
            title: plain(catalog, Str::AddFilter),
            mode_label: plain(catalog, Str::FilterLabel),
            text_label: plain(catalog, Str::FilterText),
            confirm: plain(catalog, Str::Add),
            modes: MODES
                .into_iter()
                .map(|mode| FilterModeEntry {
                    mode: mode.into(),
                    label: plain(catalog, mode_key(mode)),
                })
                .collect(),
            error: add.error.map(|error| {
                plain(
                    catalog,
                    match error {
                        AddError::Empty => Str::TextIsEmpty,
                        AddError::Exists => Str::LabelTextExist,
                    },
                )
            }),
        }),
        confirm: view.confirm.map(|confirm| DeleteFilterDialog {
            question: format(catalog, Str::DeleteFilter, &[Arg::Text(&confirm.text)]),
            confirm: plain(catalog, Str::Delete),
        }),
        help: view.help.then(|| HelpDialog {
            title: plain(catalog, Str::Filter),
            text: plain(catalog, Str::FilterTip),
        }),
        notice: view
            .notice
            .map(|Notice::Failed(reason)| reason.message().to_owned()),
    }
}

/// The handle of the filter page's entry.
#[derive(uniffi::Object)]
pub struct FilterPage {
    access: Access,
}

impl FilterPage {
    fn write(&self, input: impl FnOnce(&mut FilterModel)) {
        self.access.write::<FilterModel, _>(input);
    }
}

#[uniffi::export]
impl FilterPage {
    /// The handle of entry `entry`.
    #[uniffi::constructor]
    #[must_use]
    pub fn open(shell: &Arc<Shell>, entry: u64) -> Arc<Self> {
        Arc::new(Self {
            access: shell.access(entry),
        })
    }

    /// What the page shows; `None` once the entry left the stack.
    #[must_use]
    pub fn snapshot(&self) -> Option<FilterSnapshot> {
        let catalog = self.access.catalog();
        self.access
            .read::<FilterModel, _>(|model| snapshot(catalog, model))
    }

    /// The add button was tapped.
    pub fn add_tapped(&self) {
        self.write(FilterModel::add_tapped);
    }

    /// The add dialog's button was tapped with a mode and a text.
    pub fn submit_add(&self, mode: FilterMode, text: String) {
        self.write(|model| model.submit_add(mode.into(), text));
    }

    /// The add dialog went away.
    pub fn dismiss_add(&self) {
        self.write(FilterModel::dismiss_add);
    }

    /// A row or its checkbox was tapped.
    pub fn toggle(&self, id: i64) {
        self.write(|model| model.toggle(id));
    }

    /// A row's delete button was tapped.
    pub fn delete(&self, id: i64) {
        self.write(|model| model.delete(id));
    }

    /// The confirmation's delete button.
    pub fn confirm_delete(&self) {
        self.write(FilterModel::confirm_delete);
    }

    /// The confirmation went away.
    pub fn cancel_delete(&self) {
        self.write(FilterModel::cancel_delete);
    }

    /// The help button was tapped.
    pub fn show_help(&self) {
        self.write(FilterModel::show_help);
    }

    /// The help dialog went away.
    pub fn dismiss_help(&self) {
        self.write(FilterModel::dismiss_help);
    }

    /// The message was shown.
    pub fn dismiss_notice(&self) {
        self.write(FilterModel::dismiss_notice);
    }
}
