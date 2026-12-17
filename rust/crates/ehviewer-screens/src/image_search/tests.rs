use std::sync::Arc;

use ehviewer_effects::event::{Event, Ticket};
use ehviewer_effects::port;
use ehviewer_effects::request::{Request, Uri};
use ehviewer_screen_rules::shell::destination::Destination;

use super::{ImageSearchModel, Notice};
use crate::env::Failure;
use crate::navigator::{Answer, Command, Context, EntryId, Model, Saved};
use crate::testing::{Host, settle};
use crate::view::Changes;

fn context(host: &Arc<Host>) -> Context {
    Context {
        id: EntryId::new(1),
        env: host.clone(),
        changes: Changes::new(),
    }
}

fn picked(uri: Option<&str>) -> Answer {
    Answer::Event(Event::Picked {
        ticket: Ticket::new(0),
        uri: uri.map(Uri::new),
    })
}

/// A screen that asked for the picker and gets `answer`.
fn after_picker(host: &Arc<Host>, answer: Answer) -> ImageSearchModel {
    let mut model = ImageSearchModel::new(&context(host), None);
    model.select_image();
    assert_eq!(
        model.pump(),
        [Command::Platform {
            request: Request::PickImage,
            tag: 0
        }]
    );
    model.answered(0, answer);
    model
}

#[tokio::test(start_paused = true)]
async fn the_picked_image_is_shown_and_a_closed_picker_clears_it() {
    let host = Host::new();
    let mut model = after_picker(&host, picked(Some("content://image/1")));
    assert_eq!(model.view().image.as_deref(), Some("content://image/1"));

    model.select_image();
    assert_eq!(model.pump().len(), 1);
    model.answered(1, picked(None));
    assert_eq!(model.view().image, None);
}

#[tokio::test(start_paused = true)]
async fn an_answer_of_another_request_or_a_refused_picker_changes_nothing() {
    let host = Host::new();
    let mut model = after_picker(&host, picked(Some("content://image/1")));
    model.answered(7, picked(None));
    model.select_image();
    model.pump();
    model.answered(1, Answer::Failed(port::Error::Unsupported));
    model.answered(1, picked(None));
    assert_eq!(model.view().image.as_deref(), Some("content://image/1"));
    model.select_image();
    model.pump();
    model.answered(2, Answer::Done);
    assert_eq!(model.view().image.as_deref(), Some("content://image/1"));
}

#[tokio::test(start_paused = true)]
async fn searching_without_an_image_asks_for_one() {
    let host = Host::new();
    let mut model = ImageSearchModel::new(&context(&host), None);
    model.search();
    assert_eq!(model.view().notice, Some(Notice::SelectImageFirst));
    model.dismiss_notice();
    assert_eq!(model.view().notice, None);
    assert_eq!(host.searches.hashed(), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn the_search_opens_the_list_of_the_images_fingerprint() {
    let host = Host::new();
    let hash = host.searches.hashes.expect();
    let mut model = after_picker(&host, picked(Some("content://image/1")));

    model.search();
    model.search();
    assert!(model.view().searching);
    settle().await;
    assert_eq!(host.searches.hashed(), ["content://image/1"]);
    assert_eq!(model.pump(), [] as [_; 0]);

    hash.send(Ok("0123abcd".to_owned())).unwrap();
    settle().await;
    let commands = model.pump();
    assert!(!model.view().searching);
    assert!(matches!(
        commands.as_slice(),
        [Command::Navigate {
            destination: Destination::GalleryList(list),
            single_top: false,
        }] if list.mode == 4 && list.image_hash.as_deref() == Some("0123abcd")
    ));
}

#[tokio::test(start_paused = true)]
async fn an_unreadable_image_shows_why() {
    let host = Host::new();
    host.searches
        .hashes
        .expect()
        .send(Err(Failure::new("gone")))
        .unwrap();
    let mut model = after_picker(&host, picked(Some("content://image/1")));
    model.search();
    settle().await;
    assert_eq!(model.pump(), [] as [_; 0]);
    assert_eq!(
        model.view().notice,
        Some(Notice::Unreadable(Failure::new("gone")))
    );
    assert!(!model.view().searching);
}

#[tokio::test(start_paused = true)]
async fn the_image_survives_a_restart() {
    let host = Host::new();
    let model = after_picker(&host, picked(Some("content://image/1")));
    let saved = model.saved();
    assert_eq!(
        saved,
        Saved::ImageSearch(Some("content://image/1".to_owned()))
    );

    let restored = ImageSearchModel::new(&context(&host), Some(&saved));
    assert_eq!(restored.view().image.as_deref(), Some("content://image/1"));
    let blank = ImageSearchModel::new(&context(&host), Some(&Saved::Blank));
    assert_eq!(blank.view().image, None);
}
