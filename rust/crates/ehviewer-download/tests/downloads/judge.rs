//! The judgement of an update over real download directories and a fake site.

use std::collections::BTreeMap;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use ehviewer_domain::gallery_versions::{Depth, FullReason, Reuse, VersionKey};
use ehviewer_download::update::{CompareError, Newer, Pace, Turn, compare};
use ehviewer_preferences::preferences::Value;
use ehviewer_spider::BlobCache;
use ehviewer_testing::Reply;
use ehviewer_testing::site::{GID, OTHER, Site, TOKEN, preview_html, ptoken};
use tokio::sync::Notify;

use crate::rig::{Rig, ended, gallery};

#[derive(Default)]
struct Counted(AtomicUsize);

impl Pace for Counted {
    fn turn(&self) -> Pin<Box<dyn Future<Output = Turn> + Send + '_>> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Box::pin(async { Box::new(()) as Turn })
    }
}

/// A site whose newer gallery has the pages with the tokens of `newer`, out
/// of the three of the earlier one.
fn site(newer: [usize; 3]) -> Site {
    let mut site = Site::new(3);
    let previews = Arc::clone(&site.previews);
    site.previews = Arc::new(move |preview, request| {
        if !request.path().starts_with(&format!("/g/{OTHER}/")) {
            return previews(preview, request);
        }
        let mut html = preview_html(3, 4, preview, OTHER);
        // In reverse, so a token is not replaced twice.
        for page in (0..3).rev() {
            html = html.replace(&ptoken(page), &format!("slot-{page}"));
        }
        for (page, token) in newer.into_iter().enumerate() {
            html = html.replace(&format!("slot-{page}"), &ptoken(token));
        }
        Reply::ok(html)
    });
    site
}

fn follow(rig: &Rig) {
    rig.library.set_earlier_versions(
        Arc::new(|gallery_id| {
            if gallery_id == OTHER {
                vec![GID]
            } else {
                Vec::new()
            }
        }),
        rig.info_cache.clone(),
    );
}

/// A rig with a finished download of the earlier gallery.
async fn downloaded(site: &Site, settings: &[(&str, Value)]) -> Rig {
    let rig = Rig::with(site, settings).await;
    let mut events = rig.library.subscribe();
    rig.manager
        .start_download(&gallery(GID, 3), None)
        .await
        .expect("start");
    ended(&mut events, GID).await;
    rig.idle().await;
    follow(&rig);
    rig
}

async fn judge(
    rig: &Rig,
    pages: Option<usize>,
    known: &[(i32, usize)],
    depth: Depth,
    pace: &Counted,
) -> Result<Reuse, CompareError> {
    let key = VersionKey {
        gallery_id: OTHER,
        token: TOKEN.to_owned(),
    };
    let known: BTreeMap<i32, String> = known
        .iter()
        .map(|&(page, token)| (page, ptoken(token)))
        .collect();
    let newer = Newer {
        key: &key,
        pages,
        known: &known,
    };
    compare(&rig.library, &rig.registry, newer, depth, pace).await
}

fn previews(rig: &Rig, gallery_id: i64) -> usize {
    rig.server.under(&format!("/g/{gallery_id}/")).len()
}

fn incremental(shared: usize, exact: bool) -> Reuse {
    Reuse::Incremental {
        shared,
        pages: 3,
        exact,
    }
}

const NOTHING_SHARED: Reuse = Reuse::Full {
    pages: 3,
    reason: FullReason::NothingShared,
};

#[tokio::test]
async fn an_exact_judgement_counts_the_shared_pages_with_one_request() {
    let rig = downloaded(&site([9, 0, 1]), &[]).await;
    let pace = Counted::default();
    let verdict = judge(&rig, None, &[], Depth::Exact, &pace).await;
    assert_eq!(verdict.expect("verdict"), incremental(2, true));
    assert_eq!(
        (previews(&rig, OTHER), pace.0.load(Ordering::SeqCst)),
        (1, 1)
    );
    // The tokens are stored, so the next judgement asks nothing.
    let again = judge(&rig, None, &[], Depth::Quick, &pace).await;
    assert_eq!(again.expect("verdict"), incremental(1, false));
    assert_eq!(previews(&rig, OTHER), 1);
}

#[tokio::test]
async fn the_tokens_the_caller_has_are_used_before_the_site_is_asked() {
    let rig = downloaded(&site([9, 0, 1]), &[]).await;
    let pace = Counted::default();
    let verdict = judge(&rig, Some(3), &[(1, 0)], Depth::Quick, &pace).await;
    assert_eq!(verdict.expect("verdict"), incremental(1, false));
    assert_eq!(pace.0.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn a_version_with_no_page_in_common_is_downloaded_in_full() {
    let rig = downloaded(&site([7, 8, 9]), &[]).await;
    for depth in [Depth::Quick, Depth::Exact] {
        let verdict = judge(&rig, Some(3), &[], depth, &Counted::default()).await;
        assert_eq!(verdict.expect("verdict"), NOTHING_SHARED);
    }
}

#[tokio::test]
async fn files_that_are_not_originals_do_not_count_when_originals_are_wanted() {
    let settings = [("download_origin_image", Value::Boolean(true))];
    let rig = downloaded(&site([9, 0, 1]), &settings).await;
    assert!(rig.registry.config().download_original);
    for depth in [Depth::Quick, Depth::Exact] {
        let verdict = judge(&rig, Some(3), &[], depth, &Counted::default()).await;
        assert_eq!(
            verdict.expect("verdict"),
            Reuse::Full {
                pages: 3,
                reason: FullReason::NoOriginal,
            }
        );
    }
    let rig = downloaded(&site([7, 8, 9]), &settings).await;
    let verdict = judge(&rig, Some(3), &[], Depth::Exact, &Counted::default()).await;
    assert_eq!(verdict.expect("verdict"), NOTHING_SHARED);
}

#[tokio::test]
async fn an_earlier_download_without_tokens_is_read_from_its_own_previews() {
    let settings = [("save_as_cbz", Value::Boolean(true))];
    let rig = downloaded(&site([9, 0, 1]), &settings).await;
    assert!(!rig.dir(GID).join(".ehviewer").exists());
    assert!(rig.info_cache.remove(&GID.to_string()));
    let before = previews(&rig, GID);
    let pace = Counted::default();
    let verdict = judge(&rig, Some(3), &[], Depth::Exact, &pace).await;
    assert_eq!(verdict.expect("verdict"), incremental(2, true));
    assert_eq!(previews(&rig, GID) - before, 1);
    assert_eq!(pace.0.load(Ordering::SeqCst), 2);
    assert!(rig.info_cache.contains(&GID.to_string()));
}

#[tokio::test]
async fn without_a_stored_page_the_count_is_all_that_is_asked_for() {
    let rig = Rig::new(&site([9, 0, 1])).await;
    follow(&rig);
    let pace = Counted::default();
    let nothing = Reuse::Full {
        pages: 3,
        reason: FullReason::NothingStored,
    };
    let verdict = judge(&rig, Some(3), &[], Depth::Exact, &pace).await;
    assert_eq!(verdict.expect("verdict"), nothing);
    assert_eq!(pace.0.load(Ordering::SeqCst), 0);
    let verdict = judge(&rig, None, &[], Depth::Exact, &pace).await;
    assert_eq!(verdict.expect("verdict"), nothing);
    assert_eq!(pace.0.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn a_library_that_knows_no_versions_has_nothing_stored() {
    let rig = Rig::new(&site([9, 0, 1])).await;
    let verdict = judge(&rig, Some(3), &[], Depth::Exact, &Counted::default()).await;
    assert_eq!(
        verdict.expect("verdict"),
        Reuse::Full {
            pages: 3,
            reason: FullReason::NothingStored,
        }
    );
}

#[tokio::test]
async fn a_site_failure_is_no_verdict() {
    let mut gone = site([9, 0, 1]);
    let previews = Arc::clone(&gone.previews);
    gone.previews = Arc::new(move |preview, request| {
        if request.path().starts_with(&format!("/g/{OTHER}/")) {
            Reply::status(503, "busy")
        } else {
            previews(preview, request)
        }
    });
    let rig = downloaded(&gone, &[]).await;
    let failed = judge(&rig, Some(3), &[], Depth::Exact, &Counted::default()).await;
    assert!(
        matches!(
            failed,
            Err(CompareError::Site(ehviewer_engine::Error::HttpStatus(503)))
        ),
        "{failed:?}"
    );
}

#[tokio::test]
async fn pages_the_site_does_not_list_leave_the_question_open() {
    let mut holes = site([7, 8, 9]);
    let previews = Arc::clone(&holes.previews);
    holes.previews = Arc::new(move |preview, request| {
        let mut reply = preview_html(3, 4, preview, OTHER);
        if !request.path().starts_with(&format!("/g/{OTHER}/")) {
            return previews(preview, request);
        }
        for (page, token) in [(2, 9), (1, 8), (0, 7)] {
            reply = reply.replace(&ptoken(page), &ptoken(token));
        }
        Reply::ok(reply.replace("-3\"", "-2\""))
    });
    let rig = downloaded(&holes, &[]).await;
    let open = judge(&rig, Some(3), &[], Depth::Exact, &Counted::default()).await;
    assert!(matches!(open, Err(CompareError::Incomplete)), "{open:?}");
}

#[tokio::test]
async fn a_dropped_judgement_sends_nothing_more() {
    let gate = Arc::new(Notify::new());
    let mut slow = site([9, 0, 1]);
    let previews_of = Arc::clone(&slow.previews);
    let held = Arc::clone(&gate);
    slow.previews = Arc::new(move |preview, request| {
        let reply = previews_of(preview, request);
        if request.path().starts_with(&format!("/g/{OTHER}/")) {
            reply.gated(Arc::clone(&held))
        } else {
            reply
        }
    });
    let settings = [("save_as_cbz", Value::Boolean(true))];
    let rig = downloaded(&slow, &settings).await;
    rig.info_cache.remove(&GID.to_string());
    let before = previews(&rig, GID);
    let pace = Counted::default();
    let dropped = tokio::time::timeout(
        Duration::from_millis(300),
        judge(&rig, Some(3), &[], Depth::Exact, &pace),
    )
    .await;
    assert!(dropped.is_err());
    gate.notify_waiters();
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(previews(&rig, OTHER), 1);
    assert_eq!(previews(&rig, GID), before);
}

#[tokio::test]
async fn the_count_comes_from_the_previews_when_the_viewer_cannot_be_read() {
    let mut site = site([9, 0, 1]);
    site.viewer = Arc::new(|_| Reply::ok("<html></html>"));
    let rig = Rig::tuned(&site, &[], |config| config.mpv_available = true).await;
    follow(&rig);
    let pace = Counted::default();
    let verdict = judge(&rig, None, &[], Depth::Exact, &pace).await;
    assert_eq!(
        verdict.expect("verdict"),
        Reuse::Full {
            pages: 3,
            reason: FullReason::NothingStored,
        }
    );
    assert_eq!(pace.0.load(Ordering::SeqCst), 2);
}
