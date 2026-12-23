use std::fs::{self, File, FileTimes};
use std::future::Future;
use std::path::Path;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, UNIX_EPOCH};

use ehviewer_data::Data;
use ehviewer_data::clock::UtcClock;
use ehviewer_data::session::SessionController;
use ehviewer_database::schema::Database;
use ehviewer_download::{HostLocation, Library};
use ehviewer_locks::Locked;
use ehviewer_preferences::preferences::Value;
use ehviewer_preferences::shared::SharedPreferences;
use ehviewer_storage::downloads::Dirname;
use ehviewer_storage::writer::{self, JournalMode, Platform};

use super::{Job, Progress, run};
use crate::services::layout::Layout;
use crate::services::session::{Identity, Store};
use crate::services::tags::{Source, TagDatabase};
use crate::services::testing::{
    Posted, Reply, Server, closed_origin, desktop, download, engine, layout, start,
};
use crate::services::{Desktop, EventNotices, Host, Services};

const NEWS: &str = include_str!("../../../../../../crates/ehviewer-net/test_data/news.html");
const DATASET: &str = r#"{"data":[{"namespace":"female","data":{"aa":{"name":"hint"}}}]}"#;

struct Cookies(AtomicBool);

impl Identity for Cookies {
    fn has_signed_in(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }

    fn remove_all_cookies(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(async { self.0.store(false, Ordering::SeqCst) })
    }

    fn flush(&self) {}
}

struct Rig {
    notices: Arc<Posted>,
    root: tempfile::TempDir,
    job: Option<Job>,
    server: Server,
    settings: SharedPreferences,
    layout: Layout,
    library: Arc<Library>,
    progress: Arc<Progress>,
    cookies: Arc<Cookies>,
}

fn platform() -> Platform {
    Platform {
        journal: JournalMode::WriteAheadLogging,
        page_size: 4096,
        locale: "en_US".to_owned(),
    }
}

async fn rig(entries: &[(&str, Value)], cookies: bool, reachable: bool) -> Rig {
    let root = tempfile::tempdir().unwrap();
    let mut environment = Desktop::new(root.path()).environment().clone();
    environment.external_files = Some(root.path().join("external"));
    environment.external_cache = Some(root.path().join("external-cache"));
    let layout = Layout::of(&environment);
    layout.create().unwrap();
    let settings = SharedPreferences::deferred(&layout.settings);
    settings
        .commit(|preferences| {
            for (key, value) in entries {
                preferences.set((*key).to_owned(), value.clone());
            }
        })
        .unwrap();
    let server = Server::start(|request| match request.target.as_str() {
        "/news.php" => Reply::ok(NEWS),
        "/sha" => Reply::ok("one"),
        "/data" => Reply::ok(DATASET),
        _ => Reply::status(404, ""),
    })
    .await;
    let origin = if reachable {
        server.origin()
    } else {
        closed_origin()
    };
    let engine = engine(&origin);
    let downloads = root.path().join("files/download");
    fs::create_dir_all(&downloads).unwrap();
    let library = Library::open(
        writer::open(&layout.database, Database::Eh, &platform()).unwrap(),
        Arc::new(HostLocation::new(&downloads)),
        settings.clone(),
        Arc::new(|| 1_700_000_000_000),
    )
    .unwrap();
    let data = Arc::new(Data::new(
        engine.clone(),
        writer::open(&layout.database, Database::Eh, &platform()).unwrap(),
        settings.clone(),
        Arc::new(UtcClock),
    ));
    let source = Source {
        checksum_file: "tags.sha1".to_owned(),
        checksum_url: format!("{origin}/sha"),
        data_file: "tags.json".to_owned(),
        data_url: format!("{origin}/data"),
        max_bytes: 1024,
        idle_limit: std::time::Duration::from_secs(10),
    };
    let progress = Arc::new(Progress::default());
    let cookies = Arc::new(Cookies(AtomicBool::new(cookies)));
    let notices = Arc::new(Posted::default());
    let job = Job {
        settings: settings.clone(),
        identity: Arc::clone(&cookies) as Arc<dyn Identity>,
        session: Arc::new(SessionController::new(Arc::new(Store::new(
            settings.clone(),
            Arc::clone(&cookies) as Arc<dyn Identity>,
        )))),
        engine,
        data,
        library: Arc::clone(&library),
        tags: Arc::new(TagDatabase::new(layout.tag_translations.clone(), source)),
        layout: layout.clone(),
        progress: Arc::clone(&progress),
        check_events: true,
        notices: Some(Arc::clone(&notices) as Arc<dyn EventNotices>),
    };
    Rig {
        notices,
        root,
        job: Some(job),
        server,
        settings,
        layout,
        library,
        progress,
        cookies,
    }
}

impl Rig {
    async fn run(&mut self) {
        run(self.job.take().unwrap()).await;
    }
}

fn aged(path: &Path, seconds: u64) {
    File::create(path)
        .unwrap()
        .set_times(FileTimes::new().set_modified(UNIX_EPOCH + Duration::from_secs(seconds)))
        .unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn the_session_is_restored() {
    let mut rig = rig(
        &[
            ("has_signed_in", Value::Boolean(true)),
            ("need_sign_in", Value::Boolean(true)),
        ],
        true,
        true,
    )
    .await;
    rig.run().await;
    assert!(!rig.cookies.has_signed_in());
    assert_eq!(
        rig.settings
            .with(Clone::clone)
            .unwrap()
            .get("has_signed_in"),
        Some(&Value::Boolean(false))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_tag_dictionary_is_refreshed() {
    let mut rig = rig(&[], false, true).await;
    rig.run().await;
    assert!(rig.layout.tag_translations.join("tags.sha1").is_file());
    assert!(rig.server.targets().contains(&"/data".to_owned()));
}

#[tokio::test(flavor = "multi_thread")]
async fn downloads_are_grouped_by_label_only_for_a_user_with_labels_who_never_chose() {
    let mut without = rig(&[], false, false).await;
    assert!(!without.progress.initialized());
    without.run().await;
    assert!(without.progress.initialized());
    assert_eq!(
        without
            .settings
            .with(Clone::clone)
            .unwrap()
            .get("download_filter_mode"),
        None
    );

    let mut with = rig(&[], false, false).await;
    with.library.add_label(Some("favourites")).unwrap();
    with.run().await;
    assert_eq!(
        with.settings
            .with(Clone::clone)
            .unwrap()
            .get("download_filter_mode"),
        Some(&Value::Integer(0))
    );

    let mut chose = rig(&[("download_filter_mode", Value::Integer(1))], false, false).await;
    chose.library.add_label(Some("favourites")).unwrap();
    chose.run().await;
    assert_eq!(
        chose
            .settings
            .with(Clone::clone)
            .unwrap()
            .get("download_filter_mode"),
        Some(&Value::Integer(1))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_download_filter_setting_of_another_type_is_logged_and_the_list_still_starts() {
    let mut rig = rig(&[("download_filter_mode", Value::Integer(1))], false, false).await;
    rig.library.add_label(Some("favourites")).unwrap();
    fs::write(&rig.layout.settings, [0xff_u8; 8]).unwrap();
    // A handle that has not read the file yet meets the undecodable content.
    rig.job.as_mut().unwrap().settings = SharedPreferences::deferred(&rig.layout.settings);
    rig.run().await;
    assert!(rig.progress.initialized());
}

#[tokio::test(flavor = "multi_thread")]
async fn the_oldest_reports_and_saved_pages_are_deleted() {
    let mut rig = rig(&[], false, false).await;
    let crash = rig.layout.crash.clone().unwrap();
    let parse_error = rig.layout.parse_error.clone().unwrap();
    fs::create_dir_all(&crash).unwrap();
    for index in 0..12 {
        aged(&crash.join(format!("crash-{index}.log")), 100 + index);
    }
    rig.run().await;
    assert_eq!(fs::read_dir(&crash).unwrap().count(), 10);
    assert!(!crash.join("crash-0.log").exists() && !crash.join("crash-1.log").exists());
    assert!(parse_error.is_dir());
}

#[tokio::test(flavor = "multi_thread")]
async fn the_media_marker_and_the_scratch_directories_follow_the_settings_and_the_files() {
    let mut rig = rig(&[], false, false).await;
    fs::create_dir_all(&rig.layout.temp).unwrap();
    fs::write(rig.layout.temp.join("left"), b"x").unwrap();
    let external = rig.layout.external_temp.clone().unwrap();
    fs::create_dir_all(&external).unwrap();
    fs::write(external.join("left"), b"x").unwrap();
    rig.run().await;
    assert!(rig.root.path().join("files/download/.nomedia").is_file());
    assert_eq!(fs::read_dir(&rig.layout.temp).unwrap().count(), 0);
    assert_eq!(fs::read_dir(&external).unwrap().count(), 0);

    let mut scanned = rig_with_marker().await;
    scanned.run().await;
    assert!(!scanned.root.path().join("files/download/.nomedia").exists());
}

async fn rig_with_marker() -> Rig {
    let rig = rig(&[("media_scan", Value::Boolean(true))], false, false).await;
    fs::write(rig.root.path().join("files/download/.nomedia"), b"").unwrap();
    rig
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failing_cleanup_is_logged_and_the_other_tasks_go_on() {
    let mut rig = rig(&[("media_scan", Value::Integer(1))], false, false).await;
    fs::create_dir_all(rig.layout.temp.parent().unwrap()).unwrap();
    fs::write(&rig.layout.temp, b"file").unwrap();
    let crash = rig.layout.crash.clone().unwrap();
    fs::create_dir_all(crash.parent().unwrap()).unwrap();
    fs::write(&crash, b"file").unwrap();
    rig.run().await;
    assert!(rig.progress.initialized());
}

#[tokio::test(flavor = "multi_thread")]
async fn the_daily_check_posts_the_event_of_a_signed_in_account_once_a_day() {
    let mut rig = rig(
        &[
            ("request_news", Value::Boolean(true)),
            ("has_signed_in", Value::Boolean(true)),
            ("need_sign_in", Value::Boolean(false)),
        ],
        true,
        true,
    )
    .await;
    rig.run().await;
    assert_eq!(
        *rig.notices.0.locked(),
        ["<strong>Event &amp; reward</strong>"]
    );
    assert!(
        rig.server
            .targets()
            .iter()
            .any(|target| target.starts_with("/news.php"))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn without_the_setting_or_the_sign_in_nothing_is_requested() {
    let mut off = rig(&[], true, true).await;
    off.run().await;
    assert!(
        !off.server
            .targets()
            .iter()
            .any(|target| target.starts_with("/news.php"))
    );

    let mut guest = rig(&[("request_news", Value::Boolean(true))], false, true).await;
    guest.run().await;
    assert_eq!(*guest.notices.0.locked(), Vec::<String>::new());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_process_started_for_the_job_leaves_the_check_to_it() {
    let mut rig = rig(
        &[
            ("request_news", Value::Boolean(true)),
            ("has_signed_in", Value::Boolean(true)),
            ("need_sign_in", Value::Boolean(false)),
        ],
        true,
        true,
    )
    .await;
    rig.job.as_mut().unwrap().check_events = false;
    rig.run().await;
    assert_eq!(*rig.notices.0.locked(), Vec::<String>::new());
    assert!(
        !rig.server
            .targets()
            .iter()
            .any(|target| target.starts_with("/news.php"))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn an_unreachable_site_fails_the_daily_check_without_a_notice() {
    let mut rig = rig(
        &[
            ("request_news", Value::Boolean(true)),
            ("has_signed_in", Value::Boolean(true)),
            ("need_sign_in", Value::Boolean(false)),
        ],
        true,
        false,
    )
    .await;
    rig.run().await;
    assert_eq!(*rig.notices.0.locked(), Vec::<String>::new());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_switch_of_another_type_is_a_logged_failure() {
    let mut rig = rig(
        &[
            ("request_news", Value::Integer(1)),
            ("media_scan", Value::Integer(1)),
        ],
        false,
        false,
    )
    .await;
    rig.run().await;
    assert_eq!(*rig.notices.0.locked(), Vec::<String>::new());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_waiter_is_woken_when_the_list_is_prepared() {
    let mut rig = rig(&[], false, false).await;
    let progress = Arc::clone(&rig.progress);
    let mut waiting = std::pin::pin!(progress.wait_initialized());
    assert!(
        tokio::time::timeout(Duration::ZERO, &mut waiting)
            .await
            .is_err()
    );
    rig.run().await;
    waiting.await;
    assert!(progress.initialized());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_download_root_that_cannot_be_listed_is_logged_and_the_list_still_starts() {
    let mut rig = rig(&[], false, false).await;
    let downloads = rig.root.path().join("files/download");
    fs::remove_dir_all(&downloads).unwrap();
    fs::write(&downloads, b"file").unwrap();
    rig.run().await;
    assert!(rig.progress.initialized());
    assert_eq!(fs::read(&downloads).unwrap(), b"file");
}

#[tokio::test(flavor = "multi_thread")]
async fn metadata_that_cannot_be_stored_is_logged_after_the_list_is_updated() {
    let mut rig = rig(&[], false, false).await;
    let path = rig.root.path().join("broken.db");
    let journal = Platform {
        journal: JournalMode::Truncate,
        ..platform()
    };
    let mut database = writer::open_or_create(&path, Database::Eh, &journal).unwrap();
    ehviewer_storage::downloads::put_download_info_keeping_favorite(&mut database, &download(7, 0))
        .unwrap();
    ehviewer_storage::downloads::put_dirname(
        &mut database,
        &Dirname {
            gid: 7,
            dirname: "7-seven".to_owned(),
        },
    )
    .unwrap();
    let downloads = rig.root.path().join("files/download");
    fs::create_dir_all(downloads.join("7-seven")).unwrap();
    fs::write(
        downloads.join("7-seven/ComicInfo.xml"),
        "<ComicInfo><Penciller>someone</Penciller></ComicInfo>",
    )
    .unwrap();
    let library = Library::open(
        database,
        Arc::new(HostLocation::new(&downloads)),
        rig.settings.clone(),
        Arc::new(|| 1_700_000_000_000),
    )
    .unwrap();
    fs::write(&path, [0x5a_u8; 4096]).unwrap();
    rig.job.as_mut().unwrap().library = Arc::clone(&library);
    rig.run().await;
    assert!(rig.progress.initialized());
    assert_eq!(library.item(7).unwrap().artists, ["someone"]);
    assert_eq!(fs::read(&path).unwrap(), [0x5a_u8; 4096]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_media_marker_that_cannot_be_removed_is_logged_and_the_scratch_is_still_emptied() {
    let mut rig = rig(&[("media_scan", Value::Boolean(true))], false, false).await;
    let marker = rig.root.path().join("files/download/.nomedia");
    fs::create_dir_all(marker.join("inside")).unwrap();
    fs::create_dir_all(&rig.layout.temp).unwrap();
    fs::write(rig.layout.temp.join("left"), b"x").unwrap();
    rig.run().await;
    assert!(marker.is_dir());
    assert_eq!(fs::read_dir(&rig.layout.temp).unwrap().count(), 0);
}

#[test]
fn the_scratch_directories_are_emptied_in_the_background() {
    let root = tempfile::tempdir().unwrap();
    let layout = layout(root.path());
    let external = layout.external_temp.clone().unwrap();
    for directory in [&layout.temp, &external] {
        fs::create_dir_all(directory).unwrap();
        fs::write(directory.join("left-over"), b"x").unwrap();
    }
    start(root.path()).unwrap();
    for directory in [&layout.temp, &external] {
        assert!(directory.is_dir());
        assert_eq!(fs::read_dir(directory).unwrap().count(), 0);
    }
}

#[test]
fn a_scratch_path_that_is_a_file_does_not_stop_the_start() {
    let root = tempfile::tempdir().unwrap();
    let layout = layout(root.path());
    fs::create_dir_all(layout.temp.parent().unwrap()).unwrap();
    fs::write(&layout.temp, b"file").unwrap();
    assert!(start(root.path()).is_ok());
}

#[test]
fn the_session_is_restored_in_the_background() {
    let root = tempfile::tempdir().unwrap();
    let services = start(root.path()).unwrap();
    let preferences = services.settings.with(Clone::clone).unwrap();
    assert_eq!(preferences.get("need_sign_in"), Some(&Value::Boolean(true)));
    assert_eq!(
        preferences.get("has_signed_in"),
        Some(&Value::Boolean(false))
    );
}

#[test]
fn the_crash_directory_and_the_saved_pages_are_trimmed_to_ten() {
    let root = tempfile::tempdir().unwrap();
    let crash = layout(root.path()).crash.unwrap();
    fs::create_dir_all(&crash).unwrap();
    for index in 0..14 {
        fs::write(crash.join(format!("crash-{index}.log")), b"x").unwrap();
    }
    start(root.path()).unwrap();
    assert_eq!(fs::read_dir(&crash).unwrap().count(), 10);
    assert!(layout(root.path()).parse_error.unwrap().is_dir());
}

#[test]
fn the_download_directory_is_kept_out_of_media_scans() {
    let root = tempfile::tempdir().unwrap();
    start(root.path()).unwrap();
    let marker = Desktop::new(root.path())
        .environment()
        .downloads
        .join(".nomedia");
    assert!(marker.is_file());
}

#[test]
fn the_tag_dictionary_is_refreshed_from_the_published_dataset() {
    let root = tempfile::tempdir().unwrap();
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let server = runtime.block_on(Server::start(|request| {
        let target = request.target.as_str();
        if target.ends_with("/sha") {
            Reply::ok("one")
        } else if target.ends_with("/db.text.json") {
            Reply::ok(r#"{"data":[{"namespace":"female","data":{"aa":{"name":"hint"}}}]}"#)
        } else {
            Reply::status(404, "")
        }
    }));
    let services = Services::start(&desktop(root.path(), &server.origin())).unwrap();
    services.wait_for_background();
    assert_eq!(
        services.tags.translation("f", "aa").as_deref(),
        Some("hint")
    );
}
