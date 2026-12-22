use ehviewer_domain::session::{Failure, GallerySite};
use ehviewer_engine::Error;
use ehviewer_net::reader::{mpv, page};
use ehviewer_testing::Reply;

use crate::support::{EX, PUBLIC, answering, failure, fixture, serving};

const IMAGE: &str = "https://e-hentai.org/fullimg/42/page.jpg?nl=1";

#[tokio::test]
async fn the_original_image_location_is_returned_without_following_it() {
    let (engine, server) = answering(|_| Reply::redirect("https://img.example/image.jpg")).await;
    let location = engine
        .original_image_url(IMAGE, Some("https://e-hentai.org/s/aaaaaaaaaa/42-1"))
        .await
        .unwrap();
    assert_eq!(location, "https://img.example/image.jpg");
    let requests = server.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].target, "/fullimg/42/page.jpg?nl=1");
    assert_eq!(
        requests[0].header("Referer"),
        Some("https://e-hentai.org/s/aaaaaaaaaa/42-1")
    );
}

#[tokio::test]
async fn a_location_on_the_login_bounce_is_insufficient_gp() {
    let (engine, _server) =
        answering(|_| Reply::redirect("https://e-hentai.org/bounce_login.php?b=1")).await;
    assert!(matches!(
        engine.original_image_url(IMAGE, None).await,
        Err(Error::InsufficientGp)
    ));
}

#[tokio::test]
async fn an_answer_without_a_location_is_insufficient_gp_unless_a_response_fact_applies() {
    let (engine, _server) = serving("<html>nothing</html>").await;
    assert!(matches!(
        engine.original_image_url(IMAGE, None).await,
        Err(Error::InsufficientGp)
    ));
    let (engine, _server) = answering(|_| Reply::status(503, "<html>down</html>")).await;
    assert!(matches!(
        engine.original_image_url(IMAGE, None).await,
        Err(Error::HttpStatus(503))
    ));
    let (engine, _server) = serving("").await;
    assert!(matches!(
        engine.original_image_url(IMAGE, None).await,
        Err(Error::EmptyResponse(GallerySite::Public))
    ));
    let (engine, _server) =
        answering(|_| Reply::status(403, "<html>wait</html>").with("cf-mitigated", "challenge"))
            .await;
    assert!(matches!(
        engine.original_image_url(IMAGE, None).await,
        Err(Error::CloudflareChallenge)
    ));
}

#[tokio::test]
async fn the_page_tokens_come_from_the_multi_page_viewer() {
    let (engine, server) = serving(fixture("reader_mpv.html")).await;
    let tokens = engine.page_tokens(EX, 42, "0123456789").await.unwrap();
    assert_eq!(
        tokens,
        mpv::parse(&fixture("reader_mpv.html")).unwrap().tokens
    );
    assert_eq!(tokens, ["0123456789", "abcdef0123", "0123456789"]);
    let request = &server.requests()[0];
    assert_eq!(request.target, "/mpv/42/0123456789");
    assert_eq!(request.header("Referer"), Some("https://exhentai.org"));
}

#[tokio::test]
async fn a_viewer_without_an_image_list_is_the_parsers_failure() {
    let (engine, _server) = serving("<html><body>none</body></html>").await;
    assert!(matches!(
        failure(engine.page_tokens(PUBLIC, 42, "0123456789").await),
        Failure::Other(_)
    ));
}

#[tokio::test]
async fn a_reader_page_is_the_parsers_page() {
    let (engine, server) = serving(fixture("reader_page.html")).await;
    let url = "https://e-hentai.org/s/aaaaaaaaaa/42-1";
    let result = engine
        .gallery_page(PUBLIC, url, 42, "0123456789")
        .await
        .unwrap();
    assert_eq!(result, page::parse(&fixture("reader_page.html")).unwrap());
    let request = &server.requests()[0];
    assert_eq!(request.path(), "/s/aaaaaaaaaa/42-1");
    assert_eq!(
        request.header("Referer"),
        Some("https://e-hentai.org/g/42/0123456789")
    );
}

#[tokio::test]
async fn a_reader_page_with_a_blank_url_or_key_is_a_parse_failure() {
    let url = "https://e-hentai.org/s/aaaaaaaaaa/42-1";
    for body in [
        "<html><img src=\" \" style=\"x\"></html>",
        "<html><img src=\"a.jpg\" style=\"x\"><a onclick=\"return nl(' ')\"></a></html>",
    ] {
        let (engine, _server) = serving(body).await;
        let result = engine.gallery_page(PUBLIC, url, 42, "0123456789").await;
        assert!(matches!(result, Err(Error::ParseFailure)), "{body}");
    }
}

#[tokio::test]
async fn a_reader_page_without_an_image_is_the_parsers_failure() {
    let (engine, _server) = serving("<html><body>none</body></html>").await;
    let result = engine
        .gallery_page(PUBLIC, "https://e-hentai.org/s/a/42-1", 42, "0123456789")
        .await;
    assert!(matches!(failure(result), Failure::Other(_)));
}

#[tokio::test]
async fn a_reader_page_by_api_posts_the_page_request() {
    let (engine, server) = serving(fixture("reader_page.html")).await;
    let result = engine
        .gallery_page_api(
            PUBLIC,
            42,
            2,
            "bbbbbbbbbb",
            Some("show123"),
            Some("aaaaaaaaaa"),
        )
        .await
        .unwrap();
    assert_eq!(result, page::parse(&fixture("reader_page.html")).unwrap());
    let request = &server.requests()[0];
    assert_eq!(request.method, "POST");
    assert_eq!(request.path(), "/api.php");
    assert_eq!(
        request.body_text(),
        r#"{"method":"showpage","gid":42,"page":3,"imgkey":"bbbbbbbbbb","showkey":"show123"}"#
    );
    assert_eq!(
        request.header("Referer"),
        Some("https://e-hentai.org/s/aaaaaaaaaa/42-2")
    );
}

#[tokio::test]
async fn the_first_reader_page_by_api_has_no_page_referer() {
    let (engine, server) = serving(fixture("reader_page.html")).await;
    engine
        .gallery_page_api(EX, 42, 0, "bbbbbbbbbb", None, None)
        .await
        .unwrap();
    let request = &server.requests()[0];
    assert!(request.body_text().ends_with(r#""showkey":null}"#));
    assert_eq!(request.header("Referer"), None);
    assert_eq!(request.header("Origin"), Some("https://exhentai.org"));
}

#[tokio::test]
async fn a_gallery_token_is_the_first_the_api_lists() {
    let (engine, server) = serving(fixture("gallery_token.json")).await;
    let token = engine
        .gallery_token(PUBLIC, 618_395, "pagetoken1", 4)
        .await
        .unwrap();
    assert_eq!(token, "0439fa3666");
    assert_eq!(
        server.requests()[0].body_text(),
        r#"{"method":"gtoken","pagelist":[[618395,"pagetoken1",5]]}"#
    );
}

#[tokio::test]
async fn a_gallery_token_the_site_refuses_is_the_parsers_failure() {
    let (engine, _server) = serving(r#"{"tokenlist":[{"gid":1,"error":"x"}]}"#).await;
    let result = engine.gallery_token(PUBLIC, 1, "pagetoken1", 0).await;
    assert!(matches!(failure(result), Failure::Other(_)));
}
