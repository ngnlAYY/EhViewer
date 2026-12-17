use super::{Action, Effect, EmptyHint, State, View};

use Action::{ClearConfirmed, ClearTapped, GalleryDismissed, SearchApplied};
use Effect::{ClearHistory, ConfirmClear, DeleteGallery, RefreshList};

const KEYWORD: &str = "Third";

fn whole() -> View {
    View {
        search: None,
        empty_hint: EmptyHint::NoHistory,
    }
}

fn searching(keyword: &str) -> View {
    View {
        search: Some(keyword.to_owned()),
        empty_hint: EmptyHint::NoMatch,
    }
}

fn searched(state: &mut State, keyword: &str) -> Vec<Effect> {
    state.update(SearchApplied(keyword.to_owned()))
}

#[test]
fn a_new_screen_pages_the_whole_history() {
    assert_eq!(State::new().view(), whole());
}

#[test]
fn a_search_keeps_its_keyword_and_refreshes_the_list() {
    let fresh = State::new();
    let mut state = fresh.clone();
    assert_eq!(searched(&mut state, KEYWORD), vec![RefreshList]);
    assert_eq!(state.view(), searching(KEYWORD));
    // The same keyword again still refreshes.
    let before = state.clone();
    assert_eq!(searched(&mut state, KEYWORD), vec![RefreshList]);
    assert_eq!(state, before);
    // An empty keyword returns to the whole history.
    assert_eq!(searched(&mut state, ""), vec![RefreshList]);
    assert_eq!(state.view(), whole());
    assert_eq!(state, fresh);
    // Blanks are a keyword: only emptiness is tested.
    searched(&mut state, " ");
    assert_eq!(state.view(), searching(" "));
}

#[test]
fn a_saved_state_restores_the_keyword() {
    let mut state = State::new();
    searched(&mut state, KEYWORD);
    let restored = state.clone();
    assert_eq!(restored.view(), searching(KEYWORD));
    assert_eq!(restored, state);
}

#[test]
fn clearing_asks_first_and_a_swipe_deletes() {
    let mut state = State::new();
    searched(&mut state, KEYWORD);
    for (action, effect) in [
        (ClearTapped, ConfirmClear),
        (ClearConfirmed, ClearHistory),
        (GalleryDismissed, DeleteGallery),
    ] {
        let before = state.clone();
        assert_eq!(state.update(action.clone()), vec![effect], "{action:?}");
        assert_eq!(state, before);
        assert_eq!(state.view(), searching(KEYWORD));
    }
}
