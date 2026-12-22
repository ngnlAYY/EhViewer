//! Gallery lists and favorites pages.

use ehviewer_data::Error;
use ehviewer_preferences::preferences::Value;
use ehviewer_storage::lists::{Filter, FilterMode};
use ehviewer_testing::{Recorded, Reply};

use crate::support::{FAVORITES_URL, Harness, LIST_URL, site, unrated_list};

const RATED: i64 = 123_456;
const PLAIN: i64 = 654_321;

fn filter(mode: FilterMode, text: &str, enable: bool) -> Filter {
    Filter {
        mode,
        text: text.to_owned(),
        enable,
        id: None,
    }
}

fn unrated_site(request: &Recorded) -> Reply {
    if request.path() == "/" {
        Reply::ok(unrated_list())
    } else {
        site(request)
    }
}

fn ids(page: &ehviewer_domain::contracts::GalleryPage) -> Vec<i64> {
    page.items
        .iter()
        .map(|gallery| gallery.gallery_id)
        .collect()
}

fn api_requests(harness: &Harness) -> Vec<Recorded> {
    harness
        .server
        .requests()
        .into_iter()
        .filter(|request| request.path() == "/api.php")
        .collect()
}

#[tokio::test]
async fn a_list_without_missing_metadata_infers_the_language_from_title_and_tags() {
    let harness = Harness::with(&[], unrated_site).await;
    let page = harness.data.gallery_list(LIST_URL).await.unwrap();
    assert_eq!(ids(&page), vec![RATED, PLAIN]);
    assert_eq!(page.items[0].language.as_deref(), Some("EN"));
    assert_eq!(page.items[1].language, None);
    assert_eq!(page.previous.as_deref(), Some("10-2"));
    assert_eq!(page.next.as_deref(), Some("20"));
    assert_eq!(api_requests(&harness), [] as [_; 0]);
}

#[tokio::test]
async fn a_rated_gallery_requests_the_metadata_with_the_list_url_as_referer() {
    let harness = Harness::start().await;
    let page = harness.data.gallery_list(LIST_URL).await.unwrap();
    let requests = api_requests(&harness);
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].header("Referer"), Some(LIST_URL));
    // The metadata names other galleries; a fetched list keeps its languages.
    assert_eq!(page.items[0].language, None);
}

#[tokio::test]
async fn the_metadata_fill_renders_the_posted_time_in_local_time() {
    let harness = Harness::with(&[], |request| match request.path() {
        "/api.php" => Reply::ok(
            crate::support::fixture("gallery_metadata.json")
                .replace("\"gid\": 101", "\"gid\": 123456"),
        ),
        _ => site(request),
    })
    .await;
    let page = harness.data.gallery_list(LIST_URL).await.unwrap();
    assert_eq!(page.items[0].posted, "2023-11-15 06:13");
    assert_eq!(page.items[0].language.as_deref(), Some("EN"));
}

#[tokio::test]
async fn page_counts_wanted_and_missing_request_the_metadata() {
    let harness = Harness::with(&[], unrated_site).await;
    harness
        .data
        .add_filter(&filter(FilterMode::Title, "title", true))
        .unwrap();
    // Only the gallery without a page count remains.
    let page = harness.data.gallery_list(LIST_URL).await.unwrap();
    assert_eq!(ids(&page), vec![PLAIN]);
    assert_eq!(api_requests(&harness).len(), 1);
}

#[tokio::test]
async fn page_counts_not_shown_need_no_request() {
    let harness = Harness::with(
        &[("show_gallery_pages", Value::Boolean(false))],
        unrated_site,
    )
    .await;
    harness
        .data
        .add_filter(&filter(FilterMode::Title, "title", true))
        .unwrap();
    let page = harness.data.gallery_list(LIST_URL).await.unwrap();
    assert_eq!(ids(&page), vec![PLAIN]);
    assert_eq!(api_requests(&harness), [] as [_; 0]);
}

#[tokio::test]
async fn a_tag_filter_requests_the_metadata_when_no_gallery_shows_tags() {
    let settings = [("show_gallery_pages", Value::Boolean(false))];
    let enabled = Harness::with(&settings, unrated_site).await;
    enabled
        .data
        .add_filter(&filter(FilterMode::Uploader, "Alice & Bob", true))
        .unwrap();
    enabled
        .data
        .add_filter(&filter(FilterMode::Tag, "artist:other", true))
        .unwrap();
    enabled.data.gallery_list(LIST_URL).await.unwrap();
    assert_eq!(api_requests(&enabled).len(), 1);

    let disabled = Harness::with(&settings, unrated_site).await;
    disabled
        .data
        .add_filter(&filter(FilterMode::Uploader, "Alice & Bob", true))
        .unwrap();
    disabled
        .data
        .add_filter(&filter(FilterMode::Tag, "artist:other", false))
        .unwrap();
    disabled.data.gallery_list(LIST_URL).await.unwrap();
    assert_eq!(api_requests(&disabled), [] as [_; 0]);
}

#[tokio::test]
async fn a_tag_filter_needs_no_request_when_a_gallery_shows_tags() {
    let harness = Harness::with(
        &[("show_gallery_pages", Value::Boolean(false))],
        unrated_site,
    )
    .await;
    harness
        .data
        .add_filter(&filter(FilterMode::Tag, "artist:other", true))
        .unwrap();
    harness.data.gallery_list(LIST_URL).await.unwrap();
    assert_eq!(api_requests(&harness), [] as [_; 0]);
}

#[tokio::test]
async fn title_and_uploader_filters_drop_galleries_before_the_metadata_fill() {
    let harness = Harness::with(&[], unrated_site).await;
    harness
        .data
        .add_filter(&filter(FilterMode::Title, "TITLE &", true))
        .unwrap();
    harness
        .data
        .add_filter(&filter(FilterMode::Uploader, "(Disowned)", false))
        .unwrap();
    let page = harness.data.gallery_list(LIST_URL).await.unwrap();
    assert_eq!(ids(&page), vec![PLAIN]);

    let by_uploader = Harness::with(&[], unrated_site).await;
    by_uploader
        .data
        .add_filter(&filter(FilterMode::Uploader, "(Disowned)", true))
        .unwrap();
    let page = by_uploader.data.gallery_list(LIST_URL).await.unwrap();
    assert_eq!(ids(&page), vec![RATED]);
}

#[tokio::test]
async fn tag_and_namespace_filters_drop_galleries_after_the_metadata_fill() {
    let harness = Harness::with(&[], unrated_site).await;
    harness
        .data
        .add_filter(&filter(FilterMode::Tag, "Artist:Sample", true))
        .unwrap();
    let page = harness.data.gallery_list(LIST_URL).await.unwrap();
    assert_eq!(ids(&page), vec![PLAIN]);

    let by_namespace = Harness::with(&[], unrated_site).await;
    by_namespace
        .data
        .add_filter(&filter(FilterMode::TagNamespace, "language", true))
        .unwrap();
    let page = by_namespace.data.gallery_list(LIST_URL).await.unwrap();
    assert_eq!(ids(&page), vec![PLAIN]);
}

#[tokio::test]
async fn a_list_the_filters_empty_has_no_neighbours() {
    let harness = Harness::with(&[], unrated_site).await;
    harness
        .data
        .add_filter(&filter(FilterMode::Title, "title", true))
        .unwrap();
    harness
        .data
        .add_filter(&filter(FilterMode::Title, "minimal", true))
        .unwrap();
    let page = harness.data.gallery_list(LIST_URL).await.unwrap();
    assert_eq!(page.items, [] as [_; 0]);
    assert_eq!(page.previous, None);
    assert_eq!(page.next, None);
}

#[tokio::test]
async fn an_unfavorited_gallery_that_is_a_local_favorite_shows_the_local_slot() {
    let harness = Harness::with(&[], unrated_site).await;
    let mut local = crate::support::listed();
    local.truncate(2);
    harness.data.add_local_favorites(&local).unwrap();
    let page = harness.data.gallery_list(LIST_URL).await.unwrap();
    // The cloud favorite keeps its category; the unfavorited one becomes local.
    assert_eq!(page.items[0].favorite_slot, 0);
    assert_eq!(page.items[1].favorite_slot, -1);

    let plain = Harness::with(&[], unrated_site).await;
    let page = plain.data.gallery_list(LIST_URL).await.unwrap();
    assert_eq!(page.items[1].favorite_slot, -2);
}

#[tokio::test]
async fn list_failures_are_the_engines() {
    let harness = Harness::with(&[], |_| Reply::status(500, "<html>error</html>")).await;
    assert!(matches!(
        harness.data.gallery_list(LIST_URL).await,
        Err(Error::Engine(ehviewer_engine::Error::HttpStatus(500)))
    ));
}

#[tokio::test]
async fn a_setting_of_the_wrong_type_stops_the_list_before_any_request() {
    let harness = Harness::with(&[("gallery_site_2", Value::Boolean(true))], site).await;
    assert!(matches!(
        harness.data.gallery_list(LIST_URL).await,
        Err(Error::SettingType(_))
    ));
    assert_eq!(harness.server.requests(), [] as [_; 0]);
}

#[tokio::test]
async fn the_exhentai_setting_sends_the_list_request_to_that_site() {
    let harness = Harness::with(&[("gallery_site_2", Value::Integer(1))], unrated_site).await;
    harness
        .data
        .gallery_list("https://exhentai.org/")
        .await
        .unwrap();
    let request = &harness.server.requests()[0];
    assert!(
        request
            .header("Referer")
            .is_some_and(|referer| referer.contains("exhentai"))
    );
}

#[tokio::test]
async fn a_favorites_page_is_not_filtered_and_marks_local_favorites() {
    let harness = Harness::start().await;
    harness
        .data
        .add_filter(&filter(FilterMode::Title, "minimal", true))
        .unwrap();
    harness
        .data
        .add_local_favorites(&crate::support::listed())
        .unwrap();
    let page = harness.data.favorites(FAVORITES_URL).await.unwrap();
    assert_eq!(page.page.items.len(), 2);
    assert_eq!(page.page.items[1].favorite_slot, -1);
    // The rated gallery asks for metadata; the categories are not stored.
    assert_eq!(api_requests(&harness).len(), 1);
    assert_eq!(
        harness.data.settings().favorite_category(1).unwrap(),
        "Favorites 1"
    );
}

#[tokio::test]
async fn a_cloud_favorites_page_stores_its_categories_counts_and_total() {
    let harness = Harness::start().await;
    let page = harness.data.cloud_favorites(FAVORITES_URL).await.unwrap();
    let settings = harness.data.settings();
    assert_eq!(settings.favorite_categories().unwrap(), page.categories);
    assert_eq!(settings.favorite_counts().unwrap(), page.counts);
    assert_eq!(settings.favorite_cloud_count().unwrap(), 45);
}

#[tokio::test]
async fn a_favorites_page_without_ten_categories_is_not_remembered() {
    let harness = Harness::start().await;
    let mut page = harness.data.favorites(FAVORITES_URL).await.unwrap();
    page.categories.pop();
    page.counts.pop();
    assert!(matches!(
        harness.data.remember_favorites(&page),
        Err(Error::FavoriteCategories)
    ));
}

fn query(mode: i32) -> ehviewer_net::gallery::list_url_parser::GalleryListUrlState {
    ehviewer_net::gallery::list_url_parser::GalleryListUrlState {
        mode,
        previous: None,
        next: None,
        seek: None,
        range: 0,
        category: -1,
        keyword: None,
        image_hash: None,
        language: -1,
        advanced_search: -1,
        minimum_rating: -1,
        page_from: -1,
        page_to: -1,
    }
}

#[tokio::test]
async fn the_list_url_follows_the_stored_site_the_session_and_the_language() {
    let guest = Harness::start().await;
    let mut home = query(0);
    assert_eq!(
        guest.data.list_url(&home, false).unwrap(),
        "https://e-hentai.org/?f_cats=767"
    );
    assert_eq!(
        guest.data.list_url(&home, true).unwrap(),
        "https://e-hentai.org/"
    );

    let signed_in = Harness::with(
        &[
            ("gallery_site_2", Value::Integer(1)),
            ("has_signed_in", Value::Boolean(true)),
        ],
        site,
    )
    .await;
    home.keyword = Some("cats".to_owned());
    home.language = 1;
    home.next = Some("20-1".to_owned());
    assert_eq!(
        signed_in.data.list_url(&home, false).unwrap(),
        "https://exhentai.org/?f_search=language%3Achinese+cats&next=20-1"
    );
    home.language = 14;
    assert_eq!(
        signed_in.data.list_url(&home, false).unwrap(),
        "https://exhentai.org/?f_search=cats&next=20-1"
    );
}

#[tokio::test]
async fn a_list_url_needs_a_known_mode_and_the_keyword_its_mode_reads() {
    let harness = Harness::start().await;
    assert!(matches!(
        harness.data.list_url(&query(7), false),
        Err(Error::InvalidInput)
    ));
    assert!(matches!(
        harness.data.list_url(&query(1), false),
        Err(Error::Engine(_))
    ));
    let mut toplist = query(6);
    toplist.keyword = Some("11".to_owned());
    toplist.seek = Some("3".to_owned());
    assert_eq!(
        harness.data.list_url(&toplist, false).unwrap(),
        "https://e-hentai.org/toplist.php?tl=11&p=3"
    );
    for (mode, expected) in [
        (5, "https://e-hentai.org/watched?f_cats=767"),
        (3, "https://e-hentai.org/popular"),
    ] {
        assert_eq!(
            harness.data.list_url(&query(mode), false).unwrap(),
            expected
        );
    }
}

#[tokio::test]
async fn the_favorites_url_follows_the_stored_site_and_the_cursors() {
    use ehviewer_domain::catalog_state::Navigation;
    let navigation = Navigation {
        next: Some("30-2".to_owned()),
        ..Navigation::default()
    };
    let harness = Harness::start().await;
    assert_eq!(
        harness.data.favorites_url(-1, None, &navigation).unwrap(),
        "https://e-hentai.org/favorites.php?favcat=all&next=30-2"
    );
    let ex = Harness::with(&[("gallery_site_2", Value::Integer(1))], site).await;
    assert_eq!(
        ex.data
            .favorites_url(3, Some("a b"), &Navigation::default())
            .unwrap(),
        "https://exhentai.org/favorites.php?favcat=3&f_search=a+b"
    );
}
