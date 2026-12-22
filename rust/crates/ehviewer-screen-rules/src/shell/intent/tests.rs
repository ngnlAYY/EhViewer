use super::{Intent, Shared, Uri};
use crate::shell::tests::{CONFIG, composed, created, detail, navigate, run};
use crate::shell::{Action, Effect};
use ehviewer_domain::destination::Destination;

fn view(text: &str) -> Action {
    Action::NewIntent(Intent::View(Some(Uri::Other {
        text: text.to_owned(),
    })))
}

fn send_text(text: Option<&str>) -> Action {
    Action::NewIntent(Intent::Send(Shared::Text(text.map(str::to_owned))))
}

#[test]
fn a_content_uri_opens_the_reader_on_top_with_its_text() {
    let mut state = composed(CONFIG);
    assert_eq!(
        run(
            &mut state,
            Action::NewIntent(Intent::View(Some(Uri::Content {
                text: "content://x/1".to_owned()
            })))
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
fn a_view_intent_without_data_and_other_intents_do_nothing() {
    let mut state = composed(CONFIG);
    for intent in [Intent::View(None), Intent::Main, Intent::Other] {
        assert_eq!(run(&mut state, Action::NewIntent(intent)), [] as [_; 0]);
    }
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
    assert_eq!(run(&mut state, send_text(Some("cats"))), [] as [_; 0]);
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
    run(&mut state, send_text(Some("cats")));
    assert_eq!(run(&mut state, Action::DialogDismissed), [] as [_; 0]);
    assert_eq!(run(&mut state, send_text(Some("dogs"))), [] as [_; 0]);
}

#[test]
fn a_shared_url_opens_and_a_shared_keyword_searches() {
    let mut state = composed(CONFIG);
    assert_eq!(
        run(&mut state, send_text(Some("https://x/g/5/dddddddddd"))),
        vec![navigate(detail(5, "dddddddddd"))]
    );
    assert_eq!(
        run(&mut state, send_text(Some("cats"))),
        vec![navigate(Destination::GalleryList(
            "keyword:cats".to_owned()
        ))]
    );
    assert_eq!(run(&mut state, send_text(None)), [] as [_; 0]);
}

#[test]
fn a_shared_image_is_hashed_then_searched() {
    let mut state = composed(CONFIG);
    assert_eq!(
        run(
            &mut state,
            Action::NewIntent(Intent::Send(Shared::Image(Some(
                "content://img".to_owned()
            ))))
        ),
        vec![Effect::HashImage {
            stream: "content://img".to_owned()
        }]
    );
    assert_eq!(run(&mut state, send_text(Some("cats"))), [] as [_; 0]);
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
fn a_share_without_a_stream_or_of_another_type_does_nothing() {
    let mut state = composed(CONFIG);
    for shared in [Shared::Image(None), Shared::Other] {
        assert_eq!(
            run(&mut state, Action::NewIntent(Intent::Send(shared))),
            [] as [_; 0]
        );
    }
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
    assert_eq!(run(&mut state, send_text(Some("cats"))), [] as [_; 0]);
}
