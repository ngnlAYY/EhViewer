//! The token map read one document at a time.

use std::collections::BTreeMap;
use std::sync::Arc;

use ehviewer_engine::Error;
use ehviewer_spider::page_tokens::GalleryTokens;
use ehviewer_spider::stored_tokens;
use ehviewer_testing::Reply;
use ehviewer_testing::site::{GID, Site, TOKEN, preview_html, ptoken, viewer_html};

use crate::rig::{Rig, gallery};

fn all() -> Vec<usize> {
    (0..10).collect()
}

fn open(rig: &Rig) -> GalleryTokens {
    rig.registry().gallery_tokens(GID, TOKEN, None)
}

fn cached(rig: &Rig) -> Vec<i32> {
    stored_tokens(None, rig.info_cache.as_ref(), GID, TOKEN)
        .into_keys()
        .collect()
}

/// Reads until nothing more is named; the preview pages requested, in order.
async fn drain(rig: &Rig, tokens: &mut GalleryTokens) -> Vec<String> {
    let mut reads = 0;
    while let Some(document) = tokens.next(&all()) {
        reads += 1;
        assert!(reads < 20, "the reading does not end");
        tokens.read(document).await.expect("read");
        assert_eq!(rig.server.requests().len(), reads, "one request a document");
    }
    rig.server.targets()
}

#[tokio::test]
async fn stored_tokens_come_first_and_then_one_preview_page_at_a_time() {
    let rig = Rig::new(&Site::new(10)).await;
    let mut tokens = open(&rig);
    assert_eq!(tokens.pages(), None);
    assert!(tokens.next(&[]).is_some(), "the count is unknown");
    assert_eq!(drain(&rig, &mut tokens).await.len(), 3);
    assert_eq!(tokens.pages(), Some(10));
    assert_eq!(tokens.tokens()[&9], ptoken(9));
    assert_eq!(cached(&rig), (0..10).collect::<Vec<_>>());
    // Another reader finds everything stored.
    assert_eq!(open(&rig).next(&all()), None);
}

#[tokio::test]
async fn only_the_preview_page_of_a_missing_token_is_asked_for() {
    let rig = Rig::new(&Site::new(10)).await;
    let mut tokens = open(&rig);
    let first = tokens.next(&[]).expect("document");
    tokens.read(first).await.expect("read");
    let last = tokens.next(&[9]).expect("document");
    tokens.read(last).await.expect("read");
    let targets = rig.server.targets();
    assert_eq!(targets.len(), 2);
    assert!(targets[1].contains("p=2"), "{targets:?}");
    assert_eq!(tokens.next(&[0, 9]), None);
}

#[tokio::test]
async fn tokens_of_the_caller_are_not_requested_and_stay_in_the_cache() {
    let rig = Rig::new(&Site::new(10)).await;
    let mut tokens = open(&rig);
    tokens.add(&(0_u8..8).map(|p| (p.into(), ptoken(p.into()))).collect());
    // The first preview page tells the count, then only the last is needed.
    let requested = drain(&rig, &mut tokens).await;
    assert_eq!(requested.len(), 2);
    assert!(requested[1].contains("p=2"), "{requested:?}");
    assert_eq!(cached(&rig), (0..10).collect::<Vec<_>>());
}

#[tokio::test]
async fn a_page_the_site_does_not_list_is_left_out_and_the_rest_is_read() {
    let mut site = Site::new(10);
    site.previews =
        Arc::new(|preview, _| Reply::ok(preview_html(10, 4, preview, GID).replace("-6\"", "-7\"")));
    let rig = Rig::new(&site).await;
    let mut tokens = open(&rig);
    assert_eq!(drain(&rig, &mut tokens).await.len(), 3);
    assert_eq!(tokens.tokens().len(), 9);
    assert!(!tokens.tokens().contains_key(&5));
}

#[tokio::test]
async fn a_preview_page_that_brings_nothing_new_ends_the_reading() {
    let mut site = Site::new(10);
    site.previews = Arc::new(|_, _| Reply::ok(preview_html(10, 4, 0, GID)));
    let rig = Rig::new(&site).await;
    let mut tokens = open(&rig);
    assert_eq!(drain(&rig, &mut tokens).await.len(), 3);
    assert_eq!(tokens.tokens().len(), 4);
}

#[tokio::test]
async fn a_failed_request_is_an_error_and_what_was_read_stays() {
    let mut site = Site::new(10);
    site.previews = Arc::new(|preview, _| match preview {
        0 => Reply::ok(preview_html(10, 4, 0, GID)),
        _ => Reply::status(503, "busy"),
    });
    let rig = Rig::new(&site).await;
    let mut tokens = open(&rig);
    let first = tokens.next(&all()).expect("document");
    tokens.read(first).await.expect("read");
    let second = tokens.next(&all()).expect("document");
    assert!(matches!(
        tokens.read(second).await,
        Err(Error::HttpStatus(503))
    ));
    assert_eq!(cached(&rig), [0, 1, 2, 3]);
}

#[tokio::test]
async fn the_viewer_lists_every_token_in_one_request() {
    let mut rig = Rig::new(&Site::new(10)).await;
    rig.config.mpv_available = true;
    let mut tokens = open(&rig);
    let requested = drain(&rig, &mut tokens).await;
    assert_eq!(requested.len(), 1);
    assert!(requested[0].starts_with("/mpv/"), "{requested:?}");
    assert_eq!(cached(&rig), (0..10).collect::<Vec<_>>());
}

#[tokio::test]
async fn a_viewer_that_cannot_be_read_leaves_the_preview_pages() {
    let mut site = Site::new(10);
    site.viewer = Arc::new(|_| Reply::ok("<html></html>"));
    let mut rig = Rig::new(&site).await;
    rig.config.mpv_available = true;
    let mut tokens = open(&rig);
    assert_eq!(drain(&rig, &mut tokens).await.len(), 4);
    assert_eq!(tokens.tokens().len(), 10);
}

#[tokio::test]
async fn a_queen_that_stops_keeps_the_tokens_read_beside_it() {
    let rig = Rig::new(&Site::new(10)).await;
    let queen = rig.queen(gallery(10));
    assert_eq!(queen.await_ready().await.expect("pages"), 10);
    let mut tokens = open(&rig);
    tokens.add(&BTreeMap::from([(4, ptoken(4)), (9, ptoken(9))]));
    let first = tokens.next(&[]).expect("document");
    tokens.read(first).await.expect("read");
    queen.stop(false).await;
    assert_eq!(cached(&rig), [0, 1, 2, 3, 4, 9]);
}

#[tokio::test]
async fn what_is_no_page_token_is_not_taken_from_the_caller() {
    let rig = Rig::new(&Site::new(10)).await;
    let mut tokens = open(&rig);
    tokens.add(&BTreeMap::from([
        (-1, ptoken(0)),
        (0, "failed".to_owned()),
        (1, ptoken(1)),
    ]));
    assert_eq!(tokens.tokens(), BTreeMap::from([(1, ptoken(1))]));
}

#[tokio::test]
async fn saved_tokens_need_the_page_count_to_be_cached() {
    let rig = Rig::new(&Site::new(10)).await;
    let mut tokens = open(&rig);
    tokens.add(&BTreeMap::from([(9, ptoken(9))]));
    tokens.save();
    assert_eq!(cached(&rig), [] as [i32; 0]);
    let first = tokens.next(&[]).expect("document");
    tokens.read(first).await.expect("read");
    tokens.add(&BTreeMap::from([(8, ptoken(8))]));
    tokens.save();
    assert_eq!(cached(&rig), [0, 1, 2, 3, 8, 9]);
}

#[tokio::test]
async fn a_viewer_that_lists_no_page_leaves_the_preview_pages() {
    let mut site = Site::new(10);
    site.viewer = Arc::new(|_| Reply::ok(viewer_html(&[])));
    let mut rig = Rig::new(&site).await;
    rig.config.mpv_available = true;
    let mut tokens = open(&rig);
    assert_eq!(drain(&rig, &mut tokens).await.len(), 4);
    assert_eq!(tokens.tokens().len(), 10);
}

// An empty answer is how the site shows a ban or a refused sign-in.
#[tokio::test]
async fn an_empty_viewer_answer_is_an_error_and_no_preview_page_is_asked_for() {
    let mut site = Site::new(10);
    site.viewer = Arc::new(|_| Reply::ok(""));
    let mut rig = Rig::new(&site).await;
    rig.config.mpv_available = true;
    let mut tokens = open(&rig);
    let viewer = tokens.next(&all()).expect("document");
    let read = tokens.read(viewer).await;
    assert!(matches!(read, Err(Error::EmptyResponse(_))), "{read:?}");
    assert_eq!(
        tokens.next(&all()),
        Some(viewer),
        "the viewer is asked again"
    );
}

#[tokio::test]
async fn a_busy_viewer_is_an_error_and_is_asked_again() {
    let mut site = Site::new(10);
    site.viewer = Arc::new(|_| Reply::status(503, "busy"));
    let mut rig = Rig::new(&site).await;
    rig.config.mpv_available = true;
    let mut tokens = open(&rig);
    let viewer = tokens.next(&all()).expect("document");
    let read = tokens.read(viewer).await;
    assert!(matches!(read, Err(Error::HttpStatus(503))), "{read:?}");
    assert_eq!(tokens.next(&all()), Some(viewer));
}

#[tokio::test]
async fn a_page_the_viewer_gives_no_token_is_read_from_its_preview_page() {
    let mut site = Site::new(10);
    let listed: Vec<String> = (0..10)
        .map(|page| {
            if page == 5 {
                String::new()
            } else {
                ptoken(page)
            }
        })
        .collect();
    site.viewer = Arc::new(move |_| Reply::ok(viewer_html(&listed)));
    let mut rig = Rig::new(&site).await;
    rig.config.mpv_available = true;
    let mut tokens = open(&rig);
    let requested = drain(&rig, &mut tokens).await;
    assert_eq!(requested.len(), 3, "{requested:?}");
    assert_eq!(tokens.tokens()[&5], ptoken(5));
}
