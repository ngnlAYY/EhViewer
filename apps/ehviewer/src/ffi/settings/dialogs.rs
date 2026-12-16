//! The dialogs and the messages of the pages as texts in the locale of the
//! shell.

use ehviewer_i18n::{Arg, Catalog, Str};
use ehviewer_screens::env::Failure;
use ehviewer_screens::settings::{about, advanced, download, eh, privacy};

use super::page::display_path;
use super::records::{OtherButton, SettingsDialog};
use super::text::{format, plain, styled};

fn failure(failure: &Failure) -> String {
    failure.message().to_owned()
}

pub(super) fn eh_dialog(catalog: Catalog, dialog: eh::Dialog) -> SettingsDialog {
    match dialog {
        eh::Dialog::SignOut {
            cookies,
            clear_igneous,
        } => SettingsDialog::SignOut {
            warning: styled(catalog.text(Str::SettingsEhIdentityCookiesSigned)),
            cookies: cookies
                .iter()
                .map(|(name, value)| format!("{name}: {value}"))
                .collect::<Vec<_>>()
                .join("\n"),
            confirm: plain(catalog, Str::SettingsEhSignOut),
            clear_igneous: clear_igneous.then(|| plain(catalog, Str::SettingsEhClearIgneous)),
        },
        eh::Dialog::FavoriteSlot { names, selected } => {
            let mut items = vec![
                plain(catalog, Str::DisabledNav),
                plain(catalog, Str::LocalFavorites),
            ];
            items.extend(names);
            SettingsDialog::Choose {
                title: plain(catalog, Str::DefaultFavoritesCollection),
                items,
                selected,
            }
        }
        eh::Dialog::NewsTime { hour, minute } => SettingsDialog::Time {
            title: plain(catalog, Str::SettingsEhRequestNewsTimepicker),
            hour,
            minute,
        },
    }
}

pub(super) fn eh_notice(notice: &eh::Notice) -> String {
    let eh::Notice::Failed(reason) = notice;
    failure(reason)
}

pub(super) fn privacy_dialog(catalog: Catalog, _dialog: privacy::Dialog) -> SettingsDialog {
    SettingsDialog::Confirm {
        title: Some(plain(catalog, Str::ClearSearchHistoryConfirm)),
        heading: None,
        text: String::new(),
        confirm: plain(catalog, Str::ClearAll),
        other: Some(OtherButton {
            label: None,
            acts: false,
        }),
    }
}

pub(super) fn privacy_notice(catalog: Catalog, notice: &privacy::Notice) -> String {
    match notice {
        privacy::Notice::HistoryCleared => plain(catalog, Str::SearchHistoryCleared),
        privacy::Notice::Failed(reason) => failure(reason),
    }
}

pub(super) fn advanced_notice(catalog: Catalog, notice: &advanced::Notice) -> String {
    match notice {
        advanced::Notice::LogDumped(uri) => format(
            catalog,
            Str::SettingsAdvancedDumpLogcatTo,
            &[Arg::Text(&display_path(uri))],
        ),
        advanced::Notice::LogDumpFailed => plain(catalog, Str::SettingsAdvancedDumpLogcatFailed),
        advanced::Notice::Exported(uri) => format(
            catalog,
            Str::SettingsAdvancedExportDataTo,
            &[Arg::Text(&display_path(uri))],
        ),
        advanced::Notice::ExportFailed => plain(catalog, Str::SettingsAdvancedExportDataFailed),
        advanced::Notice::Imported => plain(catalog, Str::SettingsAdvancedImportDataSuccessfully),
        advanced::Notice::ImportFailed => plain(catalog, Str::CantReadTheFile),
        advanced::Notice::BackupProgress { received, total } => format(
            catalog,
            Str::SettingsAdvancedBackupFavoriteStart,
            &[Arg::Text(&format!("({received}/{total})"))],
        ),
        advanced::Notice::BackupNothing => {
            plain(catalog, Str::SettingsAdvancedBackupFavoriteNothing)
        }
        advanced::Notice::BackupSucceeded => {
            plain(catalog, Str::SettingsAdvancedBackupFavoriteSuccess)
        }
        advanced::Notice::BackupFailed => plain(catalog, Str::SettingsAdvancedBackupFavoriteFailed),
        advanced::Notice::Failed(reason) => failure(reason),
    }
}

pub(super) fn download_dialog(catalog: Catalog, dialog: download::Dialog) -> SettingsDialog {
    let download::Dialog::NotEmpty { reset } = dialog;
    SettingsDialog::Confirm {
        title: Some(plain(catalog, Str::Waring)),
        heading: None,
        text: plain(catalog, Str::DefaultDownloadDirNotEmpty),
        confirm: plain(catalog, Str::PickNewDownloadLocation),
        other: Some(OtherButton {
            label: reset.then(|| plain(catalog, Str::ResetDownloadLocation)),
            acts: true,
        }),
    }
}

pub(super) fn download_notice(catalog: Catalog, notice: &download::Notice) -> String {
    match notice {
        download::Notice::CannotGetLocation => {
            plain(catalog, Str::SettingsDownloadCantGetDownloadLocation)
        }
        download::Notice::Failed(reason) => failure(reason),
    }
}

pub(super) fn about_dialog(catalog: Catalog, dialog: about::Dialog) -> SettingsDialog {
    let about::Dialog::NewVersion(offer) = dialog;
    SettingsDialog::Confirm {
        title: Some(plain(catalog, Str::NewVersionAvailable)),
        heading: Some(offer.version),
        text: offer.changelog,
        confirm: plain(catalog, Str::Download),
        other: Some(OtherButton {
            label: None,
            acts: false,
        }),
    }
}

pub(super) fn about_notice(catalog: Catalog, notice: &about::Notice) -> String {
    match notice {
        about::Notice::AlreadyLatest => plain(catalog, Str::AlreadyLatestVersion),
        about::Notice::UpdateFailed(reason) => {
            format(catalog, Str::UpdateFailed, &[Arg::Text(reason.message())])
        }
        about::Notice::Failed(reason) => failure(reason),
    }
}
