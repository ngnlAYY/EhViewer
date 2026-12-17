use std::sync::Arc;

use ehviewer_screen_rules::search_bar::LoadedTag;
use ehviewer_screen_rules::shell::destination::Destination;

use super::step_tests::loaded;
use super::{Dialog, GalleryListModel, query};
use crate::navigator::{Command, Model};
use crate::search_bar::{Suggestion, SuggestionKind};
use crate::testing::{Host, Wrote, page, settle};

use super::tests::pumped;

const DETAIL_LINK: &str = "https://e-hentai.org/g/1/0123456789/";

fn history(kind: SuggestionKind, keyword: &str) -> Suggestion {
    Suggestion {
        kind,
        keyword: keyword.to_owned(),
        hint: None,
    }
}

async fn home(host: &Arc<Host>) -> GalleryListModel {
    loaded(host, &Destination::HomePage, 0..3, None).await
}

fn remember(host: &Arc<Host>, searches: &[&str]) {
    *host.searches.history.lock().unwrap() =
        searches.iter().map(|text| (*text).to_owned()).collect();
}

#[tokio::test(start_paused = true)]
async fn expanding_the_bar_suggests_the_recent_searches_and_hides_the_buttons() {
    let host = Host::new();
    remember(&host, &["cats", "dogs"]);
    let mut list = home(&host).await;
    assert!(list.view().search_bar.image_search_offered);

    list.set_search_bar_expanded(true);
    assert!(list.view().fabs.hidden);
    pumped(&mut list).await;

    let bar = list.view().search_bar;
    assert!(bar.expanded);
    assert_eq!(
        bar.suggestions,
        [
            history(SuggestionKind::History, "cats"),
            history(SuggestionKind::History, "dogs")
        ]
    );
    assert_eq!(host.searches.terms(), Vec::<String>::new());

    list.set_search_bar_expanded(false);
    assert!(!list.view().fabs.hidden);
    assert!(!list.view().search_bar.expanded);
}

#[tokio::test(start_paused = true)]
async fn the_expanded_bar_takes_back_and_withdraws_the_drawer() {
    let host = Host::new();
    let mut list = home(&host).await;
    assert!(list.drawer_wanted());
    assert!(!list.handles_back());
    assert!(!list.back());

    list.set_search_bar_expanded(true);
    assert!(!list.drawer_wanted());
    assert!(list.handles_back());
    assert!(list.back());
    assert!(!list.view().search_bar.expanded);
    assert!(list.drawer_wanted());
    assert!(!list.back());
}

#[tokio::test(start_paused = true)]
async fn typing_suggests_the_matching_searches_then_the_tags_of_the_last_word() {
    let host = Host::new();
    remember(&host, &["cats", "dogs", "catalog"]);
    *host.searches.tags.lock().unwrap() = vec![LoadedTag {
        tag: "female:cat".to_owned(),
        hint: Some("neko".to_owned()),
    }];
    let mut list = home(&host).await;
    list.set_search_bar_expanded(true);
    // An answer to a text that was replaced before it arrived never shows.
    list.search_text_changed("d");
    list.search_text_changed("cat");
    pumped(&mut list).await;

    let view = list.view();
    assert_eq!(view.search_text, "cat");
    assert!(!view.search_bar.image_search_offered);
    assert_eq!(
        view.search_bar.suggestions,
        [
            history(SuggestionKind::History, "cats"),
            history(SuggestionKind::History, "catalog"),
            Suggestion {
                kind: SuggestionKind::Tag,
                keyword: "female:cat".to_owned(),
                hint: Some("neko".to_owned()),
            },
        ]
    );
    assert_eq!(
        host.searches.terms().last().map(String::as_str),
        Some("cat")
    );

    // A search completes the text, a tag completes the last word.
    list.suggestion_tapped(2);
    assert_eq!(list.view().search_text, "female:cat$ ");
    list.suggestion_tapped(1);
    assert_eq!(list.view().search_text, "catalog");
    pumped(&mut list).await;
    assert_eq!(list.view().search_bar.suggestions[0].keyword, "catalog");
}

#[tokio::test(start_paused = true)]
async fn a_typed_gallery_link_offers_to_open_the_gallery() {
    let host = Host::new();
    let mut list = home(&host).await;
    list.set_search_bar_expanded(true);
    list.search_text_changed(DETAIL_LINK);
    pumped(&mut list).await;
    assert_eq!(
        list.view().search_bar.suggestions,
        [history(SuggestionKind::OpenGallery, "")]
    );

    list.suggestion_tapped(0);
    assert_eq!(
        list.pump(),
        [Command::Navigate {
            destination: Destination::GalleryDetail {
                gid: 1,
                token: "0123456789".to_owned(),
                page: 0
            },
            single_top: false,
        }]
    );

    list.search_text_changed("https://e-hentai.org/s/0123456789/7-3");
    pumped(&mut list).await;
    list.suggestion_tapped(0);
    assert_eq!(
        list.pump(),
        [Command::Navigate {
            destination: Destination::Progress {
                gid: 7,
                page_token: "0123456789".to_owned(),
                page_index: 2
            },
            single_top: false,
        }]
    );
}

#[tokio::test(start_paused = true)]
async fn submitting_records_the_search_and_loads_its_list() {
    let host = Host::new();
    let mut list = home(&host).await;
    list.set_search_bar_expanded(true);
    let results = host.lists.pages.expect();
    list.search_submitted("  cats   dogs ");
    assert!(!list.view().search_bar.expanded);
    assert!(!list.view().fabs.hidden);
    settle().await;

    assert_eq!(
        host.searches.wrote(),
        [Wrote::Record("cats dogs".to_owned())]
    );
    let searched = host.lists.queries().pop().unwrap();
    assert_eq!(searched.keyword.as_deref(), Some("cats dogs"));
    results.send(Ok(page(7..8, None, None))).unwrap();
    pumped(&mut list).await;
    assert_eq!(list.rows().len(), 1);
    assert_eq!(list.view().search_text, "cats dogs");
}

#[tokio::test(start_paused = true)]
async fn an_empty_search_is_not_recorded() {
    let host = Host::new();
    let mut list = home(&host).await;
    host.lists.pages.expect();
    list.search_submitted("   ");
    settle().await;
    assert_eq!(host.searches.wrote(), [] as [_; 0]);
    assert_eq!(
        host.lists.queries().pop().unwrap(),
        query::search("", false, &host.lists.search_options_now())
    );
}

#[tokio::test(start_paused = true)]
async fn a_recorded_search_is_deleted_after_asking() {
    let host = Host::new();
    remember(&host, &["cats", "dogs"]);
    let mut list = home(&host).await;
    list.set_search_bar_expanded(true);
    pumped(&mut list).await;

    list.suggestion_delete_tapped(0);
    assert_eq!(
        list.view().dialog,
        Some(Dialog::DeleteSearch {
            keyword: "cats".to_owned()
        })
    );
    list.answer_search_delete(false);
    assert_eq!(list.view().dialog, None);
    assert_eq!(host.searches.wrote(), [] as [_; 0]);

    list.suggestion_delete_tapped(0);
    list.answer_search_delete(true);
    pumped(&mut list).await;
    assert_eq!(host.searches.wrote(), [Wrote::Delete("cats".to_owned())]);
    assert_eq!(
        list.view().search_bar.suggestions,
        [history(SuggestionKind::History, "dogs")]
    );

    // Nothing is asked without a question.
    list.answer_search_delete(true);
    assert_eq!(host.searches.wrote().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn taps_on_rows_that_are_not_there_change_nothing() {
    let host = Host::new();
    let mut list = home(&host).await;
    list.suggestion_tapped(4);
    list.suggestion_delete_tapped(4);
    assert_eq!(list.pump(), [] as [_; 0]);
    assert_eq!(list.view().dialog, None);
}

#[tokio::test(start_paused = true)]
async fn the_image_search_button_opens_the_image_search() {
    let host = Host::new();
    let mut list = home(&host).await;
    list.open_image_search();
    assert_eq!(
        list.pump(),
        [Command::Navigate {
            destination: Destination::ImageSearch,
            single_top: false,
        }]
    );
}

#[tokio::test(start_paused = true)]
async fn search_bar_direct_edges_cover_local_switch_overflow_and_standalone_delete() {
    use crate::search_bar::Bar;
    use std::convert::Infallible;

    let host = Host::new();
    remember(&host, &["cats"]);
    let mut bar: Bar<Infallible> = Bar::new(true, host.searches.clone());
    bar.set_local(true);
    bar.set_local(false);
    assert!(bar.tapped(usize::MAX, "").is_empty());
    assert!(bar.delete_tapped(usize::MAX).is_empty());
    let steps = bar.delete_confirmed("cats".to_owned());
    for step in steps {
        if let crate::search_bar::Step::Write(work) = step {
            work.await;
        }
    }
    assert_eq!(host.searches.wrote(), [Wrote::Delete("cats".to_owned())]);
}
