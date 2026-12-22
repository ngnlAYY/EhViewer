//! The downloads screen's side of the host over memory.

use std::sync::{Arc, Mutex};

use ehviewer_domain::contracts::GalleryItemSummary;
use ehviewer_domain::download::DownloadState;
use ehviewer_download::item::state_code;
use ehviewer_locks::Locked;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio::sync::{oneshot, watch};

use super::gallery;
use crate::env::{
    Borrowed, DefaultLabel, DownloadEvent, DownloadFeed, DownloadItem, DownloadOptions, Downloads,
    Failure, FilterMode, SortMode, Work,
};

/// What the screen asked of the host, in order.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Call {
    Grid(bool),
    Grouping(FilterMode),
    Recent(Option<String>),
    Default(DefaultLabel),
    Sort(SortMode),
    AddLabel(String),
    RenameLabel(String, String),
    DeleteLabel(String),
    MoveLabel(usize, usize),
    ChangeLabel(Vec<i64>, Option<String>),
    Start(i64, Option<String>),
    StartRange(Vec<i64>),
    StartAll,
    Stop(i64),
    StopRange(Vec<i64>),
    StopAll,
    Delete(Vec<i64>),
    DeleteFiles(Vec<i64>),
    Reset,
    ForgetEnded,
}

struct Inner {
    items: Vec<DownloadItem>,
    labels: Vec<String>,
    options: DownloadOptions,
    calls: Vec<Call>,
}

/// A download list in memory.
pub(crate) struct ScriptedDownloads {
    inner: Mutex<Inner>,
    ready: watch::Sender<bool>,
    senders: Mutex<Vec<UnboundedSender<DownloadEvent>>>,
    /// What the next operation waits for before it completes.
    pub held: Mutex<Option<oneshot::Receiver<()>>>,
    /// The operations whose work ran to its end.
    pub completed: Arc<Mutex<Vec<Call>>>,
    /// The failure the next operations answer with.
    pub failure: Mutex<Option<Failure>>,
    /// Whether the platform asks for the notification permission.
    pub asks_notifications: Mutex<bool>,
    /// How many times the list was read.
    pub reads: Mutex<usize>,
}

/// The download of gallery `gid` in `state` under `label`.
pub(crate) fn item(gid: i64, state: DownloadState, label: Option<&str>) -> DownloadItem {
    let summary: GalleryItemSummary = gallery(gid);
    let mut item = DownloadItem::new(
        &summary,
        format!("{gid}-dir"),
        label.map(str::to_owned),
        gid * 10,
    );
    item.state = state;
    item
}

impl Default for ScriptedDownloads {
    fn default() -> Self {
        Self {
            inner: Mutex::new(Inner {
                items: Vec::new(),
                labels: Vec::new(),
                options: DownloadOptions {
                    grid: false,
                    sort: ehviewer_download::sort_mode::DEFAULT,
                    grouping: FilterMode::Custom,
                    show_progress: false,
                    japanese_title: false,
                    recent_label: Some(String::new()),
                    default_label: DefaultLabel::Ask,
                },
                calls: Vec::new(),
            }),
            ready: watch::Sender::new(true),
            senders: Mutex::default(),
            held: Mutex::default(),
            completed: Arc::default(),
            failure: Mutex::new(None),
            asks_notifications: Mutex::new(false),
            reads: Mutex::default(),
        }
    }
}

struct Events(UnboundedReceiver<DownloadEvent>);

impl DownloadFeed for Events {
    fn next(&mut self) -> Borrowed<'_, Option<DownloadEvent>> {
        Box::pin(self.0.recv())
    }

    fn try_next(&mut self) -> Option<DownloadEvent> {
        self.0.try_recv().ok()
    }
}

impl ScriptedDownloads {
    /// The list holds `items`.
    pub(crate) fn fill(&self, items: Vec<DownloadItem>) {
        self.inner.locked().items = items;
    }

    /// The labels the list has.
    pub(crate) fn set_labels(&self, labels: &[&str]) {
        self.inner.locked().labels = labels.iter().map(|label| (*label).to_owned()).collect();
    }

    /// Changes the stored settings.
    pub(crate) fn configure(&self, change: impl FnOnce(&mut DownloadOptions)) {
        change(&mut self.inner.locked().options);
    }

    /// Changes the downloads in the list.
    pub(crate) fn edit(&self, change: impl FnOnce(&mut Vec<DownloadItem>)) {
        change(&mut self.inner.locked().items);
    }

    /// Whether the list is prepared.
    pub(crate) fn prepare(&self, ready: bool) {
        self.ready.send_replace(ready);
    }

    /// An event of the manager.
    pub(crate) fn emit(&self, event: &DownloadEvent) {
        for sender in self.senders.locked().iter() {
            sender.send(event.clone()).expect("a subscriber");
        }
    }

    /// What the screen asked so far.
    pub(crate) fn calls(&self) -> Vec<Call> {
        self.inner.locked().calls.clone()
    }

    /// The labels now.
    pub(crate) fn label_names(&self) -> Vec<String> {
        self.inner.locked().labels.clone()
    }

    /// The options now.
    pub(crate) fn current(&self) -> DownloadOptions {
        self.inner.locked().options.clone()
    }

    fn record(&self, call: Call) {
        self.inner.locked().calls.push(call);
    }

    fn outcome(&self) -> Result<(), Failure> {
        self.failure.locked().clone().map_or(Ok(()), Err)
    }

    fn work(&self, call: Call) -> Work<Result<(), Failure>> {
        self.record(call.clone());
        let result = self.outcome();
        let held = self.held.locked().take();
        let completed = Arc::clone(&self.completed);
        Box::pin(async move {
            if let Some(held) = held {
                let _ = held.await;
            }
            completed.locked().push(call);
            result
        })
    }

    fn now(&self, call: Call) -> Result<(), Failure> {
        self.record(call);
        self.outcome()
    }
}

impl Downloads for ScriptedDownloads {
    fn initialized(&self) -> bool {
        *self.ready.borrow()
    }

    fn ready(&self) -> Work<()> {
        let mut ready = self.ready.subscribe();
        Box::pin(async move {
            let _ = ready.wait_for(|ready| *ready).await;
        })
    }

    fn options(&self) -> DownloadOptions {
        self.inner.locked().options.clone()
    }

    fn set_grid(&self, grid: bool) {
        self.record(Call::Grid(grid));
        self.inner.locked().options.grid = grid;
    }

    fn set_grouping(&self, grouping: FilterMode) {
        self.record(Call::Grouping(grouping));
        self.inner.locked().options.grouping = grouping;
    }

    fn set_recent_label(&self, label: Option<&str>) {
        self.record(Call::Recent(label.map(str::to_owned)));
        self.inner.locked().options.recent_label = label.map(str::to_owned);
    }

    fn set_default_label(&self, label: DefaultLabel) {
        self.record(Call::Default(label.clone()));
        self.inner.locked().options.default_label = label;
    }

    fn sort(&self, mode: SortMode) -> Result<(), Failure> {
        self.now(Call::Sort(mode))?;
        let mut inner = self.inner.locked();
        inner.options.sort = mode;
        inner.items.reverse();
        Ok(())
    }

    fn items(&self) -> Vec<DownloadItem> {
        *self.reads.locked() += 1;
        self.inner.locked().items.clone()
    }

    fn visible(
        &self,
        mode: FilterMode,
        label: Option<&str>,
        state: Option<i32>,
        keyword: &str,
    ) -> Vec<i64> {
        self.inner
            .locked()
            .items
            .iter()
            .filter(|item| match (mode, label) {
                (_, Some("")) => true,
                (FilterMode::Custom, label) => item.label.as_deref() == label,
                (FilterMode::Artist, None) => item.artists.is_empty(),
                (FilterMode::Artist, Some(artist)) => item.artists.iter().any(|a| a == artist),
            })
            .filter(|item| state.is_none_or(|state| state_code(item.state) == state))
            .filter(|item| {
                item.gallery
                    .title
                    .as_deref()
                    .unwrap_or_default()
                    .to_lowercase()
                    .contains(&keyword.to_lowercase())
            })
            .map(DownloadItem::gid)
            .collect()
    }

    fn labels(&self) -> Vec<String> {
        self.inner.locked().labels.clone()
    }

    fn search_labels(&self, keyword: &str, limit: usize) -> Vec<String> {
        let needle = keyword.to_lowercase();
        self.inner
            .locked()
            .labels
            .iter()
            .filter(|label| label.to_lowercase().contains(&needle))
            .take(limit)
            .cloned()
            .collect()
    }

    fn add_label(&self, name: &str) -> Result<(), Failure> {
        self.now(Call::AddLabel(name.to_owned()))?;
        self.inner.locked().labels.push(name.to_owned());
        Ok(())
    }

    fn rename_label(&self, from: &str, to: &str) -> Result<(), Failure> {
        self.now(Call::RenameLabel(from.to_owned(), to.to_owned()))?;
        let mut inner = self.inner.locked();
        for label in &mut inner.labels {
            if label == from {
                to.clone_into(label);
            }
        }
        for item in &mut inner.items {
            if item.label.as_deref() == Some(from) {
                item.label = Some(to.to_owned());
            }
        }
        Ok(())
    }

    fn delete_label(&self, label: &str) -> Result<(), Failure> {
        self.now(Call::DeleteLabel(label.to_owned()))?;
        let mut inner = self.inner.locked();
        inner.labels.retain(|name| name != label);
        for item in &mut inner.items {
            if item.label.as_deref() == Some(label) {
                item.label = None;
            }
        }
        Ok(())
    }

    fn move_label(&self, from: usize, to: usize) -> Result<(), Failure> {
        self.now(Call::MoveLabel(from, to))?;
        let mut inner = self.inner.locked();
        let label = inner.labels.remove(from);
        inner.labels.insert(to, label);
        Ok(())
    }

    fn change_label(&self, gallery_ids: &[i64], label: Option<&str>) -> Result<(), Failure> {
        self.now(Call::ChangeLabel(
            gallery_ids.to_vec(),
            label.map(str::to_owned),
        ))?;
        for item in &mut self.inner.locked().items {
            if gallery_ids.contains(&item.gid()) {
                item.label = label.map(str::to_owned);
            }
        }
        Ok(())
    }

    fn start(
        &self,
        gallery: GalleryItemSummary,
        label: Option<String>,
    ) -> Work<Result<(), Failure>> {
        self.work(Call::Start(gallery.gallery_id, label))
    }

    fn asks_notifications(&self) -> bool {
        *self.asks_notifications.locked()
    }

    fn forget_ended(&self) {
        self.record(Call::ForgetEnded);
    }

    fn start_range(&self, gallery_ids: Vec<i64>) -> Work<Result<(), Failure>> {
        self.work(Call::StartRange(gallery_ids))
    }

    fn start_all(&self) -> Work<Result<(), Failure>> {
        self.work(Call::StartAll)
    }

    fn stop(&self, gallery_id: i64) -> Work<Result<(), Failure>> {
        self.work(Call::Stop(gallery_id))
    }

    fn stop_range(&self, gallery_ids: Vec<i64>) -> Work<Result<(), Failure>> {
        self.work(Call::StopRange(gallery_ids))
    }

    fn stop_all(&self) -> Work<Result<(), Failure>> {
        self.work(Call::StopAll)
    }

    fn delete_range(&self, gallery_ids: Vec<i64>) -> Work<Result<(), Failure>> {
        self.inner
            .locked()
            .items
            .retain(|item| !gallery_ids.contains(&item.gid()));
        self.work(Call::Delete(gallery_ids))
    }

    fn delete_files(&self, items: Vec<DownloadItem>) -> Work<Result<(), Failure>> {
        self.work(Call::DeleteFiles(
            items.iter().map(DownloadItem::gid).collect(),
        ))
    }

    fn reset_reading_progress(&self) -> Result<(), Failure> {
        self.now(Call::Reset)
    }

    fn events(&self) -> Box<dyn DownloadFeed> {
        let (sender, receiver) = unbounded_channel();
        self.senders.locked().push(sender);
        Box::new(Events(receiver))
    }
}
