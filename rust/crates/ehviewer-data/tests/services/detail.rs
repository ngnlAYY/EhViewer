//! The gallery detail: preparation, comments, the event notice and the cache.

use std::sync::{Arc, Mutex};

use ehviewer_data::{Data, Error};
use ehviewer_domain::contracts::GalleryDetailPage;
use ehviewer_domain::gallery_filter::Mode;
use ehviewer_locks::Locked as _;
use ehviewer_net::gallery::detail;
use ehviewer_preferences::preferences::Value;
use ehviewer_storage::lists::Filter;
use ehviewer_testing::{Recorded, Reply};

use crate::support::{DETAIL_URL, Harness, TODAY, fixture, site};

fn page() -> GalleryDetailPage {
    detail::parse(&fixture("gallery_detail.html")).expect("detail")
}

/// Reads the detail page and collects the notices of the read.
async fn read(data: &Data) -> (Result<GalleryDetailPage, Error>, Vec<String>) {
    let notices = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&notices);
    let page = data
        .gallery_detail(DETAIL_URL, move |notice| {
            sink.locked().push(notice.to_owned());
        })
        .await;
    let notices = notices.locked().clone();
    (page, notices)
}

fn monster_site(request: &Recorded) -> Reply {
    if request.path().starts_with("/g/") {
        Reply::ok(
            fixture("gallery_detail.html")
                .replace("Event &amp; reward", "You have encountered a monster!"),
        )
    } else {
        site(request)
    }
}

#[test]
fn the_fixture_is_a_favorited_english_gallery() {
    let page = page();
    assert_eq!(page.detail.gallery_info.favorite_slot, 0);
    assert_eq!(page.detail.language.as_deref(), Some("English"));
}

#[tokio::test]
async fn a_page_shows_its_language_code_and_its_tags_in_group_order() {
    let harness = Harness::start().await;
    let mut page = page();
    harness.data.fill_detail(&mut page).unwrap();
    let info = &page.detail.gallery_info;
    assert_eq!(info.language.as_deref(), Some("EN"));
    assert_eq!(info.tags, vec!["Alice & Bob", "_Second Artist", "english"]);
    assert_eq!(info.favorite_slot, 0);
}

#[tokio::test]
async fn an_unsupported_language_label_leaves_the_language() {
    let harness = Harness::start().await;
    let mut page = page();
    page.detail.language = Some("Klingon".to_owned());
    page.detail.gallery_info.language = Some("XX".to_owned());
    harness.data.fill_detail(&mut page).unwrap();
    assert_eq!(page.detail.gallery_info.language.as_deref(), Some("XX"));
    page.detail.language = None;
    harness.data.fill_detail(&mut page).unwrap();
    assert_eq!(page.detail.gallery_info.language.as_deref(), Some("XX"));
}

#[tokio::test]
async fn an_unfavorited_local_favorite_shows_the_local_slot() {
    let harness = Harness::start().await;
    let mut page = page();
    page.detail.gallery_info.favorite_slot = -2;
    harness.data.fill_detail(&mut page).unwrap();
    assert_eq!(page.detail.gallery_info.favorite_slot, -2);
    harness
        .data
        .add_local_favorites(std::slice::from_ref(&page.detail.gallery_info))
        .unwrap();
    harness.data.fill_detail(&mut page).unwrap();
    assert_eq!(page.detail.gallery_info.favorite_slot, -1);
    // A cloud favorite keeps its category whatever the local rows say.
    page.detail.gallery_info.favorite_slot = 3;
    harness.data.fill_detail(&mut page).unwrap();
    assert_eq!(page.detail.gallery_info.favorite_slot, 3);
}

#[tokio::test]
async fn a_loaded_detail_is_prepared_and_its_event_is_noted() {
    let harness = Harness::start().await;
    let (page, notices) = read(&harness.data).await;
    let page = page.unwrap();
    assert_eq!(page.detail.gallery_info.language.as_deref(), Some("EN"));
    assert_eq!(notices, [page.event_html.unwrap()]);
    assert_eq!(harness.data.settings().last_dawn_days().unwrap(), TODAY);
    assert_eq!(page.comments.comments.len(), 1);
}

#[tokio::test]
async fn a_read_that_fails_after_the_event_is_noted_still_notifies() {
    // The comment filter reads its threshold after the event is noted.
    let harness = Harness::with(
        &[("comment_threshold", Value::String("x".to_owned()))],
        site,
    )
    .await;
    let (page, notices) = read(&harness.data).await;
    assert!(matches!(page, Err(Error::SettingType(_))));
    assert_eq!(notices, ["<strong>Event &amp; reward</strong>"]);
    assert_eq!(harness.data.settings().last_dawn_days().unwrap(), TODAY);
}

#[tokio::test]
async fn a_detail_without_an_event_leaves_the_last_dawn_day() {
    let harness = Harness::with(&[], |request| {
        if request.path().starts_with("/g/") {
            Reply::ok(
                fixture("gallery_detail.html")
                    .replace("<div id=\"eventpane\">", "<div id=\"other\">"),
            )
        } else {
            site(request)
        }
    })
    .await;
    let (page, notices) = read(&harness.data).await;
    page.unwrap();
    assert_eq!(notices, [] as [String; 0]);
    assert_eq!(harness.data.settings().last_dawn_days().unwrap(), 0);
}

#[tokio::test]
async fn the_hidden_monster_event_is_noted_but_not_shown() {
    let harness = Harness::with(&[("hide_hv_events", Value::Boolean(true))], monster_site).await;
    let (page, notices) = read(&harness.data).await;
    page.unwrap();
    assert_eq!(notices, [] as [String; 0]);
    assert_eq!(harness.data.settings().last_dawn_days().unwrap(), TODAY);

    let shown = Harness::with(&[], monster_site).await;
    let (page, notices) = read(&shown.data).await;
    page.unwrap();
    assert_eq!(
        notices,
        ["<strong>You have encountered a monster!</strong>"]
    );
}

#[tokio::test]
async fn comments_of_a_loaded_detail_are_filtered_by_the_stored_filters() {
    let harness = Harness::start().await;
    harness
        .data
        .add_filter(&Filter {
            mode: Mode::Commenter,
            text: "Alice & Bob".to_owned(),
            enable: true,
            id: None,
        })
        .unwrap();
    let page = read(&harness.data).await.0.unwrap();
    assert_eq!(page.comments.comments, [] as [_; 0]);
}

#[tokio::test]
async fn detail_failures_are_the_engines() {
    let harness = Harness::with(&[], |_| Reply::status(404, "<html>missing</html>")).await;
    assert!(matches!(
        read(&harness.data).await.0,
        Err(Error::Engine(ehviewer_engine::Error::HttpStatus(404)))
    ));
}

#[tokio::test]
async fn a_cached_page_is_returned_until_it_is_forgotten() {
    let harness = Harness::start().await;
    assert_eq!(harness.data.cached_detail(42), None);
    harness.data.cache_detail(page());
    assert_eq!(harness.data.cached_detail(42).as_deref(), Some(&page()));
    harness.data.forget_detail(42);
    assert_eq!(harness.data.cached_detail(42), None);
}

#[tokio::test]
async fn twenty_five_pages_stay_cached() {
    let harness = Harness::start().await;
    for gallery_id in 0..26 {
        let mut next = page();
        next.detail.gallery_info.gallery_id = gallery_id;
        harness.data.cache_detail(next);
    }
    assert_eq!(harness.data.cached_detail(0), None);
    assert!((1..26).all(|gallery_id| harness.data.cached_detail(gallery_id).is_some()));
}
