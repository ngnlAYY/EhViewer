use std::collections::{BTreeMap, HashSet};
use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Poll, Waker};
use std::time::Duration;

use ehviewer_data::Data;
use ehviewer_database::schema::Database;
use ehviewer_domain::contracts::GalleryItemSummary;
use ehviewer_domain::gallery_versions::{Depth, FullReason, Reuse, VersionFact, VersionKey};
use ehviewer_domain::session::{Failure as SiteFailure, GallerySite};
use ehviewer_domain::settings::catalog;
use ehviewer_download::update::CompareError;
use ehviewer_engine::{Error as SiteError, VersionSink};
use ehviewer_i18n::Str;
use ehviewer_locks::Locked;
use ehviewer_preferences::preferences::Value;
use ehviewer_screens::env::{CheckScope, CheckStep, Env, Failure, Inherited, JudgeError, Versions};
use ehviewer_storage::downloads::DownloadInfo;
use ehviewer_storage::lists::DownloadLabel;
use tokio::runtime::Runtime;

use super::{Check, Stage, judge_error, usable};
use crate::services::Services;
use crate::services::testing::{Reply, Server, download, start_listing};

const FINISHED: i32 = 3;

/// What the metadata API of the test answers.
type Answer = Arc<std::sync::Mutex<String>>;

struct Rig {
    runtime: Runtime,
    services: Arc<Services>,
    server: Server,
    answer: Answer,
    root: tempfile::TempDir,
}

fn rig_listing(downloads: &[DownloadInfo]) -> Rig {
    let runtime = Runtime::new().unwrap();
    let answer = Answer::default();
    let answered = Arc::clone(&answer);
    let server = runtime.block_on(Server::start(move |_| Reply::ok(answered.locked().clone())));
    let root = tempfile::tempdir().unwrap();
    let services = Arc::new(start_listing(root.path(), &server.origin(), downloads));
    Rig {
        runtime,
        services,
        server,
        answer,
        root,
    }
}

fn newer(rig: &Rig, galleries: &[i64]) -> HashSet<i64> {
    rig.port().newer(galleries).into_keys().collect()
}

fn rig() -> Rig {
    rig_listing(&[])
}

impl Rig {
    fn port(&self) -> Arc<dyn Versions> {
        Env::versions(&*self.services)
    }

    fn visit(&self, gallery_id: i64, page_count: i32) {
        self.services
            .data
            .record_history(&summary(gallery_id, page_count))
            .unwrap();
    }

    fn read_to(&self, gallery_id: i64, page: i32) {
        self.services.data.put_read_page(gallery_id, page).unwrap();
    }

    fn positions(&self, galleries: &[i64]) -> Vec<Option<i32>> {
        let pages = self.services.data.read_pages(galleries).unwrap();
        galleries
            .iter()
            .map(|gid| pages.get(gid).copied())
            .collect()
    }

    fn adopt(&self, newer: i64) {
        self.runtime.block_on(self.port().adopt(newer));
    }

    /// Every step of a check of `scope`, and the galleries each request named.
    fn check(&self, scope: CheckScope) -> (Vec<Result<CheckStep, Failure>>, Vec<Vec<i64>>) {
        let before = self.server.requests().len();
        let port = self.port();
        let steps = self.runtime.block_on(async {
            let mut feed = port.check(scope);
            let mut steps = Vec::new();
            while let Some(step) = feed.next().await {
                steps.push(step);
            }
            steps
        });
        let asked = self.server.requests()[before..]
            .iter()
            .map(|request| asked(&request.body_text()))
            .collect();
        (steps, asked)
    }
}

/// The galleries a metadata request names: the identifiers of its
/// `[identifier,"token"]` pairs.
fn asked(body: &str) -> Vec<i64> {
    body.split('[')
        .filter_map(|part| part.split_once(',')?.0.parse().ok())
        .collect()
}

fn summary(gallery_id: i64, page_count: i32) -> GalleryItemSummary {
    GalleryItemSummary {
        token: format!("token{gallery_id}"),
        title: format!("gallery {gallery_id}"),
        page_count,
        ..GalleryItemSummary::sample(gallery_id)
    }
}

fn step(done: usize, total: usize, refused: usize, newer: usize) -> CheckStep {
    CheckStep {
        done,
        total,
        refused,
        newer,
    }
}

#[test]
fn a_check_asks_about_each_gallery_of_the_list_once_and_counts_what_it_finds() {
    let rig = rig();
    *rig.answer.locked() = concat!(
        r#"{"gmetadata":[{"gid":1,"current_gid":"9","current_key":"aa"},"#,
        r#"{"gid":2},{"gid":3,"error":"Key missing"}]}"#
    )
    .to_owned();
    let key = |gallery_id: i64, token: &str| (gallery_id, token.to_owned());
    let (steps, requests) = rig.check(CheckScope::Galleries(vec![
        key(1, "a"),
        key(4, ""),
        key(2, "b"),
        key(1, "a"),
        key(3, "c"),
    ]));
    assert_eq!(steps, [Ok(step(0, 3, 0, 0)), Ok(step(3, 3, 1, 1))]);
    assert_eq!(requests, [[1, 2, 3]]);
    assert_eq!(newer(&rig, &[1, 2, 3]), HashSet::from([1]));
    let (steps, requests) = rig.check(CheckScope::Galleries(Vec::new()));
    assert_eq!(steps, []);
    assert_eq!(requests, Vec::<Vec<i64>>::new());
}

#[test]
fn a_refused_gallery_is_not_counted_as_newer_whatever_was_known_of_it() {
    let rig = rig();
    rig.port().follow(1, 9);
    *rig.answer.locked() =
        r#"{"gmetadata":[{"gid":1,"current_gid":"9","current_key":"aa"}]}"#.to_owned();
    let scope = CheckScope::Galleries(vec![(1, "a".to_owned())]);
    let (steps, _) = rig.check(scope.clone());
    assert_eq!(steps.last(), Some(&Ok(step(1, 1, 0, 1))));
    *rig.answer.locked() = r#"{"gmetadata":[{"gid":1,"error":"Key missing"}]}"#.to_owned();
    let (steps, _) = rig.check(scope);
    assert_eq!(steps.last(), Some(&Ok(step(1, 1, 1, 0))));
    // The mark stays: the refusal says nothing about the version.
    assert_eq!(newer(&rig, &[1]), HashSet::from([1]));
}

#[test]
fn a_check_of_the_history_or_the_local_favorites_reads_every_entry() {
    let rig = rig();
    *rig.answer.locked() = r#"{"gmetadata":[]}"#.to_owned();
    for gallery_id in 1..=30 {
        rig.services.visits.record(summary(gallery_id, 1));
    }
    let (steps, requests) = rig.check(CheckScope::History);
    assert_eq!(
        steps,
        [
            Ok(step(0, 30, 0, 0)),
            Ok(step(25, 30, 0, 0)),
            Ok(step(30, 30, 0, 0))
        ]
    );
    let mut galleries: Vec<i64> = requests.concat();
    galleries.sort_unstable();
    assert_eq!(galleries, (1..=30).collect::<Vec<i64>>());

    rig.services
        .data
        .add_local_favorites(&[summary(40, 1)])
        .unwrap();
    let (steps, requests) = rig.check(CheckScope::LocalFavorites);
    assert_eq!(steps, [Ok(step(0, 1, 0, 0)), Ok(step(1, 1, 0, 0))]);
    assert_eq!(requests, [[40]]);
}

#[test]
fn a_check_asks_the_selected_site_and_ends_with_its_failure() {
    let rig = rig();
    rig.services
        .settings
        .change(|preferences| {
            preferences.set(catalog::GALLERY_SITE.key.to_owned(), Value::Integer(1));
        })
        .unwrap();
    // An empty answer is how a site turns a visitor away. The engine names it
    // by the host of the answer, which for the restricted site's API is not the
    // restricted site's own.
    let (steps, _) = rig.check(CheckScope::Galleries(vec![(1, "a".to_owned())]));
    assert_eq!(
        steps,
        [
            Ok(step(0, 1, 0, 0)),
            Err(Failure::keyed(Str::ErrorIpBanned))
        ]
    );
    let request = rig.server.requests().pop().unwrap();
    assert_eq!(request.header("origin"), Some("https://exhentai.org"));
}

#[test]
fn a_check_whose_galleries_cannot_be_read_fails_once() {
    let rig = rig();
    // A database that holds no history cannot be asked for it.
    std::fs::write(rig.root.path().join("other.db"), b"").unwrap();
    let writer = ehviewer_storage::writer::open(
        &rig.root.path().join("other.db"),
        Database::Search,
        &rig.services.database_platform,
    )
    .unwrap();
    let data = Data::new(
        rig.services.engine.clone(),
        writer,
        rig.services.settings.clone(),
        Arc::clone(&rig.services.clock),
    );
    let mut check = Check {
        data: Arc::new(data),
        store: rig.services.versions.clone(),
        visits: rig.services.visits.clone(),
        stage: Stage::Start(CheckScope::LocalFavorites),
    };
    rig.runtime.block_on(async {
        assert!(matches!(check.step().await, Some(Err(_))));
        assert_eq!(check.step().await, None);
    });
    assert!(!rig.server.paths().contains(&"/api.php".to_owned()));
}

#[test]
fn a_step_dropped_before_the_galleries_are_read_leaves_the_check_whole() {
    let rig = rig();
    *rig.answer.locked() = r#"{"gmetadata":[]}"#.to_owned();
    rig.visit(1, 1);
    let mut feed = rig.port().check(CheckScope::History);
    // One blocking thread, taken until the step is dropped, so the galleries
    // cannot be read before.
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .max_blocking_threads(1)
        .build()
        .unwrap();
    let (free, taken) = std::sync::mpsc::channel::<()>();
    runtime.block_on(async {
        drop(tokio::task::spawn_blocking(move || {
            let _ = taken.recv();
        }));
        {
            let mut dropped = pin!(feed.next());
            let mut context = Context::from_waker(Waker::noop());
            assert_eq!(dropped.as_mut().poll(&mut context), Poll::Pending);
        }
        free.send(()).unwrap();
        assert_eq!(feed.next().await, Some(Ok(step(0, 1, 0, 0))));
        assert_eq!(feed.next().await, Some(Ok(step(1, 1, 0, 0))));
    });
}

#[test]
fn a_followed_version_adopts_the_position_of_the_nearest_earlier_one() {
    let rig = rig();
    let port = rig.port();
    for (gallery_id, pages) in [(1, 20), (2, 20), (3, 5)] {
        rig.visit(gallery_id, pages);
    }
    rig.read_to(1, 12);
    // Without a link there is nothing to take.
    rig.adopt(3);
    assert_eq!(rig.positions(&[3]), [None]);

    port.follow(1, 2);
    port.follow(2, 3);
    let mut reads = rig.services.data.read_events();
    // The nearest has none, so the one before it gives its page, clamped.
    rig.adopt(3);
    assert_eq!(rig.positions(&[3]), [Some(4)]);
    assert_eq!(reads.try_recv().unwrap(), (3, 4));
    rig.read_to(2, 1);
    rig.adopt(3);
    assert_eq!(rig.positions(&[3]), [Some(4)]);
    rig.adopt(2);
    assert_eq!(rig.positions(&[1, 2]), [Some(12), Some(1)]);
}

#[test]
fn a_position_is_adopted_from_the_nearest_earlier_version_that_has_one() {
    let rig = rig();
    let port = rig.port();
    for gallery_id in [1, 2, 3] {
        rig.visit(gallery_id, 0);
    }
    port.follow(1, 2);
    port.follow(2, 3);
    // No earlier version was read.
    rig.adopt(3);
    assert_eq!(rig.positions(&[3]), [None]);
    rig.read_to(1, 12);
    rig.read_to(2, 7);
    // A gallery whose page count is unknown takes the page as it is.
    rig.adopt(3);
    assert_eq!(rig.positions(&[3]), [Some(7)]);
}

#[test]
fn a_gallery_without_a_row_adopts_nothing() {
    let rig = rig();
    rig.visit(1, 20);
    rig.read_to(1, 3);
    rig.port().follow(1, 2);
    rig.adopt(2);
    assert_eq!(rig.positions(&[2]), [None]);
    // The visit on its way into the history gives the row.
    rig.services.visits.record(summary(2, 20));
    rig.adopt(2);
    assert_eq!(rig.positions(&[2]), [Some(3)]);
}

#[test]
fn a_newer_version_takes_the_label_of_the_nearest_earlier_download() {
    let rig = rig_listing(&[
        download(1, FINISHED),
        download(3, FINISHED),
        // A state code that names no state.
        download(7, 9),
    ]);
    let library = rig.services.downloads.library();
    library.add_label(Some("kept")).unwrap();
    assert!(library.change_label(&[1], Some("kept")).unwrap());
    let port = rig.port();
    let inherited = |label: Option<&str>, gid: i64| Inherited {
        label: Some(label.map(str::to_owned)),
        earlier: Some((gid, format!("gallery {gid}"))),
    };
    assert_eq!(port.inherited(2), Inherited::default());
    // 2 is not downloaded, so 4 takes from 1.
    port.follow(1, 2);
    port.follow(2, 4);
    assert_eq!(port.inherited(4), inherited(Some("kept"), 1));
    port.follow(3, 6);
    assert_eq!(port.inherited(6), inherited(None, 3));
    port.follow(7, 10);
    assert_eq!(port.inherited(10), Inherited::default());
}

#[test]
fn only_a_label_that_exists_or_the_default_group_is_handed_on() {
    let labels = || {
        vec![DownloadLabel {
            label: "kept".to_owned(),
            position: 0,
            id: Some(1),
        }]
    };
    assert!(usable(Some("kept"), labels));
    assert!(usable(None, labels));
    assert!(!usable(Some("gone"), labels));
}

#[test]
fn the_earlier_download_is_named_by_the_title_the_settings_show() {
    let mut row = download(1, FINISHED);
    row.gallery.title_jpn = Some("japanese".to_owned());
    let rig = rig_listing(&[row]);
    rig.port().follow(1, 2);
    rig.services
        .settings
        .change(|preferences| {
            preferences.set(catalog::SHOW_JPN_TITLE.key.to_owned(), Value::Boolean(true));
        })
        .unwrap();
    assert_eq!(
        rig.port().inherited(2).earlier,
        Some((1, "japanese".to_owned()))
    );
}

#[test]
fn an_answer_is_applied_even_when_its_work_is_dropped() {
    let rig = rig_listing(&[download(1, FINISHED), download(2, FINISHED), download(3, 0)]);
    let port = rig.port();
    let library = rig.services.downloads.library();
    let keep = port.answer_replacement(1, 3, false);
    assert_eq!(rig.runtime.block_on(keep), Ok(()));
    assert!(library.contains(1));
    drop(port.answer_replacement(1, 2, true));
    rig.runtime.block_on(async {
        tokio::time::timeout(Duration::from_secs(60), async {
            while library.contains(1) {
                tokio::task::yield_now().await;
            }
        })
        .await
        .expect("the earlier download stays");
    });
    let refused = rig.runtime.block_on(port.answer_replacement(2, 2, true));
    assert_eq!(refused, Err(Failure::new("invalid input")));
}

#[test]
fn the_newer_galleries_are_those_the_store_knows() {
    let rig = rig();
    rig.services.versions.learned(&[VersionFact::Replaced {
        gallery_id: 1,
        newest: VersionKey {
            gallery_id: 2,
            token: "aa".to_owned(),
        },
    }]);
    assert_eq!(newer(&rig, &[1, 2, 3]), HashSet::from([1]));
}

fn metadata(gallery_id: i64, pages: i32, current: Option<i64>) -> String {
    let current = current.map_or_else(String::new, |current| {
        format!(r#","current_gid":"{current}","current_key":"token{current}""#)
    });
    format!(
        concat!(
            r#"{{"gid":{0},"title":"gallery {0}","title_jpn":"","category":"Manga","#,
            r#""thumb":"","uploader":"up","posted":"0","filecount":"{1}","#,
            r#""rating":"4","tags":[]{2}}}"#
        ),
        gallery_id, pages, current
    )
}

fn key(gallery_id: i64) -> VersionKey {
    VersionKey {
        gallery_id,
        token: format!("token{gallery_id}"),
    }
}

#[test]
fn the_summary_is_of_the_newest_version_the_answers_name() {
    let rig = rig();
    *rig.answer.locked() = format!(
        r#"{{"gmetadata":[{},{}]}}"#,
        metadata(6, 10, Some(7)),
        metadata(7, 12, None)
    );
    let summary = rig
        .runtime
        .block_on(rig.port().newest_summary(key(6)))
        .unwrap();
    assert_eq!((summary.gallery_id, summary.page_count), (7, 12));
    let requests: Vec<Vec<i64>> = rig
        .server
        .requests()
        .iter()
        .map(|request| asked(&request.body_text()))
        .filter(|galleries| !galleries.is_empty())
        .collect();
    assert_eq!(requests, [[6], [7]]);
}

#[test]
fn a_gallery_the_site_does_not_describe_has_no_summary() {
    let rig = rig();
    *rig.answer.locked() = r#"{"gmetadata":[]}"#.to_owned();
    assert_eq!(
        rig.runtime.block_on(rig.port().newest_summary(key(6))),
        Err(Failure::keyed(Str::UpdateGalleryUnavailable))
    );
    *rig.answer.locked() = r#"{"gmetadata":[{"gid":6,"error":"Key missing"}]}"#.to_owned();
    assert_eq!(
        rig.runtime.block_on(rig.port().newest_summary(key(6))),
        Err(Failure::keyed(Str::UpdateGalleryUnavailable))
    );
}

#[test]
fn the_automatic_check_is_due_a_day_after_the_last_one() {
    let rig = rig();
    let port = rig.port();
    let now = rig.services.clock.now_millis();
    assert!(port.automatic_check_due());
    port.automatic_check_done();
    assert!(!port.automatic_check_due());
    let day = 24 * 60 * 60 * 1000;
    rig.services.versions.set_last_automatic_check(now - day);
    assert!(port.automatic_check_due());
    rig.services
        .versions
        .set_last_automatic_check(now - day + 60_000);
    assert!(!port.automatic_check_due());
    // A clock that was set back.
    rig.services.versions.set_last_automatic_check(now + day);
    assert!(port.automatic_check_due());
}

#[test]
fn only_what_one_judgement_meets_is_a_failure_of_its_gallery() {
    let site = |error| judge_error(CompareError::Site(error));
    for error in [
        SiteError::Failure(SiteFailure::GalleryUnavailable("removed".to_owned())),
        SiteError::HttpStatus(404),
    ] {
        assert!(matches!(site(error), JudgeError::Gallery(_)));
    }
    for error in [CompareError::Incomplete, CompareError::Interrupted] {
        assert!(matches!(judge_error(error), JudgeError::Gallery(_)));
    }
    for error in [
        SiteError::Failure(SiteFailure::NeedLogin),
        SiteError::Failure(SiteFailure::IpBanned("banned".to_owned())),
        SiteError::EmptyResponse(GallerySite::Public),
        SiteError::Http(ehviewer_http::Error::Timeout),
        SiteError::HttpStatus(503),
    ] {
        assert!(matches!(site(error), JudgeError::Site(_)));
    }
}

#[test]
fn the_newer_version_is_judged_against_the_earlier_download() {
    let rig = rig_listing(&[download(1, FINISHED)]);
    let port = rig.port();
    port.follow(1, 6);
    assert_eq!(port.earlier_downloads(6), [1]);
    let verdict = rig
        .runtime
        .block_on(port.judge(key(6), Some(10), BTreeMap::new(), Depth::Quick));
    assert_eq!(
        verdict,
        Ok(Reuse::Full {
            pages: 10,
            reason: FullReason::NothingStored
        })
    );
}

#[test]
fn a_cached_page_gives_the_summary_without_asking() {
    let rig = rig();
    let cached = summary(6, 30);
    let mut page = ehviewer_net::gallery::detail::parse(include_str!(
        "../../../../../crates/ehviewer-net/test_data/gallery_detail.html"
    ))
    .unwrap();
    page.detail.gallery_info = cached.clone();
    rig.services.data.cache_detail(page);
    let described = rig.runtime.block_on(rig.port().newest_summary(key(6)));
    assert_eq!(described, Ok(cached));
    assert!(!rig.server.paths().contains(&"/api.php".to_owned()));
}

#[test]
fn a_gallery_whose_description_fails_keeps_the_failure() {
    const UNREADABLE: (u16, &str) = (200, r#"{"gmetadata":[{"gid":6,"error":"Key missing"}]}"#);
    let ask = |replies: &'static [(u16, &'static str)]| {
        let runtime = Runtime::new().unwrap();
        let asked = std::sync::atomic::AtomicUsize::new(0);
        let server = runtime.block_on(Server::start(move |request| {
            if request.path() != "/api.php" {
                return Reply::status(404, "");
            }
            let at = asked.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let (status, body) = replies[at.min(replies.len() - 1)];
            Reply::status(status, body)
        }));
        let root = tempfile::tempdir().unwrap();
        let services = start_listing(root.path(), &server.origin(), &[]);
        let failed = runtime.block_on(Env::versions(&services).newest_summary(key(6)));
        let asked = server.paths().into_iter().filter(|path| path == "/api.php");
        (failed, asked.count())
    };
    // A failure of the site itself is not asked about again.
    let (failed, requests) = ask(&[(503, "")]);
    assert!(failed.is_err());
    assert_ne!(failed, Err(Failure::keyed(Str::UpdateGalleryUnavailable)));
    assert_eq!(requests, 1);
    // An answer that refuses no gallery, and none at all.
    for second in [(200, r#"{"gmetadata":[]}"#), (503, "")] {
        let replies: &'static [(u16, &'static str)] = Box::leak(Box::new([UNREADABLE, second]));
        let (failed, requests) = ask(replies);
        assert!(failed.is_err(), "{second:?}");
        assert_ne!(failed, Err(Failure::keyed(Str::UpdateGalleryUnavailable)));
        assert_eq!(requests, 2);
    }
}

#[test]
fn the_answer_about_the_earlier_version_is_remembered() {
    let rig = rig();
    let port = rig.port();
    assert!(!port.delete_earlier_answer());
    port.set_delete_earlier_answer(true);
    assert!(rig.port().delete_earlier_answer());
}
