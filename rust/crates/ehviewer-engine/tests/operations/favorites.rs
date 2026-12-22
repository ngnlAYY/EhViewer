use std::sync::Arc;

use ehviewer_domain::session::Failure;
use ehviewer_engine::{Engine, Error};
use ehviewer_http::{Config, MemoryJar};
use ehviewer_net::gallery::favorites;
use ehviewer_testing::{Reply, Server};

use crate::support::{
    CHROME, EX, PUBLIC, answering, failure, fixture, routed, serving, serving_without_timeouts,
    unreachable_engine,
};

/// An answer of the favorite popup.
const POPUP: &str = "<!DOCTYPE html><html><body></body></html>";

#[tokio::test]
async fn a_favorite_is_posted_to_the_popup() {
    let (engine, server) = serving(POPUP).await;
    engine
        .modify_favorite(PUBLIC, 42, "0123456789", 3, "my note")
        .await
        .unwrap();
    let request = &server.requests()[0];
    assert_eq!(request.method, "POST");
    assert_eq!(
        request.target,
        "/gallerypopups.php?gid=42&t=0123456789&act=addfav"
    );
    assert_eq!(
        request.body_text(),
        "favcat=3&favnote=my+note&apply=Apply+Changes&update=1"
    );
    assert_eq!(
        request.header("Referer"),
        Some("https://e-hentai.org/gallerypopups.php?gid=42&t=0123456789&act=addfav")
    );
    assert_eq!(request.header("Origin"), Some("https://e-hentai.org"));
}

#[tokio::test]
async fn a_favorite_change_the_site_does_not_take_fails() {
    for status in [302, 403, 500, 503] {
        let (engine, _server) = answering(move |_| Reply::status(status, POPUP)).await;
        let result = engine.modify_favorite(PUBLIC, 42, "t", 3, "").await;
        assert!(
            matches!(result, Err(Error::HttpStatus(found)) if found == status),
            "{status}: {result:?}"
        );
    }
    let (engine, _server) =
        answering(|_| Reply::redirect("https://forums.e-hentai.org/bounce_login.php?b=d")).await;
    assert!(
        engine
            .modify_favorite(PUBLIC, 42, "t", 3, "")
            .await
            .is_err()
    );
    let (engine, _server) = serving("Your IP address has been temporarily banned").await;
    assert!(matches!(
        failure(engine.modify_favorite(PUBLIC, 42, "t", 3, "").await),
        Failure::IpBanned(_)
    ));
    let (engine, _server) = serving("").await;
    let result = engine.modify_favorite(PUBLIC, 42, "t", 3, "").await;
    assert!(matches!(result, Err(Error::EmptyResponse(_))), "{result:?}");
}

#[tokio::test]
async fn an_answer_over_the_body_limit_is_a_failure() {
    let limit = Config::new(CHROME).body_limit;
    let server = Server::start(move |_| Reply::ok(vec![b'x'; limit + 1])).await;
    let engine = Engine::new(routed(&server), Arc::new(MemoryJar::new())).unwrap();
    for result in [
        engine.modify_favorite(PUBLIC, 42, "t", 3, "").await,
        engine.modify_favorites(PUBLIC, &[42], 0, 3).await.map(drop),
    ] {
        assert!(
            matches!(
                result,
                Err(Error::Http(ehviewer_http::Error::BodyTooLarge { .. }))
            ),
            "{result:?}"
        );
    }
}

#[tokio::test]
async fn a_favorite_is_removed_with_the_removal_category() {
    let (engine, server) = serving(POPUP).await;
    engine
        .modify_favorite(EX, 42, "0123456789", -1, "")
        .await
        .unwrap();
    assert!(
        server.requests()[0]
            .body_text()
            .starts_with("favcat=favdel&")
    );
    assert_eq!(
        server.requests()[0].header("Origin"),
        Some("https://exhentai.org")
    );
}

#[tokio::test]
async fn a_category_outside_the_range_sends_nothing() {
    for category in [-2, 10] {
        let (engine, server) = serving("").await;
        let result = engine.modify_favorite(PUBLIC, 1, "t", category, "").await;
        assert_eq!(
            failure(result),
            Failure::Other(format!("Invalid dstCat: {category}"))
        );
        let result = engine.modify_favorites(PUBLIC, &[1], 0, category).await;
        assert!(matches!(failure(result), Failure::Other(_)));
        assert_eq!(server.requests(), [] as [_; 0]);
    }
}

#[tokio::test]
async fn a_favorite_that_cannot_be_sent_is_a_transport_error() {
    let result = unreachable_engine()
        .modify_favorite(PUBLIC, 1, "t", 0, "")
        .await;
    assert!(matches!(
        result,
        Err(Error::Http(ehviewer_http::Error::Connect(_)))
    ));
}

#[tokio::test]
async fn a_batch_move_posts_the_ids_and_returns_the_favorites_page() {
    let (engine, server) = serving(fixture("gallery_favorites.html")).await;
    let page = engine
        .modify_favorites(PUBLIC, &[7, 8], 1, 4)
        .await
        .unwrap();
    assert_eq!(
        page,
        favorites::parse(&fixture("gallery_favorites.html")).unwrap()
    );
    let request = &server.requests()[0];
    assert_eq!(request.method, "POST");
    assert_eq!(request.target, "/favorites.php?favcat=1");
    assert_eq!(
        request.body_text(),
        "ddact=fav4&modifygids%5B%5D=7&modifygids%5B%5D=8"
    );
    assert_eq!(
        request.header("Referer"),
        Some("https://e-hentai.org/favorites.php?favcat=1")
    );
}

#[tokio::test]
async fn a_batch_delete_from_everywhere_has_no_source_category() {
    let (engine, server) = serving(fixture("gallery_favorites.html")).await;
    engine.modify_favorites(PUBLIC, &[7], -1, -1).await.unwrap();
    let request = &server.requests()[0];
    assert_eq!(request.target, "/favorites.php");
    assert_eq!(request.body_text(), "ddact=delete&modifygids%5B%5D=7");
}

#[tokio::test]
async fn a_batch_answer_that_is_not_a_page_is_the_parsers_failure() {
    let (engine, _server) = serving("<!doctype html><html><body></body></html>").await;
    assert!(matches!(
        failure(engine.modify_favorites(PUBLIC, &[7], 1, 4).await),
        Failure::NoHits | Failure::Other(_)
    ));
}

#[tokio::test(start_paused = true)]
async fn favorites_added_one_by_one_start_a_second_apart() {
    let (engine, server) = serving_without_timeouts(POPUP).await;
    let started = tokio::time::Instant::now();
    engine
        .add_favorites(
            PUBLIC,
            &[(1, "aaaaaaaaaa".to_owned()), (2, "bbbbbbbbbb".to_owned())],
            2,
        )
        .await
        .unwrap();
    assert!(started.elapsed() >= std::time::Duration::from_millis(1900));
    let requests = server.requests();
    assert_eq!(requests.len(), 2);
    assert!(requests[0].target.contains("gid=1&"));
    assert!(requests[1].target.contains("gid=2&"));
    assert!(requests[1].body_text().starts_with("favcat=2&favnote=&"));
}

#[tokio::test]
async fn adding_stops_at_the_first_failure() {
    let result = unreachable_engine()
        .add_favorites(PUBLIC, &[(1, "t".to_owned()), (2, "t".to_owned())], 2)
        .await;
    assert!(matches!(result, Err(Error::Http(_))));
    let (engine, server) = serving("").await;
    let result = engine
        .add_favorites(PUBLIC, &[(1, "t".to_owned())], 10)
        .await;
    assert!(matches!(failure(result), Failure::Other(_)));
    assert_eq!(server.requests(), [] as [_; 0]);
}
