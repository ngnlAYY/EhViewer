use std::sync::Arc;

use ehviewer_domain::contracts::{
    GalleryDetailPage, GalleryItemSummary, GalleryTag, GalleryTagGroup, GalleryTagPower,
    GalleryTagVote,
};
use ehviewer_domain::download::DownloadState;
use ehviewer_effects::event::{Event, Ticket};
use ehviewer_effects::port;
use ehviewer_effects::request::{Request as Platform, Uri};
use ehviewer_thumbnail::request::Decode;

use super::{Body, Detail, Dialog, GalleryDetailModel, Notice, open_reader};
use crate::env::Details as _;
use crate::env::{Download, Failure, FavoriteChange};
use crate::gallery_actions::Sheet;
use crate::navigator::{Answer, Command, Context, EntryId, Model, Saved};
use crate::testing::{Host, detail_page, gallery, previews, settle};
use crate::view::Changes;

pub(super) fn context(host: &Arc<Host>) -> Context {
    Context {
        id: EntryId::new(1),
        env: host.clone(),
        changes: Changes::new(),
    }
}

pub(super) fn model(host: &Arc<Host>) -> GalleryDetailModel {
    GalleryDetailModel::new(&context(host), 5, "token5", None)
}

pub(super) async fn pumped(model: &mut GalleryDetailModel) -> Vec<Command> {
    settle().await;
    model.pump()
}

pub(super) fn fetched() -> Arc<GalleryDetailPage> {
    Arc::new(detail_page(5, previews(0, 4), 10))
}

pub(super) async fn loaded(host: &Arc<Host>) -> GalleryDetailModel {
    let answer = host.details.fetches.expect();
    let mut model = model(host);
    answer.send(Ok(fetched())).unwrap();
    pumped(&mut model).await;
    model
}

fn content(model: &GalleryDetailModel) -> super::Content {
    match model.view().body {
        Body::Content(content) => *content,
        other => panic!("no content: {other:?}"),
    }
}

fn picked(uri: Option<&str>) -> Answer {
    Answer::Event(Event::Picked {
        ticket: Ticket::new(0),
        uri: uri.map(Uri::new),
    })
}

fn offline() -> Failure {
    Failure::new("offline")
}

#[tokio::test(start_paused = true)]
async fn the_page_loads_is_cached_and_recorded() {
    let host = Host::new();
    let answer = host.details.fetches.expect();
    let mut model = model(&host);
    assert_eq!(model.view().body, Body::Loading);

    answer.send(Ok(fetched())).unwrap();
    pumped(&mut model).await;

    let content = content(&model);
    assert!(matches!(content.detail, Detail::Loaded(_)));
    assert_eq!(content.gallery.gallery_id, 5);
    assert_eq!(content.cover.disk_key.as_deref(), Some("key5"));
    assert!(host.details.cached(5).is_some());
    assert_eq!(*host.details.history.lock().unwrap(), [5]);
    assert_eq!(model.view().notice, None);
}

#[tokio::test(start_paused = true)]
async fn a_cached_page_shows_at_once_without_a_request() {
    let host = Host::new();
    host.details.cache.lock().unwrap().insert(5, fetched());
    let model = model(&host);
    assert!(matches!(content(&model).detail, Detail::Loaded(_)));
    assert_eq!(*host.details.history.lock().unwrap(), [5]);
}

#[tokio::test(start_paused = true)]
async fn a_failed_load_shows_its_text_and_a_tap_loads_again() {
    let host = Host::new();
    let answer = host.details.fetches.expect();
    let mut model = model(&host);
    answer.send(Err(offline())).unwrap();
    pumped(&mut model).await;
    assert_eq!(model.view().body, Body::Failed(Failure::new("offline")));
    assert_eq!(
        model.saved(),
        Saved::GalleryDetail {
            error: Some(Failure::new("offline")),
            row: None,
        }
    );
    assert!(host.details.history.lock().unwrap().is_empty());

    let again = host.details.fetches.expect();
    model.retry();
    assert_eq!(model.view().body, Body::Loading);
    again.send(Ok(fetched())).unwrap();
    pumped(&mut model).await;
    assert!(matches!(content(&model).detail, Detail::Loaded(_)));
}

#[tokio::test(start_paused = true)]
async fn a_restored_error_waits_for_a_tap_and_a_blank_error_shows_the_spinner() {
    let host = Host::new();
    let saved = Saved::GalleryDetail {
        error: Some(Failure::new("offline")),
        row: None,
    };
    let model = GalleryDetailModel::new(&context(&host), 5, "token5", Some(&saved));
    assert_eq!(model.view().body, Body::Failed(Failure::new("offline")));

    let answer = host.details.fetches.expect();
    let mut blank = super::GalleryDetailModel::new(&context(&host), 5, "token5", None);
    answer.send(Err(Failure::new("  "))).unwrap();
    pumped(&mut blank).await;
    assert_eq!(blank.view().body, Body::Loading);
}

#[tokio::test(start_paused = true)]
async fn a_failed_load_records_the_gallery_the_list_gave() {
    let host = Host::new();
    let answer = host.details.fetches.expect();
    let mut model = model(&host).listed(gallery(5));
    assert!(matches!(content(&model).detail, Detail::Loading));
    answer.send(Err(offline())).unwrap();
    pumped(&mut model).await;
    assert_eq!(*host.details.history.lock().unwrap(), [5]);
    assert_eq!(
        content(&model).detail,
        Detail::Failed(Failure::new("offline"))
    );
}

#[tokio::test(start_paused = true)]
async fn the_gallery_of_the_list_is_not_replaced_by_a_second_one() {
    let host = Host::new();
    let _answer = host.details.fetches.expect();
    let model = model(&host).listed(gallery(5)).listed(gallery(6));
    assert_eq!(content(&model).gallery.gallery_id, 5);
}

#[tokio::test(start_paused = true)]
async fn a_saved_row_of_another_gallery_or_token_is_not_shown() {
    let host = Host::new();
    let other_token = GalleryItemSummary {
        token: "other".to_owned(),
        ..gallery(5)
    };
    for row in [gallery(6), other_token] {
        let saved = Saved::GalleryDetail {
            error: Some(offline()),
            row: Some(Box::new(row)),
        };
        let model = GalleryDetailModel::new(&context(&host), 5, "token5", Some(&saved));
        assert_eq!(model.view().body, Body::Failed(offline()));
        assert_eq!(
            model.saved(),
            Saved::GalleryDetail {
                error: Some(offline()),
                row: None,
            }
        );
    }
}

#[tokio::test(start_paused = true)]
async fn a_row_is_kept_when_the_cached_page_shows_at_once() {
    let host = Host::new();
    host.details.cache.lock().unwrap().insert(5, fetched());
    let model = model(&host).listed(gallery(5));
    assert_eq!(
        model.saved(),
        Saved::GalleryDetail {
            error: None,
            row: Some(Box::new(fetched().detail.gallery_info.clone())),
        }
    );
}

#[tokio::test(start_paused = true)]
async fn refresh_forgets_the_cached_page_and_loads_again() {
    let host = Host::new();
    let mut model = loaded(&host).await;
    let answer = host.details.fetches.expect();
    model.refresh();
    assert_eq!(*host.details.forgotten.lock().unwrap(), [5]);
    assert!(host.details.cached(5).is_none());
    assert!(matches!(content(&model).detail, Detail::Loading));
    answer
        .send(Ok(Arc::new(detail_page(5, previews(0, 4), 10))))
        .unwrap();
    pumped(&mut model).await;
    assert!(matches!(content(&model).detail, Detail::Loaded(_)));
}

#[tokio::test(start_paused = true)]
async fn share_and_the_browser_go_to_the_platform() {
    let host = Host::new();
    let mut model = loaded(&host).await;
    model.share();
    model.open_browser();
    let link = "https://e-hentai.org/g/5/token5/".to_owned();
    assert_eq!(
        model.pump(),
        [
            Command::Platform {
                request: Platform::ShareText(link.clone()),
                tag: 0
            },
            Command::Platform {
                request: Platform::OpenUrl(link.clone()),
                tag: 1
            }
        ]
    );
    assert_eq!(*host.details.links.lock().unwrap(), [link]);
}

#[tokio::test(start_paused = true)]
async fn adding_tags_asks_a_guest_to_sign_in_and_votes_for_anyone_else() {
    let host = Host::new();
    let answer = host.details.fetches.expect();
    let mut model = model(&host);
    model.add_tag();
    assert_eq!(model.view().dialog, None);
    let mut guest = fetched();
    Arc::make_mut(&mut guest).detail.api_uid = -1;
    answer.send(Ok(guest)).unwrap();
    pumped(&mut model).await;
    model.add_tag();
    assert_eq!(model.view().notice, Some(Notice::SignInFirst));

    let host = Host::new();
    let mut model = loaded(&host).await;
    model.add_tag();
    assert_eq!(model.view().dialog, Some(Dialog::AddTags));
    model.tags_chosen(&[]);
    assert_eq!(model.view().dialog, None);
    model.add_tag();
    let mut voted = detail_page(5, previews(0, 4), 10);
    voted.tag_groups = vec![GalleryTagGroup {
        namespace: "female".to_owned(),
        tags: vec![GalleryTag {
            text: "glasses".to_owned(),
            power: GalleryTagPower::Solid,
            vote: GalleryTagVote::None,
        }],
    }];
    host.details
        .votes
        .expect()
        .send(Ok(Arc::new(voted)))
        .unwrap();
    let drawn = model.page_revision();
    model.tags_chosen(&["glasses".to_owned(), "x".to_owned()]);
    pumped(&mut model).await;
    assert_eq!(model.view().notice, Some(Notice::TagsVoted));
    assert!(model.page_revision() > drawn);
    assert_eq!(model.tag_groups().len(), 1);
    assert_eq!(
        model.vote_of("female", "glasses"),
        Some(GalleryTagVote::None)
    );
    assert_eq!(model.vote_of("female", "x"), None);
    assert_eq!(host.details.cached(5).unwrap().tag_groups.len(), 1);

    host.details.votes.expect().send(Err(offline())).unwrap();
    model.vote_tag("female:glasses", -1);
    pumped(&mut model).await;
    assert_eq!(model.view().notice, Some(Notice::VoteFailed(offline())));
}

#[tokio::test(start_paused = true)]
async fn clearing_the_image_cache_needs_the_page_and_a_confirmation() {
    let host = Host::new();
    let answer = host.details.fetches.expect();
    let mut model = model(&host);
    model.clear_cache();
    assert_eq!(model.view().dialog, None);
    answer.send(Ok(fetched())).unwrap();
    pumped(&mut model).await;

    model.clear_cache();
    assert_eq!(model.view().dialog, Some(Dialog::ConfirmClearCache));
    model.dismiss_dialog();
    assert!(host.details.cleared.lock().unwrap().is_empty());
    model.clear_cache();
    model.confirm();
    pumped(&mut model).await;
    assert_eq!(*host.details.cleared.lock().unwrap(), [5]);
    assert_eq!(model.view().notice, Some(Notice::CacheCleared));
    model.confirm();
    assert_eq!(model.view().dialog, None);
}

fn finished(dirname: Option<&str>) -> Download {
    Download {
        state: DownloadState::Finished,
        dirname: dirname.map(str::to_owned),
        pages: 10,
    }
}

#[tokio::test(start_paused = true)]
async fn export_needs_a_finished_download() {
    let host = Host::new();
    let mut model = loaded(&host).await;
    model.export();
    assert_eq!(model.view().dialog, Some(Dialog::DownloadFirst));
    model.dismiss_dialog();
    *host.details.download.lock().unwrap() = Some(Download {
        state: DownloadState::Downloading,
        dirname: Some("5-title".to_owned()),
        pages: 10,
    });
    model.export();
    assert_eq!(model.view().dialog, Some(Dialog::DownloadFirst));
}

#[tokio::test(start_paused = true)]
async fn an_export_asks_for_a_document_and_writes_it() {
    let host = Host::new();
    let mut model = loaded(&host).await;
    *host.details.download.lock().unwrap() = Some(finished(Some("5-title")));
    model.export();
    assert_eq!(
        model.pump(),
        [Command::Platform {
            request: Platform::CreateDocument {
                name: "gallery 5.cbz".to_owned(),
                mime: "application/vnd.comicbook+zip".to_owned()
            },
            tag: 0
        }]
    );
    model.answered(9, picked(Some("content://doc/9")));
    assert!(host.details.exported.lock().unwrap().is_empty());

    host.details.exports.expect().send(Ok(())).unwrap();
    model.answered(0, picked(Some("content://doc/1")));
    assert!(model.view().busy, "the export runs");
    pumped(&mut model).await;
    assert!(!model.view().busy);
    assert_eq!(
        *host.details.exported.lock().unwrap(),
        [(5, "5-title".to_owned(), Uri::new("content://doc/1"))]
    );
    assert_eq!(model.view().notice, Some(Notice::Exported));
}

#[tokio::test(start_paused = true)]
async fn a_failed_export_says_so() {
    let host = Host::new();
    let mut model = loaded(&host).await;
    *host.details.download.lock().unwrap() = Some(finished(Some("5-title")));
    model.export();
    model.pump();
    host.details.exports.expect().send(Err(offline())).unwrap();
    model.answered(0, picked(Some("content://doc/1")));
    pumped(&mut model).await;
    assert_eq!(model.view().notice, Some(Notice::ExportFailed));
    assert!(!model.view().busy);
}

#[tokio::test(start_paused = true)]
async fn an_export_without_a_document_or_a_directory_writes_nothing() {
    let host = Host::new();
    let mut model = loaded(&host).await;
    *host.details.download.lock().unwrap() = Some(finished(Some("5-title")));
    model.export();
    model.pump();
    model.answered(0, picked(None));
    model.export();
    model.pump();
    model.answered(1, Answer::Done);

    *host.details.download.lock().unwrap() = Some(finished(None));
    model.export();
    model.pump();
    model.answered(2, picked(Some("content://doc/1")));
    settle().await;
    assert!(host.details.exported.lock().unwrap().is_empty());
    assert_eq!(model.view().notice, None);
}

#[tokio::test(start_paused = true)]
async fn a_link_to_a_page_offers_to_read_from_it() {
    let host = Host::new();
    let _answer = host.details.fetches.expect();
    let mut model = model(&host).listed(gallery(5)).at_page(3);
    assert_eq!(model.view().dialog, Some(Dialog::ReadFrom { page: 3 }));
    model.read_from_answered(true);
    assert_eq!(model.view().dialog, None);
    assert_eq!(model.pump(), [open_reader(&gallery(5), 3)]);
    assert_eq!(model.pump(), [] as [_; 0]);
    model.read_from_answered(true);
    assert_eq!(model.pump(), [] as [_; 0]);
}

#[tokio::test(start_paused = true)]
async fn declining_the_offer_opens_nothing() {
    let host = Host::new();
    let _answer = host.details.fetches.expect();
    let mut model = model(&host).at_page(2).listed(gallery(5));
    assert_eq!(model.view().dialog, Some(Dialog::ReadFrom { page: 2 }));
    model.read_from_answered(false);
    assert_eq!(model.pump(), [] as [_; 0]);
}

#[tokio::test(start_paused = true)]
async fn the_comments_written_on_the_screen_above_are_previewed_and_stay_cached() {
    let host = Host::new();
    let mut model = loaded(&host).await;
    let mut newer = (*fetched()).clone();
    newer.comments.comments = vec![crate::testing::comment(9, "z")];
    host.details.cache(Arc::new(newer));
    model.on_resume();
    let shown = model.comments_preview().expect("a preview");
    assert_eq!(shown.comments.len(), 1);
}

#[tokio::test(start_paused = true)]
async fn a_vote_that_started_before_new_comments_keeps_them() {
    let host = Host::new();
    let mut model = loaded(&host).await;
    let answer = host.details.votes.expect();
    model.vote_tag("artist:a", 1);
    let mut newer = (*fetched()).clone();
    newer.comments.comments = vec![crate::testing::comment(9, "z")];
    host.details.cache(Arc::new(newer));
    answer.send(Ok(fetched())).unwrap();
    pumped(&mut model).await;
    assert_eq!(
        host.details.cached(5).unwrap().comments.comments.len(),
        1,
        "the vote writes the comments it started with over the newer ones"
    );
    assert_eq!(
        model.comments_preview().expect("a preview").comments.len(),
        1
    );
}

#[tokio::test(start_paused = true)]
async fn an_export_proposes_the_title_the_screen_shows() {
    let host = Host::new();
    host.lists.display.lock().unwrap().japanese_title = true;
    let answer = host.details.fetches.expect();
    let mut page = fetched();
    Arc::make_mut(&mut page).detail.gallery_info.title_japanese = Some("nihongo".to_owned());
    answer.send(Ok(page)).unwrap();
    let mut model = model(&host);
    pumped(&mut model).await;
    *host.details.download.lock().unwrap() = Some(finished(Some("5-title")));
    model.export();
    assert!(matches!(
        &model.pump()[..],
        [Command::Platform { request: Platform::CreateDocument { name, .. }, .. }]
            if name == "nihongo.cbz"
    ));
}

#[tokio::test(start_paused = true)]
async fn favorite_changes_update_the_shown_gallery() {
    let host = Host::new();
    let mut model = loaded(&host).await;
    let change = |gallery_id, slot| FavoriteChange {
        gallery_id,
        slot,
        name: Some("Favorites 3".to_owned()),
        note: None,
    };
    host.details.publish(&change(6, 1));
    host.details.publish(&change(5, 3));
    pumped(&mut model).await;
    pumped(&mut model).await;
    let Detail::Loaded(loaded) = content(&model).detail else {
        panic!("loaded")
    };
    assert_eq!(loaded.favorite.slot, 3);
    assert_eq!(loaded.favorite.name.as_deref(), Some("Favorites 3"));
}

#[tokio::test(start_paused = true)]
async fn the_note_the_favorite_button_asks_for_loads_once() {
    let host = Host::new();
    let mut model = loaded(&host).await;
    host.details.publish(&FavoriteChange {
        gallery_id: 5,
        slot: 2,
        name: None,
        note: None,
    });
    pumped(&mut model).await;
    let note = host.details.notes.expect();
    model.favorite();
    note.send(Ok("kept".to_owned())).unwrap();
    pumped(&mut model).await;
    // No answer is scripted for a second load.
    for _ in 0..2 {
        let Some(Sheet::FavoriteSlot { note, .. }) = model.view().actions.sheet else {
            panic!("the question")
        };
        assert_eq!(note, "kept");
        model.actions.dismiss();
        model.favorite();
    }
}

#[tokio::test(start_paused = true)]
async fn aggressive_preloading_stores_the_first_previews_when_the_page_shows() {
    let host = Host::new();
    host.details.settings.lock().unwrap().aggressive = true;
    let _model = loaded(&host).await;
    settle().await;
    let warmed = host.details.warmed.lock().unwrap().clone();
    assert_eq!(warmed.len(), 4);
    assert!(
        warmed
            .iter()
            .all(|request| request.decode == Decode::Discard)
    );
}

#[tokio::test(start_paused = true)]
async fn a_stored_reading_position_moves_the_read_button() {
    let host = Host::new();
    let mut model = loaded(&host).await;
    host.details.store_read(6, 3);
    pumped(&mut model).await;
    assert_eq!(content(&model).read_page, 0);
    host.details.store_read(5, 7);
    pumped(&mut model).await;
    assert_eq!(content(&model).read_page, 7);

    *host.details.read.lock().unwrap() = 8;
    let drawn = model.page_revision();
    model.on_resume();
    assert_eq!(content(&model).read_page, 8);
    assert!(model.page_revision() > drawn);

    let drawn = model.page_revision();
    model.on_translations();
    assert!(model.page_revision() > drawn);
}

#[tokio::test(start_paused = true)]
async fn a_link_no_browser_takes_says_so() {
    let host = Host::new();
    let mut model = loaded(&host).await;
    model.open_browser();
    model.pump();
    model.answered(0, Answer::Failed(port::Error::NoHandler));
    assert_eq!(model.view().notice, Some(Notice::NoBrowser));
}

#[tokio::test(start_paused = true)]
async fn leaving_the_stack_drops_the_work() {
    let host = Host::new();
    let answer = host.details.fetches.expect();
    let model = model(&host);
    drop(model);
    settle().await;
    assert!(answer.send(Ok(fetched())).is_err());
}
