use std::sync::Arc;

use ehviewer_i18n::Str;

use super::{INVALID_LINK, Problem, ProgressModel};
use crate::env::Failure;
use crate::navigator::{Answer, Command, Context, EntryId, Model, Saved, Target};
use crate::testing::{Host, settle};
use crate::view::Changes;

fn context(host: &Arc<Host>) -> Context {
    Context {
        id: EntryId::new(1),
        env: host.clone(),
        changes: Changes::new(),
    }
}

fn link(host: &Arc<Host>) -> ProgressModel {
    ProgressModel::new(&context(host), 5, "pagetoken", 3, None)
}

async fn pumped(model: &mut ProgressModel) -> Vec<Command> {
    settle().await;
    model.pump()
}

#[tokio::test(start_paused = true)]
async fn the_token_replaces_the_screen_with_the_gallery() {
    let host = Host::new();
    let answer = host.details.tokens.expect();
    let mut model = link(&host);
    assert_eq!(model.view().error, None);
    answer.send(Ok("gallerytoken".to_owned())).unwrap();
    assert_eq!(
        pumped(&mut model).await,
        [Command::Replace(Target::GalleryDetail {
            gid: 5,
            token: "gallerytoken".to_owned(),
            page: 3
        })]
    );
}

#[tokio::test(start_paused = true)]
async fn a_token_that_arrives_while_covered_opens_the_gallery_on_return() {
    let host = Host::new();
    let answer = host.details.tokens.expect();
    let mut model = link(&host);
    model.on_covered();
    answer.send(Ok("t".to_owned())).unwrap();
    assert_eq!(pumped(&mut model).await, [] as [_; 0]);
    model.on_resume();
    assert!(matches!(model.pump().as_slice(), [Command::Replace(_)]));
}

#[tokio::test(start_paused = true)]
async fn a_failed_request_shows_its_text_and_a_tap_asks_again() {
    let host = Host::new();
    let answer = host.details.tokens.expect();
    let mut model = link(&host);
    answer.send(Err(Failure::new("offline"))).unwrap();
    assert_eq!(pumped(&mut model).await, [] as [_; 0]);
    assert_eq!(
        model.view().error,
        Some(Problem::Failed(Failure::new("offline")))
    );

    let again = host.details.tokens.expect();
    model.retry();
    assert_eq!(model.view().error, None);
    again.send(Ok("t".to_owned())).unwrap();
    assert_eq!(pumped(&mut model).await.len(), 1);
}

#[tokio::test(start_paused = true)]
async fn a_blank_failure_keeps_the_spinner() {
    let host = Host::new();
    let answer = host.details.tokens.expect();
    let mut model = link(&host);
    answer.send(Err(Failure::new(" "))).unwrap();
    pumped(&mut model).await;
    assert_eq!(model.view().error, None);
    model.retry();
}

#[tokio::test(start_paused = true)]
async fn a_broken_link_shows_the_invalid_link_error_without_a_request() {
    let host = Host::new();
    let model = ProgressModel::new(&context(&host), -1, "pagetoken", 3, None);
    assert_eq!(model.view().error, Some(Problem::InvalidLink));
    assert_eq!(INVALID_LINK, "invalid_link");
}

#[tokio::test(start_paused = true)]
async fn the_saved_error_survives_a_restart_and_the_request_does_not() {
    let host = Host::new();
    let answer = host.details.tokens.expect();
    let mut model = link(&host);
    // The catalog string stays one, so a changed language is followed.
    let timeout = Failure::keyed(Str::ErrorTimeout);
    answer.send(Err(timeout.clone())).unwrap();
    pumped(&mut model).await;
    let saved = model.saved();
    assert!(matches!(saved, Saved::Progress { .. }));

    let restored = ProgressModel::new(&context(&host), 5, "pagetoken", 3, Some(&saved));
    assert_eq!(restored.view().error, Some(Problem::Failed(timeout)));
}

#[tokio::test(start_paused = true)]
async fn leaving_the_stack_drops_the_request() {
    let host = Host::new();
    let answer = host.details.tokens.expect();
    drop(link(&host));
    settle().await;
    assert!(answer.send(Ok("t".to_owned())).is_err());
}

#[tokio::test(start_paused = true)]
async fn platform_answers_change_nothing() {
    let host = Host::new();
    let _answer = host.details.tokens.expect();
    let mut model = link(&host);
    model.answered(0, Answer::Done);
    assert_eq!(model.view().error, None);
}
