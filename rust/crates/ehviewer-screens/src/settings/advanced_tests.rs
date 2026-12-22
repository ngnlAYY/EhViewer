use std::time::Duration;

use ehviewer_domain::settings::catalog;
use ehviewer_effects::language::AppLanguage;
use ehviewer_effects::port::Error;
use ehviewer_effects::request::{Request, Uri};
use ehviewer_effects::settings::Screen;

use super::StoredRows;
use super::advanced::{AdvancedModel, Notice};
use super::rows::{Id, Kind, Summary};
use super::support::{context, find, ids, picked};
use crate::env::Failure;
use crate::navigator::{Answer, Command, Model, Saved};
use crate::testing::{ConfigCall, Host, favorites_page, settle};

fn model(host: &std::sync::Arc<Host>) -> AdvancedModel {
    AdvancedModel::new(&context(host))
}

fn platform(request: Request, tag: u64) -> Command {
    Command::Platform { request, tag }
}

#[tokio::test(start_paused = true)]
async fn the_rows_follow_the_account_and_list_the_languages() {
    let host = Host::new();
    host.effects.set_language(AppLanguage::Tag("ja".to_owned()));
    let mut model = model(&host);
    let rows = model.view().rows;
    assert_eq!(
        ids(&rows),
        [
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
            Id::OpenByDefault,
        ]
    );
    assert_eq!(
        find(&rows, Id::AppLanguage).kind,
        Kind::Language {
            languages: vec!["system".to_owned(), "en".to_owned(), "ja".to_owned()],
            selected: "ja".to_owned()
        }
    );
    assert_eq!(find(&rows, Id::DumpLog).summary, Summary::Fixed);
    assert_eq!(model.saved(), Saved::Blank);
    host.configuration.sign_in(false);
    assert!(ids(&model.view().rows).contains(&Id::BackupFavorites));
    model.tap(Id::Security);
    assert_eq!(model.pump(), [] as [_; 0]);
}

#[tokio::test(start_paused = true)]
async fn the_hardware_bitmap_threshold_needs_hardware_bitmaps() {
    let host = Host::new();
    host.configuration.no_hardware_bitmaps();
    let rows = model(&host).view().rows;
    assert!(!ids(&rows).contains(&Id::HardwareBitmapThreshold));
    assert!(ids(&rows).contains(&Id::PreloadThumbAggressively));
}

#[tokio::test(start_paused = true)]
async fn the_options_are_stored_and_the_crash_log_switch_applies_at_once() {
    let host = Host::new();
    let mut model = model(&host);
    model.set_switch(Id::SaveCrashLog, false);
    model.set_switch(Id::AnimateItems, false);
    model.choose(Id::ReadCacheSize, 1280);
    model.slide(Id::HardwareBitmapThreshold, 4096);
    assert_eq!(
        host.configuration.calls(),
        [
            ConfigCall::CrashLog(false),
            ConfigCall::Flag(catalog::ANIMATE_ITEMS.key, false),
            ConfigCall::Number(catalog::READ_CACHE_SIZE.key, 1280),
            ConfigCall::Number(catalog::HARDWARE_BITMAP_THRESHOLD.key, 4096),
        ]
    );
    host.configuration.fail("crash_log");
    model.set_switch(Id::SaveCrashLog, true);
    assert_eq!(
        model.view().notice,
        Some(Notice::Failed(Failure::new("crash_log")))
    );
    model.dismiss_notice();
    assert_eq!(model.view().notice, None);
}

#[tokio::test(start_paused = true)]
async fn the_language_is_requested_from_the_platform() {
    let host = Host::new();
    let mut model = model(&host);
    model.choose_language("ja");
    model.choose_language("system");
    assert_eq!(
        host.effects.requests(),
        [
            Request::SetAppLanguage(AppLanguage::Tag("ja".to_owned())),
            Request::SetAppLanguage(AppLanguage::System),
        ]
    );
    host.effects.fail_with(Some(Error::Unsupported));
    model.choose_language("ja");
    assert!(matches!(model.view().notice, Some(Notice::Failed(_))));
}

#[tokio::test(start_paused = true)]
async fn the_log_export_and_import_run_on_the_picked_document() {
    let host = Host::new();
    let mut model = model(&host);
    for id in [Id::DumpLog, Id::ExportData, Id::ImportData] {
        model.tap(id);
    }
    assert_eq!(
        model.pump(),
        [
            platform(
                Request::CreateDocument {
                    name: "log-stamp.zip".to_owned(),
                    mime: "application/zip".to_owned()
                },
                0
            ),
            platform(
                Request::CreateDocument {
                    name: "stamp.db".to_owned(),
                    mime: "application/octet-stream".to_owned()
                },
                1
            ),
            platform(
                Request::OpenDocument {
                    mime: "application/octet-stream".to_owned()
                },
                2
            ),
        ]
    );
    model.answered(0, picked(Some("content://doc/log")));
    model.answered(1, picked(Some("content://doc/db")));
    model.answered(2, picked(Some("content://doc/in")));
    settle().await;
    model.pump();
    let calls = host.configuration.calls();
    assert_eq!(
        calls,
        [
            ConfigCall::DumpLog(Uri::new("content://doc/log")),
            ConfigCall::Export(Uri::new("content://doc/db")),
            ConfigCall::Import(Uri::new("content://doc/in")),
        ]
    );
    let mut notices = Vec::new();
    while let Some(notice) = model.view().notice {
        notices.push(notice);
        model.dismiss_notice();
    }
    assert_eq!(notices, [Notice::Imported]);
}

#[tokio::test(start_paused = true)]
async fn each_step_says_where_it_went_or_that_it_failed() {
    let host = Host::new();
    let mut model = model(&host);
    model.answered(0, picked(Some("content://doc/log")));
    settle().await;
    model.pump();
    assert_eq!(
        model.view().notice,
        Some(Notice::LogDumped(Uri::new("content://doc/log")))
    );
    model.dismiss_notice();
    model.answered(1, picked(Some("content://doc/db")));
    settle().await;
    model.pump();
    assert_eq!(
        model.view().notice,
        Some(Notice::Exported(Uri::new("content://doc/db")))
    );
    model.dismiss_notice();

    for name in ["dump_log", "export", "import"] {
        host.configuration.fail(name);
    }
    for tag in 0..3 {
        model.answered(tag, picked(Some("content://doc/x")));
        settle().await;
        model.pump();
    }
    let mut notices = Vec::new();
    while let Some(notice) = model.view().notice {
        notices.push(notice);
        model.dismiss_notice();
    }
    assert_eq!(
        notices,
        [
            Notice::LogDumpFailed,
            Notice::ExportFailed,
            Notice::ImportFailed
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn the_page_is_busy_while_a_picked_document_is_written_or_read() {
    let host = Host::new();
    let mut model = model(&host);
    for tag in 0..3 {
        model.answered(tag, picked(None));
        assert!(!model.view().busy);
        model.answered(tag, picked(Some("content://doc/x")));
        assert!(model.view().busy);
        settle().await;
        model.pump();
        assert!(!model.view().busy);
    }
}

#[tokio::test(start_paused = true)]
async fn a_closed_picker_runs_nothing() {
    let host = Host::new();
    let mut model = model(&host);
    model.answered(0, picked(None));
    model.answered(1, Answer::Done);
    model.answered(2, Answer::Failed(Error::Failed));
    settle().await;
    model.pump();
    assert_eq!(host.configuration.calls(), [] as [_; 0]);
    assert_eq!(model.view().notice, None);
}

#[tokio::test(start_paused = true)]
async fn the_open_by_default_page_falls_back_to_the_applications_details() {
    let host = Host::new();
    let mut model = model(&host);
    model.tap(Id::OpenByDefault);
    assert_eq!(
        model.pump(),
        [platform(Request::OpenSettings(Screen::OpenByDefault), 3)]
    );
    model.answered(3, Answer::Failed(Error::NoHandler));
    assert_eq!(
        model.pump(),
        [platform(
            Request::OpenSettings(Screen::ApplicationDetails),
            4
        )]
    );
    model.answered(4, Answer::Failed(Error::NoHandler));
    model.answered(3, Answer::Done);
    assert_eq!(model.pump(), [] as [_; 0]);
}

#[tokio::test(start_paused = true)]
async fn the_backup_stores_each_page_waiting_the_download_delay_between_them() {
    let host = Host::new();
    host.configuration.sign_in(false);
    host.configuration.put_number(catalog::DOWNLOAD_DELAY, 2000);
    host.configuration
        .push_page(favorites_page(25, vec![30, 20], true));
    host.configuration
        .push_page(favorites_page(25, vec![], false));
    let mut model = model(&host);
    model.tap(Id::BackupFavorites);
    settle().await;
    model.pump();
    settle().await;
    assert_eq!(
        host.configuration.calls(),
        [ConfigCall::Load(false), ConfigCall::Store]
    );
    assert_eq!(
        model.view().notice,
        Some(Notice::BackupProgress {
            received: 25,
            total: 50
        })
    );
    tokio::time::advance(Duration::from_millis(1999)).await;
    settle().await;
    model.pump();
    assert_eq!(host.configuration.calls().len(), 2);
    tokio::time::advance(Duration::from_millis(1)).await;
    settle().await;
    model.pump();
    settle().await;
    assert_eq!(
        host.configuration.calls(),
        [
            ConfigCall::Load(false),
            ConfigCall::Store,
            ConfigCall::Load(true),
            ConfigCall::Store
        ]
    );
    let mut notices = Vec::new();
    while let Some(notice) = model.view().notice {
        notices.push(notice);
        model.dismiss_notice();
    }
    assert_eq!(
        notices,
        [
            Notice::BackupProgress {
                received: 25,
                total: 50
            },
            Notice::BackupProgress {
                received: 50,
                total: 50
            },
            Notice::BackupSucceeded
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn an_empty_first_page_says_there_was_nothing_and_a_failure_ends_the_backup() {
    let host = Host::new();
    host.configuration
        .push_page(favorites_page(0, vec![], false));
    let mut model = model(&host);
    model.tap(Id::BackupFavorites);
    settle().await;
    model.pump();
    let mut notices = Vec::new();
    while let Some(notice) = model.view().notice {
        notices.push(notice);
        model.dismiss_notice();
    }
    assert_eq!(notices, [Notice::BackupNothing, Notice::BackupSucceeded]);

    host.configuration.fail("load");
    model.tap(Id::BackupFavorites);
    settle().await;
    model.pump();
    assert_eq!(model.view().notice, Some(Notice::BackupFailed));
    model.dismiss_notice();
    assert_eq!(model.view().notice, None);

    let host = Host::new();
    host.configuration.fail("store");
    host.configuration
        .push_page(favorites_page(5, vec![5], true));
    let mut model = self::model(&host);
    model.tap(Id::BackupFavorites);
    settle().await;
    model.pump();
    settle().await;
    model.pump();
    model.dismiss_notice();
    assert_eq!(model.view().notice, Some(Notice::BackupFailed));
}
