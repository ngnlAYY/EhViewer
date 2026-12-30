use ehviewer_domain::session::Failure;
use ehviewer_engine::Error;
use ehviewer_http::ApiKey;
use ehviewer_net::gallery::{comment_vote, comments, rate, tag_vote};
use ehviewer_testing::Reply;

use crate::support::{EX, PUBLIC, answering, failure, fixture, serving, unreachable_engine};

const GALLERY: &str = "https://e-hentai.org/g/42/0123456789/";
const DETAIL: &str = "https://e-hentai.org/g/42/0123456789";

#[tokio::test]
async fn a_comment_is_posted_and_the_page_it_redirects_to_is_read() {
    let (engine, server) = answering(|request| match request.method.as_str() {
        "POST" => Reply::redirect("https://e-hentai.org/g/42/0123456789/?comments=1"),
        _ => Reply::ok(fixture("gallery_comments.html")),
    })
    .await;
    let page = engine
        .comment_gallery(PUBLIC, GALLERY, "Nice & good", None)
        .await
        .unwrap();
    assert_eq!(
        page,
        comments::parse(&fixture("gallery_comments.html")).unwrap()
    );
    let requests = server.requests();
    assert_eq!(requests[0].method, "POST");
    assert_eq!(requests[0].path(), "/g/42/0123456789/");
    assert_eq!(requests[0].body_text(), "commenttext_new=Nice+%26+good");
    assert_eq!(requests[0].header("Referer"), Some(GALLERY));
    assert_eq!(requests[0].header("Origin"), Some("https://e-hentai.org"));
    assert_eq!(requests[1].method, "GET");
    assert_eq!(requests[1].target, "/g/42/0123456789/?comments=1");
    assert_eq!(requests[1].header("Referer"), Some(GALLERY));
}

#[tokio::test]
async fn a_relative_comment_redirect_is_resolved_against_the_gallery_url() {
    let (engine, server) = answering(|request| match request.method.as_str() {
        "POST" => Reply::redirect("/g/42/0123456789/?hc=1"),
        _ => Reply::ok(fixture("gallery_comments.html")),
    })
    .await;
    engine
        .comment_gallery(PUBLIC, GALLERY, "c", None)
        .await
        .unwrap();
    assert_eq!(server.requests()[1].target, "/g/42/0123456789/?hc=1");
}

#[tokio::test]
async fn a_comment_without_a_redirect_reads_the_gallery_page() {
    let (engine, server) = answering(|request| match request.method.as_str() {
        "POST" => Reply::ok("posted"),
        _ => Reply::ok(fixture("gallery_comments.html")),
    })
    .await;
    engine
        .comment_gallery(PUBLIC, GALLERY, "edited", Some(5))
        .await
        .unwrap();
    let requests = server.requests();
    assert_eq!(
        requests[0].body_text(),
        "commenttext_edit=edited&edit_comment=5"
    );
    assert_eq!(requests[1].target, "/g/42/0123456789/");
}

#[tokio::test]
async fn a_comment_page_the_site_refuses_is_the_parsers_failure() {
    let (engine, _server) = answering(|request| match request.method.as_str() {
        "POST" => Reply::ok("posted"),
        _ => Reply::ok(fixture("gallery_comments_warning.html")),
    })
    .await;
    let result = engine.comment_gallery(PUBLIC, GALLERY, "c", None).await;
    assert_eq!(
        failure(result),
        Failure::Other("Comment access denied".to_owned())
    );
}

#[tokio::test]
async fn a_comment_that_cannot_be_posted_is_a_transport_error() {
    let result = unreachable_engine()
        .comment_gallery(PUBLIC, GALLERY, "c", None)
        .await;
    assert!(matches!(result, Err(Error::Http(_))));
}

#[tokio::test]
async fn a_rating_is_signed_and_rounded_up_to_half_stars() {
    let (engine, server) = serving(fixture("gallery_rate.json")).await;
    let rating = engine
        .rate_gallery(PUBLIC, &ApiKey::new(9, "key"), 42, "0123456789", 4.3)
        .await
        .unwrap();
    assert_eq!(rating, rate::parse(&fixture("gallery_rate.json")).unwrap());
    let request = &server.requests()[0];
    assert_eq!(request.method, "POST");
    assert_eq!(request.path(), "/api.php");
    assert_eq!(request.header("Content-Type"), Some("application/json"));
    assert_eq!(request.header("Referer"), Some(DETAIL));
    assert_eq!(
        request.body_text(),
        r#"{"method":"rategallery","apiuid":9,"apikey":"key","gid":42,"token":"0123456789","rating":9}"#
    );
}

#[tokio::test]
async fn a_rating_the_site_rejects_is_the_parsers_failure() {
    let (engine, _server) = serving(r#"{"error":"nope"}"#).await;
    let result = engine
        .rate_gallery(PUBLIC, &ApiKey::new(9, "key"), 42, "0123456789", 4.0)
        .await;
    assert!(matches!(failure(result), Failure::Other(_)));
}

#[tokio::test]
async fn a_comment_vote_is_signed_and_returns_the_new_score() {
    let (engine, server) = serving(fixture("gallery_comment_vote.json")).await;
    let vote = engine
        .vote_comment(EX, &ApiKey::new(9, "key"), 42, "0123456789", 77, -1)
        .await
        .unwrap();
    assert_eq!(
        vote,
        comment_vote::parse(&fixture("gallery_comment_vote.json")).unwrap()
    );
    let request = &server.requests()[0];
    assert_eq!(request.header("Origin"), Some("https://exhentai.org"));
    assert_eq!(
        request.body_text(),
        r#"{"method":"votecomment","apiuid":9,"apikey":"key","gid":42,"token":"0123456789","comment_id":77,"comment_vote":-1}"#
    );
}

#[tokio::test]
async fn a_comment_vote_the_site_rejects_is_the_parsers_failure() {
    let (engine, _server) = serving("[]").await;
    let result = engine
        .vote_comment(PUBLIC, &ApiKey::new(9, "key"), 42, "0123456789", 77, 1)
        .await;
    assert!(matches!(failure(result), Failure::Other(_)));
}

#[tokio::test]
async fn a_tag_vote_is_signed_and_returns_the_tags() {
    let (engine, server) = serving(fixture("gallery_tag_vote.json")).await;
    let tags = engine
        .vote_tag(
            PUBLIC,
            &ApiKey::new(9, "key"),
            42,
            "0123456789",
            "artist:alice",
            1,
        )
        .await
        .unwrap();
    assert_eq!(
        tags,
        tag_vote::parse(&fixture("gallery_tag_vote.json")).unwrap()
    );
    assert_eq!(
        server.requests()[0].body_text(),
        r#"{"method":"taggallery","apiuid":9,"apikey":"key","gid":42,"token":"0123456789","tags":"artist:alice","vote":1}"#
    );
}

#[tokio::test]
async fn a_tag_vote_the_site_rejects_shows_its_message() {
    let (engine, _server) = serving(r#"{"error":"The tag is invalid"}"#).await;
    let result = engine
        .vote_tag(PUBLIC, &ApiKey::new(9, "key"), 42, "0123456789", "bad", 1)
        .await;
    assert_eq!(
        failure(result),
        Failure::Other("The tag is invalid".to_owned())
    );
}

#[tokio::test]
async fn a_comment_the_site_does_not_take_fails() {
    let (engine, server) = answering(|request| match request.method.as_str() {
        "POST" => Reply::status(503, "unavailable"),
        _ => Reply::ok(fixture("gallery_comments.html")),
    })
    .await;
    let result = engine.comment_gallery(PUBLIC, GALLERY, "c", None).await;
    assert!(matches!(result, Err(Error::HttpStatus(503))), "{result:?}");
    assert_eq!(server.requests().len(), 1);
}
