use std::sync::Arc;

use ehviewer_domain::contracts::GalleryVersionSummary;

use super::tests::{context, fetched, loaded, model, pumped};
use crate::env::{Details as _, Inherited};
use crate::gallery_actions::Sheet;
use crate::navigator::Model as _;
use crate::testing::{Host, VersionCall, detail_page, gallery};

fn newer_version(gallery_id: i64) -> GalleryVersionSummary {
    GalleryVersionSummary {
        gallery_id,
        token: format!("token{gallery_id}"),
        title: "newer".to_owned(),
        posted: String::new(),
    }
}

fn adoptions(host: &Host) -> Vec<VersionCall> {
    host.versions.calls()
}

#[tokio::test(start_paused = true)]
async fn picking_a_newer_version_records_the_link_before_it_opens() {
    let host = Host::new();
    let mut page = detail_page(5, Vec::new(), 0);
    page.detail.newer_versions = vec![newer_version(6)];
    host.details.cache(Arc::new(page));
    let mut model = model(&host);
    pumped(&mut model).await;
    let shown = host.versions.calls().len();
    model.newer_version(1);
    assert_eq!(host.versions.calls().len(), shown);
    assert_eq!(model.pump(), []);
    model.newer_version(0);
    // Recorded before the navigator takes the command.
    assert_eq!(host.versions.calls()[shown..], [VersionCall::Follow(5, 6)]);
    assert_eq!(model.pump().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn each_show_of_the_page_adopts_after_the_visit_is_recorded() {
    // A fetched page, then the same page again after a refresh.
    let host = Host::new();
    let answer = host.details.fetches.expect();
    let context = context(&host);
    let mut model = super::GalleryDetailModel::new(&context, 5, "token5", None).listed(gallery(5));
    assert_eq!(adoptions(&host), []);
    answer.send(Ok(fetched())).unwrap();
    pumped(&mut model).await;
    assert_eq!(*host.details.history.lock().unwrap(), [5]);
    assert_eq!(adoptions(&host), [VersionCall::Adopt(5)]);
    model.on_resume();
    pumped(&mut model).await;
    assert_eq!(adoptions(&host).len(), 1);
    let answer = host.details.fetches.expect();
    model.refresh();
    answer.send(Ok(fetched())).unwrap();
    pumped(&mut model).await;
    assert_eq!(adoptions(&host).len(), 2);

    // A cached page.
    let host = Host::new();
    host.details.cache(fetched());
    let mut model = super::tests::model(&host);
    pumped(&mut model).await;
    assert_eq!(adoptions(&host), [VersionCall::Adopt(5)]);
}

#[tokio::test(start_paused = true)]
async fn a_page_that_failed_to_load_adopts_nothing() {
    let host = Host::new();
    let answer = host.details.fetches.expect();
    let mut model = model(&host).listed(gallery(5));
    answer
        .send(Err(crate::env::Failure::new("offline")))
        .unwrap();
    pumped(&mut model).await;
    assert_eq!(adoptions(&host), []);
}

#[tokio::test(start_paused = true)]
async fn leaving_the_screen_does_not_stop_an_adoption() {
    let host = Host::new();
    let (release, held) = tokio::sync::oneshot::channel();
    *host.versions.held.lock().unwrap() = Some(held);
    let model = loaded(&host).await;
    drop(model);
    release.send(()).unwrap();
    crate::testing::settle().await;
    assert_eq!(*host.versions.adopted.lock().unwrap(), [5]);
}

#[tokio::test(start_paused = true)]
async fn the_download_button_takes_the_earlier_label_asks_and_passes_the_answer_on() {
    let host = Host::new();
    host.downloads.set_labels(&["a"]);
    host.versions.inherited.lock().unwrap().insert(
        5,
        Inherited {
            label: Some(Some("a".to_owned())),
            earlier: Some((4, "earlier".to_owned())),
        },
    );
    let mut model = loaded(&host).await;
    model.download();
    pumped(&mut model).await;
    assert_eq!(
        model.view().actions.sheet,
        Some(Sheet::ReplaceEarlier {
            title: "earlier".to_owned()
        })
    );
    model.actions().unwrap().answer_replacement(true);
    pumped(&mut model).await;
    assert_eq!(model.view().actions.sheet, None);
    assert_eq!(
        adoptions(&host).last(),
        Some(&VersionCall::Answer(4, 5, true))
    );
}
