use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ehviewer_download::notification::{
    CHANNEL, Channel, Intent, Notification, Notifier, Operation, Slot, Text,
};
use ehviewer_download::service::{Command, Keep, Step};
use ehviewer_download::{Error, Event};
use ehviewer_spider::Fatal;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use super::*;
use ehviewer_i18n::{Catalog, Locale};

#[derive(Clone, Debug, PartialEq)]
enum Call {
    Channel(&'static str),
    Notify(Slot),
    Foreground(Slot),
    Cancel(Slot),
    Start(Request),
    StopSelf,
}

struct Recording {
    calls: Mutex<Vec<Call>>,
    allowed: AtomicBool,
    /// Whether the service cannot be started.
    refuses: AtomicBool,
}

impl Recording {
    fn new(allowed: bool) -> Arc<Self> {
        Arc::new(Self {
            calls: Mutex::new(Vec::new()),
            allowed: AtomicBool::new(allowed),
            refuses: AtomicBool::new(false),
        })
    }

    fn record(&self, call: Call) {
        self.calls.lock().expect("calls").push(call);
    }

    fn calls(&self) -> Vec<Call> {
        self.calls.lock().expect("calls").clone()
    }

    fn take(&self) -> Vec<Call> {
        std::mem::take(&mut *self.calls.lock().expect("calls"))
    }
}

impl Platform for Recording {
    fn create_channel(&self, channel: &Channel) {
        self.record(Call::Channel(channel.id_suffix));
    }

    fn notify(&self, notification: &Notification) {
        self.record(Call::Notify(notification.slot));
    }

    fn foreground(&self, notification: &Notification) {
        self.record(Call::Foreground(notification.slot));
    }

    fn cancel(&self, slot: Slot) {
        self.record(Call::Cancel(slot));
    }

    fn notifications_allowed(&self) -> bool {
        self.allowed.load(Ordering::SeqCst)
    }

    fn start_service(&self, request: Request) -> bool {
        self.record(Call::Start(request));
        !self.refuses.load(Ordering::SeqCst)
    }

    fn stop_self(&self) {
        self.record(Call::StopSelf);
    }
}

fn fatal() -> Operation {
    let mut notifier = Notifier::new();
    notifier
        .handle(&Event::Fatal(Fatal::QuotaExceeded), false)
        .remove(0)
}

fn foreground() -> Operation {
    Notifier::new().created()
}

fn step(operations: Vec<Operation>, keep: Keep) -> Step {
    Step { operations, keep }
}

const SECOND: Duration = Duration::from_secs(1);

// Intents.

#[test]
fn request_actions_round_trip_and_unknown_actions_are_refused() {
    for request in [Request::Queued, Request::StopAll, Request::Clear] {
        assert_eq!(Request::from_action(request.action()), Some(request));
    }
    assert_eq!(Request::from_action("android.intent.action.MAIN"), None);
}

#[test]
fn queued_request_takes_the_queue_and_the_others_run_one_command() {
    let mut queue = VecDeque::from([Command::StartAll, Command::StopAll]);
    assert_eq!(
        Request::StopAll.commands(&mut queue),
        vec![Command::StopAll]
    );
    assert_eq!(Request::Clear.commands(&mut queue), vec![Command::Clear]);
    assert_eq!(queue.len(), 2);
    assert_eq!(
        Request::Queued.commands(&mut queue),
        vec![Command::StartAll, Command::StopAll]
    );
    assert!(queue.is_empty());
}

#[test]
fn notification_intents_go_to_the_service_or_the_downloads_screen() {
    assert_eq!(target(Intent::StopAll), Target::Service(Request::StopAll));
    assert_eq!(target(Intent::Clear), Target::Service(Request::Clear));
    assert_eq!(
        target(Intent::OpenDownloads { clear: true }),
        Target::Activity(OpenDownloads { clear: true })
    );
    assert_ne!(
        OpenDownloads { clear: true }.request_code(),
        OpenDownloads { clear: false }.request_code()
    );
}

// Pacing.

#[test]
fn a_slot_runs_once_per_interval_and_the_latest_operation_wins() {
    let mut pacer = Pacer::default();
    assert_eq!(pacer.next_due(Duration::ZERO), None);
    pacer.submit(foreground());
    assert_eq!(pacer.next_due(Duration::ZERO), Some(Duration::ZERO));
    assert_eq!(pacer.due(Duration::ZERO), vec![foreground()]);
    pacer.submit(Operation::Cancel(Slot::Downloading));
    pacer.submit(foreground());
    assert_eq!(pacer.due(Duration::from_millis(400)), [] as [_; 0]);
    assert_eq!(
        pacer.next_due(Duration::from_millis(400)),
        Some(Duration::from_millis(600))
    );
    assert_eq!(pacer.due(SECOND), vec![foreground()]);
    assert_eq!(pacer.next_due(SECOND), None);
}

#[test]
fn slots_are_paced_independently_and_drain_ignores_the_interval() {
    let mut pacer = Pacer::default();
    pacer.submit(fatal());
    pacer.submit(foreground());
    assert_eq!(pacer.due(Duration::ZERO), vec![foreground(), fatal()]);
    pacer.submit(fatal());
    pacer.submit(Operation::Cancel(Slot::Downloaded));
    assert_eq!(
        pacer.drain(),
        vec![Operation::Cancel(Slot::Downloaded), fatal()]
    );
    assert_eq!(pacer.drain(), [] as [_; 0]);
    assert_eq!(slot(&fatal()), Slot::Fatal);
    assert_eq!(slot(&Operation::Cancel(Slot::Downloaded)), Slot::Downloaded);
}

// The adapter.

#[test]
fn notifications_need_the_permission_but_the_foreground_and_removal_do_not() {
    let platform = Recording::new(false);
    let adapter = Adapter::new(Arc::clone(&platform));
    adapter.create_channel();
    adapter.apply(
        &step(
            vec![fatal(), foreground(), Operation::Cancel(Slot::Downloaded)],
            Keep::Hold,
        ),
        Duration::ZERO,
    );
    assert_eq!(
        platform.take(),
        vec![
            Call::Channel(CHANNEL.id_suffix),
            Call::Foreground(Slot::Downloading),
            Call::Cancel(Slot::Downloaded),
        ]
    );
    platform.allowed.store(true, Ordering::SeqCst);
    adapter.apply(&step(vec![fatal()], Keep::Hold), SECOND);
    assert_eq!(platform.take(), vec![Call::Notify(Slot::Fatal)]);
}

#[test]
fn only_a_release_decision_stops_the_service() {
    let platform = Recording::new(true);
    let adapter = Adapter::new(Arc::clone(&platform));
    adapter.apply_keep(Keep::Hold);
    adapter.apply_keep(Keep::Release);
    adapter.apply_keep(Keep::Release);
    assert_eq!(platform.take(), vec![Call::StopSelf, Call::StopSelf]);
}

#[test]
fn closing_posts_what_waits_except_the_foreground() {
    let platform = Recording::new(true);
    let adapter = Adapter::new(Arc::clone(&platform));
    adapter.apply(
        &step(vec![fatal(), foreground()], Keep::Hold),
        Duration::ZERO,
    );
    platform.take();
    adapter.apply(
        &step(
            vec![fatal(), foreground(), Operation::Cancel(Slot::Downloaded)],
            Keep::Hold,
        ),
        Duration::from_millis(100),
    );
    assert_eq!(platform.take(), vec![Call::Cancel(Slot::Downloaded)]);
    assert_eq!(
        adapter.next_due(Duration::from_millis(100)),
        Some(Duration::from_millis(900))
    );
    adapter.close();
    assert_eq!(platform.take(), vec![Call::Notify(Slot::Fatal)]);
    assert!(adapter.is_closed());
    adapter.close();
    adapter.apply(&step(vec![fatal()], Keep::Release), SECOND);
    adapter.apply_keep(Keep::Release);
    adapter.flush(SECOND);
    assert_eq!(platform.calls(), [] as [_; 0]);
}

#[test]
fn flushing_runs_what_the_interval_released() {
    let platform = Recording::new(true);
    let adapter = Adapter::new(Arc::clone(&platform));
    adapter.apply(&step(vec![fatal()], Keep::Hold), Duration::ZERO);
    adapter.apply(&step(vec![fatal()], Keep::Hold), Duration::from_millis(10));
    adapter.flush(Duration::from_millis(500));
    adapter.flush(SECOND);
    assert_eq!(
        platform.take(),
        vec![Call::Notify(Slot::Fatal), Call::Notify(Slot::Fatal)]
    );
}

// Text.

fn shown(text: &Text) -> String {
    render(text, Catalog::new(Locale::Base))
}

#[test]
fn plain_texts_render_their_string() {
    for (text, expected) in [
        (Text::DownloadService, "Download Service"),
        (Text::StopAll, "Stop all"),
        (Text::DownloadsDone, "Download Finished"),
        (Text::Unknown, "Weird"),
        (Text::IpBanned, "IP banned"),
        (Text::InsufficientFunds, "Insufficient Funds"),
        (
            Text::InsufficientGp,
            "Insufficient GP to download original images",
        ),
        (Text::QuotaExceeded, "509 Alert"),
        (
            Text::QuotaExceededText,
            "Image limit has been reached. Please stop download and have a relax.",
        ),
    ] {
        assert_eq!(shown(&text), expected);
    }
    assert_eq!(shown(&Text::Verbatim("Title".to_owned())), "Title");
}

#[test]
fn counted_and_titled_texts_fill_their_arguments() {
    assert_eq!(shown(&Text::LineSucceeded("A".to_owned())), "Succeeded: A");
    assert_eq!(shown(&Text::LineFailed("B".to_owned())), "Failed: B");
    assert_eq!(shown(&Text::AllSucceeded(3)), "3 succeeded");
    assert_eq!(shown(&Text::AllFailed(2)), "2 failed");
    assert_eq!(
        shown(&Text::Mixed {
            finished: 4,
            failed: 1
        }),
        "4 succeeded, 1 failed"
    );
}

#[test]
fn every_language_fills_the_arguments_of_its_texts() {
    for locale in Locale::ALL {
        let shown = |text| render(&text, Catalog::new(locale));
        for text in [
            Text::LineSucceeded("title".to_owned()),
            Text::LineFailed("title".to_owned()),
        ] {
            assert!(shown(text).contains("title"), "{locale:?}");
        }
        for text in [Text::AllSucceeded(73), Text::AllFailed(73)] {
            assert!(shown(text).contains("73"), "{locale:?}");
        }
        let mixed = shown(Text::Mixed {
            finished: 73,
            failed: 41,
        });
        assert!(mixed.contains("73") && mixed.contains("41"), "{locale:?}");
        let speed = shown(Text::Speed {
            bytes_per_second: 7,
        });
        assert!(speed.contains("7 B/s"), "{locale:?}");
        let remaining = shown(Text::SpeedRemaining {
            bytes_per_second: 7,
            remaining_milliseconds: 41_000,
        });
        assert!(
            remaining.contains("7 B/s") && remaining.contains("41"),
            "{locale:?}"
        );
    }
}

#[test]
fn speeds_use_binary_prefixes_and_a_negative_speed_is_zero() {
    let speed = |bytes_per_second| shown(&Text::Speed { bytes_per_second });
    assert_eq!(speed(-5), "0 B/s");
    assert_eq!(speed(1023), "1023 B/s");
    assert_eq!(speed(1024), "1.0 KiB/s");
    assert_eq!(speed(1280), "1.3 KiB/s");
    assert_eq!(speed(1536 * 1024), "1.5 MiB/s");
    assert_eq!(speed(1 << 30), "1.0 GiB/s");
    assert_eq!(speed(1 << 40), "1.0 TiB/s");
    assert_eq!(speed(1 << 50), "1.0 PiB/s");
    assert_eq!(speed(1 << 60), "1.0 EiB/s");
    assert_eq!(speed(i64::MAX), "8.0 EiB/s");
}

#[test]
fn the_decimal_separator_is_the_one_of_the_language() {
    let speed = Text::Speed {
        bytes_per_second: 1536,
    };
    assert_eq!(render(&speed, Catalog::new(Locale::De)), "1,5 KiB/s");
    assert_eq!(render(&speed, Catalog::new(Locale::ZhCn)), "1.5 KiB/s");
}

#[test]
fn remaining_time_uses_the_largest_unit_above_one_and_a_half() {
    let remaining = |remaining_milliseconds| {
        shown(&Text::SpeedRemaining {
            bytes_per_second: 0,
            remaining_milliseconds,
        })
    };
    assert_eq!(remaining(0), "0 B/s, 0 secs left");
    assert_eq!(remaining(1000), "0 B/s, 1 sec left");
    assert_eq!(remaining(90_000), "0 B/s, 90 secs left");
    assert_eq!(remaining(90_001), "0 B/s, 1 min left");
    assert_eq!(remaining(2 * 3_600_000), "0 B/s, 2 hours left");
    assert_eq!(remaining(3 * 86_400_000), "0 B/s, 3 days left");
    assert_eq!(remaining(600 * 86_400_000), "0 B/s, 1 year left");
    assert_eq!(remaining(i64::MAX), "0 B/s, 292471208 years left");
}

// The controller.

struct Scripted {
    notifier: Mutex<Notifier>,
    events: Mutex<Option<UnboundedSender<Event>>>,
    idle: AtomicBool,
    handled: Mutex<Vec<Command>>,
    /// Held commands end when their sender sends.
    hold: Mutex<Option<tokio::sync::oneshot::Receiver<()>>>,
}

impl Scripted {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            notifier: Mutex::new(Notifier::new()),
            events: Mutex::new(None),
            idle: AtomicBool::new(false),
            handled: Mutex::new(Vec::new()),
            hold: Mutex::new(None),
        })
    }

    fn emit(&self, event: Event) {
        self.events
            .lock()
            .expect("events")
            .as_ref()
            .expect("subscribed")
            .send(event)
            .expect("receiver");
    }
}

impl Downloads for Scripted {
    fn created(&self) -> Step {
        step(
            vec![self.notifier.lock().expect("notifier").created()],
            Keep::Hold,
        )
    }

    fn subscribe(&self) -> UnboundedReceiver<Event> {
        let (sender, receiver) = unbounded_channel();
        *self.events.lock().expect("events") = Some(sender);
        receiver
    }

    fn on_event(&self, event: &Event) -> Step {
        step(
            self.notifier.lock().expect("notifier").handle(event, false),
            self.keep(),
        )
    }

    fn handle(&self, command: Command) -> impl std::future::Future<Output = Result<Keep, Error>> {
        self.handled.lock().expect("handled").push(command.clone());
        let result = match command {
            Command::StopAll => {
                self.idle.store(true, Ordering::SeqCst);
                Ok(self.keep())
            }
            Command::Clear => Err(Error::InvalidInput),
            _ => Ok(self.keep()),
        };
        let held = self.hold.lock().expect("hold").take();
        async move {
            if let Some(held) = held {
                let _ = held.await;
            }
            result
        }
    }

    fn keep(&self) -> Keep {
        if self.idle.load(Ordering::SeqCst) {
            Keep::Release
        } else {
            Keep::Hold
        }
    }
}

struct Fixture {
    platform: Arc<Recording>,
    downloads: Arc<Scripted>,
    controller: Arc<Controller<Recording, Scripted>>,
}

fn fixture(allowed: bool) -> Fixture {
    let platform = Recording::new(allowed);
    let downloads = Scripted::new();
    let controller = Controller::new(
        Arc::clone(&platform),
        Arc::clone(&downloads),
        tokio::runtime::Handle::current(),
    );
    Fixture {
        platform,
        downloads,
        controller,
    }
}

async fn settle(duration: Duration) {
    tokio::time::sleep(duration).await;
}

#[tokio::test(start_paused = true)]
async fn starting_queues_the_command_and_the_service_runs_it() {
    let fixture = fixture(true);
    drop(fixture.controller.start(Command::StartAll));
    drop(fixture.controller.start(Command::StartRange(vec![1, 2])));
    assert_eq!(
        fixture.platform.take(),
        vec![Call::Start(Request::Queued), Call::Start(Request::Queued)]
    );
    fixture.controller.on_create();
    assert_eq!(
        fixture.platform.take(),
        vec![
            Call::Channel("download"),
            Call::Foreground(Slot::Downloading),
        ]
    );
    fixture.controller.on_command(Some(Request::Queued));
    settle(Duration::from_millis(1)).await;
    assert_eq!(
        *fixture.downloads.handled.lock().expect("handled"),
        vec![Command::StartAll, Command::StartRange(vec![1, 2])]
    );
    assert_eq!(fixture.platform.calls(), [] as [_; 0]);
}

#[tokio::test(start_paused = true)]
async fn the_service_stays_while_a_queued_command_has_not_finished() {
    let fixture = fixture(true);
    let (release, held) = tokio::sync::oneshot::channel();
    *fixture.downloads.hold.lock().expect("hold") = Some(held);
    fixture.downloads.idle.store(true, Ordering::SeqCst);
    drop(fixture.controller.start(Command::StartAll));
    drop(fixture.controller.start(Command::StartRange(vec![1])));
    fixture.controller.on_create();
    fixture.platform.take();
    fixture.controller.on_command(Some(Request::Queued));
    settle(Duration::from_millis(1)).await;
    // The intent of the second start finds the queue taken, and an event
    // arrives while nothing runs yet.
    fixture.controller.on_command(Some(Request::Queued));
    fixture.downloads.emit(Event::Fatal(Fatal::QuotaExceeded));
    settle(Duration::from_millis(1)).await;
    assert!(!fixture.platform.calls().contains(&Call::StopSelf));

    release.send(()).expect("held");
    settle(Duration::from_millis(1)).await;
    assert!(fixture.platform.calls().contains(&Call::StopSelf));
}

#[tokio::test(start_paused = true)]
async fn the_commands_of_a_later_intent_wait_for_those_of_the_earlier() {
    let fixture = fixture(true);
    let (release, held) = tokio::sync::oneshot::channel();
    *fixture.downloads.hold.lock().expect("hold") = Some(held);
    let range = |id| Command::StartRange(vec![id]);
    drop(fixture.controller.start(range(1)));
    drop(fixture.controller.start(range(2)));
    fixture.controller.on_create();
    fixture.controller.on_command(Some(Request::Queued));
    settle(Duration::from_millis(1)).await;
    drop(fixture.controller.start(range(3)));
    fixture.controller.on_command(Some(Request::Queued));
    settle(Duration::from_millis(1)).await;
    release.send(()).expect("held");
    settle(Duration::from_millis(1)).await;
    assert_eq!(
        *fixture.downloads.handled.lock().expect("handled"),
        [range(1), range(2), range(3)]
    );
}

#[tokio::test(start_paused = true)]
async fn the_sender_of_a_command_receives_its_outcome() {
    let fixture = fixture(true);
    let started = fixture.controller.start(Command::StartAll);
    let failed = fixture.controller.start(Command::Clear);
    fixture.controller.on_create();
    fixture.controller.on_command(Some(Request::Queued));
    assert!(started.await.expect("answered").is_ok());
    assert!(matches!(
        failed.await.expect("answered"),
        Err(Error::InvalidInput)
    ));
}

#[tokio::test(start_paused = true)]
async fn a_command_runs_at_once_when_the_service_cannot_start() {
    let fixture = fixture(true);
    fixture.platform.refuses.store(true, Ordering::SeqCst);
    let started = fixture.controller.start(Command::StartAll);
    assert!(started.await.expect("answered").is_ok());
    assert_eq!(
        *fixture.downloads.handled.lock().expect("handled"),
        vec![Command::StartAll]
    );
}

#[tokio::test(start_paused = true)]
async fn the_service_stops_when_a_command_leaves_nothing_to_run() {
    let fixture = fixture(true);
    fixture.controller.on_create();
    fixture.platform.take();
    fixture.controller.on_command(Some(Request::StopAll));
    settle(Duration::from_millis(1)).await;
    assert_eq!(fixture.platform.take(), vec![Call::StopSelf]);
}

#[tokio::test(start_paused = true)]
async fn a_failed_command_is_logged_and_the_service_still_decides_to_stay() {
    let fixture = fixture(true);
    fixture.controller.on_create();
    fixture.platform.take();
    fixture.controller.on_command(Some(Request::Clear));
    settle(Duration::from_millis(1)).await;
    assert_eq!(
        *fixture.downloads.handled.lock().expect("handled"),
        vec![Command::Clear]
    );
    assert_eq!(fixture.platform.calls(), [] as [_; 0]);
}

#[tokio::test(start_paused = true)]
async fn a_clear_reaches_the_downloads_without_starting_the_service() {
    let fixture = fixture(true);
    fixture.controller.clear();
    settle(Duration::from_millis(1)).await;
    assert_eq!(
        *fixture.downloads.handled.lock().expect("handled"),
        vec![Command::Clear]
    );
    assert_eq!(fixture.platform.calls(), [] as [_; 0]);
}

#[tokio::test(start_paused = true)]
async fn a_restart_without_an_intent_stops_an_idle_service() {
    let fixture = fixture(true);
    fixture.controller.on_create();
    fixture.downloads.idle.store(true, Ordering::SeqCst);
    fixture.platform.take();
    fixture.controller.on_command(None);
    settle(Duration::from_millis(1)).await;
    assert_eq!(fixture.platform.take(), vec![Call::StopSelf]);
}

#[tokio::test(start_paused = true)]
async fn a_command_before_the_service_exists_is_dropped() {
    let fixture = fixture(true);
    fixture.controller.on_command(Some(Request::StopAll));
    settle(Duration::from_millis(1)).await;
    assert!(
        fixture
            .downloads
            .handled
            .lock()
            .expect("handled")
            .is_empty()
    );
}

#[tokio::test(start_paused = true)]
async fn events_become_paced_notifications() {
    let fixture = fixture(true);
    fixture.controller.on_create();
    fixture.platform.take();
    fixture.downloads.emit(Event::Fatal(Fatal::QuotaExceeded));
    settle(Duration::from_millis(1)).await;
    assert_eq!(fixture.platform.take(), vec![Call::Notify(Slot::Fatal)]);
    fixture.downloads.emit(Event::Fatal(Fatal::InsufficientGp));
    settle(Duration::from_millis(400)).await;
    assert_eq!(fixture.platform.calls(), [] as [_; 0]);
    settle(Duration::from_millis(700)).await;
    assert_eq!(fixture.platform.take(), vec![Call::Notify(Slot::Fatal)]);
}

#[tokio::test(start_paused = true)]
async fn destroying_the_service_posts_the_last_notification_and_releases_the_lock() {
    let fixture = fixture(true);
    fixture.controller.on_create();
    fixture.downloads.emit(Event::Fatal(Fatal::QuotaExceeded));
    settle(Duration::from_millis(1)).await;
    fixture.downloads.emit(Event::Fatal(Fatal::InsufficientGp));
    settle(Duration::from_millis(1)).await;
    fixture.platform.take();
    fixture.controller.on_destroy();
    assert_eq!(fixture.platform.take(), vec![Call::Notify(Slot::Fatal)]);
    fixture.controller.on_destroy();
    assert_eq!(fixture.platform.calls(), [] as [_; 0]);
}

#[tokio::test(start_paused = true)]
async fn creating_the_service_again_ends_the_previous_run() {
    let fixture = fixture(true);
    fixture.controller.on_create();
    fixture.platform.take();
    fixture.controller.on_create();
    assert_eq!(
        fixture.platform.take(),
        vec![
            Call::Channel("download"),
            Call::Foreground(Slot::Downloading),
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn the_controller_drives_its_platform() {
    let fixture = fixture(false);
    assert!(Arc::ptr_eq(
        fixture.controller.platform(),
        &fixture.platform
    ));
}
