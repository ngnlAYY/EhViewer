use std::fs::{self, File, FileTimes};
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use ehviewer_net::tag_translation::Query;
use ehviewer_testing::Chunk;
use tokio::sync::Notify;

use super::{Error, Source, TagDatabase};
use crate::services::testing::{Reply, Server, closed_origin, engine};

const DATASET: &str =
    r#"{"data":[{"namespace":"female","data":{"aa":{"name":"hint"},"bb":{"name":"other"}}}]}"#;
const OTHER_DATASET: &str = r#"{"data":[{"namespace":"female","data":{"aa":{"name":"changed"}}}]}"#;

fn source(origin: &str) -> Source {
    Source {
        checksum_file: "tags.sha1".to_owned(),
        checksum_url: format!("{origin}/sha"),
        data_file: "tags.json".to_owned(),
        data_url: format!("{origin}/data"),
        max_bytes: 1024,
        idle_limit: Duration::from_millis(500),
    }
}

fn database(directory: &Path, origin: &str) -> TagDatabase {
    TagDatabase::new(directory.join("tag-translations"), source(origin))
}

fn stored_data(directory: &Path) -> std::path::PathBuf {
    directory.join("tag-translations/tags.json.rust-v1")
}

fn age(path: &Path, seconds: u64) {
    File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_times(FileTimes::new().set_modified(SystemTime::now() - Duration::from_secs(seconds)))
        .unwrap();
}

fn files(directory: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(directory.join("tag-translations"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

async fn serve(checksum: &'static str, dataset: &'static str) -> Server {
    Server::start(move |request| match request.target.as_str() {
        "/sha" => Reply::ok(checksum),
        "/data" => Reply::ok(dataset),
        _ => Reply::status(404, ""),
    })
    .await
}

#[tokio::test]
async fn the_published_dictionary_is_stored_and_loaded() {
    let root = tempfile::tempdir().unwrap();
    let server = serve("one", DATASET).await;
    let tags = database(root.path(), &server.origin());
    assert!(!tags.initialized());
    assert_eq!(tags.translation("f", "aa"), None);
    assert_eq!(
        tags.suggest(&Query {
            keyword: "aa".to_owned(),
            translate: true,
            limit: 5
        }),
        [] as [_; 0]
    );

    tags.refresh(&engine(&server.origin())).await;

    assert!(tags.initialized());
    assert_eq!(tags.translation("f", "aa").as_deref(), Some("hint"));
    assert_eq!(
        tags.suggest(&Query {
            keyword: "bb".to_owned(),
            translate: false,
            limit: 5
        })
        .len(),
        1
    );
    assert_eq!(files(root.path()), ["tags.json.rust-v1", "tags.sha1"]);
    assert_eq!(
        fs::read_to_string(root.path().join("tag-translations/tags.sha1")).unwrap(),
        "one"
    );
}

#[tokio::test]
async fn a_stored_dictionary_newer_than_a_day_needs_no_request() {
    let root = tempfile::tempdir().unwrap();
    let server = serve("one", DATASET).await;
    database(root.path(), &server.origin())
        .refresh(&engine(&server.origin()))
        .await;
    let requests = server.targets().len();

    let restarted = database(root.path(), &closed_origin());
    restarted.refresh(&engine(&closed_origin())).await;

    assert_eq!(restarted.translation("f", "aa").as_deref(), Some("hint"));
    assert_eq!(server.targets().len(), requests);
}

#[tokio::test]
async fn an_old_dictionary_is_kept_while_the_checksum_is_unchanged() {
    let root = tempfile::tempdir().unwrap();
    let server = serve("one", DATASET).await;
    database(root.path(), &server.origin())
        .refresh(&engine(&server.origin()))
        .await;
    age(&stored_data(root.path()), 3 * 86_400);
    let before = server.targets().len();

    let restarted = database(root.path(), &server.origin());
    restarted.refresh(&engine(&server.origin())).await;

    assert_eq!(restarted.translation("f", "aa").as_deref(), Some("hint"));
    assert_eq!(server.targets().len(), before + 1);
    assert_eq!(server.targets().last().map(String::as_str), Some("/sha"));
}

#[tokio::test]
async fn an_unchanged_checksum_keeps_the_dictionary_fresh_for_a_day() {
    let root = tempfile::tempdir().unwrap();
    let server = serve("one", DATASET).await;
    database(root.path(), &server.origin())
        .refresh(&engine(&server.origin()))
        .await;
    age(&stored_data(root.path()), 3 * 86_400);
    let restarted = database(root.path(), &server.origin());
    restarted.refresh(&engine(&server.origin())).await;
    let requests = server.targets().len();

    let again = database(root.path(), &closed_origin());
    again.refresh(&engine(&closed_origin())).await;

    assert_eq!(again.translation("f", "aa").as_deref(), Some("hint"));
    assert_eq!(server.targets().len(), requests);
}

#[tokio::test]
async fn a_changed_checksum_replaces_the_dictionary() {
    let root = tempfile::tempdir().unwrap();
    let first = serve("one", DATASET).await;
    database(root.path(), &first.origin())
        .refresh(&engine(&first.origin()))
        .await;
    age(&stored_data(root.path()), 3 * 86_400);

    let second = serve("two", OTHER_DATASET).await;
    let restarted = database(root.path(), &second.origin());
    restarted.refresh(&engine(&second.origin())).await;

    assert_eq!(restarted.translation("f", "aa").as_deref(), Some("changed"));
    assert_eq!(restarted.translation("f", "bb"), None);
    assert_eq!(files(root.path()), ["tags.json.rust-v1", "tags.sha1"]);
    assert_eq!(
        fs::read_to_string(root.path().join("tag-translations/tags.sha1")).unwrap(),
        "two"
    );
}

#[tokio::test]
async fn a_loaded_dictionary_is_checked_again_on_the_next_refresh() {
    let root = tempfile::tempdir().unwrap();
    let server = serve("one", DATASET).await;
    let tags = database(root.path(), &server.origin());
    let engine = engine(&server.origin());
    tags.refresh(&engine).await;
    tags.refresh(&engine).await;
    assert_eq!(server.targets(), ["/sha", "/data", "/sha"]);
}

#[tokio::test]
async fn a_failed_download_leaves_no_staging_file_and_keeps_the_dictionary() {
    let root = tempfile::tempdir().unwrap();
    let first = serve("one", DATASET).await;
    let tags = database(root.path(), &first.origin());
    tags.refresh(&engine(&first.origin())).await;

    let broken = Server::start(|request| match request.target.as_str() {
        "/sha" => Reply::ok("two"),
        _ => Reply::status(500, "no"),
    })
    .await;
    age(&stored_data(root.path()), 3 * 86_400);
    let stale = TagDatabase::new(
        root.path().join("tag-translations"),
        source(&broken.origin()),
    );
    stale.refresh(&engine(&broken.origin())).await;

    assert_eq!(stale.translation("f", "aa").as_deref(), Some("hint"));
    assert_eq!(files(root.path()), ["tags.json.rust-v1", "tags.sha1"]);
}

#[tokio::test]
async fn a_dataset_that_is_not_a_dictionary_is_not_stored() {
    let root = tempfile::tempdir().unwrap();
    let server = serve("one", "not json").await;
    let tags = database(root.path(), &server.origin());

    tags.refresh(&engine(&server.origin())).await;

    assert!(!tags.initialized());
    assert_eq!(files(root.path()), Vec::<String>::new());
}

#[tokio::test]
async fn a_dataset_over_the_limit_is_refused_and_removed() {
    let root = tempfile::tempdir().unwrap();
    let big: &'static str = Box::leak("x".repeat(2000).into_boxed_str());
    let server = serve("one", big).await;
    let tags = database(root.path(), &server.origin());

    let outcome = tags.update(&engine(&server.origin())).await;

    assert!(matches!(outcome, Err(Error::TooLarge)));
    assert_eq!(files(root.path()), Vec::<String>::new());
}

#[tokio::test]
async fn a_stored_dataset_that_cannot_be_parsed_is_downloaded_again() {
    let root = tempfile::tempdir().unwrap();
    fs::create_dir_all(root.path().join("tag-translations")).unwrap();
    fs::write(stored_data(root.path()), "garbage").unwrap();
    let server = serve("one", DATASET).await;
    let tags = database(root.path(), &server.origin());

    tags.refresh(&engine(&server.origin())).await;

    assert_eq!(tags.translation("f", "aa").as_deref(), Some("hint"));
}

#[tokio::test]
async fn an_unreachable_site_is_a_logged_failure_and_nothing_is_loaded() {
    let root = tempfile::tempdir().unwrap();
    let origin = closed_origin();
    let tags = database(root.path(), &origin);
    assert!(matches!(
        tags.update(&engine(&origin)).await,
        Err(Error::Http(_))
    ));
    tags.refresh(&engine(&origin)).await;
    assert!(!tags.initialized());
}

#[tokio::test]
async fn a_checksum_the_site_refuses_is_a_status_error() {
    let root = tempfile::tempdir().unwrap();
    let server = Server::start(|_| Reply::status(404, "")).await;
    let tags = database(root.path(), &server.origin());
    assert!(matches!(
        tags.update(&engine(&server.origin())).await,
        Err(Error::Status(404))
    ));
}

#[tokio::test]
async fn a_dataset_the_site_refuses_is_a_status_error() {
    let root = tempfile::tempdir().unwrap();
    let server = Server::start(|request| match request.target.as_str() {
        "/sha" => Reply::ok("one"),
        _ => Reply::status(503, ""),
    })
    .await;
    let tags = database(root.path(), &server.origin());
    assert!(matches!(
        tags.update(&engine(&server.origin())).await,
        Err(Error::Status(503))
    ));
}

#[tokio::test]
async fn a_directory_that_is_a_file_is_an_io_error() {
    let root = tempfile::tempdir().unwrap();
    fs::write(root.path().join("tag-translations"), "file").unwrap();
    let tags = database(root.path(), &closed_origin());
    assert!(matches!(
        tags.update(&engine(&closed_origin())).await,
        Err(Error::Io(_))
    ));
    tags.refresh(&engine(&closed_origin())).await;
}

#[test]
fn the_translations_come_from_the_published_dataset() {
    let source = Source::translations();
    assert!(source.checksum_url.ends_with("/sha"));
    assert!(source.data_url.ends_with("/db.text.json"));
    assert_eq!(source.max_bytes, 64 * 1024 * 1024);
}

#[test]
fn errors_name_their_cause_without_a_url() {
    let errors = [
        Error::Io(std::io::ErrorKind::NotFound),
        Error::Http(ehviewer_http::Error::Timeout),
        Error::Status(500),
        Error::TooLarge,
        Error::Dataset,
    ];
    for error in errors {
        let text = error.to_string();
        assert!(!text.is_empty() && !text.contains("://"), "{text}");
    }
}

/// A server whose dataset stops before its head, or after it.
async fn stalling(before_head: bool, gate: &Arc<Notify>) -> Server {
    let gate = Arc::clone(gate);
    Server::start(move |request| match request.target.as_str() {
        "/sha" => Reply::ok("one"),
        _ if before_head => Reply::ok(DATASET).gated(Arc::clone(&gate)),
        _ => Reply::chunked(vec![Chunk::new(DATASET).gated(Arc::clone(&gate))]),
    })
    .await
}

#[tokio::test]
async fn a_dataset_that_stalls_fails_the_update() {
    for before_head in [true, false] {
        let root = tempfile::tempdir().unwrap();
        let gate = Arc::new(Notify::new());
        let server = stalling(before_head, &gate).await;
        let tags = database(root.path(), &server.origin());
        let engine = engine(&server.origin());
        let updated = tokio::time::timeout(Duration::from_secs(20), tags.update(&engine)).await;
        assert!(
            matches!(updated, Ok(Err(Error::Http(ehviewer_http::Error::Timeout)))),
            "{before_head}: {updated:?}"
        );
        assert_eq!(files(root.path()), [] as [&str; 0]);
        gate.notify_waiters();
    }
}
