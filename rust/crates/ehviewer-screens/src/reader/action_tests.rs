use std::fs;

use ehviewer_effects::event::{Event, Ticket};
use ehviewer_effects::gallery::Placement;
use ehviewer_effects::port::Error;
use ehviewer_effects::request::{Permission, Request, Uri};

use super::tests::reading;
use super::{Dialog, Flag, Notice, ReaderModel, Setting};
use crate::navigator::{Answer, Command, Model as _};
use crate::scope;
use crate::testing::{Host, settle};

/// The platform requests an action made, with their tags.
fn platform(model: &mut ReaderModel) -> Vec<(Request, u64)> {
    model
        .pump()
        .into_iter()
        .filter_map(|command| match command {
            Command::Platform { request, tag } => Some((request, tag)),
            _ => None,
        })
        .collect()
}

/// Runs `start`, answers the copy of the page with `uri` and returns what the
/// action asks the platform.
async fn provide(
    host: &Host,
    model: &mut ReaderModel,
    start: impl FnOnce(&mut ReaderModel),
    uri: Option<&str>,
) -> Vec<(Request, u64)> {
    let answer = host.readers.images.expect();
    start(model);
    assert!(answer.send(uri.map(Uri::new)).is_ok());
    settle().await;
    platform(model)
}

fn notice(model: &ReaderModel) -> Option<Notice> {
    model.view().notice
}

/// Waits for the file work of an action to say how it ended.
async fn stored(model: &mut ReaderModel) {
    let mut wakes = scope::wakes();
    loop {
        model.pump();
        if notice(model).is_some() {
            return;
        }
        wakes.changed().await.unwrap();
    }
}

const IMAGE: &str = "file:///temp/Title - 2.png";

#[tokio::test(start_paused = true)]
async fn a_long_tap_opens_the_sheet_when_the_setting_allows_it() {
    let host = Host::new();
    let (mut model, _loader) = reading(&host, 3, 0).await;
    model.page_pressed(7);
    assert_eq!(model.view().dialog, None);
    model.page_pressed(1);
    assert_eq!(model.view().dialog, Some(Dialog::Page { index: 1 }));
    model.dismiss_dialog();
    model.set(Setting::Flag(Flag::LongTapAction, false));
    model.page_pressed(1);
    assert_eq!(model.view().dialog, None);
}

#[tokio::test(start_paused = true)]
async fn share_offers_the_copy_with_the_gallery_address() {
    let host = Host::new();
    let (mut model, _loader) = reading(&host, 3, 0).await;
    model.page_pressed(1);
    let requests = provide(&host, &mut model, |model| model.share(1), Some(IMAGE)).await;
    assert_eq!(model.view().dialog, None);
    assert_eq!(
        requests
            .iter()
            .map(|(request, _)| request)
            .collect::<Vec<_>>(),
        [&Request::ShareImage {
            image: Uri::new(IMAGE),
            gallery_url: Some("https://e-hentai.org/g/5/token5/".to_owned()),
        }]
    );
    let tag = requests[0].1;
    model.answered(tag + 1, Answer::Failed(Error::NoHandler));
    assert_eq!(notice(&model), None);
    model.answered(tag, Answer::Done);
    assert_eq!(notice(&model), None);
    model.answered(tag, Answer::Failed(Error::NoHandler));
    assert_eq!(notice(&model), None);
}

#[tokio::test(start_paused = true)]
async fn a_chooser_that_cannot_start_says_no_app_can_take_the_image() {
    let host = Host::new();
    let (mut model, _loader) = reading(&host, 3, 0).await;
    let requests = provide(&host, &mut model, |model| model.share(0), Some(IMAGE)).await;
    model.answered(requests[0].1, Answer::Failed(Error::NoHandler));
    assert_eq!(notice(&model), Some(Notice::NoActivity));
    model.dismiss_notice();
    assert_eq!(notice(&model), None);

    let requests = provide(&host, &mut model, |model| model.share(0), Some(IMAGE)).await;
    model.answered(
        requests[0].1,
        Answer::Event(Event::Unavailable {
            ticket: Ticket::new(1),
        }),
    );
    assert_eq!(notice(&model), Some(Notice::NoActivity));
}

#[tokio::test(start_paused = true)]
async fn a_page_that_cannot_be_copied_cannot_be_saved() {
    let host = Host::new();
    let (mut model, _loader) = reading(&host, 3, 0).await;
    assert_eq!(
        provide(&host, &mut model, |model| model.share(0), None).await,
        [] as [_; 0]
    );
    assert_eq!(notice(&model), Some(Notice::CannotSave));
    model.dismiss_notice();
    assert_eq!(
        provide(&host, &mut model, |model| model.copy(0), None).await,
        [] as [_; 0]
    );
    assert_eq!(notice(&model), Some(Notice::CannotSave));
    model.share(9);
    model.copy(9);
    model.save(9);
    model.save_to(9);
}

#[tokio::test(start_paused = true)]
async fn copy_puts_the_page_on_the_clipboard_and_says_so_before_android_13() {
    let host = Host::new();
    let (mut model, _loader) = reading(&host, 3, 0).await;
    let requests = provide(&host, &mut model, |model| model.copy(2), Some(IMAGE)).await;
    assert_eq!(requests[0].0, Request::CopyImage(Uri::new(IMAGE)));
    assert_eq!(notice(&model), Some(Notice::Copied));

    host.readers.platform.lock().unwrap().announces_copy = false;
    model.dismiss_notice();
    let requests = provide(&host, &mut model, |model| model.copy(2), Some(IMAGE)).await;
    assert_eq!(requests.len(), 1);
    assert_eq!(notice(&model), None);
}

#[tokio::test(start_paused = true)]
async fn save_writes_the_page_through_the_media_store() {
    let host = Host::new();
    let files = tempfile::tempdir().unwrap();
    let file = files.path().join("saved.png");
    host.effects.set_document_file(Some(file.clone()));
    let (mut model, _loader) = reading(&host, 3, 0).await;
    model.save(1);
    // The write is not on the thread that asked for it.
    assert_eq!(notice(&model), None);
    stored(&mut model).await;
    assert_eq!(platform(&mut model), [] as [_; 0]);

    assert_eq!(fs::read(&file).unwrap(), b"page 1");
    let inserted = host.effects.inserted();
    assert_eq!(inserted.len(), 1);
    assert_eq!(inserted[0].display_name, "Title - 2.png");
    assert_eq!(inserted[0].mime_type, "image/png");
    assert!(matches!(inserted[0].placement, Placement::Pending { .. }));
    assert_eq!(host.effects.published().len(), 1);
    assert_eq!(
        notice(&model),
        Some(Notice::Saved {
            path: "Pictures/EhViewer/Title - 2.png".to_owned()
        })
    );
}

#[tokio::test(start_paused = true)]
async fn a_page_that_cannot_be_written_is_removed_and_says_so_before_saying_it_saved() {
    let host = Host::new();
    let (mut model, _loader) = reading(&host, 3, 0).await;
    model.save(0);
    stored(&mut model).await;
    assert_eq!(host.effects.deleted().len(), 1);
    assert_eq!(host.effects.published(), [] as [_; 0]);
    assert_eq!(notice(&model), Some(Notice::CannotSave));
    model.dismiss_notice();
    assert!(matches!(notice(&model), Some(Notice::Saved { .. })));
    model.dismiss_notice();
    assert_eq!(notice(&model), None);
}

#[tokio::test(start_paused = true)]
async fn a_page_its_provider_refuses_is_removed() {
    let host = Host::new();
    let files = tempfile::tempdir().unwrap();
    host.effects
        .set_document_file(Some(files.path().join("saved.png")));
    host.effects.refuse_document_closes(true);
    let (mut model, _loader) = reading(&host, 3, 0).await;
    model.save(1);
    stored(&mut model).await;
    assert_eq!(notice(&model), Some(Notice::CannotSave));
    assert_eq!(host.effects.deleted().len(), 1);
    assert_eq!(host.effects.published(), [] as [_; 0]);
}

#[tokio::test(start_paused = true)]
async fn a_media_store_that_does_not_end_the_image_changes_nothing_the_user_is_told() {
    let host = Host::new();
    host.effects.fail_image_endings_with(Some(Error::Failed));
    let files = tempfile::tempdir().unwrap();
    let (mut model, _loader) = reading(&host, 3, 0).await;
    model.save(0);
    stored(&mut model).await;
    assert_eq!(notice(&model), Some(Notice::CannotSave));
    model.dismiss_notice();
    model.dismiss_notice();

    host.effects
        .set_document_file(Some(files.path().join("saved.png")));
    model.save(1);
    stored(&mut model).await;
    assert!(matches!(notice(&model), Some(Notice::Saved { .. })));
    assert_eq!(host.effects.deleted(), [] as [_; 0]);
    assert_eq!(host.effects.published(), [] as [_; 0]);
}

#[tokio::test(start_paused = true)]
async fn save_before_scoped_storage_asks_for_storage_access() {
    let host = Host::new();
    host.readers.platform.lock().unwrap().scoped_storage = false;
    let pictures = tempfile::tempdir().unwrap();
    host.effects
        .set_pictures_directory(Some(pictures.path().to_path_buf()));
    host.effects
        .set_document_file(Some(pictures.path().join("out.png")));
    let (mut model, _loader) = reading(&host, 3, 0).await;

    model.save(1);
    let requests = platform(&mut model);
    assert_eq!(
        requests[0].0,
        Request::RequestPermission(Permission::StorageWrite)
    );
    model.answered(
        requests[0].1,
        Answer::Event(Event::PermissionAnswered {
            ticket: Ticket::new(1),
            granted: false,
        }),
    );
    assert_eq!(notice(&model), Some(Notice::PermissionDenied));
    model.dismiss_notice();

    model.save(1);
    let requests = platform(&mut model);
    model.answered(requests[0].1, Answer::Done);
    stored(&mut model).await;
    let inserted = host.effects.inserted();
    assert!(
        matches!(&inserted[0].placement, Placement::Shared { path } if path.ends_with("EhViewer/Title - 2.png"))
    );
    assert!(pictures.path().join("EhViewer").is_dir());
    assert!(
        matches!(notice(&model), Some(Notice::Saved { path }) if path.ends_with("EhViewer/Title - 2.png"))
    );
    assert_eq!(host.effects.published(), [] as [_; 0]);
    model.dismiss_notice();

    model.save(1);
    let requests = platform(&mut model);
    model.answered(requests[0].1, Answer::Failed(Error::Failed));
    assert_eq!(notice(&model), Some(Notice::PermissionDenied));
}

#[tokio::test(start_paused = true)]
async fn an_unprepared_directory_or_media_store_cannot_save() {
    let host = Host::new();
    host.readers.platform.lock().unwrap().scoped_storage = false;
    let (mut model, _loader) = reading(&host, 3, 0).await;
    model.save(1);
    let requests = platform(&mut model);
    model.answered(requests[0].1, Answer::Done);
    assert_eq!(notice(&model), Some(Notice::CannotSave));
    model.dismiss_notice();

    host.readers.platform.lock().unwrap().scoped_storage = true;
    host.effects.fail_with(Some(Error::Failed));
    model.save(1);
    stored(&mut model).await;
    assert_eq!(notice(&model), Some(Notice::CannotSave));
}

#[tokio::test(start_paused = true)]
async fn save_to_writes_the_page_to_the_picked_document() {
    let host = Host::new();
    let files = tempfile::tempdir().unwrap();
    let file = files.path().join("picked.png");
    host.effects.set_document_file(Some(file.clone()));
    let (mut model, _loader) = reading(&host, 3, 0).await;

    model.save_to(2);
    let requests = platform(&mut model);
    assert_eq!(
        requests[0].0,
        Request::CreateDocument {
            name: "Title - 3.png".to_owned(),
            mime: "image/png".to_owned()
        }
    );
    model.answered(
        requests[0].1,
        Answer::Event(Event::Picked {
            ticket: Ticket::new(1),
            uri: Some(Uri::new("content://documents/3")),
        }),
    );
    stored(&mut model).await;
    assert_eq!(fs::read(&file).unwrap(), b"page 2");
    assert_eq!(
        notice(&model),
        Some(Notice::Saved {
            path: "content://documents/3".to_owned()
        })
    );
}

#[tokio::test(start_paused = true)]
async fn a_dismissed_picker_does_nothing_and_a_failed_one_says_no_app_can_take_it() {
    let host = Host::new();
    let (mut model, _loader) = reading(&host, 3, 0).await;
    model.save_to(0);
    let requests = platform(&mut model);
    model.answered(
        requests[0].1,
        Answer::Event(Event::Picked {
            ticket: Ticket::new(1),
            uri: None,
        }),
    );
    assert_eq!(notice(&model), None);

    model.save_to(0);
    let requests = platform(&mut model);
    model.answered(requests[0].1, Answer::Failed(Error::NoHandler));
    assert_eq!(notice(&model), Some(Notice::NoActivity));
    model.dismiss_notice();

    // The write to the picked document fails: no recorded document file.
    model.save_to(0);
    let requests = platform(&mut model);
    model.answered(
        requests[0].1,
        Answer::Event(Event::Picked {
            ticket: Ticket::new(1),
            uri: Some(Uri::new("content://documents/4")),
        }),
    );
    stored(&mut model).await;
    assert_eq!(notice(&model), Some(Notice::NoActivity));
}

#[tokio::test(start_paused = true)]
async fn the_picked_document_is_named_by_the_path_the_platform_shows() {
    let host = Host::new();
    let files = tempfile::tempdir().unwrap();
    host.effects
        .set_document_file(Some(files.path().join("picked.png")));
    host.readers.shown.lock().unwrap().insert(
        "content://documents/3".to_owned(),
        "/storage/emulated/0/Download/Title - 3.png".to_owned(),
    );
    let (mut model, _loader) = reading(&host, 3, 0).await;
    model.save_to(2);
    let requests = platform(&mut model);
    model.answered(
        requests[0].1,
        Answer::Event(Event::Picked {
            ticket: Ticket::new(1),
            uri: Some(Uri::new("content://documents/3")),
        }),
    );
    stored(&mut model).await;
    assert_eq!(
        notice(&model),
        Some(Notice::Saved {
            path: "/storage/emulated/0/Download/Title - 3.png".to_owned()
        })
    );
}

#[tokio::test(start_paused = true)]
async fn leaving_during_a_save_still_publishes_the_image() {
    let host = Host::new();
    let files = tempfile::tempdir().unwrap();
    host.effects
        .set_document_file(Some(files.path().join("saved.png")));
    let (mut model, _loader) = reading(&host, 3, 0).await;
    let mut wakes = scope::wakes();
    model.save(1);
    drop(model);
    while host.effects.published().is_empty() {
        wakes.changed().await.unwrap();
    }
}
