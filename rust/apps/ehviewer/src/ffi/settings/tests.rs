use std::sync::Arc;
use std::sync::mpsc::Receiver;

use ehviewer_effects::event::{Event, Ticket};
use ehviewer_effects::port::Error;
use ehviewer_effects::request::Uri;
use ehviewer_i18n::Str;
use ehviewer_screen_rules::eh_settings::FavSlotSummary;
use ehviewer_screens::env::Env;
use ehviewer_screens::navigator::{Answer, Context, EntryId, Model, SavedEntry, SavedStack};
use ehviewer_screens::settings::{
    AdvancedModel, Choice, Id, Kind, Label, LicensesModel, Row, Summary, about, advanced, download,
    eh, privacy,
};
use ehviewer_screens::view::Changes;

use super::page::{Page, decode, display_path};
use super::text::styled;
use ehviewer_i18n::{Catalog, Locale};

use super::*;
use crate::ffi::tests::{Notice, PATIENCE, ready, running, signed_in, until};
use crate::ffi::{Destination, ShellSnapshot};
use crate::services::{Desktop, Services};

type Fixture = (Arc<Shell>, Receiver<Notice>, u64);

/// A shell whose stack is the settings hub over `destination`.
fn open(locales: &[&str], destination: Destination) -> Fixture {
    let stack = SavedStack::new(vec![
        SavedEntry {
            id: None,
            destination: Destination::Settings.into(),
            saved: None,
        },
        SavedEntry {
            id: None,
            destination: destination.into(),
            saved: None,
        },
    ]);
    let (shell, notices) = running(locales, Some(stack), signed_in);
    let snapshot = until(&shell, &notices, |snapshot| {
        ready(snapshot) && snapshot.stack.len() == 2
    });
    let entry = snapshot.stack[1].id;
    (shell, notices, entry)
}

fn page(fixture: &Fixture, kind: SettingsKind) -> Arc<SettingsPage> {
    SettingsPage::open(&fixture.0, fixture.2, kind)
}

fn row(snapshot: &SettingsSnapshot, id: RowId) -> &SettingsRow {
    snapshot
        .rows
        .iter()
        .find(|row| row.id == id)
        .unwrap_or_else(|| panic!("no row {id:?}"))
}

fn summary(snapshot: &SettingsSnapshot, id: RowId) -> String {
    row(snapshot, id)
        .summary
        .as_ref()
        .map_or_default(|summary| summary.text.clone())
}

/// Waits until the page's snapshot satisfies `done`.
fn page_until(
    fixture: &Fixture,
    page: &SettingsPage,
    done: impl Fn(&SettingsSnapshot) -> bool,
) -> SettingsSnapshot {
    loop {
        let snapshot = page.snapshot().expect("the entry is on the stack");
        if done(&snapshot) {
            return snapshot;
        }
        fixture.1.recv_timeout(PATIENCE).unwrap();
    }
}

fn navigated(fixture: &Fixture, count: usize) -> ShellSnapshot {
    until(&fixture.0, &fixture.1, |snapshot| {
        snapshot.stack.len() == count
    })
}

#[test]
fn the_hub_lists_the_pages_and_opens_one() {
    let fixture = open(&[], Destination::Settings);
    let hub = page(&fixture, SettingsKind::Hub);
    let snapshot = hub.snapshot().unwrap();
    let titles: Vec<_> = snapshot.rows.iter().map(|row| row.title.as_str()).collect();
    assert_eq!(titles, ["EH", "Download", "Privacy", "Advanced", "About"]);
    assert!(
        snapshot
            .rows
            .iter()
            .all(|row| row.control == RowControl::Page)
    );
    hub.tap(RowId::About);
    let stack = navigated(&fixture, 3).stack;
    assert_eq!(stack[2].destination, Destination::AboutSettings);
}

#[test]
fn the_titles_follow_the_device_language() {
    let fixture = open(&["de-DE"], Destination::Settings);
    let shown = navigated(&fixture, 2);
    assert_eq!(shown.stack[1].title, "Einstellungen");
}

#[test]
fn the_eh_page_shows_rows_and_stores_a_flipped_switch() {
    let fixture = open(&[], Destination::EhSettings);
    let eh = page(&fixture, SettingsKind::Eh);
    let snapshot = eh.snapshot().unwrap();
    let theme = row(&snapshot, RowId::DarkTheme);
    assert_eq!(theme.title, "Dark theme");
    assert!(matches!(
        &theme.control,
        RowControl::Choice { entries, .. } if entries.len() == 3
    ));
    assert!(theme.summary.is_some());
    assert_eq!(
        summary(&snapshot, RowId::ShowGalleryPages),
        "Display the number of pages in the gallery list"
    );
    assert_eq!(
        row(&snapshot, RowId::BlackDarkTheme).control,
        RowControl::Switch { checked: false }
    );
    eh.set_switch(RowId::BlackDarkTheme, true);
    let snapshot = page_until(&fixture, &eh, |snapshot| {
        row(snapshot, RowId::BlackDarkTheme).control == RowControl::Switch { checked: true }
    });
    assert!(row(&snapshot, RowId::LaunchPage).summary.is_some());
    eh.choose(RowId::ListMode, 1);
    let snapshot = page_until(&fixture, &eh, |snapshot| {
        !snapshot.rows.iter().any(|row| row.id == RowId::DetailSize)
    });
    assert_eq!(summary(&snapshot, RowId::ListMode), "Thumb");
}

#[test]
fn the_default_favorites_slot_is_chosen_from_a_dialog() {
    let fixture = open(&[], Destination::EhSettings);
    let eh = page(&fixture, SettingsKind::Eh);
    eh.tap(RowId::DefaultFavoriteSlot);
    let snapshot = page_until(&fixture, &eh, |snapshot| snapshot.dialog.is_some());
    let Some(SettingsDialog::Choose { items, .. }) = snapshot.dialog else {
        panic!("a choice dialog");
    };
    assert_eq!(
        items[..2],
        ["Disabled".to_owned(), "Local Favorites".to_owned()]
    );
    eh.pick_item(1);
    let snapshot = page_until(&fixture, &eh, |snapshot| snapshot.dialog.is_none());
    assert_eq!(
        summary(&snapshot, RowId::DefaultFavoriteSlot),
        "Local Favorites"
    );
}

#[test]
fn the_news_time_is_picked_in_a_dialog() {
    let fixture = open(&[], Destination::EhSettings);
    let eh = page(&fixture, SettingsKind::Eh);
    eh.tap(RowId::RequestNewsTime);
    let snapshot = page_until(&fixture, &eh, |snapshot| snapshot.dialog.is_some());
    assert!(matches!(
        snapshot.dialog,
        Some(SettingsDialog::Time { title, .. }) if title == "Set time to request news"
    ));
    eh.dismiss_dialog();
    assert_eq!(eh.snapshot().unwrap().dialog, None);
    eh.tap(RowId::RequestNewsTime);
    eh.pick_time(7, 30);
    assert_eq!(eh.snapshot().unwrap().dialog, None);
    assert_eq!(eh.snapshot().unwrap().notice, None);
}

#[test]
fn a_link_row_carries_its_address() {
    let fixture = open(&[], Destination::AboutSettings);
    let about = page(&fixture, SettingsKind::About);
    let snapshot = about.snapshot().unwrap();
    let release = row(&snapshot, RowId::LatestRelease);
    let RowControl::Link { url } = &release.control else {
        panic!("a link");
    };
    assert!(url.ends_with("/releases"));
    assert_eq!(release.summary.as_ref().unwrap().text, *url);
    assert!(summary(&snapshot, RowId::Version).contains("Committed at"));
    assert_eq!(snapshot.busy, None);
}

#[test]
fn the_author_is_struck_through_by_line() {
    let fixture = open(&[], Destination::AboutSettings);
    let snapshot = page(&fixture, SettingsKind::About).snapshot().unwrap();
    let author = row(&snapshot, RowId::Author).summary.clone().unwrap();
    assert_eq!(author.text, "Hippo \nNekoInverter\n飛鳥澪\nFoolbar");
    assert_eq!(
        author
            .spans
            .iter()
            .map(|span| span.style)
            .collect::<Vec<_>>(),
        [TextStyle::Strike; 3]
    );
    assert_eq!((author.spans[0].start, author.spans[0].end), (0, 6));
}

#[test]
fn the_privacy_page_confirms_before_it_clears_the_history() {
    let fixture = open(&[], Destination::PrivacySettings);
    let privacy = page(&fixture, SettingsKind::Privacy);
    let snapshot = privacy.snapshot().unwrap();
    assert!(!row(&snapshot, RowId::Security).enabled);
    assert_eq!(snapshot.rows.len(), 3);
    privacy.tap(RowId::ClearSearchHistory);
    let snapshot = page_until(&fixture, &privacy, |snapshot| snapshot.dialog.is_some());
    assert!(matches!(
        snapshot.dialog,
        Some(SettingsDialog::Confirm { confirm, .. }) if confirm == "Clear all"
    ));
    privacy.dismiss_dialog();
    assert_eq!(privacy.snapshot().unwrap().dialog, None);
    privacy.tap(RowId::ClearSearchHistory);
    privacy.confirm_dialog();
    let snapshot = page_until(&fixture, &privacy, |snapshot| snapshot.notice.is_some());
    assert_eq!(snapshot.notice.as_deref(), Some("Search history cleared"));
    privacy.dismiss_notice();
    assert_eq!(privacy.snapshot().unwrap().notice, None);
}

#[test]
fn the_download_page_formats_its_summaries_and_snaps_its_slider() {
    let fixture = open(&[], Destination::DownloadSettings);
    let download = page(&fixture, SettingsKind::Download);
    download.choose(RowId::MultiThreadDownload, 5);
    download.slide(RowId::TimeoutSpeed, 7);
    let snapshot = page_until(&fixture, &download, |snapshot| {
        summary(snapshot, RowId::MultiThreadDownload) == "Up to 5 images"
    });
    assert_eq!(
        summary(&snapshot, RowId::DownloadDelay),
        "Delay 1000 ms per download"
    );
    assert!(matches!(
        row(&snapshot, RowId::TimeoutSpeed).control,
        RowControl::Slider {
            value: 7,
            min: 3,
            max: 10,
            ..
        }
    ));
    assert_eq!(
        row(&snapshot, RowId::MediaScan)
            .summary
            .as_ref()
            .unwrap()
            .text,
        summary(&snapshot, RowId::MediaScan)
    );
    assert_ne!(summary(&snapshot, RowId::DownloadLocation), "");
}

#[test]
fn the_advanced_page_lists_the_languages_by_their_own_names() {
    let fixture = open(&[], Destination::AdvancedSettings);
    let advanced = page(&fixture, SettingsKind::Advanced);
    let snapshot = advanced.snapshot().unwrap();
    let RowControl::Language { entries, selected } = &row(&snapshot, RowId::AppLanguage).control
    else {
        panic!("a language choice");
    };
    assert_eq!(selected, "system");
    assert_eq!(entries[0].label, "System Language (Default)");
    let labels: Vec<_> = entries.iter().map(|entry| entry.label.as_str()).collect();
    assert!(labels.contains(&"日本語") && labels.contains(&"Deutsch"));
    assert_eq!(
        summary(&snapshot, RowId::AppLanguage),
        "System Language (Default)"
    );
    assert!(matches!(
        row(&snapshot, RowId::ReadCacheSize).control,
        RowControl::Choice { .. }
    ));
    assert_eq!(summary(&snapshot, RowId::ReadCacheSize), "640 MB");
    advanced.choose_language("de");
    let snapshot = page_until(&fixture, &advanced, |snapshot| snapshot.notice.is_some());
    assert!(snapshot.notice.is_some());
    advanced.dismiss_notice();
}

#[test]
fn the_advanced_page_is_busy_while_it_writes_a_picked_document() {
    let root = tempfile::tempdir().unwrap();
    let services = Services::start(&Desktop::new(root.path())).unwrap();
    services.wait_for_background();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let _entered = runtime.enter();
    let env: Arc<dyn Env> = Arc::new(services);
    let mut model = AdvancedModel::new(&Context {
        id: EntryId::new(1),
        env,
        changes: Changes::new(),
    });
    let english = Catalog::new(Locale::Base);
    assert_eq!(Page::view(&model, english).busy, None);
    let document = Uri::new(format!("file://{}/out.db", root.path().display()));
    // The tag of the export.
    model.answered(
        1,
        Answer::Event(Event::Picked {
            ticket: Ticket::new(0),
            uri: Some(document),
        }),
    );
    assert_eq!(
        Page::view(&model, english).busy.as_deref(),
        Some(english.text(Str::PleaseWait))
    );
}

#[test]
fn the_filter_page_adds_flips_and_deletes() {
    let fixture = open(&[], Destination::Filter);
    let filter = FilterPage::open(&fixture.0, fixture.2);
    let wait = |done: &dyn Fn(&FilterSnapshot) -> bool| loop {
        let snapshot = filter.snapshot().unwrap();
        if done(&snapshot) {
            return snapshot;
        }
        fixture.1.recv_timeout(PATIENCE).unwrap();
    };
    let snapshot = wait(&|snapshot| snapshot.loaded);
    assert!(snapshot.show_tip);
    filter.add_tapped();
    let snapshot = wait(&|snapshot| snapshot.add.is_some());
    let add = snapshot.add.unwrap();
    assert_eq!(add.modes.len(), 6);
    assert_eq!(add.modes[0].label, "Title");
    filter.submit_add(FilterMode::Title, " ".to_owned());
    let snapshot = wait(&|snapshot| snapshot.add.as_ref().is_some_and(|add| add.error.is_some()));
    assert_eq!(
        snapshot.add.unwrap().error.as_deref(),
        Some("Text is empty")
    );
    filter.submit_add(FilterMode::Uploader, "someone".to_owned());
    let snapshot = wait(&|snapshot| !snapshot.groups.is_empty());
    assert_eq!(snapshot.groups[0].mode, FilterMode::Uploader);
    assert_eq!(snapshot.groups[0].title, "Uploader");
    let added = snapshot.groups[0].filters[0].clone();
    assert!(added.enable);
    filter.toggle(added.id);
    let snapshot = wait(&|snapshot| !snapshot.groups[0].filters[0].enable);
    assert_eq!(snapshot.groups[0].filters[0].text, "someone");
    filter.delete(added.id);
    let snapshot = wait(&|snapshot| snapshot.confirm.is_some());
    assert_eq!(
        snapshot.confirm.unwrap().question,
        "Delete blocker \"someone\"?"
    );
    filter.cancel_delete();
    filter.delete(added.id);
    filter.confirm_delete();
    let snapshot = wait(&|snapshot| snapshot.groups.is_empty());
    assert!(snapshot.show_tip);
    filter.show_help();
    let snapshot = wait(&|snapshot| snapshot.help.is_some());
    assert!(
        snapshot
            .help
            .unwrap()
            .text
            .starts_with("This blocking system")
    );
    filter.dismiss_help();
    filter.dismiss_add();
    filter.dismiss_notice();
    assert_eq!(filter.snapshot().unwrap().help, None);
}

#[test]
fn the_licenses_page_lists_the_libraries() {
    let fixture = open(&[], Destination::Licenses);
    let licenses = LicensesPage::open(&fixture.0, fixture.2);
    let snapshot = licenses.snapshot().unwrap();
    assert_ne!(snapshot.libraries, [] as [_; 0]);
    assert!(
        snapshot
            .libraries
            .iter()
            .all(|library| !library.name.is_empty())
    );
    licenses.open_library(u32::MAX);
}

#[test]
fn the_message_of_the_licenses_page_is_shown_until_it_is_dismissed() {
    let fixture = open(&[], Destination::Licenses);
    let licenses = LicensesPage::open(&fixture.0, fixture.2);
    fixture
        .0
        .access(fixture.2)
        .write::<LicensesModel, _>(|model| model.answered(0, Answer::Failed(Error::NoHandler)));
    let notice = licenses.snapshot().unwrap().notice;
    assert_eq!(notice.as_deref(), Some("Just install a browser please."));
    licenses.dismiss_notice();
    assert_eq!(licenses.snapshot().unwrap().notice, None);
}

#[test]
fn a_page_of_another_entry_has_no_snapshot() {
    let fixture = open(&[], Destination::Settings);
    let gone = SettingsPage::open(&fixture.0, 999, SettingsKind::Eh);
    assert_eq!(gone.snapshot(), None);
    gone.tap(RowId::Eh);
    assert!(LicensesPage::open(&fixture.0, 999).snapshot().is_none());
    assert!(FilterPage::open(&fixture.0, 999).snapshot().is_none());
    assert!(page(&fixture, SettingsKind::Eh).snapshot().is_none());
}

fn all_ids() -> Vec<Id> {
    vec![
        Id::Eh,
        Id::Download,
        Id::Privacy,
        Id::Advanced,
        Id::About,
        Id::Account,
        Id::GallerySite,
        Id::UserConfig,
        Id::MyTags,
        Id::DefaultFavoriteSlot,
        Id::DarkTheme,
        Id::BlackDarkTheme,
        Id::HarmonizeCategoryColor,
        Id::LaunchPage,
        Id::ListMode,
        Id::ListThumbSize,
        Id::DetailSize,
        Id::ThumbColumns,
        Id::ShowGalleryPages,
        Id::ShowReadingProgress,
        Id::ShowVoteStatus,
        Id::ShowComments,
        Id::CommentThreshold,
        Id::ShowTagTranslations,
        Id::TagTranslationsSource,
        Id::Filter,
        Id::MeteredNetworkWarning,
        Id::ShowJpnTitle,
        Id::RequestNews,
        Id::RequestNewsTime,
        Id::HideHvEvents,
        Id::Security,
        Id::SecurityDelay,
        Id::EnabledSecurity,
        Id::ClearSearchHistory,
        Id::SaveParseErrorBody,
        Id::SaveCrashLog,
        Id::DumpLog,
        Id::ReadCacheSize,
        Id::AppLanguage,
        Id::HardwareBitmapThreshold,
        Id::PreloadThumbAggressively,
        Id::AnimateItems,
        Id::DesktopSite,
        Id::ExportData,
        Id::ImportData,
        Id::BackupFavorites,
        Id::OpenByDefault,
        Id::DownloadLocation,
        Id::MediaScan,
        Id::MultiThreadDownload,
        Id::DownloadDelay,
        Id::TimeoutSpeed,
        Id::PreloadImage,
        Id::DownloadOriginImage,
        Id::SaveAsCbz,
        Id::ArchiveMetadata,
        Id::Declaration,
        Id::Author,
        Id::LatestRelease,
        Id::Source,
        Id::License,
        Id::Version,
        Id::BackupBeforeUpdate,
        Id::CiUpdateChannel,
        Id::AutoUpdates,
        Id::CheckForUpdates,
    ]
}

#[test]
fn every_row_id_round_trips() {
    for id in all_ids() {
        assert_eq!(Id::from(RowId::from(id)), id);
    }
}

#[test]
fn markup_becomes_styled_text_in_utf16_units() {
    let text = styled("a<b>b😀</b>&lt;c&gt;&amp;<br><del>d$</del>");
    assert_eq!(text.text, "ab😀&\nd@");
    assert_eq!(
        text.spans,
        [
            StyleSpan {
                style: TextStyle::Bold,
                start: 1,
                end: 4
            },
            StyleSpan {
                style: TextStyle::Strike,
                start: 6,
                end: 8
            },
        ]
    );
    assert_eq!(styled("</b>x").text, "x");
    assert_eq!(styled("1 &lt; 2").text, "1 < 2");
}

#[test]
fn documents_are_shown_as_paths() {
    use ehviewer_effects::request::Uri;
    assert_eq!(
        display_path(&Uri::new("file:///data/a%20b.db")),
        "/data/a b.db"
    );
    assert_eq!(
        display_path(&Uri::new(
            "content://com.android.externalstorage.documents/document/primary%3ADownload%2Flog.zip"
        )),
        "/storage/emulated/0/Download/log.zip"
    );
    assert_eq!(display_path(&Uri::new("content://x/y")), "content://x/y");
    assert_eq!(decode("100%"), "100%");
    assert_eq!(decode("%zz"), "%zz");
}

#[test]
fn every_row_has_a_title_and_a_fixed_text_where_it_names_one() {
    let catalog = Catalog::new(Locale::resolve::<&str>(&[]));
    for id in all_ids() {
        let shown = text::row(
            catalog,
            &Row::new(id, Kind::Action).with(Summary::Fixed),
            &[],
        );
        assert!(!shown.title.is_empty(), "{id:?}");
    }
    for id in [
        Id::SecurityDelay,
        Id::MultiThreadDownload,
        Id::DownloadDelay,
        Id::PreloadImage,
    ] {
        let shown = text::row(
            catalog,
            &Row::new(id, Kind::Action).with(Summary::Number(3)),
            &[],
        );
        assert!(shown.summary.unwrap().text.contains('3'), "{id:?}");
    }
    let summary = |summary: Summary, favorites: &[String]| {
        text::row(
            catalog,
            &Row::new(Id::DefaultFavoriteSlot, Kind::Info).with(summary),
            favorites,
        )
        .summary
        .map(|summary| summary.text)
    };
    assert_eq!(
        summary(Summary::FavoriteSlot(FavSlotSummary::Local), &[]).as_deref(),
        Some("Local Favorites")
    );
    assert_eq!(
        summary(
            Summary::FavoriteSlot(FavSlotSummary::Slot(1)),
            &["a".to_owned(), "b".to_owned()]
        )
        .as_deref(),
        Some("b")
    );
    assert_eq!(
        summary(Summary::FavoriteSlot(FavSlotSummary::Slot(-1)), &[]).as_deref(),
        Some("")
    );
    assert!(summary(Summary::FavoriteSlot(FavSlotSummary::Warning), &[]).is_some());
    assert!(summary(Summary::Immediately, &[]).is_some());
    assert_ne!(
        summary(Summary::State(true), &[]),
        summary(Summary::State(false), &[])
    );
    assert_eq!(
        summary(Summary::Text("x".to_owned()), &[]).as_deref(),
        Some("x")
    );
    assert_eq!(summary(Summary::None, &[]), None);
    assert_eq!(summary(Summary::Number(1), &[]), None);
}

#[test]
fn choices_and_links_show_their_entries_and_addresses() {
    let catalog = Catalog::new(Locale::resolve::<&str>(&[]));
    let choices = text::row(
        catalog,
        &Row::new(
            Id::ListMode,
            Kind::Choice {
                choices: vec![
                    Choice {
                        value: 0,
                        label: Label::Key("no_such_text"),
                    },
                    Choice {
                        value: 1,
                        label: Label::Number(7),
                    },
                    Choice {
                        value: 2,
                        label: Label::Megabytes(64),
                    },
                ],
                selected: 2,
            },
        ),
        &[],
    );
    assert_eq!(choices.summary.unwrap().text, "64 MB");
    assert!(matches!(
        choices.control,
        RowControl::Choice { entries, .. }
            if entries[0].label == "no_such_text" && entries[1].label == "7"
    ));
    let bare = text::row(catalog, &Row::new(Id::Source, Kind::Link(None)), &[]);
    assert_eq!(bare.control, RowControl::Link { url: String::new() });
    let link = |url: Option<&str>| {
        text::row(
            catalog,
            &Row::new(Id::Declaration, Kind::Link(url.map(str::to_owned))),
            &[],
        )
        .summary
        .map(|summary| summary.text)
    };
    assert_eq!(
        link(Some("https://example.invalid")).as_deref(),
        Some("https://example.invalid")
    );
    assert!(link(None).is_some());
}

#[test]
fn the_dialogs_and_messages_of_the_pages_are_texts() {
    use ehviewer_screens::env::{Failure, Offer};
    let catalog = Catalog::new(Locale::resolve::<&str>(&[]));
    let reason = || Failure::new("because");
    let signed_out = dialogs::eh_dialog(
        catalog,
        eh::Dialog::SignOut {
            cookies: vec![
                ("a".to_owned(), "1".to_owned()),
                ("b".to_owned(), "2".to_owned()),
            ],
            clear_igneous: true,
        },
    );
    assert!(matches!(
        signed_out,
        SettingsDialog::SignOut { cookies, clear_igneous: Some(_), .. } if cookies == "a: 1\nb: 2"
    ));
    let slot = dialogs::eh_dialog(
        catalog,
        eh::Dialog::FavoriteSlot {
            names: vec!["Favorites 0".to_owned()],
            selected: 2,
        },
    );
    assert!(matches!(slot, SettingsDialog::Choose { items, selected: 2, .. } if items.len() == 3));
    assert_eq!(
        dialogs::eh_notice(Catalog::new(Locale::Base), &eh::Notice::Failed(reason())),
        "because"
    );
    assert_eq!(
        dialogs::privacy_notice(catalog, &privacy::Notice::Failed(reason())),
        "because"
    );
    assert!(matches!(
        dialogs::download_dialog(catalog, download::Dialog::NotEmpty { reset: true }),
        SettingsDialog::Confirm {
            other: Some(OtherButton {
                label: Some(_),
                acts: true
            }),
            ..
        }
    ));
    assert!(matches!(
        dialogs::download_dialog(catalog, download::Dialog::NotEmpty { reset: false }),
        SettingsDialog::Confirm {
            other: Some(OtherButton {
                label: None,
                acts: true
            }),
            ..
        }
    ));
    assert_eq!(
        dialogs::download_notice(catalog, &download::Notice::Failed(reason())),
        "because"
    );
    assert_ne!(
        dialogs::download_notice(catalog, &download::Notice::CannotGetLocation),
        ""
    );
    let offer = Offer {
        version: "1.2".to_owned(),
        changelog: "all new".to_owned(),
        link: "https://example.invalid/a.apk".to_owned(),
    };
    assert!(matches!(
        dialogs::about_dialog(catalog, about::Dialog::NewVersion(offer)),
        SettingsDialog::Confirm { heading: Some(version), text, .. }
            if version == "1.2" && text == "all new"
    ));
    assert_eq!(
        dialogs::about_notice(catalog, &about::Notice::UpdateFailed(reason())),
        "Update failed: because"
    );
    assert_eq!(
        dialogs::about_notice(catalog, &about::Notice::AlreadyLatest),
        "Already the latest version"
    );
    assert_eq!(
        dialogs::about_notice(catalog, &about::Notice::Failed(reason())),
        "because"
    );
    assert_eq!(
        dialogs::about_notice(catalog, &about::Notice::Failed(reason())),
        "because"
    );
}

#[test]
fn the_messages_of_the_advanced_page_are_texts() {
    use ehviewer_effects::request::Uri;
    use ehviewer_screens::env::Failure;
    let catalog = Catalog::new(Locale::resolve::<&str>(&[]));
    let reason = || Failure::new("because");
    let uri = || Uri::new("file:///data/log.zip");
    let notices = [
        advanced::Notice::LogDumped(uri()),
        advanced::Notice::LogDumpFailed,
        advanced::Notice::Exported(uri()),
        advanced::Notice::ExportFailed,
        advanced::Notice::Imported,
        advanced::Notice::ImportFailed,
        advanced::Notice::BackupProgress {
            received: 1,
            total: 4,
        },
        advanced::Notice::BackupNothing,
        advanced::Notice::BackupSucceeded,
        advanced::Notice::BackupFailed,
        advanced::Notice::Failed(reason()),
    ];
    let texts: Vec<_> = notices
        .iter()
        .map(|notice| dialogs::advanced_notice(catalog, notice))
        .collect();
    assert!(texts[0].contains("/data/log.zip") && texts[2].contains("/data/log.zip"));
    assert!(texts[6].contains("(1/4)"));
    assert_eq!(texts[10], "because");
    assert!(texts.iter().all(|text| !text.is_empty()));
}

#[test]
fn every_input_reaches_every_page_without_harm() {
    for (kind, destination) in [
        (SettingsKind::Hub, Destination::Settings),
        (SettingsKind::Eh, Destination::EhSettings),
        (SettingsKind::Privacy, Destination::PrivacySettings),
        (SettingsKind::Advanced, Destination::AdvancedSettings),
        (SettingsKind::Download, Destination::DownloadSettings),
        (SettingsKind::About, Destination::AboutSettings),
    ] {
        let fixture = open(&[], destination);
        let page = page(&fixture, kind);
        page.tap(RowId::Declaration);
        page.open_link(String::new());
        page.set_switch(RowId::ShowComments, false);
        page.choose(RowId::DarkTheme, 0);
        page.slide(RowId::ListThumbSize, 40);
        page.choose_language("system");
        page.other_dialog();
        page.pick_item(0);
        page.pick_time(0, 0);
        page.copy_cookies();
        page.dismiss_dialog();
        page.dismiss_notice();
        page.confirm_dialog();
    }
}

#[test]
fn a_language_without_a_name_is_shown_by_its_tag() {
    let catalog = Catalog::new(Locale::resolve::<&str>(&[]));
    assert_eq!(language::name(catalog, "xx"), "xx");
}

#[test]
fn every_mode_adds_a_group_and_a_repeated_text_is_refused() {
    let fixture = open(&[], Destination::Filter);
    let filter = FilterPage::open(&fixture.0, fixture.2);
    let wait = |done: &dyn Fn(&FilterSnapshot) -> bool| loop {
        let snapshot = filter.snapshot().unwrap();
        if done(&snapshot) {
            return snapshot;
        }
        fixture.1.recv_timeout(PATIENCE).unwrap();
    };
    wait(&|snapshot| snapshot.loaded);
    for (count, mode) in [
        FilterMode::Title,
        FilterMode::Uploader,
        FilterMode::Tag,
        FilterMode::TagNamespace,
        FilterMode::Commenter,
        FilterMode::Comment,
    ]
    .into_iter()
    .enumerate()
    {
        filter.add_tapped();
        filter.submit_add(mode, "same".to_owned());
        wait(&|snapshot| snapshot.groups.len() == count + 1);
    }
    let snapshot = wait(&|snapshot| snapshot.add.is_none());
    assert!(snapshot.groups.iter().all(|group| group.filters.len() == 1));
    filter.add_tapped();
    filter.submit_add(FilterMode::Title, "same".to_owned());
    let snapshot = wait(&|snapshot| snapshot.add.as_ref().is_some_and(|add| add.error.is_some()));
    assert_eq!(snapshot.add.unwrap().error.as_deref(), Some("Label exists"));
}
