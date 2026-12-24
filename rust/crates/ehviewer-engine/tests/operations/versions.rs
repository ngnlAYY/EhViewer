//! What the engine tells about newer versions of galleries, and the check
//! that asks for it.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use ehviewer_domain::contracts::GalleryItemSummary;
use ehviewer_domain::gallery_versions::{VersionAnswers, VersionFact, VersionKey};
use ehviewer_domain::session::{Failure, GallerySite};
use ehviewer_engine::{Engine, Error, VersionSink};
use ehviewer_net::gallery::{detail, list};
use ehviewer_testing::Reply;

use crate::support::{EX, PUBLIC, answering, failure, fixture, serving};

const GALLERY: &str = "https://e-hentai.org/g/42/0123456789/";

/// An answer with a replaced gallery, a newest one, a refused one and one
/// whose newest version is unreadable.
const ANSWER: &str = r#"{"gmetadata":[
    {"gid":1,"title":"one","title_jpn":"","category":"misc","thumb":"t","posted":0,"filecount":1,"rating":1,"tags":[],"current_gid":"9","current_key":"aa28f4a72a"},
    {"gid":2,"title":"two","title_jpn":"","category":"misc","thumb":"t","posted":0,"filecount":1,"rating":1,"tags":[]},
    {"gid":3,"title":"three","title_jpn":"","category":"misc","thumb":"t","posted":0,"filecount":1,"rating":1,"tags":[],"current_gid":"9"}
]}"#;

const REFUSED: &str = r#"{"gmetadata":[
    {"gid":1,"current_gid":"9","current_key":"aa28f4a72a"},
    {"gid":2231376,"error":"Key missing, or incorrect key provided."},
    {"gid":2}
]}"#;

#[derive(Default)]
struct Learned(Mutex<Vec<Vec<VersionFact>>>);

impl VersionSink for Learned {
    fn learned(&self, facts: &[VersionFact]) {
        self.0.lock().unwrap().push(facts.to_vec());
    }
}

impl Learned {
    fn reports(&self) -> Vec<Vec<VersionFact>> {
        self.0.lock().unwrap().clone()
    }
}

fn listen(engine: &Engine) -> Arc<Learned> {
    let learned = Arc::new(Learned::default());
    engine.set_version_sink(learned.clone());
    learned
}

fn key(gallery_id: i64, token: &str) -> VersionKey {
    VersionKey {
        gallery_id,
        token: token.to_owned(),
    }
}

fn replaced_and_latest() -> Vec<VersionFact> {
    vec![
        VersionFact::Replaced {
            gallery_id: 1,
            newest: key(9, "aa28f4a72a"),
        },
        VersionFact::Latest { gallery_id: 2 },
    ]
}

fn gallery(gallery_id: i64) -> GalleryItemSummary {
    let mut summary = list::parse(&fixture("gallery_list.html"))
        .unwrap()
        .items
        .remove(0);
    summary.gallery_id = gallery_id;
    summary
}

async fn fill(engine: &Engine) -> Vec<GalleryItemSummary> {
    let mut galleries = vec![gallery(1), gallery(2), gallery(3)];
    engine
        .fill_gallery_list(PUBLIC, &mut galleries, None, |_| String::new())
        .await
        .unwrap();
    galleries
}

#[tokio::test]
async fn the_metadata_fill_reports_what_its_answer_tells() {
    let (engine, _server) = serving(ANSWER).await;
    let unheard = fill(&engine).await;
    let learned = listen(&engine);
    // A clone of the engine reports to the same sink.
    let heard = fill(&engine.clone()).await;
    assert_eq!(heard, unheard);
    assert_eq!(heard[2].title, "three");
    assert_eq!(learned.reports(), [replaced_and_latest()]);
}

#[tokio::test]
async fn an_answer_that_tells_nothing_or_fails_reports_nothing() {
    for body in [r#"{"gmetadata":[]}"#, "not json"] {
        let (engine, _server) = serving(body).await;
        let learned = listen(&engine);
        let mut galleries = [gallery(1)];
        let result = engine
            .fill_gallery_list(PUBLIC, &mut galleries, None, |_| String::new())
            .await;
        assert_eq!(result.is_ok(), body.starts_with('{'), "{body}");
        let answers = engine.versions(PUBLIC, &[key(1, "a")]).await;
        assert_eq!(answers.is_ok(), body.starts_with('{'), "{body}");
        assert_eq!(learned.reports(), [] as [Vec<VersionFact>; 0], "{body}");
    }
}

#[tokio::test]
async fn a_detail_read_reports_the_newest_version_its_page_lists() {
    let (engine, _server) = serving(fixture("gallery_detail.html")).await;
    let parsed = detail::parse(&fixture("gallery_detail.html")).unwrap();
    let unheard = engine.gallery_detail(PUBLIC, GALLERY).await.unwrap();
    let learned = listen(&engine);
    let heard = engine.gallery_detail(PUBLIC, GALLERY).await.unwrap();
    assert_eq!(unheard, parsed);
    assert_eq!(heard, parsed);
    let listed = &parsed.detail.newer_versions[0];
    assert_eq!(
        learned.reports(),
        [vec![VersionFact::Listed {
            gallery_id: 42,
            newest: key(listed.gallery_id, &listed.token),
        }]]
    );
}

#[tokio::test]
async fn a_detail_page_that_lists_no_later_version_reports_nothing() {
    // The page's gallery is now above the one it links.
    let page = fixture("gallery_detail.html").replace("var gid = 42;", "var gid = 44;");
    let (engine, _server) = serving(page).await;
    let learned = listen(&engine);
    let detail = engine.gallery_detail(PUBLIC, GALLERY).await.unwrap().detail;
    assert_eq!(detail.gallery_info.gallery_id, 44);
    assert_eq!(detail.newer_versions.len(), 1);
    assert_eq!(learned.reports(), [] as [Vec<VersionFact>; 0]);
}

#[tokio::test]
async fn a_version_check_asks_the_metadata_api_and_keeps_the_good_items() {
    let (engine, server) = serving(REFUSED).await;
    let learned = listen(&engine);
    let asked = [key(1, "aaaaaaaaaa"), key(2_231_376, "b"), key(2, "c")];
    let answers = engine.versions(PUBLIC, &asked).await.unwrap();
    assert_eq!(
        answers,
        VersionAnswers {
            facts: replaced_and_latest(),
            refused: vec![2_231_376],
        }
    );
    assert_eq!(learned.reports(), [replaced_and_latest()]);
    let request = &server.requests()[0];
    assert_eq!(request.method, "POST");
    assert_eq!(request.path(), "/api.php");
    assert_eq!(request.header("Referer"), None);
    assert_eq!(request.header("Origin"), Some("https://e-hentai.org"));
    assert_eq!(
        request.body_text(),
        r#"{"method":"gdata","gidlist":[[1,"aaaaaaaaaa"],[2231376,"b"],[2,"c"]],"namespace":1}"#
    );
    engine.versions(EX, &asked).await.unwrap();
    assert_eq!(
        server.requests()[1].header("Origin"),
        Some("https://exhentai.org")
    );
}

#[tokio::test]
async fn a_version_check_of_nothing_sends_nothing() {
    let (engine, server) = serving("").await;
    let learned = listen(&engine);
    let answers = engine.versions(PUBLIC, &[]).await.unwrap();
    assert_eq!(answers, VersionAnswers::default());
    assert_eq!(server.requests(), [] as [_; 0]);
    assert_eq!(learned.reports(), [] as [Vec<VersionFact>; 0]);
}

#[tokio::test]
async fn a_version_check_takes_a_plain_text_answer_for_a_ban() {
    for body in [
        "Your IP address has been temporarily banned",
        "\u{feff} \n Your IP address has been temporarily banned",
        "[]",
        "  ",
    ] {
        let (engine, _server) = serving(body).await;
        let result = engine.versions(PUBLIC, &[key(1, "a")]).await;
        assert_eq!(failure(result), Failure::IpBanned(body.to_owned()));
    }
}

#[tokio::test]
async fn a_version_check_takes_an_unusable_document_for_an_invalid_answer() {
    for body in [
        r#"{"error":"nope"}"#,
        "{",
        " \n{\"gmetadata\":null}",
        "<html></html>",
        "\u{feff}<html></html>",
    ] {
        let (engine, _server) = serving(body).await;
        let result = engine.versions(PUBLIC, &[key(1, "a")]).await;
        assert_eq!(
            failure(result),
            Failure::Other("Gallery metadata response is invalid".to_owned()),
            "{body}"
        );
    }
}

#[tokio::test]
async fn a_version_check_reports_a_bad_status_before_a_ban_notice() {
    let (engine, _server) = answering(|_| Reply::status(429, "Slow down")).await;
    let result = engine.versions(PUBLIC, &[key(1, "a")]).await;
    assert!(matches!(result, Err(Error::HttpStatus(429))), "{result:?}");
}

#[tokio::test]
async fn a_failed_version_check_leaves_the_engine_as_it_was() {
    let count = AtomicUsize::new(0);
    let (engine, _server) = answering(move |_| match count.fetch_add(1, Ordering::SeqCst) {
        0 => Reply::ok(""),
        1 => Reply::ok("banned"),
        _ => Reply::ok(REFUSED),
    })
    .await;
    let asked = [key(1, "a")];
    assert!(matches!(
        engine.versions(PUBLIC, &asked).await,
        Err(Error::EmptyResponse(GallerySite::Public))
    ));
    assert!(matches!(
        failure(engine.versions(PUBLIC, &asked).await),
        Failure::IpBanned(_)
    ));
    assert_eq!(
        engine.versions(PUBLIC, &asked).await.unwrap().refused,
        [2_231_376]
    );
}
