use ehviewer_screen_rules::search_bar::LoadedTag;
use ehviewer_screen_rules::shell::destination::Destination;

use super::tests::{host, ids, model, pumped};
use super::{Body, Dialog, INITIAL_LOAD};
use crate::navigator::{Command, Model};
use crate::search_bar::{Suggestion, SuggestionKind};
use crate::testing::{HistoryCall as Call, Wrote, settle};

fn recorded(keyword: &str) -> Suggestion {
    Suggestion {
        kind: SuggestionKind::History,
        keyword: keyword.to_owned(),
        hint: None,
    }
}

fn remember(host: &std::sync::Arc<crate::testing::Host>, searches: &[&str]) {
    *host.searches.history.lock().unwrap() =
        searches.iter().map(|text| (*text).to_owned()).collect();
}

#[tokio::test(start_paused = true)]
async fn expanding_the_bar_suggests_the_recent_searches_and_locks_the_drawer() {
    let host = host([1]);
    remember(&host, &["cats", "dogs"]);
    let mut model = model(&host);
    pumped(&mut model).await;
    assert!(model.view().search_bar.image_search_offered);

    model.set_search_bar_expanded(true);
    assert!(!model.view().drawer_swipe);
    pumped(&mut model).await;
    let bar = model.view().search_bar;
    assert!(bar.expanded);
    assert_eq!(bar.suggestions, [recorded("cats"), recorded("dogs")]);
    assert_eq!(host.searches.terms(), Vec::<String>::new());

    model.set_search_bar_expanded(false);
    assert!(model.view().drawer_swipe);
    assert!(!model.view().search_bar.expanded);
}

#[tokio::test(start_paused = true)]
async fn typing_suggests_the_matching_searches_then_the_tags_of_the_last_word() {
    let host = host([1]);
    remember(&host, &["cats", "dogs", "catalog"]);
    *host.searches.tags.lock().unwrap() = vec![LoadedTag {
        tag: "female:cat".to_owned(),
        hint: Some("neko".to_owned()),
    }];
    let mut model = model(&host);
    model.set_search_bar_expanded(true);
    // An answer to a text that was replaced before it arrived never shows.
    model.search_text_changed("d");
    model.search_text_changed("cat");
    pumped(&mut model).await;

    let bar = model.view().search_bar;
    assert!(!bar.image_search_offered);
    assert_eq!(
        bar.suggestions,
        [
            recorded("cats"),
            recorded("catalog"),
            Suggestion {
                kind: SuggestionKind::Tag,
                keyword: "female:cat".to_owned(),
                hint: Some("neko".to_owned()),
            }
        ]
    );
    assert_eq!(
        host.searches.terms().last().map(String::as_str),
        Some("cat")
    );

    // A tapped recorded search fills the field; a tapped tag completes the word.
    model.suggestion_tapped(1);
    pumped(&mut model).await;
    assert_eq!(model.view().search_bar.suggestions[0], recorded("catalog"));
    model.search_text_changed("a cat");
    pumped(&mut model).await;
    model.suggestion_tapped(2);
    model.suggestion_tapped(99);
    pumped(&mut model).await;
}

#[tokio::test(start_paused = true)]
async fn typing_in_a_collapsed_bar_loads_nothing() {
    let host = host([1]);
    remember(&host, &["cats"]);
    let mut model = model(&host);
    model.search_text_changed("c");
    pumped(&mut model).await;
    assert_eq!(model.view().search_bar.suggestions, [] as [_; 0]);
}

#[tokio::test(start_paused = true)]
async fn a_submitted_search_is_recorded_collapses_the_bar_and_searches() {
    let host = host([1, 2, 12]);
    let mut model = model(&host);
    model.set_search_bar_expanded(true);
    pumped(&mut model).await;
    model.search_submitted("  gallery 1 ");
    assert!(!model.view().search_bar.expanded);
    pumped(&mut model).await;
    assert_eq!(
        host.searches.wrote(),
        [Wrote::Record("gallery 1".to_owned())]
    );
    assert_eq!(model.view().keyword.as_deref(), Some("gallery 1"));
    assert_eq!(ids(&model.view()), [1, 12]);

    model.search_submitted("");
    pumped(&mut model).await;
    assert_eq!(host.searches.wrote().len(), 1);
    assert_eq!(model.view().keyword, None);
}

#[tokio::test(start_paused = true)]
async fn deleting_a_recorded_search_asks_first() {
    let host = host([1]);
    remember(&host, &["cats", "dogs"]);
    let mut model = model(&host);
    model.set_search_bar_expanded(true);
    pumped(&mut model).await;

    model.suggestion_delete_tapped(0);
    assert_eq!(
        model.view().dialog,
        Some(Dialog::DeleteSearch {
            keyword: "cats".to_owned()
        })
    );
    model.answer_search_delete(false);
    pumped(&mut model).await;
    assert_eq!(host.searches.wrote(), [] as [_; 0]);

    model.suggestion_delete_tapped(0);
    model.answer_search_delete(true);
    pumped(&mut model).await;
    assert_eq!(host.searches.wrote(), [Wrote::Delete("cats".to_owned())]);
    assert_eq!(model.view().search_bar.suggestions, [recorded("dogs")]);
    model.answer_search_delete(true);
    model.suggestion_delete_tapped(7);
    assert_eq!(model.view().dialog, None);
}

#[tokio::test(start_paused = true)]
async fn the_image_search_button_opens_the_image_search() {
    let host = host([1]);
    let mut model = model(&host);
    model.open_image_search();
    assert_eq!(
        model.pump(),
        [Command::Navigate {
            destination: Destination::ImageSearch,
            single_top: false
        }]
    );
}

#[tokio::test(start_paused = true)]
async fn the_search_text_is_not_the_applied_keyword() {
    let host = host([1]);
    let mut model = model(&host);
    pumped(&mut model).await;
    model.search_text_changed("abc");
    settle().await;
    assert_eq!(model.view().keyword, None);
    assert_eq!(model.view().body, Body::Rows);
    assert_eq!(host.history.calls(), [Call::First(None, INITIAL_LOAD)]);
}
