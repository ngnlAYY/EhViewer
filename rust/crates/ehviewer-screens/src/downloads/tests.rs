use std::sync::Arc;

use ehviewer_domain::download::DownloadState;
use ehviewer_spider::Fatal;
use ehviewer_thumbnail::request::Request;

use super::{
    Body, Button, Dialog, DownloadsModel, Fab, FabAction, FilterState, Layout, Notice, Status,
    Title,
};
use crate::env::{DownloadEvent, Failure, FilterMode};
use crate::gallery_detail::open_reader;
use crate::navigator::{Command, Context, EntryId, Model, Saved, Target};
use crate::search_bar::Searching as _;
use crate::testing::{DownloadCall as Call, Host, download_item as item, settle};
use crate::view::{Changes, Since};

pub(super) fn context(host: &Arc<Host>) -> Context {
    Context {
        id: EntryId::new(1),
        env: host.clone(),
        changes: Changes::new(),
    }
}

pub(super) fn host() -> Arc<Host> {
    let host = Host::new();
    host.downloads.set_labels(&["a", "b"]);
    host.downloads.fill(vec![
        item(1, DownloadState::Finished, Some("a")),
        item(2, DownloadState::Downloading, Some("a")),
        item(3, DownloadState::None, None),
        item(4, DownloadState::Failed, Some("b")),
    ]);
    host
}

pub(super) fn model(host: &Arc<Host>) -> DownloadsModel {
    DownloadsModel::new(&context(host), None)
}

pub(super) async fn pumped(model: &mut DownloadsModel) -> Vec<Command> {
    settle().await;
    model.pump()
}

pub(super) fn ids(model: &DownloadsModel) -> Vec<i64> {
    model
        .cards()
        .iter()
        .map(|card| card.gallery.gallery_id)
        .collect()
}

pub(super) fn checked(model: &DownloadsModel) -> Vec<i64> {
    model
        .cards()
        .iter()
        .filter(|card| card.checked)
        .map(|card| card.gallery.gallery_id)
        .collect()
}

fn offline() -> Failure {
    Failure::new("offline")
}

#[tokio::test(start_paused = true)]
async fn the_list_shows_every_download_as_a_card() {
    let host = host();
    let model = model(&host);
    let view = model.view();
    assert_eq!(view.body, Body::Cards);
    assert_eq!(view.title, Title::All);
    assert_eq!(view.layout, Layout::List);
    assert_eq!(ids(&model), [1, 2, 3, 4]);
    let cards = model.cards();
    assert_eq!(cards[0].title, "gallery 1");
    assert_eq!(cards[0].thumbnail, Request::gallery("key1", false, None));
    assert_eq!(cards[0].status, Status::Finished { pages: 10 });
    assert_eq!(cards[0].read, None);
    assert_eq!(cards[0].button, Button::Done);
    assert_eq!(cards[1].status, Status::Preparing);
    assert_eq!(cards[1].button, Button::Stop);
    assert_eq!(cards[2].status, Status::NotStarted);
    assert_eq!(cards[2].button, Button::Start);
    assert_eq!(cards[3].status, Status::Failed { legacy: 0 });
    assert_eq!(cards[3].button, Button::Start);
}

#[tokio::test(start_paused = true)]
async fn titles_follow_the_japanese_setting_and_progress_follows_the_reading() {
    let host = host();
    host.downloads.edit(|items| {
        items[0].gallery.title_jpn = Some("japanese".to_owned());
        items[1].state = DownloadState::Waiting;
        items[2].state = DownloadState::Invalid;
        items[3].legacy = 2;
    });
    host.downloads.configure(|options| {
        options.japanese_title = true;
        options.show_progress = true;
        options.grid = true;
    });
    *host.details.read.lock().unwrap() = 6;
    let model = model(&host);
    let cards = model.cards();
    assert_eq!(model.view().layout, Layout::Grid);
    assert_eq!(cards[0].title, "japanese");
    assert_eq!(cards[0].status, Status::Finished { pages: 10 });
    assert_eq!(cards[0].read, Some(7));
    assert_eq!(cards[1].status, Status::Waiting);
    assert_eq!(cards[1].button, Button::Stop);
    assert_eq!(cards[2].status, Status::Invalid);
    assert_eq!(cards[3].status, Status::Failed { legacy: 2 });
    *host.details.read.lock().unwrap() = 0;
    let model = self::model(&host);
    assert_eq!(model.cards()[0].status, Status::Finished { pages: 10 });
    assert_eq!(model.cards()[0].read, None);
}

#[tokio::test(start_paused = true)]
async fn a_running_download_shows_its_pages_and_speed() {
    let host = host();
    host.downloads.edit(|items| {
        items[1].total = 10;
        items[1].finished = 3;
        items[1].speed = 1536;
        items[2].state = DownloadState::Downloading;
        items[2].total = 10;
        items[2].finished = 0;
        items[2].speed = -1;
    });
    let model = model(&host);
    let cards = model.cards();
    assert_eq!(
        cards[1].status,
        Status::Transferring {
            finished: 3,
            total: 10,
            speed: 1536
        }
    );
    assert_eq!(
        cards[2].status,
        Status::Transferring {
            finished: 0,
            total: 10,
            speed: 0
        }
    );
}

#[tokio::test(start_paused = true)]
async fn the_restoring_list_is_read_once_it_is_prepared() {
    let host = host();
    host.downloads.prepare(false);
    let mut model = model(&host);
    assert_eq!(model.view().body, Body::Restoring);
    assert_eq!(model.cards(), [] as [_; 0]);
    assert_eq!(pumped(&mut model).await, [] as [_; 0]);
    assert_eq!(model.view().body, Body::Restoring);
    host.downloads.prepare(true);
    pumped(&mut model).await;
    assert_eq!(model.view().body, Body::Cards);
    assert_eq!(ids(&model), [1, 2, 3, 4]);
}

#[tokio::test(start_paused = true)]
async fn an_empty_list_says_so() {
    let host = Host::new();
    let model = model(&host);
    assert_eq!(model.view().body, Body::Empty);
}

#[tokio::test(start_paused = true)]
async fn events_keep_the_cards_current() {
    let host = host();
    let mut model = model(&host);
    let mut progress = item(2, DownloadState::Downloading, Some("a"));
    progress.total = 4;
    progress.finished = 1;
    progress.speed = 2048;
    host.downloads
        .emit(&DownloadEvent::Changed(progress.clone().into()));
    host.downloads.emit(&DownloadEvent::Progress(
        item(9, DownloadState::None, None).into(),
    ));
    pumped(&mut model).await;
    pumped(&mut model).await;
    assert_eq!(
        model.cards()[1].status,
        Status::Transferring {
            finished: 1,
            total: 4,
            speed: 2048
        }
    );
    assert_eq!(ids(&model), [1, 2, 3, 4]);

    let mut next = progress.clone();
    next.finished = 2;
    host.downloads
        .emit(&DownloadEvent::Changed(next.clone().into()));
    pumped(&mut model).await;
    assert_eq!(
        model.cards()[1].status,
        Status::Transferring {
            finished: 2,
            total: 4,
            speed: 2048
        }
    );
    let drawn = model.base.changes().revision();
    host.downloads.emit(&DownloadEvent::Changed(next.into()));
    pumped(&mut model).await;
    pumped(&mut model).await;
    assert_eq!(model.base.changes().revision(), drawn);

    host.downloads.edit(|items| {
        items.remove(0);
        items[0].state = DownloadState::Finished;
    });
    host.downloads.emit(&DownloadEvent::Removed(
        item(1, DownloadState::Finished, None).into(),
    ));
    pumped(&mut model).await;
    assert_eq!(ids(&model), [2, 3, 4]);
    assert_eq!(model.cards()[0].button, Button::Done);

    // The `Changed` that follows each of these says what moved.
    let reads = *host.downloads.reads.lock().unwrap();
    for event in [
        DownloadEvent::Started(progress.clone().into()),
        DownloadEvent::Finished(progress.clone().into()),
        DownloadEvent::Cancelled(progress.into()),
    ] {
        host.downloads.emit(&event);
        pumped(&mut model).await;
    }
    assert_eq!(*host.downloads.reads.lock().unwrap(), reads);
}

#[tokio::test(start_paused = true)]
async fn a_change_of_state_draws_the_card_in_place_unless_invalid() {
    let host = host();
    let mut model = model(&host);
    let held = model.row_changes().revision();
    let reads = *host.downloads.reads.lock().unwrap();
    let emit = |state: DownloadState| {
        host.downloads.edit(|items| items[2].state = state);
        host.downloads
            .emit(&DownloadEvent::Changed(item(3, state, None).into()));
    };
    emit(DownloadState::Waiting);
    pumped(&mut model).await;
    assert_eq!(model.row_changes().since(held), Since::Rows(vec![2]));
    assert_eq!(model.cards()[2].button, Button::Stop);
    assert_eq!(*host.downloads.reads.lock().unwrap(), reads);

    // An invalid download does not count as listed for the newer versions.
    emit(DownloadState::Invalid);
    pumped(&mut model).await;
    assert_eq!(*host.downloads.reads.lock().unwrap(), reads + 1);
    emit(DownloadState::None);
    pumped(&mut model).await;
    assert_eq!(*host.downloads.reads.lock().unwrap(), reads + 2);
    assert_eq!(model.cards()[2].status, Status::NotStarted);
}

#[tokio::test(start_paused = true)]
async fn an_event_of_a_download_the_filter_hides_draws_nothing() {
    let host = host();
    let mut model = model(&host);
    model.choose_state();
    model.state_picked(5);
    assert_eq!(ids(&model), [4]);
    let drawn = model.base.changes().revision();
    let mut hidden = item(2, DownloadState::Downloading, Some("a"));
    hidden.total = 4;
    host.downloads
        .emit(&DownloadEvent::Changed(hidden.clone().into()));
    host.downloads.emit(&DownloadEvent::Progress(hidden.into()));
    pumped(&mut model).await;
    pumped(&mut model).await;
    assert_eq!(model.base.changes().revision(), drawn);
    assert_eq!(ids(&model), [4]);

    host.downloads
        .edit(|items| items[3].state = DownloadState::None);
    host.downloads.emit(&DownloadEvent::Changed(
        item(4, DownloadState::None, Some("b")).into(),
    ));
    pumped(&mut model).await;
    assert!(model.base.changes().revision() > drawn);
    assert_eq!(ids(&model), [] as [i64; 0]);
}

#[tokio::test(start_paused = true)]
async fn a_fatal_failure_is_a_notice() {
    let host = host();
    let mut model = model(&host);
    host.downloads
        .emit(&DownloadEvent::Fatal(Fatal::IpBanned("banned".to_owned())));
    pumped(&mut model).await;
    assert_eq!(
        model.view().notice,
        Some(Notice::Fatal(Failure::new("banned")))
    );
    model.dismiss_notice();
    assert_eq!(model.view().notice, None);
}

#[tokio::test(start_paused = true)]
async fn a_tap_opens_the_reader_and_records_the_visit() {
    let host = host();
    *host.details.read.lock().unwrap() = 3;
    let mut model = model(&host);
    model.tap(1);
    model.tap(77);
    assert_eq!(
        pumped(&mut model).await,
        [open_reader(
            &item(1, DownloadState::Finished, Some("a")).summary(),
            3
        )]
    );
    assert_eq!(pumped(&mut model).await, [] as [_; 0]);
    assert_eq!(*host.details.history.lock().unwrap(), [1]);
}

#[tokio::test(start_paused = true)]
async fn a_long_press_selects_and_taps_toggle_while_selecting() {
    let host = host();
    let mut model = model(&host);
    assert_eq!(
        model.view().fab.actions,
        [FabAction::Shuffle, FabAction::Sort, FabAction::Filter]
    );
    assert!(model.drawer_wanted());
    model.long_press(2);
    model.long_press(2);
    model.long_press(77);
    let view = model.view();
    assert_eq!(checked(&model), [2]);
    assert!(view.selecting);
    assert!(!model.drawer_wanted());
    assert_eq!(
        view.fab,
        Fab {
            hidden: false,
            expanded: true,
            actions: vec![
                FabAction::SelectAll,
                FabAction::Start,
                FabAction::Stop,
                FabAction::Delete,
                FabAction::Move
            ]
        }
    );
    model.tap(3);
    assert_eq!(checked(&model), [2, 3]);
    model.tap(2);
    assert_eq!(checked(&model), [3]);
    assert_eq!(pumped(&mut model).await, [] as [_; 0]);
    model.select_all();
    assert_eq!(checked(&model), [1, 2, 3, 4]);
    model.toggle_menu(true);
    assert_eq!(checked(&model), Vec::<i64>::new());
    assert!(model.view().fab.expanded);
    model.toggle_menu(false);
    assert!(!model.view().fab.expanded);
}

#[tokio::test(start_paused = true)]
async fn the_action_button_hides_unless_something_is_selected() {
    let host = host();
    let mut model = model(&host);
    model.set_fab_hidden(true);
    assert!(model.view().fab.hidden);
    let drawn = model.base.changes().revision();
    model.set_fab_hidden(true);
    assert_eq!(model.base.changes().revision(), drawn);
    model.long_press(1);
    assert!(!model.view().fab.hidden);
    model.toggle_menu(false);
    assert!(model.view().fab.hidden);
}

#[tokio::test(start_paused = true)]
async fn a_card_button_starts_or_stops_and_a_failure_is_a_notice() {
    let host = host();
    let mut model = model(&host);
    model.start(3);
    model.start(77);
    model.stop(2);
    pumped(&mut model).await;
    assert_eq!(
        host.downloads.calls(),
        [Call::Start(3, None), Call::Stop(2)]
    );
    assert_eq!(model.view().notice, None);
    *host.downloads.failure.lock().unwrap() = Some(offline());
    model.start_all();
    pumped(&mut model).await;
    assert_eq!(model.view().notice, Some(Notice::Failed(offline())));
}

#[tokio::test(start_paused = true)]
async fn the_menu_starts_and_stops_everything() {
    let host = host();
    let mut model = model(&host);
    model.start_all();
    model.stop_all();
    model.start_all_reversed();
    pumped(&mut model).await;
    assert_eq!(
        host.downloads.calls(),
        [
            Call::StartAll,
            Call::StopAll,
            Call::StartRange(vec![4, 3, 2])
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn the_selection_starts_and_stops_together() {
    let host = host();
    let mut model = model(&host);
    model.long_press(1);
    model.tap(3);
    model.start_selected();
    assert_eq!(checked(&model), Vec::<i64>::new());
    model.long_press(2);
    model.stop_selected();
    pumped(&mut model).await;
    assert_eq!(
        host.downloads.calls(),
        [Call::StartRange(vec![1, 3]), Call::StopRange(vec![2])]
    );
    assert!(!model.view().fab.expanded);
}

#[tokio::test(start_paused = true)]
async fn removing_the_selection_asks_first_and_remembers_the_box() {
    let host = host();
    *host.details.remove_files.lock().unwrap() = true;
    let mut model = model(&host);
    model.remove_selected();
    assert_eq!(model.view().dialog, None);
    model.long_press(1);
    model.long_press(2);
    model.remove_selected();
    assert_eq!(
        model.view().dialog,
        Some(Dialog::RemoveSelected {
            count: 2,
            remove_files: true
        })
    );
    assert_eq!(checked(&model), Vec::<i64>::new());
    model.confirm_remove(false);
    pumped(&mut model).await;
    assert_eq!(host.downloads.calls(), [Call::Delete(vec![1, 2])]);
    assert!(!*host.details.remove_files.lock().unwrap());
    assert_eq!(model.view().dialog, None);
    model.confirm_remove(true);
    assert_eq!(host.downloads.calls().len(), 1);

    model.long_press(3);
    model.remove_selected();
    model.confirm_remove(true);
    pumped(&mut model).await;
    assert_eq!(
        host.downloads.calls()[1..],
        [Call::Delete(vec![3]), Call::DeleteFiles(vec![3])]
    );
    assert!(*host.details.remove_files.lock().unwrap());
}

#[tokio::test(start_paused = true)]
async fn a_failed_removal_keeps_the_files_and_says_so() {
    let host = host();
    let mut model = model(&host);
    model.long_press(4);
    model.remove_selected();
    *host.downloads.failure.lock().unwrap() = Some(offline());
    model.confirm_remove(true);
    pumped(&mut model).await;
    assert_eq!(host.downloads.calls(), [Call::Delete(vec![4])]);
    assert_eq!(model.view().notice, Some(Notice::Failed(offline())));
}

#[tokio::test(start_paused = true)]
async fn the_selection_moves_to_a_label() {
    let host = host();
    let mut model = model(&host);
    model.move_selected();
    model.long_press(3);
    model.long_press(4);
    model.move_selected();
    assert_eq!(
        model.view().dialog,
        Some(Dialog::MoveSelected {
            labels: vec!["a".to_owned(), "b".to_owned()]
        })
    );
    model.move_to(9);
    assert!(model.view().dialog.is_some());
    model.move_to(1);
    assert_eq!(
        host.downloads.calls(),
        [Call::ChangeLabel(vec![3, 4], Some("a".to_owned()))]
    );
    assert_eq!(model.view().dialog, None);
    model.move_to(1);
    assert_eq!(host.downloads.calls().len(), 1);

    model.long_press(1);
    model.move_selected();
    model.move_to(0);
    assert_eq!(host.downloads.calls()[1], Call::ChangeLabel(vec![1], None));
}

#[tokio::test(start_paused = true)]
async fn a_move_that_fails_says_so_and_a_moved_download_leaves_its_group() {
    let host = host();
    host.downloads
        .configure(|options| options.recent_label = Some("b".to_owned()));
    let mut model = model(&host);
    assert_eq!(ids(&model), [4]);
    assert_eq!(model.view().title, Title::Group("b".to_owned()));
    model.long_press(4);
    model.move_selected();
    model.move_to(1);
    assert_eq!(ids(&model), Vec::<i64>::new());
    assert_eq!(model.view().body, Body::Empty);

    model.select_group(Some(""));
    model.long_press(1);
    model.move_selected();
    *host.downloads.failure.lock().unwrap() = Some(offline());
    model.move_to(0);
    assert_eq!(model.view().notice, Some(Notice::Failed(offline())));
}

#[tokio::test(start_paused = true)]
async fn the_sort_menu_picks_a_mode_and_a_grouping_box() {
    let host = host();
    let mut model = model(&host);
    model.choose_sort();
    let Some(Dialog::Sort {
        modes,
        selected,
        group,
    }) = model.view().dialog
    else {
        panic!("no sort dialog");
    };
    assert_eq!(modes.len(), 8);
    assert_eq!(selected, Some(0));
    assert!(!group);
    model.sort_picked(9, false);
    assert!(model.view().dialog.is_some());
    model.sort_picked(1, true);
    assert_eq!(
        host.downloads.calls(),
        [Call::Sort(ehviewer_download::SortMode {
            group: true,
            ..modes[1]
        })]
    );
    assert_eq!(ids(&model), [4, 3, 2, 1]);
    model.choose_sort();
    let Some(Dialog::Sort {
        selected, group, ..
    }) = model.view().dialog
    else {
        panic!("no sort dialog");
    };
    assert_eq!(selected, Some(1));
    assert!(group);
    model.sort_picked(1, true);
    assert_eq!(host.downloads.calls().len(), 1);
    model.sort_picked(1, true);
    assert_eq!(host.downloads.calls().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn a_failed_sort_says_so() {
    let host = host();
    let mut model = model(&host);
    model.choose_sort();
    *host.downloads.failure.lock().unwrap() = Some(offline());
    model.sort_picked(2, false);
    assert_eq!(model.view().notice, Some(Notice::Failed(offline())));
}

#[tokio::test(start_paused = true)]
async fn the_state_menu_filters_the_list() {
    let host = host();
    let mut model = model(&host);
    model.choose_state();
    let Some(Dialog::State { states, selected }) = model.view().dialog else {
        panic!("no state dialog");
    };
    assert_eq!(states.len(), 6);
    assert_eq!(selected, 0);
    model.state_picked(9);
    model.state_picked(5);
    assert_eq!(ids(&model), [4]);
    model.choose_state();
    let Some(Dialog::State { selected, .. }) = model.view().dialog else {
        panic!("no state dialog");
    };
    assert_eq!(selected, 5);
    model.state_picked(0);
    assert_eq!(ids(&model), [1, 2, 3, 4]);
    model.state_picked(1);
    assert_eq!(ids(&model), [1, 2, 3, 4]);
}

#[tokio::test(start_paused = true)]
async fn a_changed_filter_brings_the_search_bar_back() {
    let host = host();
    let mut model = model(&host);
    pumped(&mut model).await;
    let resets = |model: &DownloadsModel| model.view().search_bar_resets;
    assert_eq!(resets(&model), 0);

    model.choose_state();
    model.state_picked(5);
    assert_eq!(resets(&model), 1);
    model.select_group(Some("a"));
    assert_eq!(resets(&model), 2);
    model.search_submitted("gallery");
    pumped(&mut model).await;
    assert_eq!(resets(&model), 3);

    // Neither what happens to the downloads nor coming back moves the bar,
    // even when the list empties.
    host.downloads.edit(Vec::clear);
    host.downloads.emit(&DownloadEvent::Removed(
        item(1, DownloadState::Finished, Some("a")).into(),
    ));
    pumped(&mut model).await;
    model.on_resume();
    model.select_group(Some("a"));
    assert_eq!(model.view().body, Body::Empty);
    assert_eq!(resets(&model), 3);
}

#[tokio::test(start_paused = true)]
async fn every_shown_download_has_the_page_the_reading_stopped_at() {
    let host = host();
    host.downloads
        .configure(|options| options.show_progress = true);
    *host.details.read.lock().unwrap() = 11;
    let model = model(&host);
    assert!(model.cards().iter().all(|card| card.read == Some(12)));
}

#[tokio::test(start_paused = true)]
async fn the_reading_progress_is_reset_after_asking() {
    let host = host();
    let mut model = model(&host);
    model.confirm_reset();
    assert_eq!(host.downloads.calls(), [] as [_; 0]);
    model.reset_progress();
    assert_eq!(model.view().dialog, Some(Dialog::ResetProgress));
    model.confirm_reset();
    assert_eq!(host.downloads.calls(), [Call::Reset]);
    model.reset_progress();
    *host.downloads.failure.lock().unwrap() = Some(offline());
    model.confirm_reset();
    assert_eq!(model.view().notice, Some(Notice::Failed(offline())));
    model.reset_progress();
    model.dismiss();
    assert_eq!(model.view().dialog, None);
}

#[tokio::test(start_paused = true)]
async fn shuffle_opens_a_random_download_without_a_visit() {
    let host = host();
    let mut model = model(&host);
    *host.lists.below.lock().unwrap() = 2;
    model.shuffle();
    assert_eq!(read_gallery(&pumped(&mut model).await), 3);
    *host.lists.below.lock().unwrap() = 3;
    model.shuffle();
    assert_eq!(read_gallery(&pumped(&mut model).await), 4);
    assert!(host.details.history.lock().unwrap().is_empty());
    host.downloads.edit(Vec::clear);
    model.toggle_menu(false);
    let mut empty = self::model(&host);
    empty.shuffle();
    assert_eq!(pumped(&mut empty).await, [] as [_; 0]);
}

/// The gallery of the reader the only command navigates to.
fn read_gallery(commands: &[Command]) -> i64 {
    match commands {
        [
            Command::Navigate {
                destination: Target::Reader { gid, .. },
                ..
            },
        ] => *gid,
        _ => panic!("not a reader navigation: {commands:?}"),
    }
}

#[tokio::test(start_paused = true)]
async fn the_cover_opens_the_detail_screen() {
    let host = host();
    let mut model = model(&host);
    model.open_detail(3);
    model.open_detail(77);
    assert_eq!(
        pumped(&mut model).await,
        [Command::Navigate {
            destination: Target::GalleryDetail {
                gid: 3,
                token: "token3".to_owned(),
                page: 0
            },
            single_top: false
        }]
    );
}

#[tokio::test(start_paused = true)]
async fn the_grid_is_a_setting() {
    let host = host();
    let mut model = model(&host);
    assert!(!model.grid());
    model.toggle_grid();
    assert!(model.grid());
    assert_eq!(model.view().layout, Layout::Grid);
    assert_eq!(host.downloads.calls(), [Call::Grid(true)]);
}

#[tokio::test(start_paused = true)]
async fn the_filter_is_saved_and_restored() {
    let host = host();
    let mut model = model(&host);
    model.select_group(Some("a"));
    model.choose_state();
    model.state_picked(4);
    model.search_submitted("gallery 1");
    let saved = model.saved();
    assert_eq!(
        saved,
        Saved::Downloads(FilterState {
            mode: FilterMode::Custom,
            label: Some("a".to_owned()),
            state: Some(DownloadState::Finished),
            keyword: "gallery 1".to_owned(),
        })
    );
    let restored = DownloadsModel::new(&context(&host), Some(&saved));
    assert_eq!(ids(&restored), [1]);
    assert_eq!(restored.view().search.text, "gallery 1");
    let fresh = DownloadsModel::new(&context(&host), Some(&Saved::Blank));
    assert_eq!(ids(&fresh), [1, 2]);
}

#[tokio::test(start_paused = true)]
async fn answers_of_the_platform_are_ignored() {
    let host = host();
    let mut model = model(&host);
    model.answered(1, crate::navigator::Answer::Done);
    assert_eq!(model.cards().len(), 4);
}

#[tokio::test(start_paused = true)]
async fn the_artist_groups_follow_the_artists_a_download_writes() {
    let host = host();
    host.downloads
        .configure(|options| options.grouping = FilterMode::Artist);
    let mut model = model(&host);
    pumped(&mut model).await;
    assert_eq!(model.view().sheet.groups, [] as [_; 0]);
    assert_eq!(model.view().sheet.ungrouped, 4);

    let mut written = item(1, DownloadState::Finished, Some("a"));
    written.artists = vec!["painter".to_owned()];
    host.downloads.edit(|items| items[0] = written.clone());
    host.downloads.emit(&DownloadEvent::Changed(written.into()));
    pumped(&mut model).await;
    let sheet = model.view().sheet;
    assert_eq!(sheet.ungrouped, 3);
    assert_eq!(
        sheet
            .groups
            .iter()
            .map(|group| (group.name.as_str(), group.count))
            .collect::<Vec<_>>(),
        [("painter", 1)]
    );
}

#[tokio::test(start_paused = true)]
async fn the_search_bar_resume_and_events_update_cards() {
    let host = host();
    *host.searches.history.lock().unwrap() = vec!["gallery 1".to_owned(), "old".to_owned()];
    *host.details.read.lock().unwrap() = 3;
    host.downloads
        .configure(|options| options.show_progress = true);
    let mut model = model(&host);
    pumped(&mut model).await;

    assert!(!model.display().grid);
    assert_eq!(model.cards().len(), 4);
    assert_eq!(model.cards()[0].status, Status::Finished { pages: 10 });
    assert_eq!(model.cards()[0].read, Some(4));

    *host.details.read.lock().unwrap() = 5;
    model.on_resume();
    assert_eq!(model.cards()[0].status, Status::Finished { pages: 10 });
    assert_eq!(model.cards()[0].read, Some(6));

    model.set_search_expanded(true);
    pumped(&mut model).await;
    model.search_text_changed("g");
    pumped(&mut model).await;
    model.suggestion_tapped(0);
    pumped(&mut model).await;
    assert_eq!(model.view().search.text, "gallery 1");

    model.search_text_changed("label:a");
    pumped(&mut model).await;
    model.suggestion_tapped(0);
    pumped(&mut model).await;
    assert!(!model.view().search.bar.expanded);

    model.set_search_expanded(true);
    model.search_text_changed("");
    pumped(&mut model).await;
    model.suggestion_delete_tapped(1);
    assert!(matches!(
        model.view().dialog,
        Some(Dialog::DeleteSearch { .. })
    ));
    model.answer_search_delete(false);
    assert_eq!(model.view().dialog, None);
    model.suggestion_delete_tapped(1);
    model.answer_search_delete(true);
    pumped(&mut model).await;

    let mut progressed = item(2, DownloadState::Downloading, Some("a"));
    progressed.total = 8;
    progressed.finished = 5;
    progressed.speed = 1024;
    host.downloads
        .emit(&DownloadEvent::Changed(progressed.into()));
    pumped(&mut model).await;
    assert_eq!(
        model
            .cards()
            .iter()
            .find(|c| c.gallery.gallery_id == 2)
            .unwrap()
            .status,
        Status::Transferring {
            finished: 5,
            total: 8,
            speed: 1024,
        }
    );
    host.downloads.edit(|items| items.retain(|i| i.gid() != 3));
    host.downloads.emit(&DownloadEvent::Removed(
        item(3, DownloadState::None, None).into(),
    ));
    pumped(&mut model).await;
    assert!(!ids(&model).contains(&3));
}

#[tokio::test(start_paused = true)]
async fn the_events_that_wait_read_the_list_once_and_mark_the_cards() {
    let host = host();
    let mut model = model(&host);
    let held = model.row_changes().revision();
    let mut running = item(2, DownloadState::Downloading, Some("a"));
    host.downloads
        .emit(&DownloadEvent::Changed(running.clone().into()));
    pumped(&mut model).await;
    assert_eq!(model.row_changes().since(held), Since::Same);

    running.total = 4;
    host.downloads.edit(|items| items[1] = running.clone());
    host.downloads
        .emit(&DownloadEvent::Changed(running.clone().into()));
    pumped(&mut model).await;
    assert_eq!(model.row_changes().since(held), Since::Rows(vec![1]));

    let reads = *host.downloads.reads.lock().unwrap();
    for _ in 0..3 {
        host.downloads
            .emit(&DownloadEvent::Removed(running.clone().into()));
    }
    pumped(&mut model).await;
    assert_eq!(*host.downloads.reads.lock().unwrap(), reads + 1);
}

#[tokio::test(start_paused = true)]
async fn a_removal_runs_to_its_end_after_the_screen_is_left() {
    let host = host();
    let (release, held) = tokio::sync::oneshot::channel();
    *host.downloads.held.lock().unwrap() = Some(held);
    let mut model = model(&host);
    model.long_press(3);
    model.remove_selected();
    model.confirm_remove(true);
    settle().await;
    drop(model);
    settle().await;
    release.send(()).expect("the removal still waits");
    settle().await;
    assert_eq!(
        *host.downloads.completed.lock().unwrap(),
        [Call::Delete(vec![3]), Call::DeleteFiles(vec![3])]
    );
}

#[tokio::test(start_paused = true)]
async fn shuffle_can_open_any_download_of_a_long_list() {
    let host = host();
    host.downloads.fill(
        (1..=250)
            .map(|gid| item(gid, DownloadState::Finished, None))
            .collect(),
    );
    let mut model = model(&host);
    *host.lists.range.lock().unwrap() = 0;
    *host.lists.below.lock().unwrap() = 137;
    model.shuffle();
    assert_eq!(read_gallery(&pumped(&mut model).await), 138);
}

#[tokio::test(start_paused = true)]
async fn a_download_the_list_stops_showing_leaves_the_selection() {
    let host = host();
    let mut model = model(&host);
    model.long_press(1);
    model.tap(3);
    model.select_group(Some("a"));
    assert_eq!(checked(&model), [1]);
    assert!(model.view().selecting);
    // Showing it again does not select it again, and no action reaches it.
    model.select_group(Some(""));
    assert_eq!(checked(&model), [1]);
    model.start_selected();
    pumped(&mut model).await;
    assert_eq!(
        host.downloads.calls().last(),
        Some(&Call::StartRange(vec![1]))
    );

    model.long_press(1);
    model.select_group(Some("b"));
    assert!(!model.view().selecting);
}

#[tokio::test(start_paused = true)]
async fn the_grid_drops_the_selection_it_cannot_show() {
    let host = host();
    let mut model = model(&host);
    model.long_press(3);
    model.toggle_grid();
    assert_eq!(checked(&model), Vec::<i64>::new());
    model.tap(1);
    assert_eq!(read_gallery(&pumped(&mut model).await), 1);
}

#[tokio::test(start_paused = true)]
async fn a_selection_changes_only_the_marks_of_the_cards() {
    let host = host();
    let mut model = model(&host);
    let title = |model: &DownloadsModel| model.cards()[1].title.as_ptr();
    let built = title(&model);
    model.long_press(1);
    assert_eq!(checked(&model), [1]);
    assert_eq!(title(&model), built);
    model.select_all();
    assert_eq!(checked(&model), [1, 2, 3, 4]);
    assert_eq!(title(&model), built);
    model.stop_selected();
    assert_eq!(checked(&model), Vec::<i64>::new());
    assert_eq!(title(&model), built);
    model.long_press(1);
    model.toggle_grid();
    assert_eq!(checked(&model), Vec::<i64>::new());
    assert_eq!(title(&model), built);
}
