use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use ehviewer_engine::Engine;
use ehviewer_testing::{Chunk, Reply, Server};
use tempfile::TempDir;

use super::*;
use crate::testing::{apk, engine, zip};

const PACKAGE: &str = "moe.example.app";

fn request<'a>(url: &'a str, target: &'a Path) -> Request<'a> {
    Request {
        url,
        target,
        package: PACKAGE,
        limit: MAX_PACKAGE_BYTES,
        min_speed: 0,
        timing: Timing::default(),
    }
}

async fn fetch_to(engine: &Engine, request: Request<'_>) -> (Result<(), Error>, Vec<Progress>) {
    let mut seen = Vec::new();
    let result = fetch(engine.transport(), None, request, |progress| {
        seen.push(progress);
    })
    .await;
    (result, seen)
}

fn names(directory: &Path) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(directory)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[tokio::test]
async fn an_apk_is_published_with_its_progress() {
    let package = apk(PACKAGE);
    let body = package.clone();
    let server = Server::start(move |_| Reply::ok(&body)).await;
    let directory = TempDir::new().unwrap();
    let target = directory.path().join("update.apk");
    fs::write(&target, b"previous").unwrap();
    let (result, progress) = fetch_to(&engine(), request(&server.url("/asset"), &target)).await;
    result.unwrap();
    assert_eq!(fs::read(&target).unwrap(), package);
    assert_eq!(names(directory.path()), ["update.apk"]);
    let last = progress.last().unwrap();
    assert_eq!(last.received, u64::try_from(package.len()).unwrap());
    assert_eq!(last.total, Some(last.received));
    assert_eq!(
        progress.iter().map(|step| step.chunk).sum::<usize>(),
        package.len()
    );
}

#[tokio::test]
async fn an_apk_is_requested_as_a_binary_and_a_zip_is_not() {
    let package = apk(PACKAGE);
    let bundle = zip(&[("app.apk", &package)]);
    let server = Server::start(move |request| {
        Reply::ok(if request.target.ends_with("zip") {
            &bundle
        } else {
            &package
        })
    })
    .await;
    let directory = TempDir::new().unwrap();
    let target = directory.path().join("update.apk");
    for url in ["/asset", "/artifact.zip"] {
        let (result, _) = fetch_to(&engine(), request(&server.url(url), &target)).await;
        result.unwrap();
    }
    let requests = server.requests();
    assert_eq!(
        requests[0].header("Accept"),
        Some("application/octet-stream")
    );
    assert_ne!(
        requests[1].header("Accept"),
        Some("application/octet-stream")
    );
}

#[tokio::test]
async fn a_zip_is_extracted_and_only_the_apk_is_published() {
    let package = apk(PACKAGE);
    let bundle = zip(&[("notes.txt", b"notes"), ("nested/app.apk", &package)]);
    let server = Server::start(move |_| Reply::ok(&bundle)).await;
    let directory = TempDir::new().unwrap();
    let target = directory.path().join("update.apk");
    let (result, _) = fetch_to(&engine(), request(&server.url("/a.zip"), &target)).await;
    result.unwrap();
    assert_eq!(fs::read(&target).unwrap(), package);
    assert_eq!(names(directory.path()), ["update.apk"]);
}

#[tokio::test]
async fn a_package_of_another_application_is_refused_and_nothing_stays() {
    let other = apk("moe.other.app");
    let bundle = zip(&[("app.apk", &other)]);
    let server = Server::start(move |request| {
        Reply::ok(if request.target.ends_with("zip") {
            &bundle
        } else {
            &other
        })
    })
    .await;
    let directory = TempDir::new().unwrap();
    let target = directory.path().join("update.apk");
    fs::write(&target, b"previous").unwrap();
    for url in ["/asset", "/a.zip"] {
        let (result, _) = fetch_to(&engine(), request(&server.url(url), &target)).await;
        assert!(matches!(result, Err(Error::WrongPackage)), "{url}");
    }
    assert_eq!(fs::read(&target).unwrap(), b"previous");
    assert_eq!(names(directory.path()), ["update.apk"]);
}

#[tokio::test]
async fn a_body_that_is_not_a_package_is_refused() {
    let bundle = zip(&[("notes.txt", b"notes")]);
    let two = zip(&[("a.apk", b"a"), ("b.apk", b"b")]);
    let server = Server::start(move |request| match request.target.as_str() {
        "/none.zip" => Reply::ok(&bundle),
        "/two.zip" => Reply::ok(&two),
        _ => Reply::ok(b"text"),
    })
    .await;
    let directory = TempDir::new().unwrap();
    let target = directory.path().join("update.apk");
    for url in ["/none.zip", "/two.zip", "/text", "/text.zip"] {
        let (result, _) = fetch_to(&engine(), request(&server.url(url), &target)).await;
        assert!(matches!(result, Err(Error::Package(_))), "{url}");
    }
    assert_eq!(names(directory.path()), Vec::<String>::new());
}

#[tokio::test]
async fn a_failing_status_and_an_empty_body_publish_nothing() {
    let server = Server::start(|request| match request.target.as_str() {
        "/empty" => Reply::ok(""),
        _ => Reply::status(404, "gone"),
    })
    .await;
    let directory = TempDir::new().unwrap();
    let target = directory.path().join("update.apk");
    let (result, _) = fetch_to(&engine(), request(&server.url("/gone"), &target)).await;
    assert!(matches!(result, Err(Error::Status(404))));
    let (result, _) = fetch_to(&engine(), request(&server.url("/empty"), &target)).await;
    assert!(matches!(result, Err(Error::Empty)));
    assert_eq!(names(directory.path()), Vec::<String>::new());
}

#[tokio::test]
async fn a_body_over_the_limit_is_refused() {
    let server = Server::start(|_| Reply::ok(vec![0_u8; 100])).await;
    let directory = TempDir::new().unwrap();
    let target = directory.path().join("update.apk");
    let url = server.url("/big");
    let mut over = request(&url, &target);
    over.limit = 99;
    let (result, _) = fetch_to(&engine(), over).await;
    assert!(matches!(result, Err(Error::TooLarge)));
    for limit in [0, MAX_PACKAGE_BYTES + 1] {
        let url = server.url("/big");
        let mut invalid = request(&url, &target);
        invalid.limit = limit;
        let (result, _) = fetch_to(&engine(), invalid).await;
        assert!(matches!(
            result,
            Err(Error::Io(std::io::ErrorKind::InvalidInput))
        ));
    }
    assert_eq!(names(directory.path()), Vec::<String>::new());
}

#[tokio::test]
async fn a_zip_whose_apk_exceeds_the_limit_is_refused() {
    let bundle = zip(&[("app.apk", &vec![7_u8; 4096])]);
    let server = Server::start(move |_| Reply::ok(&bundle)).await;
    let directory = TempDir::new().unwrap();
    let target = directory.path().join("update.apk");
    let (result, _) = fetch_to(&engine(), request(&server.url("/a.zip"), &target)).await;
    assert!(matches!(result, Err(Error::Package(_))));
    assert_eq!(names(directory.path()), Vec::<String>::new());
}

#[tokio::test]
async fn a_target_without_a_directory_is_refused() {
    let server = Server::start(|_| Reply::ok("x")).await;
    let (result, _) = fetch_to(&engine(), request(&server.url("/"), Path::new("/"))).await;
    assert!(matches!(result, Err(Error::Io(_))));
    let missing: PathBuf = TempDir::new().unwrap().path().join("gone/update.apk");
    let (result, _) = fetch_to(&engine(), request(&server.url("/"), &missing)).await;
    assert!(matches!(result, Err(Error::Io(_))));
}

#[tokio::test(start_paused = true)]
async fn a_server_that_does_not_answer_is_a_connect_timeout() {
    let server = Server::start(|_| Reply::ok("").after(Duration::from_secs(5))).await;
    let directory = TempDir::new().unwrap();
    let target = directory.path().join("update.apk");
    let url = server.url("/");
    let mut slow = request(&url, &target);
    slow.timing.connect = Duration::from_millis(100);
    let (result, _) = fetch_to(&engine(), slow).await;
    assert!(matches!(result, Err(Error::ConnectTimeout)));
}

fn trickle() -> Reply {
    Reply::chunked(vec![
        Chunk::new([1; 64]),
        Chunk::new([2; 64]).after(Duration::from_millis(600)),
    ])
}

fn quick() -> Timing {
    Timing {
        connect: Duration::from_secs(5),
        speed_window: Duration::from_millis(100),
        speed_sample: Duration::from_millis(50),
    }
}

#[tokio::test]
async fn a_transfer_below_the_minimum_speed_fails_and_leaves_nothing() {
    let server = Server::start(|_| trickle()).await;
    let directory = TempDir::new().unwrap();
    let target = directory.path().join("update.apk");
    let url = server.url("/");
    let mut slow = request(&url, &target);
    slow.timing = quick();
    slow.min_speed = 1_000_000;
    let (result, _) = fetch_to(&engine(), slow).await;
    assert!(matches!(result, Err(Error::LowSpeed)));
    assert_eq!(names(directory.path()), Vec::<String>::new());
}

#[tokio::test]
async fn a_zero_minimum_speed_accepts_a_slow_transfer() {
    let server = Server::start(|_| trickle()).await;
    let directory = TempDir::new().unwrap();
    let target = directory.path().join("update.apk");
    let url = server.url("/");
    let mut slow = request(&url, &target);
    slow.timing = quick();
    let (result, progress) = fetch_to(&engine(), slow).await;
    assert!(matches!(result, Err(Error::Package(_))));
    assert_eq!(progress.len(), 2);
    assert_eq!(progress[0].total, None);
}

#[tokio::test(start_paused = true)]
async fn dropping_the_future_cancels_and_removes_the_scratch_files() {
    let server = Server::start(|_| trickle()).await;
    let directory = TempDir::new().unwrap();
    let target = directory.path().join("update.apk");
    let engine = engine();
    let first = tokio::time::timeout(
        Duration::from_millis(300),
        fetch(
            engine.transport(),
            None,
            request(&server.url("/"), &target),
            |_| {},
        ),
    )
    .await;
    assert!(first.is_err());
    assert_eq!(names(directory.path()), Vec::<String>::new());
}

#[tokio::test]
async fn a_target_that_cannot_be_replaced_is_an_error_and_leaves_nothing_else() {
    let package = apk(PACKAGE);
    let server = Server::start(move |_| Reply::ok(&package)).await;
    let directory = TempDir::new().unwrap();
    let target = directory.path().join("update.apk");
    fs::create_dir(&target).unwrap();
    fs::write(target.join("inner"), b"x").unwrap();
    let (result, _) = fetch_to(&engine(), request(&server.url("/asset"), &target)).await;
    assert!(matches!(result, Err(Error::Io(_))));
    assert_eq!(names(directory.path()), ["update.apk"]);
}

#[tokio::test]
async fn an_empty_zip_apk_and_unreachable_server_report_errors() {
    let empty_apk_zip = zip(&[("app.apk", b"")]);
    let server = Server::start(move |_| Reply::ok(&empty_apk_zip)).await;
    let directory = TempDir::new().unwrap();
    let target = directory.path().join("update.apk");
    let (result, _) = fetch_to(&engine(), request(&server.url("/a.zip"), &target)).await;
    assert!(matches!(result, Err(Error::Package(_) | Error::TooLarge)));

    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);
    let dead_url = format!("http://127.0.0.1:{port}/asset");
    let (result, _) = fetch_to(&engine(), request(&dead_url, &target)).await;
    assert!(result.is_err());
}

#[test]
fn blocking_on_shut_down_runtime_maps_join_error_to_interrupted() {
    use std::future::Future;
    use std::pin::pin;
    use std::task::{Context, Poll, Waker};

    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let handle = rt.handle().clone();
    rt.shutdown_background();

    let _guard = handle.enter();
    let mut fut = pin!(super::blocking(|| Ok::<(), Error>(())));
    let mut cx = Context::from_waker(Waker::noop());
    assert!(matches!(
        fut.as_mut().poll(&mut cx),
        Poll::Ready(Err(Error::Io(std::io::ErrorKind::Interrupted)))
    ));
}

#[tokio::test]
async fn a_package_of_several_write_blocks_is_written_whole() {
    let mut state = 1_u32;
    let body: Vec<u8> = (0..WRITE_BLOCK)
        .flat_map(|_| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            state.to_le_bytes()
        })
        .collect();
    let bundle = zip(&[("app.apk", &apk(PACKAGE)), ("padding", &body)]);
    let server = Server::start(move |_| Reply::ok(&bundle)).await;
    let directory = TempDir::new().unwrap();
    let target = directory.path().join("update.apk");
    let (result, _) = fetch_to(&engine(), request(&server.url("/a.zip"), &target)).await;
    result.unwrap();
    assert_eq!(fs::read(&target).unwrap(), apk(PACKAGE));
}
