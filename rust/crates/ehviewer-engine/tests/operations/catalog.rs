use ehviewer_domain::contracts::GalleryItemSummary;
use ehviewer_domain::session::Failure;
use ehviewer_net::gallery::{detail, favorites, list, metadata, preview};
use ehviewer_testing::Reply;

use crate::support::{EX, PUBLIC, answering, failure, fixture, serving, serving_without_timeouts};

const SHELL: &str = "<!doctype html><html><body>BODY</body></html>";

fn page(body: &str) -> String {
    SHELL.replace("BODY", body)
}

#[tokio::test]
async fn a_gallery_list_is_the_parsers_page() {
    let (engine, server) = serving(fixture("gallery_list.html")).await;
    let page = engine
        .gallery_list(EX, "https://exhentai.org/?f_search=a%20b&page=1")
        .await
        .unwrap();
    assert_eq!(page, list::parse(&fixture("gallery_list.html")).unwrap());
    let request = &server.requests()[0];
    assert_eq!(request.target, "/?f_search=a%20b&page=1");
    assert_eq!(request.header("Referer"), Some("https://exhentai.org"));
}

#[tokio::test]
async fn a_gallery_list_reports_the_empty_results_the_site_names() {
    let url = "https://e-hentai.org/";
    let (engine, _server) = serving(page("<div class='itg'></div>")).await;
    assert_eq!(
        failure(engine.gallery_list(PUBLIC, url).await),
        Failure::NoHits
    );
    let (engine, _server) = serving(page(
        "<p class='searchwarn'>You do not have any watched tags</p>",
    ))
    .await;
    assert_eq!(
        failure(engine.gallery_list(PUBLIC, url).await),
        Failure::NoWatched
    );
    let (engine, _server) = serving(page("<p class='searchwarn'>Invalid query</p>")).await;
    assert_eq!(
        failure(engine.gallery_list(PUBLIC, url).await),
        Failure::Other("Invalid query".to_owned())
    );
    let (engine, _server) = serving("Your IP address has been banned").await;
    assert_eq!(
        failure(engine.gallery_list(PUBLIC, url).await),
        Failure::IpBanned("Your IP address has been banned".to_owned())
    );
}

#[tokio::test]
async fn a_gallery_detail_is_the_parsers_page() {
    let (engine, _server) = serving(fixture("gallery_detail.html")).await;
    let page = engine
        .gallery_detail(PUBLIC, "https://e-hentai.org/g/42/0123456789/")
        .await
        .unwrap();
    assert_eq!(
        page,
        detail::parse(&fixture("gallery_detail.html")).unwrap()
    );
}

#[tokio::test]
async fn a_removed_gallery_is_unavailable() {
    let (engine, _server) = serving(page("<div class='d'>Gallery removed by uploader</div>")).await;
    let result = engine
        .gallery_detail(PUBLIC, "https://e-hentai.org/g/42/0123456789/")
        .await;
    assert!(matches!(failure(result), Failure::GalleryUnavailable(_)));
}

#[tokio::test]
async fn a_removed_gallery_stays_unavailable_behind_a_bad_status() {
    let (engine, _server) = answering(|_| {
        Reply::status(
            404,
            page("<div class='d'>Gallery removed by uploader</div>"),
        )
    })
    .await;
    let result = engine
        .gallery_detail(PUBLIC, "https://e-hentai.org/g/42/0123456789/")
        .await;
    assert!(matches!(failure(result), Failure::GalleryUnavailable(_)));
}

#[tokio::test]
async fn previews_are_the_parsers_page() {
    let (engine, _server) = serving(fixture("gallery_preview.html")).await;
    let page = engine
        .previews(PUBLIC, "https://e-hentai.org/g/42/0123456789/?p=1")
        .await
        .unwrap();
    assert_eq!(
        page,
        preview::parse(&fixture("gallery_preview.html")).unwrap()
    );
    let (engine, _server) = serving(fixture("gallery_preview_unavailable.html")).await;
    let result = engine
        .previews(PUBLIC, "https://e-hentai.org/g/42/0123456789/?p=1")
        .await;
    assert!(matches!(failure(result), Failure::GalleryUnavailable(_)));
}

#[tokio::test]
async fn the_favorites_page_is_the_parsers_page() {
    let (engine, _server) = serving(fixture("gallery_favorites.html")).await;
    let page = engine
        .favorites(PUBLIC, "https://e-hentai.org/favorites.php")
        .await
        .unwrap();
    assert_eq!(
        page,
        favorites::parse(&fixture("gallery_favorites.html")).unwrap()
    );
    let (engine, _server) = serving(fixture("gallery_list.html")).await;
    let result = engine
        .favorites(PUBLIC, "https://e-hentai.org/favorites.php")
        .await;
    assert!(matches!(
        failure(result),
        Failure::Other(_) | Failure::NoHits
    ));
}

#[tokio::test]
async fn the_favorite_note_is_the_popups_text() {
    let (engine, server) =
        serving(page("<textarea name='favnote'>Note &amp; more</textarea>")).await;
    let note = engine
        .favorite_note(PUBLIC, 42, "0123456789")
        .await
        .unwrap();
    assert_eq!(note, "Note & more");
    let request = &server.requests()[0];
    assert_eq!(
        request.target,
        "/gallerypopups.php?gid=42&t=0123456789&act=addfav"
    );
    assert_eq!(
        request.header("Referer"),
        Some("https://e-hentai.org/g/42/0123456789")
    );
}

#[tokio::test]
async fn a_popup_without_a_note_field_is_a_parse_failure() {
    let (engine, _server) = serving(page("nothing")).await;
    assert!(matches!(
        engine.favorite_note(PUBLIC, 42, "0123456789").await,
        Err(ehviewer_engine::Error::ParseFailure)
    ));
}

fn gallery(gid: i64, token: &str) -> GalleryItemSummary {
    let mut summary = list::parse(&fixture("gallery_list.html"))
        .unwrap()
        .items
        .remove(0);
    summary.gallery_id = gid;
    token.clone_into(&mut summary.token);
    "old".clone_into(&mut summary.title);
    summary
}

#[tokio::test]
async fn the_metadata_fill_copies_each_entry_onto_the_first_gallery_with_its_id() {
    let (engine, server) = serving(fixture("gallery_metadata.json")).await;
    let mut galleries = vec![
        gallery(101, "aaaaaaaaaa"),
        gallery(101, "bbbbbbbbbb"),
        gallery(5, "c"),
    ];
    engine
        .fill_gallery_list(
            PUBLIC,
            &mut galleries,
            Some("https://e-hentai.org/?page=2"),
            |time| format!("at {time}"),
        )
        .await
        .unwrap();
    let batch = metadata::parse(&fixture("gallery_metadata.json")).unwrap();
    let item = &batch.items[0];
    assert_eq!(galleries[0].title, item.title);
    assert_eq!(
        galleries[0].title_japanese.as_deref(),
        Some(item.title_japanese.as_str())
    );
    assert_eq!(galleries[0].category, item.category);
    assert_eq!(galleries[0].thumbnail_key, item.thumbnail_key);
    assert_eq!(galleries[0].uploader, item.uploader);
    assert_eq!(galleries[0].posted, "at 1700000000");
    assert_eq!(galleries[0].tags, item.tags);
    assert_eq!(galleries[0].page_count, 12);
    assert_eq!(galleries[0].language.as_deref(), Some("EN"));
    assert_eq!(galleries[1].title, "old");
    assert_eq!(galleries[2].title, "old");
    let request = &server.requests()[0];
    assert_eq!(request.method, "POST");
    assert_eq!(request.path(), "/api.php");
    assert_eq!(request.header("Content-Type"), Some("application/json"));
    assert_eq!(
        request.header("Referer"),
        Some("https://e-hentai.org/?page=2")
    );
    assert_eq!(request.header("Origin"), Some("https://e-hentai.org"));
    assert_eq!(
        request.body_text(),
        r#"{"method":"gdata","gidlist":[[101,"aaaaaaaaaa"],[101,"bbbbbbbbbb"],[5,"c"]],"namespace":1}"#
    );
}

#[tokio::test]
async fn the_metadata_fill_of_an_empty_list_sends_nothing() {
    let (engine, server) = serving("").await;
    engine
        .fill_gallery_list(PUBLIC, &mut [], None, |_| String::new())
        .await
        .unwrap();
    assert_eq!(server.requests(), [] as [_; 0]);
}

#[tokio::test(start_paused = true)]
async fn the_metadata_fill_batches_galleries_by_25_and_waits_between_waves_of_five() {
    let (engine, server) = serving_without_timeouts(r#"{"gmetadata":[]}"#).await;
    let mut galleries: Vec<_> = (0..126).map(|gid| gallery(gid, "tttttttttt")).collect();
    let started = tokio::time::Instant::now();
    engine
        .fill_gallery_list(EX, &mut galleries, None, |_| String::new())
        .await
        .unwrap();
    assert!(started.elapsed() >= std::time::Duration::from_secs(5));
    let counts: Vec<usize> = server
        .requests()
        .iter()
        .map(|request| request.body_text().matches("],[").count() + 1)
        .collect();
    assert_eq!(counts[5], 1);
    assert!(counts[..5].iter().all(|count| *count == 25), "{counts:?}");
    assert_eq!(
        server.requests()[0].header("Origin"),
        Some("https://exhentai.org")
    );
}

#[tokio::test(start_paused = true)]
async fn the_metadata_fill_stops_at_the_first_failing_wave() {
    let (engine, server) = serving_without_timeouts("not json").await;
    let mut galleries: Vec<_> = (0..126).map(|gid| gallery(gid, "tttttttttt")).collect();
    let started = tokio::time::Instant::now();
    let result = engine
        .fill_gallery_list(PUBLIC, &mut galleries, None, |_| String::new())
        .await;
    assert!(matches!(failure(result), Failure::Other(_)));
    assert!(started.elapsed() < std::time::Duration::from_secs(5));
    assert!(server.requests().len() <= 5);
}
