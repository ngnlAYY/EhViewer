use super::{Intent, Shared, Uri};
use crate::shell::tests::{composed, created, detail, navigate, run};
use crate::shell::{Action, Effect};
use crate::testing::CONFIG;
use ehviewer_domain::destination::Destination;

fn view(text: &str) -> Action {
    Action::NewIntent(Intent::View(Uri::Other {
        text: text.to_owned(),
    }))
}

fn send_text(text: &str) -> Action {
    Action::NewIntent(Intent::Send(Shared::Text(text.to_owned())))
}

#[test]
fn a_content_uri_opens_the_reader_on_top_with_its_text() {
    let mut state = composed(CONFIG);
    assert_eq!(
        run(
            &mut state,
            Action::NewIntent(Intent::View(Uri::Content {
                text: "content://x/1".to_owned()
            }))
        ),
        vec![Effect::Navigate {
            destination: Destination::ReaderArchive {
                source: "content://x/1".to_owned()
            },
            single_top: true,
        }]
    );
}

#[test]
fn the_launcher_intent_does_nothing() {
    let mut state = composed(CONFIG);
    assert_eq!(
        run(&mut state, Action::NewIntent(Intent::Main)),
        [] as [_; 0]
    );
}

#[test]
fn a_site_url_opens_its_destination() {
    let mut state = composed(CONFIG);
    assert_eq!(
        run(&mut state, view("https://x/g/5/dddddddddd")),
        vec![navigate(detail(5, "dddddddddd"))]
    );
}

#[test]
fn an_unparsable_url_asks_for_text_and_copies_the_answer_before_the_next_intent() {
    let mut state = composed(CONFIG);
    assert_eq!(
        run(&mut state, view("https://nowhere")),
        vec![Effect::PromptUrlText {
            initial: "https://nowhere".to_owned()
        }]
    );
    assert_eq!(run(&mut state, send_text("cats")), [] as [_; 0]);
    assert_eq!(
        run(&mut state, Action::UrlTextConfirmed("edited".to_owned())),
        vec![
            Effect::CopyToClipboard("edited".to_owned()),
            navigate(Destination::GalleryList("keyword:cats".to_owned())),
        ]
    );
    assert_eq!(
        run(&mut state, Action::UrlTextConfirmed("again".to_owned())),
        [] as [_; 0]
    );
}

#[test]
fn dismissing_the_url_text_dialog_stops_intent_handling() {
    let mut state = composed(CONFIG);
    run(&mut state, view("https://nowhere"));
    run(&mut state, send_text("cats"));
    assert_eq!(run(&mut state, Action::DialogDismissed), [] as [_; 0]);
    assert_eq!(run(&mut state, send_text("dogs")), [] as [_; 0]);
}

#[test]
fn a_new_activity_restarts_intent_handling_and_drops_the_stale_intents() {
    let mut state = composed(CONFIG);
    run(&mut state, view("https://nowhere"));
    assert_eq!(run(&mut state, Action::DialogDismissed), [] as [_; 0]);
    assert_eq!(run(&mut state, send_text("dogs")), [] as [_; 0]);
    assert_eq!(run(&mut state, Action::Attached), [] as [_; 0]);
    assert_eq!(
        run(&mut state, send_text("cats")),
        vec![navigate(Destination::GalleryList(
            "keyword:cats".to_owned()
        ))]
    );
}

#[test]
fn a_new_activity_ends_an_open_url_text_dialog_and_drops_the_queue() {
    let mut state = composed(CONFIG);
    run(&mut state, view("https://nowhere"));
    run(&mut state, send_text("dogs"));
    assert_eq!(run(&mut state, Action::Attached), [] as [_; 0]);
    assert_eq!(state.view().dialog, None);
    assert_eq!(
        run(&mut state, send_text("cats")),
        vec![navigate(Destination::GalleryList(
            "keyword:cats".to_owned()
        ))]
    );
    assert_eq!(
        run(&mut state, Action::UrlTextConfirmed("late".to_owned())),
        [] as [_; 0]
    );
}

#[test]
fn an_activity_attaching_before_the_content_composes_keeps_the_queue() {
    let mut state = created(CONFIG);
    run(&mut state, send_text("cats"));
    assert_eq!(run(&mut state, Action::Attached), [] as [_; 0]);
    assert!(
        run(&mut state, Action::Initialized).contains(&navigate(Destination::GalleryList(
            "keyword:cats".to_owned()
        )))
    );
}

#[test]
fn a_shared_url_opens_and_a_shared_keyword_searches() {
    let mut state = composed(CONFIG);
    assert_eq!(
        run(&mut state, send_text("https://x/g/5/dddddddddd")),
        vec![navigate(detail(5, "dddddddddd"))]
    );
    assert_eq!(
        run(&mut state, send_text("cats")),
        vec![navigate(Destination::GalleryList(
            "keyword:cats".to_owned()
        ))]
    );
}

#[test]
fn a_shared_image_is_hashed_then_searched() {
    let mut state = composed(CONFIG);
    assert_eq!(
        run(
            &mut state,
            Action::NewIntent(Intent::Send(Shared::Image("content://img".to_owned())))
        ),
        vec![Effect::HashImage {
            stream: "content://img".to_owned()
        }]
    );
    assert_eq!(run(&mut state, send_text("cats")), [] as [_; 0]);
    assert_eq!(
        run(&mut state, Action::ImageHashed("abc".to_owned())),
        vec![
            navigate(Destination::GalleryList("image:abc".to_owned())),
            navigate(Destination::GalleryList("keyword:cats".to_owned())),
        ]
    );
    assert_eq!(
        run(&mut state, Action::ImageHashed("late".to_owned())),
        [] as [_; 0]
    );
}

#[test]
fn the_download_notification_opens_the_downloads_and_may_clear_the_service_first() {
    let mut state = composed(CONFIG);
    let notification = |clear_download_service| {
        Action::NewIntent(Intent::StartDownloadScene {
            clear_download_service,
        })
    };
    assert_eq!(
        run(&mut state, notification(true)),
        vec![
            Effect::ClearDownloadService,
            navigate(Destination::Downloads)
        ]
    );
    assert_eq!(
        run(&mut state, notification(false)),
        vec![navigate(Destination::Downloads)]
    );
}

#[test]
fn intents_wait_until_the_content_composes() {
    let mut state = created(CONFIG);
    assert_eq!(run(&mut state, send_text("cats")), [] as [_; 0]);
}
