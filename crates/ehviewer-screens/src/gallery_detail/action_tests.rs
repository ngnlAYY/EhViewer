use ehviewer_domain::download::DownloadState;
use ehviewer_effects::request::Request as Platform;

use super::tests::{fetched, loaded, pumped};
use super::{
    Body, CommentsFooter, CommentsPreview, Detail, Dialog, Fetched, GalleryDetailModel, Notice,
    ReaderRequest,
};
use crate::env::{Download, Failure, FavoriteChange};
use crate::navigator::{Command, Model as _, Target};
use crate::testing::{Host, comment, gallery};

fn offline() -> Failure {
    Failure::new("offline")
}

fn notice(model: &GalleryDetailModel) -> Option<Notice> {
    model.view().notice
}

fn dialog(model: &GalleryDetailModel) -> Option<Dialog> {
    model.view().dialog
}

/// Gives the gallery the favorite slot `slot` (with a `note`) as the host's
/// feed does.
async fn favorited(host: &Host, model: &mut GalleryDetailModel, slot: i32, note: Option<&str>) {
    host.details.publish(&FavoriteChange {
        gallery_id: 5,
        slot,
        name: Some("Favorites".to_owned()),
        note: note.map(str::to_owned),
    });
    pumped(model).await;
}

fn changed(host: &Host) -> Vec<(i64, i32, String)> {
    host.details.changed.lock().unwrap().clone()
}

#[tokio::test(start_paused = true)]
async fn the_default_slot_adds_the_gallery_and_the_answer_is_said() {
    let host = Host::new();
    let mut model = loaded(&host).await;
    *host.details.default_slot.lock().unwrap() = 3;
    let answer = host.details.changes.expect();
    model.favorite();
    assert_eq!(changed(&host), [(5, 3, String::new())]);
    answer.send(Ok(true)).unwrap();
    pumped(&mut model).await;
    assert_eq!(notice(&model), Some(Notice::Favorited));

    let answer = host.details.changes.expect();
    model.favorite();
    answer.send(Err(offline())).unwrap();
    pumped(&mut model).await;
    assert_eq!(notice(&model), Some(Notice::FavoriteFailed));
}

#[tokio::test(start_paused = true)]
async fn the_default_slot_removes_a_favorite() {
    let host = Host::new();
    let mut model = loaded(&host).await;
    *host.details.default_slot.lock().unwrap() = 3;
    favorited(&host, &mut model, 2, Some("note")).await;
    let answer = host.details.changes.expect();
    model.favorite();
    assert_eq!(changed(&host), [(5, -2, String::new())]);
    answer.send(Ok(false)).unwrap();
    pumped(&mut model).await;
    assert_eq!(notice(&model), Some(Notice::Unfavorited));

    let answer = host.details.changes.expect();
    model.favorite();
    answer.send(Err(offline())).unwrap();
    pumped(&mut model).await;
    assert_eq!(notice(&model), Some(Notice::UnfavoriteFailed));
}

#[tokio::test(start_paused = true)]
async fn a_signed_out_user_toggles_the_local_favorite() {
    let host = Host::new();
    let mut model = loaded(&host).await;
    *host.details.signed_in.lock().unwrap() = false;
    let _answer = host.details.changes.expect();
    model.favorite();
    assert_eq!(changed(&host), [(5, -1, String::new())]);
}

#[tokio::test(start_paused = true)]
async fn without_a_default_the_slot_is_asked_with_its_note() {
    let host = Host::new();
    let mut model = loaded(&host).await;
    model.favorite();
    let Some(Dialog::FavoriteSlot {
        names,
        remove_row,
        note,
    }) = dialog(&model)
    else {
        panic!("a slot dialog: {:?}", dialog(&model));
    };
    assert_eq!((names.len(), remove_row, note.as_str()), (10, false, ""));

    let answer = host.details.changes.expect();
    model.favorite_picked(2, "kept");
    assert_eq!(dialog(&model), None);
    assert_eq!(changed(&host), [(5, 1, "kept".to_owned())]);
    answer.send(Ok(true)).unwrap();
    pumped(&mut model).await;
    assert_eq!(notice(&model), Some(Notice::Favorited));

    model.favorite();
    model.favorite_picked(99, "");
    assert_eq!(dialog(&model), None);
    model.favorite_picked(0, "");
    assert_eq!(changed(&host).len(), 1);
}

#[tokio::test(start_paused = true)]
async fn a_cloud_favorite_loads_its_note_before_the_slot_is_asked() {
    let host = Host::new();
    let mut model = loaded(&host).await;
    favorited(&host, &mut model, 2, None).await;
    let note = host.details.notes.expect();
    model.favorite();
    assert_eq!(dialog(&model), None);
    note.send(Ok("hello".to_owned())).unwrap();
    pumped(&mut model).await;
    assert!(matches!(
        dialog(&model),
        Some(Dialog::FavoriteSlot { remove_row: true, note, .. }) if note == "hello"
    ));

    let answer = host.details.changes.expect();
    model.favorite_picked(0, "hello");
    assert_eq!(changed(&host), [(5, -2, "hello".to_owned())]);
    answer.send(Ok(false)).unwrap();
    pumped(&mut model).await;
    assert_eq!(notice(&model), Some(Notice::Unfavorited));

    let note = host.details.notes.expect();
    favorited(&host, &mut model, 2, None).await;
    model.favorite();
    note.send(Err(offline())).unwrap();
    pumped(&mut model).await;
    assert_eq!(dialog(&model), None);
    assert_eq!(notice(&model), Some(Notice::FavoriteFailed));
}

#[tokio::test(start_paused = true)]
async fn the_favorite_button_waits_for_a_gallery() {
    let host = Host::new();
    let _answer = host.details.fetches.expect();
    let mut model = super::tests::model(&host);
    model.favorite();
    model.favorite_picked(0, "");
    assert_eq!(dialog(&model), None);
    assert!(changed(&host).is_empty());
}

#[tokio::test(start_paused = true)]
async fn removing_a_download_asks_remembers_the_box_and_says_a_failure() {
    let host = Host::new();
    let mut model = loaded(&host).await;
    *host.details.download.lock().unwrap() = Some(Download {
        state: DownloadState::Finished,
        dirname: Some("dir".to_owned()),
    });
    *host.details.remove_files.lock().unwrap() = true;
    model.download();
    assert_eq!(
        dialog(&model),
        Some(Dialog::ConfirmRemoveDownload {
            title: "gallery 5".to_owned(),
            remove_files: true
        })
    );
    model.dismiss_dialog();
    model.confirm_remove(true);
    assert!(host.details.removed.lock().unwrap().is_empty());

    model.download();
    let answer = host.details.removes.expect();
    model.confirm_remove(false);
    assert_eq!(dialog(&model), None);
    assert!(!*host.details.remove_files.lock().unwrap());
    assert_eq!(*host.details.removed.lock().unwrap(), [(5, false)]);
    answer.send(Err(offline())).unwrap();
    pumped(&mut model).await;
    assert_eq!(notice(&model), Some(Notice::RemoveFailed(offline())));

    model.download();
    let answer = host.details.removes.expect();
    model.confirm_remove(true);
    answer.send(Ok(())).unwrap();
    pumped(&mut model).await;
    assert_eq!(
        *host.details.removed.lock().unwrap(),
        [(5, false), (5, true)]
    );
}

fn with_comments(count: i64) -> Fetched {
    let mut fetched = fetched();
    fetched.page.comments.comments = (1..=count).map(|id| comment(id, "someone")).collect();
    fetched
}

fn preview(model: &GalleryDetailModel) -> Option<CommentsPreview> {
    let Body::Content(content) = model.view().body else {
        panic!("no content");
    };
    match content.detail {
        Detail::Loaded(loaded) => loaded.comments,
        other => panic!("not loaded: {other:?}"),
    }
}

#[tokio::test(start_paused = true)]
async fn the_body_previews_two_comments_and_says_what_follows() {
    for (count, shown, footer) in [
        (0, 0, CommentsFooter::NoComments),
        (2, 2, CommentsFooter::NoMoreComments),
        (3, 2, CommentsFooter::MoreComments),
    ] {
        let host = Host::new();
        let answer = host.details.fetches.expect();
        let mut model = super::tests::model(&host);
        answer.send(Ok(with_comments(count))).unwrap();
        pumped(&mut model).await;
        let preview = preview(&model).expect("a preview");
        assert_eq!((preview.comments.len(), preview.footer), (shown, footer));
    }

    let host = Host::new();
    *host.details.show_comments.lock().unwrap() = false;
    let model = loaded(&host).await;
    assert_eq!(preview(&model), None);
    let waiting_host = Host::new();
    let _answer = waiting_host.details.fetches.expect();
    let waiting = super::tests::model(&waiting_host);
    assert_eq!(waiting.comments_preview(), None);
}

#[tokio::test(start_paused = true)]
async fn the_comments_open_from_the_preview_and_its_links_go_where_they_point() {
    let host = Host::new();
    let mut model = loaded(&host).await;
    let comments = Command::Navigate {
        destination: Target::GalleryComments { gid: 5 },
        single_top: false,
    };
    model.comments_tapped();
    model.comment_link("#c12");
    assert_eq!(model.pump(), [comments.clone(), comments]);

    model.comment_link("https://e-hentai.org/s/0123456789/5-3");
    assert_eq!(
        model.take_reader_requests(),
        [ReaderRequest {
            gallery: gallery(5),
            page: 2
        }]
    );
    model.comment_link("https://e-hentai.org/g/9/0123456789/");
    model.comment_link("https://e-hentai.org/s/0123456789/9-3");
    model.comment_link("https://example.org/");
    let commands = model.pump();
    assert_eq!(commands.len(), 3);
    assert!(matches!(
        commands[0],
        Command::Navigate {
            destination: Target::GalleryDetail { gid: 9, .. },
            ..
        }
    ));
    assert!(matches!(
        commands[1],
        Command::Navigate {
            destination: Target::Progress { gid: 9, .. },
            ..
        }
    ));
    assert!(matches!(
        &commands[2],
        Command::Platform { request: Platform::OpenUrl(url), .. } if url == "https://example.org/"
    ));
}
