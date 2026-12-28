use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ehviewer_domain::session::Failure;
use ehviewer_engine::Error as EngineError;
use ehviewer_http::{Config, MemoryJar, Route};
use ehviewer_net::http_defaults::Timeouts;
use ehviewer_preferences::store::PreferencesFile;
use ehviewer_testing::{Recorded, Reply, Server, scratch};
use tokio::sync::Notify;
use tokio::time::{Instant, advance, sleep, timeout};

use super::file::{MAX_LINKS, MAX_RECORDS, MAX_TOKEN, MAX_WISHES};
use super::*;

fn path() -> PathBuf {
    scratch().join("versions.preferences_pb")
}

fn key(gallery_id: i64) -> VersionKey {
    VersionKey {
        gallery_id,
        token: format!("t{gallery_id}"),
    }
}

fn latest(gallery_id: i64) -> VersionFact {
    VersionFact::Latest { gallery_id }
}

fn replaced(gallery_id: i64, newest: i64) -> VersionFact {
    VersionFact::Replaced {
        gallery_id,
        newest: key(newest),
    }
}

fn listed(gallery_id: i64, newest: i64) -> VersionFact {
    VersionFact::Listed {
        gallery_id,
        newest: key(newest),
    }
}

/// The `(gallery, newest)` pairs the store knows among the first galleries.
fn known(versions: &Versions) -> Vec<(i64, i64)> {
    let asked: Vec<i64> = (1..=100).collect();
    let mut known: Vec<_> = versions
        .newer(&asked)
        .into_iter()
        .map(|(gallery, newest)| {
            assert_eq!(
                newest,
                key(newest.gallery_id),
                "the token goes with its gallery"
            );
            (gallery, newest.gallery_id)
        })
        .collect();
    known.sort_unstable();
    known
}

fn after(facts: &[VersionFact]) -> Vec<(i64, i64)> {
    let versions = Versions::new(path());
    // One answer each, as the order of the answers is what counts.
    for fact in facts {
        versions.learned(std::slice::from_ref(fact));
    }
    known(&versions)
}

fn seed(path: &Path, value: Value) {
    let file = SharedPreferences::deferred(path);
    file.commit(|preferences| preferences.set(KEY.to_owned(), value))
        .unwrap();
}

fn seeded(state: &State) -> (PathBuf, Versions) {
    let path = path();
    seed(&path, Value::Bytes(state.encode()));
    (path.clone(), Versions::new(path))
}

fn stored(path: &Path) -> State {
    State::decode(PreferencesFile::new(path).read().unwrap().get(KEY))
}

#[test]
fn an_api_answer_replaces_or_removes_the_record() {
    assert_eq!(after(&[replaced(1, 2)]), [(1, 2)]);
    assert_eq!(after(&[replaced(1, 3), replaced(1, 2)]), [(1, 2)]);
    assert_eq!(after(&[replaced(1, 2), latest(1)]), []);
    assert_eq!(after(&[latest(1)]), []);
    assert_eq!(after(&[replaced(1, 3), latest(2)]), [(1, 3)]);
}

#[test]
fn a_page_only_raises_the_known_version() {
    assert_eq!(after(&[listed(1, 2)]), [(1, 2)]);
    assert_eq!(after(&[replaced(1, 2), listed(1, 3)]), [(1, 3)]);
    assert_eq!(after(&[replaced(1, 3), listed(1, 2)]), [(1, 3)]);
    assert_eq!(after(&[latest(1), listed(1, 2)]), [(1, 2)]);

    // The same gallery under another token keeps the token the API gave.
    let versions = Versions::new(path());
    versions.learned(&[replaced(1, 2)]);
    versions.learned(&[VersionFact::Listed {
        gallery_id: 1,
        newest: VersionKey {
            gallery_id: 2,
            token: "other".to_owned(),
        },
    }]);
    assert_eq!(known(&versions), [(1, 2)]);
}

#[test]
fn a_replaced_target_takes_the_records_that_point_at_it_along() {
    assert_eq!(after(&[replaced(1, 2), replaced(2, 3)]), [(1, 3), (2, 3)]);
    assert_eq!(after(&[replaced(1, 2), listed(2, 3)]), [(1, 3), (2, 3)]);
    // A page that changes nothing moves nothing.
    assert_eq!(
        after(&[replaced(2, 5), replaced(1, 2), listed(2, 3)]),
        [(1, 2), (2, 5)]
    );
    // A record that would point at its own gallery goes.
    assert_eq!(after(&[replaced(2, 1), replaced(1, 2)]), [(1, 2)]);
}

#[test]
fn a_page_that_lists_a_replaced_version_means_its_replacement() {
    assert_eq!(after(&[replaced(2, 3), listed(1, 2)]), [(1, 3), (2, 3)]);
    assert_eq!(
        after(&[replaced(1, 3), replaced(2, 4), listed(1, 2)]),
        [(1, 4), (2, 4)]
    );
    // Not an older one, though.
    assert_eq!(after(&[replaced(3, 2), listed(1, 3)]), [(1, 3), (3, 2)]);
    // The API's answer stands as given.
    assert_eq!(after(&[replaced(2, 3), replaced(1, 2)]), [(1, 2), (2, 3)]);
}

#[test]
fn a_fact_without_a_usable_target_changes_nothing() {
    for token in [String::new(), "a".repeat(MAX_TOKEN + 1)] {
        let versions = Versions::new(path());
        versions.learned(&[replaced(1, 2)]);
        let newest = VersionKey {
            gallery_id: 3,
            token,
        };
        versions.learned(&[
            VersionFact::Replaced {
                gallery_id: 1,
                newest: newest.clone(),
            },
            VersionFact::Listed {
                gallery_id: 4,
                newest,
            },
        ]);
        assert_eq!(known(&versions), [(1, 2)]);
    }
    assert_eq!(after(&[replaced(1, 2), replaced(1, 1)]), [(1, 2)]);
    assert_eq!(after(&[listed(1, 1)]), []);
}

#[test]
fn links_keep_every_step_the_user_took() {
    let versions = Versions::new(path());
    versions.follow(1, 2);
    versions.follow(1, 3);
    versions.follow(4, 4);
    assert_eq!(versions.ancestors(2), [1]);
    assert_eq!(versions.ancestors(3), [1]);
    assert_eq!(versions.ancestors(4), [] as [i64; 0]);

    versions.follow(2, 3);
    versions.follow(7, 2);
    // Every gallery behind 3, highest identifier first, however it was reached.
    assert_eq!(versions.ancestors(3), [7, 2, 1]);
    versions.follow(1, 3);
    assert_eq!(versions.ancestors(3), [7, 2, 1]);
    // Links are not version records.
    assert_eq!(known(&versions), []);
}

#[test]
fn ancestors_order_followed_and_recorded_galleries_by_identifier() {
    let versions = Versions::new(path());
    versions.learned(&[replaced(4, 9), replaced(6, 9), replaced(5, 9)]);
    versions.follow(2, 9);
    versions.follow(1, 4);
    versions.follow(6, 9);
    // Each once.
    assert_eq!(versions.ancestors(9), [6, 5, 4, 2, 1]);
    assert_eq!(versions.ancestors(4), [1]);
}

#[test]
fn ancestors_end_in_a_cycle_and_after_sixteen() {
    let versions = Versions::new(path());
    versions.follow(1, 2);
    versions.follow(2, 1);
    assert_eq!(versions.ancestors(2), [1]);
    assert_eq!(versions.ancestors(1), [2]);
    for gallery in 10..40 {
        versions.follow(gallery, gallery + 1);
    }
    let nearest: Vec<i64> = (24..40).rev().collect();
    assert_eq!(versions.ancestors(40), nearest);
}

#[test]
fn the_last_wish_about_an_earlier_download_wins() {
    let path = path();
    let versions = Versions::new(&path);
    versions.set_wish(1, 3, 7).unwrap();
    versions.set_wish(2, 3, 7).unwrap();
    versions.clone().set_wish(1, 4, 8).unwrap();
    assert_eq!(versions.wishes(), [(2, 3, 7), (1, 4, 8)]);
    // The file holds each wish as soon as it is reported.
    assert_eq!(stored(&path).wishes, [(2, 3, 7), (1, 4, 8)]);
    versions.clear_wish(2).unwrap();
    versions.clear_wish(9).unwrap();
    assert_eq!(stored(&path).wishes, [(1, 4, 8)]);
    assert!(matches!(
        versions.set_wish(5, 5, 7),
        Err(Error::InvalidInput)
    ));
    assert_eq!(versions.wishes(), [(1, 4, 8)]);
}

#[test]
fn no_wish_is_taken_past_the_bound_and_none_is_dropped_for_one() {
    let most = i64::try_from(MAX_WISHES).unwrap();
    let (_, versions) = seeded(&State {
        wishes: (1..=most).map(|earlier| (earlier, 10_000, 7)).collect(),
        ..State::default()
    });
    assert!(matches!(
        versions.set_wish(most + 1, 10_000, 7),
        Err(Error::InvalidInput)
    ));
    assert_eq!(versions.wishes().len(), MAX_WISHES);
    versions.set_wish(1, 10_001, 7).unwrap();
    assert_eq!(versions.wishes().len(), MAX_WISHES);
    versions.clear_wish(2).unwrap();
    versions.set_wish(most + 1, 10_000, 7).unwrap();
}

#[test]
fn everything_outlives_the_store() {
    let path = path();
    let versions = Versions::new(&path);
    versions.learned(&[replaced(1, 2)]);
    versions.follow(1, 2);
    versions.set_wish(1, 2, 7).unwrap();
    versions.flush().unwrap();
    drop(versions);
    let reopened = Versions::new(&path);
    assert_eq!(known(&reopened), [(1, 2)]);
    assert_eq!(reopened.ancestors(2), [1]);
    assert_eq!(reopened.wishes(), [(1, 2, 7)]);
}

#[test]
fn the_file_is_written_only_for_a_change() {
    let path = path();
    let versions = Versions::new(&path);
    versions.learned(&[latest(1)]);
    versions.follow(2, 2);
    versions.learned(&[replaced(1, 2)]);
    versions.flush().unwrap();
    std::fs::remove_file(&path).unwrap();
    versions.learned(&[replaced(1, 2), latest(3)]);
    versions.flush().unwrap();
    assert!(!path.exists());
}

#[test]
fn a_file_that_is_no_document_is_removed() {
    let path = path();
    std::fs::write(&path, [0xff, 0xff, 0xff]).unwrap();
    let versions = Versions::new(&path);
    assert!(path.exists(), "nothing is read before the first use");
    assert_eq!(known(&versions), []);
    assert!(!path.exists());
    versions.learned(&[replaced(1, 2)]);
    versions.flush().unwrap();
    assert_eq!(stored(&path).records, [(1, 2, "t2".to_owned())]);
}

#[test]
fn a_corrupt_file_that_cannot_be_removed_is_left_alone() {
    let path = path();
    std::fs::write(&path, [0xff, 0xff, 0xff]).unwrap();
    let directory = path.parent().unwrap();
    let access = |mode| {
        std::fs::set_permissions(directory, std::fs::Permissions::from_mode(mode)).unwrap();
    };
    let versions = Versions::new(&path);
    access(0o500);
    versions.learned(&[replaced(1, 2)]);
    assert_eq!(known(&versions), []);
    assert!(matches!(
        versions.set_wish(1, 2, 7),
        Err(Error::Preferences(_))
    ));
    access(0o700);
    assert_eq!(std::fs::read(&path).unwrap(), [0xff, 0xff, 0xff]);
}

#[test]
fn a_value_that_does_not_decode_reads_as_nothing_known() {
    let mut trailing = State::default().encode();
    trailing.push(0);
    for value in [
        Value::Integer(1),
        Value::Bytes(vec![0xff]),
        Value::Bytes(trailing),
    ] {
        let path = path();
        seed(&path, value);
        let versions = Versions::new(&path);
        assert_eq!(known(&versions), []);
        assert_eq!(versions.wishes(), []);
        versions.learned(&[replaced(1, 2)]);
        versions.flush().unwrap();
        assert_eq!(stored(&path).records, [(1, 2, "t2".to_owned())]);
    }
}

#[test]
fn stored_entries_that_break_a_rule_are_dropped() {
    let records = vec![
        (1, 1, "a".to_owned()),
        (2, 3, String::new()),
        (4, 5, "a".repeat(MAX_TOKEN + 1)),
        (6, 7, "t7".to_owned()),
    ];
    let most = i64::try_from(MAX_WISHES).unwrap();
    let mut wishes = vec![(1, 1, 7)];
    wishes.extend((1..=most + 1).map(|earlier| (earlier, 0, 7)));
    let (_, versions) = seeded(&State {
        records,
        wishes,
        ..State::default()
    });
    assert_eq!(known(&versions), [(6, 7)]);
    assert_eq!(versions.wishes().len(), MAX_WISHES);
    assert_eq!(versions.wishes()[0], (1, 0, 7));
}

#[test]
fn a_file_that_cannot_be_read_reads_as_empty_and_is_left_alone() {
    let path = path();
    std::fs::create_dir(&path).unwrap();
    let versions = Versions::new(&path);
    versions.learned(&[replaced(1, 2)]);
    versions.follow(1, 2);
    assert_eq!(known(&versions), []);
    assert_eq!(versions.ancestors(2), [] as [i64; 0]);
    assert_eq!(versions.wishes(), []);
    assert!(matches!(
        versions.set_wish(1, 2, 7),
        Err(Error::Preferences(_))
    ));
    assert!(matches!(versions.clear_wish(1), Err(Error::Preferences(_))));
    versions.flush().unwrap();
    assert!(path.is_dir());
    // The next use after the file became readable reads it.
    std::fs::remove_dir(&path).unwrap();
    versions.learned(&[replaced(1, 2)]);
    assert_eq!(known(&versions), [(1, 2)]);
}

#[test]
fn a_wish_that_cannot_be_written_is_not_kept() {
    let path = path();
    let versions = Versions::new(&path);
    versions.set_wish(1, 2, 7).unwrap();
    // A directory in the place of the scratch file fails every write.
    let scratch_file = path.with_extension("preferences_pb.tmp");
    std::fs::create_dir(&scratch_file).unwrap();
    assert!(matches!(
        versions.set_wish(1, 3, 8),
        Err(Error::Preferences(_))
    ));
    assert!(matches!(
        versions.set_wish(4, 5, 7),
        Err(Error::Preferences(_))
    ));
    assert_eq!(versions.wishes(), [(1, 2, 7)]);
    versions.learned(&[replaced(1, 2)]);
    assert!(matches!(versions.flush(), Err(Error::Preferences(_))));
    assert!(matches!(versions.clear_wish(1), Err(Error::Preferences(_))));
    assert_eq!(versions.wishes(), []);
    std::fs::remove_dir(&scratch_file).unwrap();
    versions.flush().unwrap();
    let state = stored(&path);
    assert_eq!(state.wishes, []);
    assert_eq!(state.records, [(1, 2, "t2".to_owned())]);
}

#[test]
fn the_oldest_records_are_evicted() {
    let versions = Versions::new(path());
    let most = i64::try_from(MAX_RECORDS).unwrap();
    let facts: Vec<_> = (1..=most)
        .map(|gallery| replaced(gallery, 100_000))
        .collect();
    versions.learned(&facts);
    // What is learned again as it is keeps its age; what changes is young.
    versions.learned(&[replaced(1, 100_000), replaced(2, 100_001)]);
    versions.learned(&[replaced(most + 1, 100_000), replaced(most + 2, 100_000)]);
    let kept = versions.newer(&[1, 2, 3, 4, most + 2]);
    let mut kept: Vec<_> = kept.into_keys().collect();
    kept.sort_unstable();
    assert_eq!(kept, [2, 4, most + 2]);
}

#[test]
fn a_record_that_follows_its_replaced_target_is_young_again() {
    let versions = Versions::new(path());
    let most = i64::try_from(MAX_RECORDS).unwrap();
    let facts: Vec<_> = (1..=most)
        .map(|gallery| {
            let newest = if gallery == 3 { 1 } else { gallery };
            replaced(gallery, 100_000 + newest)
        })
        .collect();
    versions.learned(&facts);
    // Records 1 and 3 move on with their target; one record is over the bound.
    versions.learned(&[replaced(100_001, 200_000)]);
    let kept = versions.newer(&[1, 2, 3, 4, 100_001]);
    let mut kept: Vec<_> = kept.into_keys().collect();
    kept.sort_unstable();
    assert_eq!(kept, [1, 3, 4, 100_001]);
}

#[test]
fn the_oldest_links_are_evicted_and_never_one_with_a_wish() {
    let most = i64::try_from(MAX_LINKS).unwrap();
    let (path, versions) = seeded(&State {
        links: (1..=most)
            .map(|gallery| (gallery + 10_000, gallery))
            .collect(),
        wishes: vec![(1, 10_001, 7)],
        ..State::default()
    });
    // The wished link does not count: two more evict only one.
    versions.follow(20_000, 20_001);
    versions.follow(20_002, 20_003);
    assert_eq!(versions.ancestors(10_001), [1]);
    assert_eq!(versions.ancestors(10_002), [] as [i64; 0]);
    assert_eq!(versions.ancestors(10_003), [3]);
    assert_eq!(versions.ancestors(20_003), [20_002]);
    versions.flush().unwrap();
    assert_eq!(stored(&path).links.len(), MAX_LINKS + 1);
    // Without its wish it is the oldest link again.
    versions.clear_wish(1).unwrap();
    assert_eq!(versions.ancestors(10_001), [] as [i64; 0]);
    assert_eq!(stored(&path).links.len(), MAX_LINKS);
}

#[test]
fn the_stored_value_is_bounded() {
    let token = "a".repeat(MAX_TOKEN);
    let big = i64::MAX - 100_000;
    let count = i64::try_from(MAX_RECORDS + MAX_LINKS + MAX_WISHES).unwrap();
    let mut state = State {
        delete_earlier: false,
        checked: None,
        records: (0..count)
            .map(|n| (big + n, i64::MAX, token.clone()))
            .collect(),
        links: (0..count).map(|n| (i64::MAX, big + n)).collect(),
        wishes: (0..count).map(|n| (big + n, i64::MAX, i64::MAX)).collect(),
    };
    let decoded = State::decode(Some(&Value::Bytes(state.encode())));
    state.wishes.truncate(MAX_WISHES);
    assert_eq!(decoded.wishes, state.wishes);
    assert_eq!(decoded.records.len(), MAX_RECORDS);
    assert_eq!(decoded.links.len(), MAX_LINKS + MAX_WISHES);
    assert!(
        decoded.encode().len() < 300_000,
        "{}",
        decoded.encode().len()
    );
}

const HOST: &str = "api.e-hentai.org";
const API: &str = "/api.php";

/// A site that answers the metadata API with `reply` of the request's index,
/// an engine that reports to a store, and the time of each request.
struct Checked {
    versions: Versions,
    engine: Engine,
    server: Server,
    arrivals: Arc<Mutex<Vec<Instant>>>,
}

impl Checked {
    async fn new(reply: impl Fn(usize) -> Reply + Send + Sync + 'static) -> Self {
        let arrivals = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&arrivals);
        let server = Server::start(move |_: &Recorded| {
            let mut seen = seen.locked();
            seen.push(Instant::now());
            reply(seen.len() - 1)
        })
        .await;
        let mut config = Config::new("141.0.7390.122");
        config.routes = vec![Route {
            host: HOST.to_owned(),
            origin: server.origin(),
        }];
        // Paused time would run out a transport timeout.
        config.timeouts = Timeouts::default();
        let engine = Engine::new(config, Arc::new(MemoryJar::new())).unwrap();
        let versions = Versions::new(path());
        engine.set_version_sink(Arc::new(versions.clone()));
        Self {
            versions,
            engine,
            server,
            arrivals,
        }
    }

    async fn quiet() -> Self {
        Self::new(|_| Reply::ok(r#"{"gmetadata":[]}"#)).await
    }

    /// A check of `requests` requests' worth of galleries.
    fn run(&self, requests: i64) -> CheckRun {
        let galleries = (1..=requests * 25).map(key).collect();
        self.versions
            .check(self.engine.clone(), GallerySite::Public, galleries)
    }

    /// The whole seconds from `start` to each request.
    fn seconds(&self, start: Instant) -> Vec<u64> {
        let arrivals = self.arrivals.locked();
        arrivals
            .iter()
            .map(|at| {
                let elapsed = *at - start;
                assert!(elapsed.subsec_millis() < 50, "{elapsed:?}");
                elapsed.as_secs()
            })
            .collect()
    }
}

async fn drain(run: &mut CheckRun) {
    while let Some(step) = run.step().await {
        step.unwrap();
    }
}

fn step(done: usize, total: usize, refused: usize) -> CheckStep {
    CheckStep {
        done,
        total,
        refused,
    }
}

#[tokio::test]
async fn a_check_asks_each_gallery_with_a_token_once_in_requests_of_25() {
    let site = Checked::quiet().await;
    let mut galleries: Vec<_> = (1..=27).map(key).collect();
    galleries.insert(1, key(1));
    galleries.insert(
        3,
        VersionKey {
            gallery_id: 99,
            token: String::new(),
        },
    );
    let mut run = site
        .versions
        .check(site.engine.clone(), GallerySite::Public, galleries);
    assert_eq!(run.step().await.unwrap().unwrap(), step(25, 27, 0));
    assert_eq!(run.step().await.unwrap().unwrap(), step(27, 27, 0));
    assert!(run.step().await.is_none());
    let bodies: Vec<_> = site
        .server
        .requests()
        .iter()
        .map(Recorded::body_text)
        .collect();
    assert_eq!(bodies.len(), 2);
    assert!(
        bodies[0].contains(r#"[[1,"t1"],[2,"t2"],[3,"t3"],"#),
        "{}",
        bodies[0]
    );
    assert!(!bodies[0].contains("99"), "{}", bodies[0]);
    assert!(
        bodies[1].contains(r#"[[26,"t26"],[27,"t27"]]"#),
        "{}",
        bodies[1]
    );
}

#[tokio::test]
async fn a_check_of_nothing_is_over_at_once() {
    let site = Checked::quiet().await;
    assert!(site.run(0).step().await.is_none());
    assert_eq!(site.server.requests(), [] as [Recorded; 0]);
}

#[tokio::test]
async fn a_check_counts_the_refused_galleries_of_its_requests() {
    let site = Checked::new(|index| {
        Reply::ok(match index {
            0 => r#"{"gmetadata":[{"gid":1,"error":"no"},{"gid":2,"error":"no"},{"gid":900,"error":"no"}]}"#,
            _ => r#"{"gmetadata":[{"gid":26,"error":"no"}]}"#,
        })
    })
    .await;
    let mut run = site.run(2);
    assert_eq!(run.refused(), [] as [i64; 0]);
    assert_eq!(run.step().await.unwrap().unwrap(), step(25, 50, 2));
    assert_eq!(run.refused(), [1, 2]);
    assert_eq!(run.step().await.unwrap().unwrap(), step(50, 50, 3));
    assert_eq!(run.refused(), [1, 2, 26]);
}

#[tokio::test]
async fn a_failed_request_ends_the_check_and_keeps_what_was_learned() {
    let site = Checked::new(|index| {
        Reply::ok(match index {
            0 => r#"{"gmetadata":[{"gid":1,"current_gid":"900","current_key":"aa"}]}"#,
            _ => "Your IP address has been temporarily banned",
        })
    })
    .await;
    let mut run = site.run(3);
    assert_eq!(run.step().await.unwrap().unwrap(), step(25, 75, 0));
    assert!(matches!(
        run.step().await,
        Some(Err(EngineError::Failure(Failure::IpBanned(_))))
    ));
    assert!(run.step().await.is_none());
    assert_eq!(site.server.hits(API), 2);
    assert_eq!(site.versions.newer(&[1])[&1].gallery_id, 900);
}

#[tokio::test(start_paused = true)]
async fn four_requests_are_followed_by_a_pause_of_five_seconds() {
    let site = Checked::quiet().await;
    let start = Instant::now();
    drain(&mut site.run(9)).await;
    assert_eq!(site.seconds(start), [0, 0, 0, 0, 5, 5, 5, 5, 10]);
}

#[tokio::test(start_paused = true)]
async fn five_idle_seconds_start_a_new_wave_and_fewer_do_not() {
    let site = Checked::quiet().await;
    let start = Instant::now();
    drain(&mut site.run(3)).await;
    sleep(Duration::from_secs(5)).await;
    drain(&mut site.run(2)).await;
    sleep(Duration::from_secs(4)).await;
    drain(&mut site.run(3)).await;
    assert_eq!(site.seconds(start), [0, 0, 0, 5, 5, 9, 9, 14]);
}

#[tokio::test(start_paused = true)]
async fn concurrent_checks_share_one_pace() {
    let site = Checked::quiet().await;
    let start = Instant::now();
    let (mut first, mut second) = (site.run(3), site.run(3));
    let second = tokio::spawn(async move { drain(&mut second).await });
    drain(&mut first).await;
    second.await.unwrap();
    assert_eq!(site.seconds(start), [0, 0, 0, 0, 5, 5]);
}

#[tokio::test(start_paused = true)]
async fn a_step_dropped_while_it_waits_sends_nothing() {
    let site = Checked::quiet().await;
    let start = Instant::now();
    let mut run = site.run(5);
    for _ in 0..4 {
        run.step().await.unwrap().unwrap();
    }
    assert!(timeout(Duration::from_secs(2), run.step()).await.is_err());
    drop(run);
    assert_eq!(site.server.hits(API), 4);
    // The pause goes on for the check that follows.
    drain(&mut site.run(1)).await;
    assert_eq!(site.seconds(start), [0, 0, 0, 0, 5]);
}

#[tokio::test(start_paused = true)]
async fn the_step_after_a_dropped_one_asks_the_same_galleries() {
    let site = Checked::quiet().await;
    let mut run = site.run(5);
    for _ in 0..4 {
        run.step().await.unwrap().unwrap();
    }
    assert!(timeout(Duration::from_secs(2), run.step()).await.is_err());
    sleep(Duration::from_mins(1)).await;
    assert_eq!(site.server.hits(API), 4);
    assert_eq!(run.step().await.unwrap().unwrap(), step(125, 125, 0));
    assert!(run.step().await.is_none());
}

#[tokio::test(start_paused = true)]
async fn a_step_dropped_in_flight_sends_nothing_more_and_counts_for_the_pace() {
    let never = Arc::new(Notify::new());
    let gate = Arc::clone(&never);
    let site = Checked::new(move |index| {
        let reply = Reply::ok(r#"{"gmetadata":[]}"#);
        if index == 3 {
            reply.gated(Arc::clone(&gate))
        } else {
            reply
        }
    })
    .await;
    let start = Instant::now();
    let mut run = site.run(6);
    for _ in 0..3 {
        run.step().await.unwrap().unwrap();
    }
    {
        let step = run.step();
        tokio::pin!(step);
        tokio::select! {
            _ = &mut step => panic!("the site holds the answer back"),
            () = site.server.wait_hits(API, 4) => {}
        }
        // The request is abandoned three seconds after it was sent.
        advance(Duration::from_secs(3)).await;
    }
    drop(run);
    sleep(Duration::from_secs(1)).await;
    assert_eq!(site.server.hits(API), 4);
    drain(&mut site.run(1)).await;
    assert_eq!(site.seconds(start), [0, 0, 0, 0, 8]);
}

#[tokio::test(start_paused = true)]
async fn a_step_dropped_behind_another_check_sends_nothing() {
    let site = Checked::quiet().await;
    let mut ahead = site.run(5);
    for _ in 0..4 {
        ahead.step().await.unwrap().unwrap();
    }
    let mut behind = site.run(1);
    // The first check holds the pace through its pause.
    tokio::select! {
        biased;
        _ = ahead.step() => panic!("the pause comes first"),
        _ = behind.step() => panic!("the other check is ahead"),
        () = sleep(Duration::from_secs(1)) => {}
    }
    drop((ahead, behind));
    sleep(Duration::from_mins(1)).await;
    assert_eq!(site.server.hits(API), 4);
}

#[test]
fn the_answer_and_the_time_of_the_automatic_check_are_kept() {
    let path = path();
    let versions = Versions::new(&path);
    assert!(!versions.delete_earlier_answer());
    assert_eq!(versions.last_automatic_check(), None);
    versions.set_delete_earlier_answer(true);
    versions.set_last_automatic_check(1_700_000_000_000);
    versions.flush().unwrap();
    let reread = Versions::new(&path);
    assert!(reread.delete_earlier_answer());
    assert_eq!(reread.last_automatic_check(), Some(1_700_000_000_000));
}

#[test]
fn a_file_without_the_answer_and_the_time_keeps_what_it_holds() {
    #[derive(serde::Serialize)]
    struct Without {
        records: Vec<(i64, i64, String)>,
        links: Vec<(i64, i64)>,
        wishes: Vec<(i64, i64, i64)>,
    }
    let mut bytes = Vec::new();
    let content = Without {
        records: vec![(1, 2, "t2".to_owned())],
        links: Vec::new(),
        wishes: Vec::new(),
    };
    ciborium::into_writer(&content, &mut bytes).unwrap();
    let path = path();
    seed(&path, Value::Bytes(bytes));
    let versions = Versions::new(&path);
    assert_eq!(known(&versions), [(1, 2)]);
    assert!(!versions.delete_earlier_answer());
    assert_eq!(versions.last_automatic_check(), None);
}

#[tokio::test(start_paused = true)]
async fn turns_and_checks_share_one_pace() {
    let site = Checked::quiet().await;
    let start = Instant::now();
    for _ in 0..3 {
        drop(site.versions.turn().await);
    }
    drain(&mut site.run(2)).await;
    assert_eq!(site.seconds(start), [0, 5]);
    for _ in 0..3 {
        drop(site.versions.turn().await);
    }
    let waited = Instant::now();
    drop(site.versions.turn().await);
    assert_eq!(waited.elapsed(), Duration::from_secs(5));
}
