use std::sync::Arc;
use std::time::{Duration, Instant};

use ehviewer_domain::contracts::GalleryItemSummary;

use super::super::gallery_list::GalleryAction;
use super::super::tests::{FACTS, PATIENCE, ready, signed_in, started, until};
use super::super::{Destination, DrawerDestination, EntryActions, EntrySearch};
use super::{HistoryBody, HistoryDialog, HistoryScreen};
use crate::ffi::launch;
use crate::ffi::rows::Held;
use crate::services::testing::{Reply, Server, start_at};
use crate::services::{Desktop, Services};

fn gallery(gid: i64) -> GalleryItemSummary {
    GalleryItemSummary {
        title: format!("Hist {gid}"),
        token: format!("tok{gid}"),
        thumbnail_key: format!("h{gid}.jpg"),
        category: 2,
        posted: "2024-01-01 00:00".to_owned(),
        uploader: Some("user".to_owned()),
        rating: 4.0,
        tags: vec!["artist:a".to_owned()],
        page_count: 10,
        language: Some("English".to_owned()),
        ..GalleryItemSummary::sample(gid)
    }
}

fn latest_visit(services: &Services) -> Option<i64> {
    let page = services.data.history_first(None, 1).unwrap();
    page.galleries.first().map(|shown| shown.gallery_id)
}

#[test]
fn history_screen_covers_rows_search_clear_dismiss_and_actions() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let server = runtime.block_on(Server::start(|_| Reply::status(404, "")));
    let root = tempfile::tempdir().unwrap();
    let services = Arc::new(start_at(root.path(), &server.origin()).unwrap());
    signed_in(&services);
    services
        .settings
        .change(|prefs| {
            prefs.set(
                ehviewer_domain::settings::catalog::SHOW_READING_PROGRESS
                    .key
                    .to_owned(),
                ehviewer_preferences::preferences::Value::Boolean(true),
            );
        })
        .unwrap();
    services.data.record_history(&gallery(10)).unwrap();
    // The history is ordered by the millisecond of the visit.
    std::thread::sleep(Duration::from_millis(2));
    services.data.record_history(&gallery(20)).unwrap();
    assert_eq!(latest_visit(&services), Some(20));
    services.data.put_read_page(10, 4).unwrap();
    let history = services.search_history.as_ref().unwrap();
    history.record("Hist").unwrap();
    history.record("OldHist").unwrap();

    let begun = Arc::clone(&services);
    let (shell, notices) = started(&[], move || launch::begin(&begun, FACTS, None));
    until(&shell, &notices, ready);
    shell.select(DrawerDestination::History);
    let snap = until(&shell, &notices, |s| {
        s.stack
            .last()
            .is_some_and(|e| matches!(e.destination, Destination::History))
    });
    let entry = snap.stack.last().unwrap().id;
    let screen = HistoryScreen::open(&shell, entry);

    let loaded = loop {
        if let Some(s) = screen.snapshot(0)
            && s.body == HistoryBody::Rows
        {
            break s;
        }
        notices.recv_timeout(PATIENCE).unwrap();
    };
    assert_eq!(loaded.items.len(), 2);

    screen.item_shown(0);
    screen.retry();
    screen.long_press(10);
    let actions = EntryActions::open(&shell, entry);
    actions.pick(GalleryAction::Download);
    actions.pick_download_label(0, false);
    // A download is a visit, which must not follow the clearing below.
    let begun = Instant::now();
    while latest_visit(&services) != Some(10) {
        assert!(begun.elapsed() < PATIENCE, "the download is in the history");
        std::thread::sleep(Duration::from_millis(1));
    }
    actions.pick_favorite_slot(0, "note");
    actions.confirm_remove(false);
    actions.pick_move_label(0);
    actions.dismiss();
    actions.dismiss_notice();
    let search = EntrySearch::open(&shell, entry);
    exercise_history_search_and_clear(&screen, &search, &shell, &notices);
}

fn exercise_history_search_and_clear(
    screen: &HistoryScreen,
    search: &EntrySearch,
    shell: &super::super::Shell,
    notices: &std::sync::mpsc::Receiver<super::super::tests::Notice>,
) {
    search.set_expanded(true);
    search.set_text("Old");
    loop {
        if let Some(s) = screen.snapshot(0)
            && !s.bar.suggestions.is_empty()
        {
            break;
        }
        notices.recv_timeout(PATIENCE).unwrap();
    }
    let deleted = screen.snapshot(0).unwrap().bar.suggestions[0]
        .keyword
        .clone();
    search.delete_suggestion(0);
    assert!(matches!(
        screen.snapshot(0).unwrap().dialog,
        Some(HistoryDialog::DeleteSearch { .. })
    ));
    search.answer_delete(true);
    loop {
        if let Some(s) = screen.snapshot(0)
            && s.dialog.is_none()
            && s.bar.suggestions.iter().all(|row| row.keyword != deleted)
        {
            break;
        }
        notices.recv_timeout(PATIENCE).unwrap();
    }
    search.set_text("H");
    loop {
        if let Some(s) = screen.snapshot(0)
            && s.bar.suggestions.iter().any(|row| row.keyword == "Hist")
        {
            break;
        }
        notices.recv_timeout(PATIENCE).unwrap();
    }
    search.tap_suggestion(0);
    search.submit("no-such-match");
    let empty_match = loop {
        if let Some(s) = screen.snapshot(0)
            && matches!(s.body, HistoryBody::Empty { .. })
        {
            break s;
        }
        notices.recv_timeout(PATIENCE).unwrap();
    };
    assert!(matches!(empty_match.body, HistoryBody::Empty { .. }));
    search.submit("");
    loop {
        if let Some(s) = screen.snapshot(0)
            && s.body == HistoryBody::Rows
        {
            break;
        }
        notices.recv_timeout(PATIENCE).unwrap();
    }

    search.open_image_search();
    assert!(shell.back());
    screen.open_item(10);
    assert!(shell.back());

    screen.dismiss_item(20);
    screen.clear_tapped();
    assert!(matches!(
        screen.snapshot(0).unwrap().dialog,
        Some(HistoryDialog::ConfirmClear { .. })
    ));
    screen.answer_clear(true);
    let empty_all = loop {
        if let Some(s) = screen.snapshot(0)
            && matches!(s.body, HistoryBody::Empty { .. })
        {
            break s;
        }
        notices.recv_timeout(PATIENCE).unwrap();
    };
    assert!(matches!(empty_all.body, HistoryBody::Empty { .. }));
    screen.dismiss_notice();
}

struct FailingHistories;

impl ehviewer_screens::env::Histories for FailingHistories {
    fn generation(&self) -> u64 {
        0
    }
    fn options(&self) -> ehviewer_screens::env::HistoryOptions {
        ehviewer_screens::env::HistoryOptions {
            show_pages: false,
            show_progress: false,
        }
    }
    fn first(
        &self,
        _keyword: Option<String>,
        _size: i32,
    ) -> ehviewer_screens::env::Work<
        Result<ehviewer_screens::env::HistoryPage, ehviewer_screens::env::Failure>,
    > {
        Box::pin(async { Err(ehviewer_screens::env::Failure::new("first failed")) })
    }
    fn after(
        &self,
        _keyword: Option<String>,
        _key: i32,
        _size: i32,
        _total: i32,
    ) -> ehviewer_screens::env::Work<
        Result<ehviewer_screens::env::HistoryPage, ehviewer_screens::env::Failure>,
    > {
        Box::pin(async { Err(ehviewer_screens::env::Failure::new("after failed")) })
    }
    fn delete(
        &self,
        _gallery_id: i64,
    ) -> ehviewer_screens::env::Work<Result<(), ehviewer_screens::env::Failure>> {
        Box::pin(async { Err(ehviewer_screens::env::Failure::new("delete failed")) })
    }
    fn clear(&self) -> ehviewer_screens::env::Work<Result<(), ehviewer_screens::env::Failure>> {
        Box::pin(async { Err(ehviewer_screens::env::Failure::new("clear failed")) })
    }
}

struct WrapperEnv {
    inner: Arc<Services>,
    histories: Arc<dyn ehviewer_screens::env::Histories>,
}

impl ehviewer_screens::env::Env for WrapperEnv {
    fn handle(&self) -> tokio::runtime::Handle {
        tokio::runtime::Handle::current()
    }
    fn effects(&self) -> Arc<dyn ehviewer_effects::port::Effects> {
        ehviewer_screens::env::Env::effects(self.inner.as_ref())
    }
    fn copy_notice(&self) -> Option<String> {
        ehviewer_screens::env::Env::copy_notice(self.inner.as_ref())
    }
    fn account(&self) -> Arc<dyn ehviewer_screens::env::Account> {
        ehviewer_screens::env::Env::account(self.inner.as_ref())
    }
    fn web_pages(&self) -> Option<Arc<dyn ehviewer_screens::env::WebPages>> {
        ehviewer_screens::env::Env::web_pages(self.inner.as_ref())
    }
    fn lists(&self) -> Arc<dyn ehviewer_screens::env::Lists> {
        ehviewer_screens::env::Env::lists(self.inner.as_ref())
    }
    fn searches(&self) -> Arc<dyn ehviewer_screens::env::Searches> {
        ehviewer_screens::env::Env::searches(self.inner.as_ref())
    }
    fn details(&self) -> Arc<dyn ehviewer_screens::env::Details> {
        ehviewer_screens::env::Env::details(self.inner.as_ref())
    }
    fn comments(&self) -> Arc<dyn ehviewer_screens::env::Comments> {
        ehviewer_screens::env::Env::comments(self.inner.as_ref())
    }
    fn transfers(&self) -> Arc<dyn ehviewer_screens::env::Transfers> {
        ehviewer_screens::env::Env::transfers(self.inner.as_ref())
    }
    fn readers(&self) -> Arc<dyn ehviewer_screens::env::Readers> {
        ehviewer_screens::env::Env::readers(self.inner.as_ref())
    }
    fn downloads(&self) -> Arc<dyn ehviewer_screens::env::Downloads> {
        ehviewer_screens::env::Env::downloads(self.inner.as_ref())
    }
    fn favorites(&self) -> Arc<dyn ehviewer_screens::env::Favorites> {
        ehviewer_screens::env::Env::favorites(self.inner.as_ref())
    }
    fn histories(&self) -> Arc<dyn ehviewer_screens::env::Histories> {
        Arc::clone(&self.histories)
    }
    fn configuration(&self) -> Arc<dyn ehviewer_screens::env::Configuration> {
        ehviewer_screens::env::Env::configuration(self.inner.as_ref())
    }
    fn filters(&self) -> Arc<dyn ehviewer_screens::env::Filters> {
        ehviewer_screens::env::Env::filters(self.inner.as_ref())
    }
    fn libraries(&self) -> Arc<dyn ehviewer_screens::env::Libraries> {
        ehviewer_screens::env::Env::libraries(self.inner.as_ref())
    }
}

#[test]
fn history_convert_renders_body_failed_and_notice_failed() {
    use ehviewer_screens::env::Env;
    use ehviewer_screens::history::HistoryModel;
    use ehviewer_screens::navigator::{Context, EntryId, Model as _};
    use ehviewer_screens::view::Changes;

    let root = tempfile::tempdir().unwrap();
    let services = Arc::new(Services::start(&Desktop::new(root.path())).unwrap());
    services.wait_for_background();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let env: Arc<dyn Env> = Arc::new(WrapperEnv {
        inner: Arc::clone(&services),
        histories: Arc::new(FailingHistories),
    });
    let catalog = ehviewer_i18n::Catalog::new(ehviewer_i18n::Locale::resolve::<&str>(&[]));
    runtime.block_on(async {
        let mut model = HistoryModel::new(
            &Context {
                id: EntryId::new(1),
                env,
                changes: Changes::new(),
            },
            None,
        );
        let mut body_failed = super::convert::snapshot(&model, catalog, Held::new(0, 0));
        for _ in 0..32 {
            tokio::task::yield_now().await;
            let _ = model.pump();
            body_failed = super::convert::snapshot(&model, catalog, Held::new(0, 0));
            if matches!(body_failed.body, HistoryBody::Failed { .. }) {
                break;
            }
        }
        assert!(matches!(body_failed.body, HistoryBody::Failed { .. }));

        model.clear_tapped();
        model.answer_clear(true);
        let mut notice_failed = super::convert::snapshot(&model, catalog, Held::new(0, 0));
        for _ in 0..32 {
            tokio::task::yield_now().await;
            let _ = model.pump();
            notice_failed = super::convert::snapshot(&model, catalog, Held::new(0, 0));
            if notice_failed.notice.is_some() {
                break;
            }
        }
        assert!(notice_failed.notice.is_some());
    });
}
