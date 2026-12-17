use super::{Action, Effect, Message, Outcome, State, View};

use Effect::{OpenGallery, RequestToken};
use Outcome::{Accepted, Cancelled};

const GID: i64 = 2_000_000;
const TOKEN: &str = "0123456789";
const PAGE: i32 = 3;
/// The text an invalid link shows.
const WRONG: &str = "Something wrong happened";
/// A failed request's text.
const FAILURE: &str = "Request failed";

/// A text with its blankness.
fn text(text: &str) -> Message {
    Message::new(text, text.trim().is_empty())
}

fn launched() -> Action {
    Action::Launched {
        invalid: text(WRONG),
    }
}

fn retry() -> Action {
    Action::Retry {
        invalid: text(WRONG),
    }
}

fn completed(job: u64, outcome: Outcome) -> Action {
    Action::TokenCompleted { job, outcome }
}

fn failed(job: u64, message: &str) -> Action {
    completed(job, Outcome::Failed(text(message)))
}

const SPINNER: View = View { error: None };

fn error(text: &str) -> View {
    View {
        error: Some(text.to_owned()),
    }
}

fn valid() -> State {
    State::new(GID, TOKEN, PAGE)
}

/// A valid link, launched: its first token request is running.
fn requesting() -> State {
    let mut state = valid();
    state.update(launched());
    state
}

#[test]
fn a_new_screen_shows_the_spinner_until_its_effect_starts() {
    let mut state = valid();
    assert_eq!(state.view(), SPINNER);
    assert_eq!(state.update(launched()), vec![RequestToken { job: 1 }]);
    assert_eq!(state.view(), SPINNER);
}

#[test]
fn each_invalid_argument_shows_the_error_without_a_request() {
    for (gid, token, page) in [(-1, TOKEN, PAGE), (GID, "invalid", PAGE), (GID, TOKEN, -1)] {
        let mut state = State::new(gid, token, page);
        assert_eq!(state.update(launched()), [] as [_; 0]);
        assert_eq!(state.view(), error(WRONG), "{gid} {token} {page}");
        // A click empties the error and checks again.
        assert_eq!(state.update(retry()), [] as [_; 0]);
        assert_eq!(state.view(), error(WRONG));
    }
    // Other negative values and an empty token are not invalid.
    let mut other = State::new(-2, "", -2);
    assert_eq!(other.update(launched()), vec![RequestToken { job: 1 }]);
}

#[test]
fn a_token_replaces_the_screen_with_the_gallery() {
    let mut state = requesting();
    assert_eq!(
        state.update(completed(1, Accepted)),
        vec![OpenGallery { job: 1 }]
    );
    assert_eq!(state.view(), SPINNER);
    assert_eq!(state.update(completed(1, Accepted)), [] as [_; 0]);
}

#[test]
fn a_failure_shows_its_text_and_a_click_asks_again() {
    let mut state = requesting();
    assert_eq!(state.update(failed(1, FAILURE)), [] as [_; 0]);
    assert_eq!(state.view(), error(FAILURE));
    // The effect runs again for the new text and does nothing.
    assert_eq!(state.update(launched()), [] as [_; 0]);
    assert_eq!(state.view(), error(FAILURE));
    assert_eq!(state.update(retry()), vec![RequestToken { job: 2 }]);
    assert_eq!(state.view(), SPINNER);
}

#[test]
fn blank_or_empty_failures_leave_the_spinner() {
    let mut blank = requesting();
    blank.update(failed(1, " "));
    assert_eq!(blank.view(), SPINNER);
    // Nothing can be clicked, and a recreated screen does not ask again.
    assert_eq!(blank.update(retry()), [] as [_; 0]);
    blank.update(Action::Restore);
    assert_eq!(blank.update(launched()), [] as [_; 0]);

    let mut empty = requesting();
    empty.update(failed(1, ""));
    assert_eq!(empty.view(), SPINNER);
    assert_eq!(empty.update(retry()), [] as [_; 0]);
    assert_eq!(empty.update(launched()), [] as [_; 0]);
    // A recreated screen asks again.
    empty.update(Action::Restore);
    assert_eq!(empty.update(launched()), vec![RequestToken { job: 2 }]);
}

#[test]
fn a_cancelled_request_changes_nothing_else() {
    let mut state = requesting();
    assert_eq!(state.update(completed(1, Cancelled)), [] as [_; 0]);
    assert_eq!(state.view(), SPINNER);
    assert_eq!(state.update(retry()), [] as [_; 0]);
}

#[test]
fn an_empty_invalid_text_leaves_the_spinner() {
    let mut state = State::new(-1, TOKEN, PAGE);
    assert_eq!(
        state.update(Action::Launched { invalid: text("") }),
        [] as [_; 0]
    );
    assert_eq!(state.view(), SPINNER);
}

#[test]
fn a_recreated_screen_drops_its_request_and_asks_again() {
    let mut state = requesting();
    assert_eq!(state.update(Action::Restore), [] as [_; 0]);
    assert_eq!(state.view(), SPINNER);
    assert_eq!(state.update(completed(1, Accepted)), [] as [_; 0]);
    assert_eq!(state.update(launched()), vec![RequestToken { job: 2 }]);
    // A second launch while that request runs asks nothing more.
    assert_eq!(state.update(launched()), [] as [_; 0]);
    // A shown error survives recreation.
    state.update(failed(2, FAILURE));
    state.update(Action::Restore);
    assert_eq!(state.view(), error(FAILURE));
}

#[test]
fn a_job_other_than_the_running_one_is_ignored() {
    let mut state = requesting();
    assert_eq!(state.update(completed(7, Accepted)), [] as [_; 0]);
    assert_eq!(state.update(failed(7, FAILURE)), [] as [_; 0]);
    assert_eq!(state.view(), SPINNER);
    assert_eq!(
        state.update(completed(1, Accepted)),
        vec![OpenGallery { job: 1 }]
    );
}

#[test]
fn empty_text_is_always_blank() {
    assert_eq!(Message::new("", false), Message::new("", true));
}
