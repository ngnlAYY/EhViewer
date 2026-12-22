use std::cell::RefCell;

use super::{Notice, Notifier, Outcome, run};

#[test]
fn only_success_is_recorded_as_success() {
    assert!(Outcome::Success.is_success());
    assert!(!Outcome::Retry.is_success());
}

#[derive(Default)]
struct Recorder {
    posted: RefCell<Vec<Notice<String>>>,
    unreadable: bool,
    unpostable: bool,
}

impl Notifier for Recorder {
    type Text = String;
    type Error = String;

    fn parse(&self, html: &str) -> Result<Notice<String>, String> {
        if self.unreadable {
            return Err("unreadable".to_owned());
        }
        let link = html
            .split_once("href=\"")
            .and_then(|(_, rest)| rest.split_once('"').map(|(url, _)| url.to_owned()));
        Ok(Notice {
            text: html.to_owned(),
            link,
        })
    }

    fn post(&self, notice: Notice<String>) -> Result<(), String> {
        if self.unpostable {
            return Err("denied".to_owned());
        }
        self.posted.borrow_mut().push(notice);
        Ok(())
    }
}

async fn outcome(result: Result<Option<String>, String>, notifier: &Recorder) -> Outcome {
    run(async || result, notifier).await
}

#[tokio::test]
async fn no_event_pane_posts_nothing() {
    let notifier = Recorder::default();
    assert_eq!(outcome(Ok(None), &notifier).await, Outcome::Success);
    assert!(notifier.posted.borrow().is_empty());
}

#[tokio::test]
async fn an_event_pane_is_posted_with_its_first_link() {
    let notifier = Recorder::default();
    let html = "<a href=\"https://e-hentai.org/news\">News</a>".to_owned();
    assert_eq!(
        outcome(Ok(Some(html.clone())), &notifier).await,
        Outcome::Success
    );
    assert_eq!(
        *notifier.posted.borrow(),
        [Notice {
            text: html,
            link: Some("https://e-hentai.org/news".to_owned()),
        }]
    );
}

#[tokio::test]
async fn a_failed_check_is_retried() {
    let notifier = Recorder::default();
    let result = outcome(Err("offline".to_owned()), &notifier).await;
    assert_eq!(result, Outcome::Retry);
    assert!(notifier.posted.borrow().is_empty());
}

#[tokio::test]
async fn an_unreadable_pane_is_retried() {
    let notifier = Recorder {
        unreadable: true,
        ..Recorder::default()
    };
    let result = outcome(Ok(Some("pane".to_owned())), &notifier).await;
    assert_eq!(result, Outcome::Retry);
}

#[tokio::test]
async fn a_notice_that_cannot_be_posted_still_succeeds() {
    let notifier = Recorder {
        unpostable: true,
        ..Recorder::default()
    };
    let result = outcome(Ok(Some("pane".to_owned())), &notifier).await;
    assert_eq!(result, Outcome::Success);
}

#[test]
fn the_notice_takes_no_identifier_of_the_download_notifications() {
    use ehviewer_download::notification::Slot;

    for slot in [Slot::Downloading, Slot::Downloaded, Slot::Fatal] {
        assert_ne!(super::NOTIFICATION_ID, slot.id());
    }
}
