use std::sync::Arc;

use ehviewer_domain::contracts::{GalleryDetailPage, GalleryItemSummary};
use ehviewer_domain::settings::catalog;
use ehviewer_effects::recorder::Recorder;
use ehviewer_effects::request::Uri;
use ehviewer_locks::Locked as _;
use ehviewer_net::gallery::GallerySite;
use ehviewer_net::gallery::detail;
use ehviewer_preferences::preferences::Value;
use ehviewer_screen_rules::shell::clipboard::text_hash;
use ehviewer_screens::env::{Details, Env, ReadFeed as _};
use ehviewer_thumbnail::request::Request;
use tokio::runtime::Runtime;

use crate::services::testing::{Posted, Reply, Server, closed_origin, routes};
use crate::services::{Desktop, Services};

const DETAIL: &str =
    include_str!("../../../../../crates/ehviewer-net/test_data/gallery_detail.html");
const PREVIEW: &str =
    include_str!("../../../../../crates/ehviewer-net/test_data/gallery_preview.html");
const TAG_VOTE: &str =
    include_str!("../../../../../crates/ehviewer-net/test_data/gallery_tag_vote.json");
const RATE: &str = include_str!("../../../../../crates/ehviewer-net/test_data/gallery_rate.json");
const TOKEN: &str = include_str!("../../../../../crates/ehviewer-net/test_data/gallery_token.json");

struct Rig {
    runtime: Runtime,
    services: Arc<Services>,
    server: Server,
    root: tempfile::TempDir,
}

fn rig() -> Rig {
    rig_posting(None)
}

/// A rig whose event panes go to `notices`.
fn rig_posting(notices: Option<Arc<Posted>>) -> Rig {
    let runtime = Runtime::new().unwrap();
    let server = runtime.block_on(Server::start(|request| {
        let target = request.target.as_str();
        if target.starts_with("/api.php") {
            Reply::ok(api(target))
        } else if target.starts_with("/gallerypopups.php") {
            Reply::ok("<textarea>a note</textarea>")
        } else if target.contains("?p=") {
            Reply::ok(PREVIEW)
        } else if target.starts_with("/g/") {
            Reply::ok(DETAIL)
        } else {
            Reply::status(404, "")
        }
    }));
    let root = tempfile::tempdir().unwrap();
    let mut services =
        Services::start(&Desktop::new(root.path()).with_routes(routes(&server.origin()))).unwrap();
    services.wait_for_background();
    services.notices = notices.map(|posted| posted as _);
    Rig {
        runtime,
        services: Arc::new(services),
        server,
        root,
    }
}

/// The answer of the API: the one the last test step needs.
fn api(_target: &str) -> String {
    TAG_VOTE.to_owned()
}

impl Rig {
    fn details(&self) -> Arc<dyn Details> {
        self.services.details()
    }
}

fn page() -> GalleryDetailPage {
    detail::parse(DETAIL).expect("detail")
}

fn summary() -> GalleryItemSummary {
    page().detail.gallery_info
}

fn pages(rig: &Rig, effects: Arc<Recorder>) -> super::Pages {
    super::Pages {
        data: Arc::clone(&rig.services.data),
        notices: None,
        settings: rig.services.settings.clone(),
        thumbnails: rig.services.images.loader().clone(),
        registry: Arc::clone(&rig.services.registry),
        downloads: Arc::clone(&rig.services.downloads),
        effects,
        session: Arc::clone(&rig.services.session),
        visits: rig.services.visits.clone(),
    }
}

#[test]
fn a_read_page_posts_its_event_pane_as_a_notification() {
    let posted = Arc::new(Posted::default());
    let rig = rig_posting(Some(Arc::clone(&posted)));
    let info = summary();
    rig.runtime
        .block_on(rig.details().fetch(info.gallery_id, info.token))
        .unwrap();
    assert_eq!(*posted.0.locked(), [page().event_html.unwrap()]);
}

#[test]
fn a_read_that_fails_after_the_event_pane_still_posts_it() {
    let posted = Arc::new(Posted::default());
    let rig = rig_posting(Some(Arc::clone(&posted)));
    // The comment filter reads its threshold after the event is noted.
    rig.services
        .settings
        .change(|preferences| {
            preferences.set(
                catalog::COMMENT_THRESHOLD.key.to_owned(),
                Value::String("x".to_owned()),
            );
        })
        .unwrap();
    let info = summary();
    let read = rig
        .runtime
        .block_on(rig.details().fetch(info.gallery_id, info.token));
    assert!(read.is_err());
    assert_eq!(*posted.0.locked(), [page().event_html.unwrap()]);
}

#[test]
fn the_link_names_the_stored_site() {
    let rig = rig();
    assert_eq!(rig.details().url(7, "abc"), "https://e-hentai.org/g/7/abc");
    rig.services
        .data
        .settings()
        .set_gallery_site(GallerySite::ExHentai)
        .unwrap();
    assert_eq!(rig.details().url(7, "abc"), "https://exhentai.org/g/7/abc");
}

#[test]
fn a_page_is_cached_forgotten_and_recorded() {
    let rig = rig();
    let details = rig.details();
    let gid = summary().gallery_id;
    assert!(details.cached(gid).is_none());
    details.cache(Arc::new(page()));
    assert_eq!(details.cached(gid), Some(Arc::new(page())));
    details.forget(gid);
    assert!(details.cached(gid).is_none());
    assert!(details.listed(gid).is_none());
    details.note_listed(&summary());
    assert_eq!(details.listed(gid), Some(summary()));
    details.record_history(summary());
    assert!(rig.services.data.listed(gid).is_some());
    rig.services.visits.wait();
    assert_eq!(rig.services.visits.stored(), 1);
    assert_eq!(details.read_page(gid), 0);
}

#[test]
fn a_stored_reading_position_reaches_the_feed() {
    let rig = rig();
    let details = rig.details();
    let gallery = summary();
    let gid = gallery.gallery_id;
    rig.services.data.record_history(&gallery).unwrap();
    let mut reads = details.reads();
    rig.services.data.put_read_page(gid, 3).unwrap();
    assert_eq!(rig.runtime.block_on(reads.next()), Some((gid, 3)));
}

#[test]
fn the_page_and_its_previews_load_from_the_site() {
    let rig = rig();
    let details = rig.details();
    let info = summary();
    let fetched = rig
        .runtime
        .block_on(details.fetch(info.gallery_id, info.token.clone()))
        .unwrap();
    assert_eq!(fetched.page.detail.gallery_info.gallery_id, info.gallery_id);
    let previews = rig
        .runtime
        .block_on(details.previews(info.gallery_id, info.token.clone(), 2))
        .unwrap();
    assert_ne!(previews.previews, [] as [_; 0]);
    assert!(
        rig.server
            .targets()
            .iter()
            .any(|target| target.ends_with("?p=2"))
    );
    assert!(
        rig.runtime
            .block_on(details.fetch(1, "x".to_owned()))
            .is_ok()
    );
}

#[test]
fn a_site_that_fails_gives_a_reason() {
    let runtime = Runtime::new().unwrap();
    let root = tempfile::tempdir().unwrap();
    let services =
        Services::start(&Desktop::new(root.path()).with_routes(routes(&closed_origin()))).unwrap();
    services.wait_for_background();
    let details = Arc::new(services).details();
    let failure = runtime
        .block_on(details.fetch(1, "x".to_owned()))
        .unwrap_err();
    assert_ne!(failure.message(), "");
    assert!(
        runtime
            .block_on(details.previews(1, "x".to_owned(), 0))
            .is_err()
    );
    assert!(
        runtime
            .block_on(details.gallery_token(1, "x".to_owned(), 0))
            .is_err()
    );
    assert!(
        runtime
            .block_on(details.vote_tags(Arc::new(page()), "a".to_owned(), 1))
            .is_err()
    );
    assert!(
        runtime
            .block_on(details.rate(Arc::new(page()), 4.0))
            .is_err()
    );
}

#[test]
fn the_preview_settings_are_read_where_they_are_used() {
    let rig = rig();
    let details = rig.details();
    let settings = details.preview_settings();
    assert_eq!((settings.threads, settings.aggressive), (3, false));
    let store = |key: &str, value: Value| {
        rig.services
            .settings
            .change(|preferences| preferences.set(key.to_owned(), value))
            .unwrap();
    };
    store(catalog::MULTI_THREAD_DOWNLOAD.key, Value::Integer(5));
    store(
        catalog::PRELOAD_THUMB_AGGRESSIVELY.key,
        Value::Boolean(true),
    );
    let settings = details.preview_settings();
    assert_eq!((settings.threads, settings.aggressive), (5, true));
    store(catalog::MULTI_THREAD_DOWNLOAD.key, Value::Integer(0));
    assert_eq!(details.preview_settings().threads, 1);
}

#[test]
fn a_late_reader_of_the_positions_gets_the_newest_and_then_the_end() {
    let (send, receive) = tokio::sync::broadcast::channel(1);
    let mut reads = super::Reads(receive);
    for page in 1..=3 {
        send.send((7, page)).unwrap();
    }
    drop(send);
    let runtime = Runtime::new().unwrap();
    assert_eq!(runtime.block_on(reads.next()), Some((7, 3)));
    assert_eq!(runtime.block_on(reads.next()), None);
}

#[test]
fn a_gallery_is_a_local_favorite_only_when_it_was_added() {
    let rig = rig();
    let (details, gallery) = (rig.details(), summary());
    assert!(!details.is_local_favorite(gallery.gallery_id));
    rig.services
        .data
        .add_local_favorites(std::slice::from_ref(&gallery))
        .unwrap();
    assert!(details.is_local_favorite(gallery.gallery_id));
}

#[test]
fn a_request_is_loaded_into_the_caches() {
    let rig = rig();
    let request = Request::url(format!("{}/image.jpg", rig.server.origin())).just_download();
    rig.runtime.block_on(rig.details().warm(request));
    assert!(rig.server.targets().contains(&"/image.jpg".to_owned()));
}

#[test]
fn a_vote_keeps_the_tags_the_site_answered() {
    let rig = rig();
    let voted = rig
        .runtime
        .block_on(
            rig.details()
                .vote_tags(Arc::new(page()), "female:glasses".to_owned(), 1),
        )
        .unwrap();
    assert_ne!(voted.tag_groups, [] as [_; 0]);
}

#[test]
fn the_token_of_a_page_comes_from_the_api() {
    let runtime = Runtime::new().unwrap();
    let server = runtime.block_on(Server::start(|_| Reply::ok(TOKEN)));
    let root = tempfile::tempdir().unwrap();
    let services =
        Services::start(&Desktop::new(root.path()).with_routes(routes(&server.origin()))).unwrap();
    services.wait_for_background();
    let details = Arc::new(services).details();
    let token = runtime
        .block_on(details.gallery_token(618_395, "pagetoken".to_owned(), 2))
        .unwrap();
    assert_eq!(token, "0439fa3666");
}

#[test]
fn a_rating_returns_the_sites_answer() {
    let runtime = Runtime::new().unwrap();
    let server = runtime.block_on(Server::start(|_| Reply::ok(RATE)));
    let root = tempfile::tempdir().unwrap();
    let services =
        Services::start(&Desktop::new(root.path()).with_routes(routes(&server.origin()))).unwrap();
    services.wait_for_background();
    let details = Arc::new(services).details();
    let rating = runtime
        .block_on(details.rate(Arc::new(page()), 4.5))
        .unwrap();
    assert!(rating.rating_count > 0);
}

#[test]
fn clearing_the_image_cache_asks_the_site_for_nothing() {
    let rig = rig();
    rig.runtime
        .block_on(rig.details().clear_image_cache(summary()));
    assert_eq!(rig.server.under("/g/").len(), 0);
    rig.runtime
        .block_on(rig.details().clear_image_cache(summary()));
}

#[test]
fn a_started_download_is_in_the_list_and_exports_its_archive() {
    let rig = rig();
    let (sink, _events) = ehviewer_effects::event::channel();
    let recorder = Arc::new(Recorder::new(sink));
    let details = pages(&rig, recorder.clone());
    let info = summary();
    assert!(details.download(info.gallery_id).is_none());
    rig.runtime
        .block_on(rig.services.downloads.start_download(&info, None))
        .unwrap();
    let download = details.download(info.gallery_id).unwrap();
    let dirname = download.dirname.unwrap();

    let target = rig.root.path().join("export.cbz");
    let uri = Uri::new(target.to_string_lossy());
    recorder.set_document_file(None);
    let missing = rig.runtime.block_on(details.export_archive(
        info.clone(),
        "absent".to_owned(),
        uri.clone(),
    ));
    assert!(missing.is_err());

    recorder.set_document_file(Some(target.clone()));
    let location = rig.services.downloads.library().location();
    let directory = location.directory(&dirname, true).unwrap().unwrap();
    directory
        .write_file(&format!("{}.cbz", info.gallery_id), b"archive")
        .unwrap();
    rig.runtime
        .block_on(details.export_archive(info.clone(), dirname.clone(), uri.clone()))
        .unwrap();
    assert_eq!(std::fs::read(&target).unwrap(), b"archive");

    let nowhere = Uri::new(rig.root.path().join("no/dir/export.cbz").to_string_lossy());
    recorder.set_document_file(None);
    let refused = rig
        .runtime
        .block_on(details.export_archive(info, dirname, nowhere.clone()));
    assert!(refused.is_err());
}

#[test]
fn a_failed_export_removes_the_document_itself() {
    let rig = rig();
    let (sink, _events) = ehviewer_effects::event::channel();
    let recorder = Arc::new(Recorder::new(sink));
    let details = pages(&rig, recorder.clone());
    let info = summary();
    rig.runtime
        .block_on(rig.services.downloads.start_download(&info, None))
        .unwrap();
    let dirname = details.download(info.gallery_id).unwrap().dirname.unwrap();
    // The directory holds no page of the gallery, so the export fails after
    // it opened the document.
    let location = rig.services.downloads.library().location();
    location.directory(&dirname, true).unwrap().unwrap();
    let target = rig.root.path().join("export.cbz");
    recorder.set_document_file(Some(target.clone()));
    let uri = Uri::new(target.to_string_lossy());
    // Nothing consumes the result beyond this test: the screen may be gone.
    let failed = rig
        .runtime
        .block_on(details.export_archive(info, dirname, uri));
    assert!(failed.is_err());
    assert!(!target.exists());
}

#[test]
fn a_shared_link_is_remembered_by_its_hash() {
    let rig = rig();
    rig.details().remember_link("https://e-hentai.org/g/1/a/");
    let stored = rig
        .services
        .settings
        .with(Clone::clone)
        .unwrap()
        .get(catalog::CLIPBOARD_TEXT_HASH_CODE.key)
        .cloned();
    assert_eq!(
        stored,
        Some(Value::Integer(text_hash("https://e-hentai.org/g/1/a/")))
    );
}

#[test]
fn an_uploader_is_filtered_by_name() {
    let rig = rig();
    rig.details().filter_uploader("someone").unwrap();
    let filters = rig.services.data.filters().unwrap();
    assert!(filters.iter().any(|filter| filter.text == "someone"));
}

#[test]
fn favorite_changes_reach_the_feed() {
    let rig = rig();
    let details = rig.details();
    let mut feed = details.favorites();
    let mut gallery = detail::parse(DETAIL).unwrap().detail.gallery_info;
    gallery.gallery_id = 9;
    gallery.favorite_slot = -2;
    gallery.favorite_name = Some("kept".to_owned());
    rig.runtime
        .block_on(rig.services.data.modify_favorite(&mut gallery, -1, ""))
        .unwrap();
    let change = rig.runtime.block_on(feed.next()).unwrap();
    assert_eq!((change.gallery_id, change.slot), (9, -1));
    assert_eq!(change.name.as_deref(), Some("kept"));
}

#[test]
fn the_settings_of_the_detail_screen_are_read_where_they_are_used() {
    let rig = rig();
    let details = rig.details();
    assert!(details.show_comments());
    assert_eq!(details.default_favorite_slot(), -2);
    assert!(details.remove_files());
    assert!(!details.signed_in());
    rig.services
        .settings
        .change(|preferences| {
            preferences.set(catalog::SHOW_COMMENTS.key.to_owned(), Value::Boolean(false));
            preferences.set(
                catalog::DEFAULT_FAVORITE_SLOT.key.to_owned(),
                Value::Integer(4),
            );
        })
        .unwrap();
    details.set_remove_files(false);
    assert!(!details.show_comments());
    assert_eq!(details.default_favorite_slot(), 4);
    assert!(!details.remove_files());
    assert_eq!(details.favorite_categories().len(), 10);
}

#[test]
fn a_favorite_change_is_published_and_the_note_comes_from_the_site() {
    let rig = rig();
    let details = rig.details();
    let mut info = summary();
    info.favorite_slot = -2;
    let mut feed = details.favorites();
    let added = rig
        .runtime
        .block_on(details.change_favorite(info.clone(), -1, String::new()))
        .unwrap();
    assert!(added);
    let change = rig.runtime.block_on(feed.next()).unwrap();
    assert_eq!((change.gallery_id, change.slot), (info.gallery_id, -1));
    let note = rig
        .runtime
        .block_on(details.favorite_note(info.gallery_id, info.token))
        .unwrap();
    assert_eq!(note, "a note");
}

#[test]
fn a_removed_download_leaves_the_list_with_or_without_its_files() {
    let rig = rig();
    let info = summary();
    let details = super::Pages {
        data: Arc::clone(&rig.services.data),
        notices: None,
        settings: rig.services.settings.clone(),
        thumbnails: rig.services.images.loader().clone(),
        registry: Arc::clone(&rig.services.registry),
        downloads: Arc::clone(&rig.services.downloads),
        effects: Arc::new(Recorder::new(ehviewer_effects::event::channel().0)),
        session: Arc::clone(&rig.services.session),
        visits: rig.services.visits.clone(),
    };
    rig.runtime
        .block_on(rig.services.downloads.start_download(&info, None))
        .unwrap();
    assert!(details.download(info.gallery_id).is_some());
    rig.runtime
        .block_on(details.remove_download(info.gallery_id, true))
        .unwrap();
    assert!(details.download(info.gallery_id).is_none());
}

#[test]
fn the_services_are_the_detail_hosts_env() {
    let rig = rig();
    let details = rig.details();
    assert!(!details.has_download(999));
    assert!(details.has_downloads(&[999]).is_empty());
    assert!(details.read_pages(&[999]).is_empty());
    details.filter_uploader("bad_uploader").unwrap();
    details.filter_tag("male:bad_tag").unwrap();
    details.remember_link("https://e-hentai.org/g/42/0123456789/");
    let _ = Env::details(rig.services.as_ref());
}
