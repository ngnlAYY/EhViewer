use std::sync::Arc;

use ehviewer_domain::destination::Destination;
use ehviewer_screen_rules::history::{EmptyHint, State};
use ehviewer_thumbnail::request::Request;

use super::{Body, Dialog, HistoryModel, INITIAL_LOAD, Notice, PAGE_SIZE, Pages};
use crate::env::{Failure, FavoriteChange};
use crate::navigator::{Command, Context, EntryId, Model, Saved};
use crate::search_bar::Searching as _;
use crate::testing::{HistoryCall as Call, Host, gallery, settle};
use crate::view::{Changes, Since};

pub(super) fn context(host: &Arc<Host>) -> Context {
    Context {
        id: EntryId::new(1),
        env: host.clone(),
        changes: Changes::new(),
    }
}

/// A host whose history holds the galleries `gids`, newest first.
pub(super) fn host(gids: impl IntoIterator<Item = i64>) -> Arc<Host> {
    let host = Host::new();
    *host.history.galleries.lock().unwrap() = gids.into_iter().map(gallery).collect();
    host
}

pub(super) fn model(host: &Arc<Host>) -> HistoryModel {
    HistoryModel::new(&context(host), None)
}

pub(super) async fn pumped(model: &mut HistoryModel) -> Vec<Command> {
    settle().await;
    model.pump()
}

pub(super) fn ids(model: &HistoryModel) -> Vec<i64> {
    model
        .rows()
        .iter()
        .map(|row| row.gallery.gallery_id)
        .collect()
}

#[tokio::test(start_paused = true)]
async fn the_first_page_shows_the_rows_newest_first() {
    let host = host(1..=3);
    let mut model = model(&host);
    assert_eq!(model.view().body, Body::Loading);
    assert!(model.view().drawer_swipe);
    pumped(&mut model).await;

    let view = model.view();
    assert_eq!(view.body, Body::Rows);
    assert_eq!(ids(&model), [1, 2, 3]);
    assert_eq!(view.keyword, None);
    assert!(!view.loading_more);
    assert_eq!(
        model.rows()[0].thumbnail,
        Request::gallery("key1", false, None)
    );
    assert_eq!(
        model.rows()[0].pages,
        Some(Pages {
            total: 10,
            read: None
        })
    );
    assert_eq!(host.history.calls(), [Call::First(None, INITIAL_LOAD)]);
}

#[tokio::test(start_paused = true)]
async fn an_empty_history_says_there_is_none() {
    let host = host([]);
    let mut model = model(&host);
    pumped(&mut model).await;
    assert_eq!(model.view().body, Body::Empty(EmptyHint::NoHistory));
}

#[tokio::test(start_paused = true)]
async fn a_failed_read_shows_its_text_and_a_retry_reads_again() {
    let host = host(1..=2);
    *host.history.failure.lock().unwrap() = Some(Failure::new("disk"));
    let mut model = model(&host);
    pumped(&mut model).await;
    assert_eq!(model.view().body, Body::Failed(Failure::new("disk")));
    assert_eq!(model.rows(), [] as [_; 0]);

    model.retry();
    assert_eq!(model.view().body, Body::Loading);
    pumped(&mut model).await;
    assert_eq!(ids(&model), [1, 2]);
}

#[tokio::test(start_paused = true)]
async fn rows_near_the_end_read_the_next_page_one_at_a_time() {
    let host = host(1..=100);
    let mut model = model(&host);
    pumped(&mut model).await;
    assert_eq!(model.rows().len(), 60);

    model.row_shown(10);
    assert!(!model.view().loading_more);
    model.row_shown(40);
    assert!(model.view().loading_more);
    model.row_shown(41);
    pumped(&mut model).await;
    let view = model.view();
    assert!(!view.loading_more);
    assert_eq!(model.rows().len(), 80);
    assert_eq!(model.rows()[79].gallery.gallery_id, 80);
    assert_eq!(
        host.history.calls(),
        [
            Call::First(None, INITIAL_LOAD),
            Call::After(None, 60, PAGE_SIZE, 100)
        ]
    );

    model.row_shown(79);
    pumped(&mut model).await;
    assert_eq!(model.rows().len(), 100);
    model.row_shown(99);
    assert_eq!(host.history.calls().len(), 3);
}

#[tokio::test(start_paused = true)]
async fn a_failed_next_page_is_a_notice_and_the_rows_stay() {
    let host = host(1..=100);
    let mut model = model(&host);
    pumped(&mut model).await;
    *host.history.failure.lock().unwrap() = Some(Failure::new("busy"));
    model.row_shown(59);
    pumped(&mut model).await;
    let view = model.view();
    assert_eq!(model.rows().len(), 60);
    assert!(!view.loading_more);
    assert_eq!(view.notice, Some(Notice::Failed(Failure::new("busy"))));
    model.dismiss_notice();
    assert_eq!(model.view().notice, None);

    model.row_shown(59);
    pumped(&mut model).await;
    assert_eq!(model.rows().len(), 80);
}

#[tokio::test(start_paused = true)]
async fn a_row_shows_the_settings_and_the_favorite_category() {
    let host = host(1..=3);
    {
        let mut galleries = host.history.galleries.lock().unwrap();
        galleries[0].favorite_slot = 3;
        galleries[1].page_count = 0;
        galleries[2].favorite_slot = -1;
    }
    host.history.options.lock().unwrap().show_progress = true;
    *host.details.read.lock().unwrap() = 4;
    let mut model = model(&host);
    pumped(&mut model).await;
    let rows = model.rows();
    assert_eq!(
        rows[0].gallery.favorite_name.as_deref(),
        Some("Favorites 3")
    );
    assert_eq!(
        rows[0].pages,
        Some(Pages {
            total: 10,
            read: Some(5)
        })
    );
    assert_eq!(rows[1].pages, None);
    assert_eq!(rows[2].gallery.favorite_name, None);

    *host.details.read.lock().unwrap() = 0;
    host.history.options.lock().unwrap().show_pages = false;
    model.retry();
    pumped(&mut model).await;
    assert_eq!(model.rows()[0].pages, None);
    host.history.options.lock().unwrap().show_pages = true;
    model.retry();
    pumped(&mut model).await;
    assert_eq!(
        model.rows()[0].pages,
        Some(Pages {
            total: 10,
            read: None
        })
    );
}

#[tokio::test(start_paused = true)]
async fn favorite_changes_of_the_host_update_the_rows() {
    let host = host(1..=2);
    let mut model = model(&host);
    pumped(&mut model).await;
    let change = FavoriteChange {
        gallery_id: 2,
        slot: 4,
        name: Some("Books".to_owned()),
        note: Some("note".to_owned()),
    };
    host.details.publish(&change);
    pumped(&mut model).await;
    let rows = model.rows();
    assert_eq!(rows[0].gallery.favorite_slot, -2);
    assert_eq!(rows[1].gallery.favorite_slot, 4);
    assert_eq!(rows[1].gallery.favorite_name.as_deref(), Some("Books"));
    assert_eq!(rows[1].gallery.favorite_note.as_deref(), Some("note"));
    host.details.publish(&FavoriteChange {
        slot: -2,
        name: None,
        note: None,
        ..change
    });
    pumped(&mut model).await;
    assert_eq!(model.rows()[1].gallery.favorite_name, None);
}

#[tokio::test(start_paused = true)]
async fn a_search_reads_the_matches_and_an_empty_one_the_whole_history() {
    let host = host([1, 2, 12, 22]);
    let mut model = model(&host);
    pumped(&mut model).await;

    model.search_submitted("gallery 2");
    // The rows stay until the matches arrive.
    assert_eq!(ids(&model), [1, 2, 12, 22]);
    pumped(&mut model).await;
    let view = model.view();
    assert_eq!(view.keyword.as_deref(), Some("gallery 2"));
    assert_eq!(ids(&model), [2, 22]);

    model.search_submitted("nothing");
    pumped(&mut model).await;
    assert_eq!(model.view().body, Body::Empty(EmptyHint::NoMatch));

    model.search_submitted("");
    pumped(&mut model).await;
    assert_eq!(model.view().keyword, None);
    assert_eq!(model.rows().len(), 4);
    assert_eq!(
        host.history.calls()[1..],
        [
            Call::First(Some("gallery 2".to_owned()), INITIAL_LOAD),
            Call::First(Some("nothing".to_owned()), INITIAL_LOAD),
            Call::First(None, INITIAL_LOAD)
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn only_the_latest_search_shows() {
    let host = host([1, 2, 3]);
    let mut model = model(&host);
    pumped(&mut model).await;
    model.search_submitted("gallery 1");
    model.search_submitted("gallery 3");
    pumped(&mut model).await;
    assert_eq!(ids(&model), [3]);
}

#[tokio::test(start_paused = true)]
async fn a_swiped_row_leaves_the_history_and_the_list_is_read_again() {
    let host = host(1..=3);
    let mut model = model(&host);
    pumped(&mut model).await;

    model.dismissed(2);
    assert_eq!(ids(&model), [1, 2, 3]);
    pumped(&mut model).await;
    pumped(&mut model).await;
    assert_eq!(ids(&model), [1, 3]);
    assert_eq!(
        host.history.calls()[1..],
        [Call::Delete(2), Call::First(None, INITIAL_LOAD)]
    );
}

#[tokio::test(start_paused = true)]
async fn a_failed_deletion_is_a_notice_and_the_list_stays() {
    let host = host(1..=3);
    let mut model = model(&host);
    pumped(&mut model).await;
    *host.history.failure.lock().unwrap() = Some(Failure::new("locked"));
    model.dismissed(2);
    pumped(&mut model).await;
    let view = model.view();
    assert_eq!(ids(&model), [1, 2, 3]);
    assert_eq!(view.notice, Some(Notice::Failed(Failure::new("locked"))));
    assert_eq!(host.history.calls().len(), 2);
}

#[tokio::test(start_paused = true)]
async fn clearing_asks_first_and_then_empties_the_list() {
    let host = host(1..=3);
    let mut model = model(&host);
    pumped(&mut model).await;

    model.clear_tapped();
    assert_eq!(model.view().dialog, Some(Dialog::ConfirmClear));
    model.answer_clear(false);
    assert_eq!(model.view().dialog, None);
    settle().await;
    assert_eq!(host.history.calls().len(), 1);

    model.clear_tapped();
    model.dismiss();
    assert_eq!(model.view().dialog, None);
    model.answer_clear(true);
    settle().await;
    assert_eq!(host.history.calls().len(), 1);

    model.clear_tapped();
    model.answer_clear(true);
    pumped(&mut model).await;
    pumped(&mut model).await;
    assert_eq!(model.view().body, Body::Empty(EmptyHint::NoHistory));
    assert_eq!(
        host.history.calls()[1..],
        [Call::Clear, Call::First(None, INITIAL_LOAD)]
    );
}

#[tokio::test(start_paused = true)]
async fn a_tap_opens_the_detail_of_the_gallery() {
    let host = host(1..=2);
    let mut model = model(&host);
    pumped(&mut model).await;
    model.open(2);
    model.open(9);
    assert_eq!(
        model.pump(),
        [Command::Navigate {
            destination: Destination::GalleryDetail {
                gid: 2,
                token: "token2".to_owned(),
                page: 0
            },
            single_top: false
        }]
    );
}

#[tokio::test(start_paused = true)]
async fn the_keyword_is_saved_and_read_again_after_a_restart() {
    let host = host([1, 2, 12]);
    let mut model = model(&host);
    pumped(&mut model).await;
    model.search_submitted("gallery 1");
    pumped(&mut model).await;
    let saved = model.saved();
    assert!(matches!(saved, Saved::History(_)));

    let mut restored = HistoryModel::new(&context(&host), Some(&saved));
    pumped(&mut restored).await;
    assert_eq!(restored.view().keyword.as_deref(), Some("gallery 1"));
    assert_eq!(ids(&restored), [1, 12]);
    assert_eq!(
        host.history.calls().last(),
        Some(&Call::First(Some("gallery 1".to_owned()), INITIAL_LOAD))
    );

    let other = HistoryModel::new(&context(&host), Some(&Saved::Blank));
    assert_eq!(other.saved(), Saved::History(State::new()));
}

#[tokio::test(start_paused = true)]
async fn the_platform_answers_are_not_used() {
    let host = host([]);
    let mut model = model(&host);
    model.answered(1, crate::navigator::Answer::Done);
    assert_eq!(model.pump(), [] as [_; 0]);
}

#[tokio::test(start_paused = true)]
async fn a_long_press_opens_the_action_sheet_and_the_permission_answer_reaches_it() {
    use crate::gallery_actions::{Choice, PERMISSION_TAG, Sheet};
    use crate::navigator::Answer;

    let host = host(1..=2);
    *host.downloads.asks_notifications.lock().unwrap() = true;
    let mut model = model(&host);
    pumped(&mut model).await;
    model.long_pressed(9);
    assert_eq!(model.view().actions.sheet, None);
    model.long_pressed(2);
    assert!(matches!(
        model.view().actions.sheet,
        Some(Sheet::Actions { ref title, .. }) if title == "gallery 2"
    ));
    Model::actions(&mut model).unwrap().pick(Choice::Download);
    assert_eq!(model.pump().len(), 1);
    model.answered(PERMISSION_TAG, Answer::Done);
    assert_eq!(host.downloads.calls().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn the_rows_follow_the_downloads_and_the_reading_positions() {
    use crate::env::Download;
    use ehviewer_domain::download::DownloadState;

    let host = host(1..=2);
    host.history.galleries.lock().unwrap()[1].page_count = 0;
    *host.history.options.lock().unwrap() = crate::env::HistoryOptions {
        show_pages: true,
        show_progress: true,
    };
    *host.details.read.lock().unwrap() = 6;
    *host.details.download.lock().unwrap() = Some(Download {
        state: DownloadState::Finished,
        dirname: None,
        pages: 10,
    });
    let mut model = model(&host);
    pumped(&mut model).await;

    assert_eq!(model.rows().len(), 2);
    assert!(!model.view().search_bar.expanded);
    assert!(!model.display().grid);
    assert!(model.downloaded(1));
    assert_eq!(model.rows()[0].pages.as_ref().and_then(|p| p.read), Some(7));

    *host.history.options.lock().unwrap() = crate::env::HistoryOptions {
        show_pages: true,
        show_progress: false,
    };
    model.on_resume();
    assert_eq!(model.rows()[0].pages.as_ref().and_then(|p| p.read), None);
    *host.history.options.lock().unwrap() = crate::env::HistoryOptions {
        show_pages: true,
        show_progress: true,
    };
    *host.details.read.lock().unwrap() = 8;
    model.on_resume();
    assert_eq!(model.rows()[0].pages.as_ref().and_then(|p| p.read), Some(9));

    assert!(!model.handles_back());
    assert!(!model.back());
    *host.searches.history.lock().unwrap() = vec!["cats".to_owned()];
    model.set_search_expanded(true);
    pumped(&mut model).await;
    assert!(model.handles_back());
    assert!(model.back());
    assert!(!model.view().search_bar.expanded);
    model.set_search_expanded(true);
    pumped(&mut model).await;
    model.suggestion_delete_tapped(0);
    assert!(matches!(
        model.view().dialog,
        Some(Dialog::DeleteSearch { .. })
    ));
    model.dismiss();
    assert_eq!(model.view().dialog, None);
    assert!(model.back());
}

#[tokio::test(start_paused = true)]
async fn a_favorite_change_marks_only_its_row() {
    let host = host(1..=3);
    let mut model = model(&host);
    pumped(&mut model).await;
    let held = model.row_changes().revision();
    host.details.publish(&FavoriteChange {
        gallery_id: 3,
        slot: 1,
        name: None,
        note: None,
    });
    pumped(&mut model).await;
    assert_eq!(model.row_changes().since(held), Since::Rows(vec![2]));
}

#[tokio::test(start_paused = true)]
async fn a_visit_since_the_last_read_reads_the_loaded_length_again_on_resume() {
    let host = host(1..=100);
    let mut model = model(&host);
    pumped(&mut model).await;
    model.row_shown(59);
    pumped(&mut model).await;
    model.on_resume();
    assert_eq!(host.history.calls().len(), 2);

    *host.history.generation.lock().unwrap() = 1;
    model.on_resume();
    pumped(&mut model).await;
    assert_eq!(host.history.calls().last(), Some(&Call::First(None, 80)));
    assert_eq!(model.rows().len(), 80);
}

#[tokio::test(start_paused = true)]
async fn rows_follow_the_page_setting_when_the_screen_comes_back() {
    let host = host(1..=2);
    host.history.options.lock().unwrap().show_pages = true;
    let mut model = model(&host);
    pumped(&mut model).await;
    let total = model.rows()[0].gallery.page_count;
    assert!(model.rows()[0].pages.is_some());

    host.history.options.lock().unwrap().show_pages = false;
    model.on_resume();
    assert_eq!(model.rows()[0].pages, None);
    host.history.options.lock().unwrap().show_pages = true;
    model.on_resume();
    assert_eq!(model.rows()[0].pages, Some(Pages { total, read: None }));
}
