use std::sync::{Arc, Mutex};
use std::time::Duration;

use ehviewer_domain::destination::{DrawerItem, Screen};
use ehviewer_effects::event::{Event, Sink, Ticket, channel};
use ehviewer_effects::port::{self, Effects};
use ehviewer_effects::recorder::Recorder;
use ehviewer_effects::request::Request;
use ehviewer_locks::Locked;
use ehviewer_screen_rules::shell::back::BackTarget;
use ehviewer_screen_rules::shell::intent::{Intent, Shared as Share, Uri};
use ehviewer_screen_rules::shell::{Action, Config, Effect, Error};
use ehviewer_screen_rules::testing::CONFIG;
use tokio::runtime::Handle;
use tokio::sync::oneshot;

use super::{
    Answer, Command, Context, EntryId, Factory, Model, Navigator, Saved, SavedEntry, SavedStack,
    Target,
};
use crate::env::Env;
use crate::root::SignInGate;
use crate::scope::{Scope, Slot};

struct Blank;

impl Model for Blank {
    fn saved(&self) -> Saved {
        Saved::Blank
    }

    fn pump(&mut self) -> Vec<Command> {
        Vec::new()
    }
}

struct Blanks;

impl Factory for Blanks {
    fn create(
        &self,
        _context: Context,
        _destination: &Target,
        _saved: Option<&Saved>,
    ) -> Box<dyn Model> {
        Box::new(Blank)
    }
}

struct Fake {
    effects: Arc<Recorder>,
    downloads: Arc<crate::testing::ScriptedDownloads>,
    configuration: Arc<crate::testing::ScriptedConfiguration>,
    searches: Arc<crate::testing::ScriptedSearches>,
    copied: Arc<Mutex<Option<String>>>,
}

impl Env for Fake {
    fn copy_notice(&self) -> Option<String> {
        self.copied.locked().clone()
    }

    fn handle(&self) -> Handle {
        Handle::current()
    }

    fn effects(&self) -> Arc<dyn Effects> {
        self.effects.clone()
    }

    fn account(&self) -> Arc<dyn crate::env::Account> {
        Arc::new(crate::testing::Scripted::default())
    }

    fn web_pages(&self) -> Option<Arc<dyn crate::env::WebPages>> {
        None
    }

    fn lists(&self) -> Arc<dyn crate::env::Lists> {
        Arc::new(crate::testing::ScriptedLists::default())
    }

    fn searches(&self) -> Arc<dyn crate::env::Searches> {
        self.searches.clone()
    }

    fn details(&self) -> Arc<dyn crate::env::Details> {
        Arc::new(crate::testing::ScriptedDetails::default())
    }

    fn comments(&self) -> Arc<dyn crate::env::Comments> {
        Arc::new(crate::testing::ScriptedComments::default())
    }

    fn transfers(&self) -> Arc<dyn crate::env::Transfers> {
        Arc::new(crate::testing::ScriptedTransfers::default())
    }

    fn readers(&self) -> Arc<dyn crate::env::Readers> {
        Arc::new(crate::testing::ScriptedReaders::default())
    }

    fn downloads(&self) -> Arc<dyn crate::env::Downloads> {
        self.downloads.clone()
    }

    fn favorites(&self) -> Arc<dyn crate::env::Favorites> {
        Arc::new(crate::testing::ScriptedFavorites::default())
    }

    fn histories(&self) -> Arc<dyn crate::env::Histories> {
        Arc::new(crate::testing::ScriptedHistories::default())
    }

    fn configuration(&self) -> Arc<dyn crate::env::Configuration> {
        self.configuration.clone()
    }

    fn versions(&self) -> Arc<dyn crate::env::Versions> {
        Arc::new(crate::testing::ScriptedVersions::default())
    }

    fn filters(&self) -> Arc<dyn crate::env::Filters> {
        Arc::new(crate::testing::ScriptedFilters::default())
    }

    fn libraries(&self) -> Arc<dyn crate::env::Libraries> {
        Arc::new(crate::testing::ScriptedLibraries::default())
    }
}

/// What a test steers in a [`Probe`] and reads back from it.
#[derive(Default)]
struct Shared {
    outbox: Vec<Command>,
    jobs: Vec<std::pin::Pin<Box<dyn Future<Output = u32> + Send>>>,
    answers: Vec<(u64, Answer)>,
    received: Vec<u32>,
    handles_back: bool,
    takes_back: bool,
    backs: u32,
    drawer_withdrawn: bool,
}

type Control = Arc<Mutex<Shared>>;

struct Probe {
    control: Control,
    scope: Scope<u32>,
    slot: Slot,
}

impl Model for Probe {
    fn saved(&self) -> Saved {
        Saved::Blank
    }

    fn pump(&mut self) -> Vec<Command> {
        let mut control = self.control.locked();
        for job in control.jobs.drain(..) {
            self.scope.spawn(&self.slot, job);
        }
        while let Some(message) = self.scope.try_next() {
            control.received.push(message);
        }
        std::mem::take(&mut control.outbox)
    }

    fn answered(&mut self, tag: u64, answer: Answer) {
        self.control.locked().answers.push((tag, answer));
    }

    fn drawer_wanted(&self) -> bool {
        !self.control.locked().drawer_withdrawn
    }

    fn handles_back(&self) -> bool {
        self.control.locked().handles_back
    }

    fn back(&mut self) -> bool {
        let mut control = self.control.locked();
        control.backs += 1;
        control.takes_back
    }
}

type Made = (EntryId, Target, Option<Saved>, Control);

#[derive(Clone, Default)]
struct Probes {
    made: Arc<Mutex<Vec<Made>>>,
}

impl Probes {
    fn control(&self, id: u64) -> Control {
        let made = self.made.lock().unwrap();
        made.iter()
            .find(|(made, ..)| made.number() == id)
            .map(|(.., control)| control.clone())
            .expect("a model for the entry")
    }

    fn count(&self) -> usize {
        self.made.lock().unwrap().len()
    }

    fn saved(&self, id: u64) -> Option<Saved> {
        let made = self.made.lock().unwrap();
        made.iter()
            .find(|(made, ..)| made.number() == id)
            .and_then(|(_, _, saved, _)| saved.clone())
    }
}

impl Factory for Probes {
    fn create(
        &self,
        context: Context,
        destination: &Target,
        saved: Option<&Saved>,
    ) -> Box<dyn Model> {
        let control = Control::default();
        self.made.lock().unwrap().push((
            context.id,
            destination.clone(),
            saved.cloned(),
            control.clone(),
        ));
        Box::new(Probe {
            control,
            scope: Scope::new(context.env.handle()),
            slot: Slot::default(),
        })
    }
}

struct Rig {
    configuration: Arc<crate::testing::ScriptedConfiguration>,
    downloads: Arc<crate::testing::ScriptedDownloads>,
    searches: Arc<crate::testing::ScriptedSearches>,
    copied: Arc<Mutex<Option<String>>>,
    navigator: Navigator,
    probes: Probes,
    recorder: Arc<Recorder>,
    sink: Sink,
}

fn rig_with(config: Config, restored: Option<SavedStack>) -> Result<Rig, Error> {
    let (sink, events) = channel();
    let recorder = Arc::new(Recorder::new(sink.clone()));
    let probes = Probes::default();
    let downloads = Arc::new(crate::testing::ScriptedDownloads::default());
    let configuration = Arc::new(crate::testing::ScriptedConfiguration::default());
    let searches = Arc::new(crate::testing::ScriptedSearches::default());
    let copied = Arc::<Mutex<Option<String>>>::default();
    let (navigator, _) = Navigator::start(
        Arc::new(Fake {
            effects: recorder.clone(),
            downloads: downloads.clone(),
            configuration: configuration.clone(),
            searches: searches.clone(),
            copied: copied.clone(),
        }),
        Box::new(probes.clone()),
        events,
        config,
        restored,
        Intent::Main,
    )?;
    Ok(Rig {
        configuration,
        downloads,
        searches,
        copied,
        navigator,
        probes,
        recorder,
        sink,
    })
}

fn rig() -> Rig {
    rig_with(CONFIG, None).unwrap()
}

fn screens(rig: &Rig) -> Vec<Screen> {
    rig.navigator
        .stack()
        .iter()
        .map(|entry| entry.destination().screen())
        .collect()
}

fn detail(gid: i64) -> Target {
    Target::GalleryDetail {
        gid,
        token: "0123456789".to_owned(),
        page: 0,
    }
}

#[tokio::test]
async fn a_fresh_launch_starts_where_the_shell_says() {
    let rig = rig();
    assert_eq!(screens(&rig), [Screen::HomePage]);
    assert_eq!(rig.navigator.shell().current(), Screen::HomePage);

    let sign_in = rig_with(
        Config {
            need_sign_in: true,
            ..CONFIG
        },
        None,
    )
    .unwrap();
    assert_eq!(screens(&sign_in), [Screen::SignIn]);

    let offline = rig_with(
        Config {
            has_network: false,
            ..CONFIG
        },
        None,
    )
    .unwrap();
    assert_eq!(screens(&offline), [Screen::Downloads]);

    let page = rig_with(
        Config {
            launch_page: 6,
            ..CONFIG
        },
        None,
    )
    .unwrap();
    assert_eq!(screens(&page), [Screen::Downloads]);

    let bad = rig_with(
        Config {
            launch_page: 8,
            ..CONFIG
        },
        None,
    );
    assert!(matches!(bad, Err(Error::LaunchPageOutOfRange(8))));
}

#[tokio::test]
async fn a_saved_stack_is_restored_with_what_its_models_kept() {
    let stack = SavedStack::new(vec![
        SavedEntry {
            id: None,
            destination: Target::Favourites,
            saved: Some(Saved::Blank),
        },
        SavedEntry {
            id: None,
            destination: detail(5),
            saved: None,
        },
    ]);
    let rig = rig_with(CONFIG, Some(stack.clone())).unwrap();
    assert_eq!(screens(&rig), [Screen::Favourites, Screen::GalleryDetail]);
    assert_eq!(rig.navigator.shell().current(), Screen::GalleryDetail);
    assert_eq!(rig.probes.saved(0), Some(Saved::Blank));
    assert_eq!(rig.probes.saved(1), None);
    assert_eq!(rig.navigator.save().entries[1].destination, detail(5));
}

#[tokio::test]
async fn a_stack_that_cannot_be_restored_falls_back_to_the_start() {
    let entry = SavedEntry {
        id: None,
        destination: Target::Settings,
        saved: None,
    };
    let old = SavedStack {
        version: SavedStack::VERSION + 1,
        entries: vec![entry],
    };
    let rig = rig_with(CONFIG, Some(old)).unwrap();
    assert_eq!(screens(&rig), [Screen::HomePage]);
    let empty = rig_with(CONFIG, Some(SavedStack::new(Vec::new()))).unwrap();
    assert_eq!(screens(&empty), [Screen::HomePage]);
}

#[tokio::test]
async fn saving_and_restoring_round_trips_the_stack() {
    let mut rig = rig();
    rig.navigator.navigate(Target::History, false);
    rig.navigator.navigate(detail(9), false);
    let saved = rig.navigator.save();
    assert!(saved.usable());
    let again = rig_with(CONFIG, Some(saved.clone())).unwrap();
    assert_eq!(again.navigator.save(), saved);
    assert_eq!(again.navigator.shell().current(), Screen::GalleryDetail);
}

#[tokio::test]
async fn navigation_pushes_replaces_and_pops() {
    let mut rig = rig();
    assert!(!rig.navigator.pop());
    rig.navigator.navigate(Target::History, false);
    rig.navigator.navigate(detail(1), false);
    assert_eq!(rig.navigator.shell().current(), Screen::GalleryDetail);
    assert_eq!(rig.probes.count(), 3);

    rig.navigator.navigate(detail(1), true);
    assert_eq!(rig.probes.count(), 3);
    rig.navigator.navigate(detail(2), true);
    assert_eq!(rig.probes.count(), 4);
    assert_eq!(screens(&rig).len(), 3);
    rig.navigator.navigate(detail(2), false);
    assert_eq!(screens(&rig).len(), 4);

    assert!(rig.navigator.pop());
    assert_eq!(rig.navigator.shell().current(), Screen::GalleryDetail);
    assert_eq!(screens(&rig).len(), 3);
    assert!(rig.navigator.pop());
    assert!(rig.navigator.pop());
    assert_eq!(screens(&rig), [Screen::HomePage]);
    assert_eq!(rig.navigator.shell().current(), Screen::HomePage);
}

#[tokio::test]
async fn the_shell_drives_the_stack() {
    let mut rig = rig();
    let rest = rig
        .navigator
        .dispatch(Action::ItemClicked(DrawerItem::Settings));
    assert_eq!(rest, [] as [_; 0]);
    assert_eq!(screens(&rig), [Screen::HomePage, Screen::Settings]);
    assert_eq!(rig.navigator.shell().current(), Screen::Settings);

    rig.navigator
        .dispatch(Action::NavDrawerSettled { open: true });
    assert_eq!(
        rig.navigator.shell().back_target(false, true),
        BackTarget::NavDrawer
    );
    let back = Action::BackPressed {
        screen_handles_back: false,
        can_pop: true,
    };
    rig.navigator.dispatch(back.clone());
    assert_eq!(
        rig.navigator.shell().back_target(false, true),
        BackTarget::BackStack
    );

    rig.navigator
        .dispatch(Action::SideSheetSettled { open: true });
    rig.navigator.dispatch(back.clone());
    assert_eq!(screens(&rig).len(), 2);
    assert_eq!(
        rig.navigator.shell().back_target(false, true),
        BackTarget::BackStack
    );

    rig.navigator.dispatch(back);
    assert_eq!(screens(&rig), [Screen::HomePage]);
    let rest = rig.navigator.dispatch(Action::BackPressed {
        screen_handles_back: false,
        can_pop: false,
    });
    assert_eq!(rest, [Effect::LetSystemHandleBack]);
}

#[tokio::test]
async fn urls_open_a_list_a_detail_or_a_page() {
    let mut rig = rig();
    rig.navigator.initialized();
    for url in [
        "https://e-hentai.org/?f_search=cat",
        "https://e-hentai.org/g/1/0123456789/",
        "https://exhentai.org/s/0123456789/1-3",
    ] {
        rig.navigator.deliver(Intent::View(Uri::Other {
            text: url.to_owned(),
        }));
    }
    assert_eq!(
        screens(&rig),
        [
            Screen::HomePage,
            Screen::GalleryList,
            Screen::GalleryDetail,
            Screen::Progress
        ]
    );
    assert_eq!(rig.navigator.root_view().url_prompt, None);
}

#[tokio::test]
async fn the_view_revision_moves_and_wakes_subscribers() {
    let mut rig = rig();
    let mut receiver = rig.navigator.subscribe();
    let before = rig.navigator.revision();
    rig.navigator.navigate(Target::History, false);
    receiver.changed().await.unwrap();
    assert!(rig.navigator.revision() > before);
}

#[tokio::test(start_paused = true)]
async fn a_platform_request_is_answered_now_or_later() {
    let mut rig = rig();
    let control = rig.probes.control(0);
    control.locked().outbox.push(Command::Platform {
        request: Request::ShareText("hello".to_owned()),
        tag: 1,
    });
    rig.navigator.pump();
    assert_eq!(control.locked().answers, [(1, Answer::Done)]);

    rig.recorder.fail_with(Some(port::Error::NoHandler));
    control.locked().outbox.push(Command::Platform {
        request: Request::OpenUrl("https://e-hentai.org/".to_owned()),
        tag: 2,
    });
    rig.navigator.pump();
    assert_eq!(
        control.locked().answers[1],
        (2, Answer::Failed(port::Error::NoHandler))
    );

    rig.recorder.fail_with(None);
    control.locked().outbox.push(Command::Platform {
        request: Request::PickDirectory,
        tag: 3,
    });
    rig.navigator.pump();
    assert_eq!(control.locked().answers.len(), 2);
    assert_eq!(rig.recorder.requests().len(), 3);
}

#[tokio::test(start_paused = true)]
async fn an_answer_reaches_only_the_screen_that_asked() {
    let mut rig = rig();
    rig.navigator.navigate(Target::History, false);
    let (bottom, top) = (rig.probes.control(0), rig.probes.control(1));
    bottom.locked().outbox.push(Command::Platform {
        request: Request::PickDirectory,
        tag: 7,
    });
    top.locked().outbox.push(Command::Platform {
        request: Request::PickDirectory,
        tag: 8,
    });
    rig.navigator.pump();
    let answered = ehviewer_effects::event::Event::Picked {
        ticket: ehviewer_effects::event::Ticket::new(0),
        uri: None,
    };
    rig.sink.send(answered.clone());
    rig.navigator.pump();
    assert_eq!(bottom.locked().answers, [(7, Answer::Event(answered))]);
    assert_eq!(top.locked().answers, [] as [_; 0]);

    assert!(rig.navigator.pop());
    rig.sink.send(ehviewer_effects::event::Event::Picked {
        ticket: ehviewer_effects::event::Ticket::new(1),
        uri: None,
    });
    rig.navigator.pump();
    assert_eq!(top.locked().answers, [] as [_; 0]);
}

#[tokio::test(start_paused = true)]
async fn a_model_navigates_and_pops_only_from_its_place() {
    let mut rig = rig();
    let home = rig.probes.control(0);
    home.locked().outbox.push(Command::Pop);
    rig.navigator.pump();
    assert_eq!(screens(&rig).len(), 1);

    home.locked().outbox.push(Command::Navigate {
        destination: detail(3),
        single_top: false,
    });
    rig.navigator.pump();
    assert_eq!(screens(&rig), [Screen::HomePage, Screen::GalleryDetail]);

    let top = rig.probes.control(1);
    home.locked().outbox.push(Command::Pop);
    top.locked().outbox.push(Command::Pop);
    rig.navigator.pump();
    assert_eq!(screens(&rig), [Screen::HomePage]);
}

#[tokio::test(start_paused = true)]
async fn a_model_gives_its_place_to_a_destination_only_from_the_top() {
    let mut rig = rig();
    rig.navigator.navigate(detail(1), false);
    let (home, top) = (rig.probes.control(0), rig.probes.control(1));
    home.locked().outbox.push(Command::Replace(detail(2)));
    rig.navigator.pump();
    assert_eq!(rig.navigator.stack()[1].destination(), &detail(1));

    top.locked().outbox.push(Command::Replace(detail(3)));
    rig.navigator.pump();
    assert_eq!(screens(&rig), [Screen::HomePage, Screen::GalleryDetail]);
    assert_eq!(rig.navigator.stack()[1].destination(), &detail(3));
}

#[tokio::test(start_paused = true)]
async fn a_command_of_an_entry_that_left_in_the_same_round_is_dropped() {
    let mut rig = rig();
    rig.navigator.navigate(detail(1), false);
    let (home, top) = (rig.probes.control(0), rig.probes.control(1));
    home.locked().outbox.push(Command::Navigate {
        destination: detail(2),
        single_top: true,
    });
    top.locked().outbox.push(Command::Platform {
        request: Request::PickDirectory,
        tag: 1,
    });
    rig.navigator.pump();
    assert_eq!(rig.recorder.requests(), [] as [_; 0]);
    assert_eq!(screens(&rig).len(), 2);
}

#[tokio::test(start_paused = true)]
async fn work_ends_with_the_entry_and_a_stale_result_never_arrives() {
    let mut rig = rig();
    rig.navigator.navigate(detail(1), false);
    let control = rig.probes.control(1);
    let (first_open, first) = oneshot::channel::<()>();
    let (second_open, second) = oneshot::channel::<()>();
    let (hold, gate) = oneshot::channel::<()>();
    {
        let mut control = control.locked();
        control.jobs.push(Box::pin(async move {
            first.await.unwrap();
            1
        }));
    }
    rig.navigator.pump();
    {
        let mut control = control.locked();
        control.jobs.push(Box::pin(async move {
            second.await.unwrap();
            2
        }));
    }
    rig.navigator.pump();
    let _ = first_open.send(());
    second_open.send(()).unwrap();
    tokio::time::sleep(Duration::from_secs(1)).await;
    rig.navigator.pump();
    assert_eq!(control.locked().received, [2]);

    control.locked().jobs.push(Box::pin(async move {
        let _ = gate.await;
        3
    }));
    rig.navigator.pump();
    tokio::task::yield_now().await;
    assert!(rig.navigator.pop());
    drop(control);
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert!(hold.is_closed());
}

#[tokio::test(start_paused = true)]
async fn the_blank_factory_builds_screens_without_state() {
    let (sink, events) = channel();
    let recorder = Arc::new(Recorder::new(sink));
    let (mut navigator, setup) = Navigator::start(
        Arc::new(Fake {
            effects: recorder,
            downloads: Arc::default(),
            configuration: Arc::default(),
            searches: Arc::default(),
            copied: Arc::default(),
        }),
        Box::new(Blanks),
        events,
        CONFIG,
        None,
        Intent::Main,
    )
    .unwrap();
    assert_ne!(setup, [] as [_; 0]);
    navigator.navigate(Target::Settings, false);
    navigator.pump();
    let saved = navigator.save();
    assert_eq!(saved.entries.len(), 2);
    assert!(
        saved
            .entries
            .iter()
            .all(|entry| entry.saved == Some(Saved::Blank))
    );

    let mut blank = Blank;
    blank.answered(0, Answer::Done);
    assert_eq!(blank.pump(), [] as [_; 0]);
}

#[tokio::test]
async fn a_typed_model_is_reachable_by_its_entry() {
    let mut rig = rig();
    let id = rig.navigator.stack()[0].id();
    assert!(rig.navigator.model::<Probe>(id).is_some());
    assert!(rig.navigator.model_mut::<Probe>(id).is_some());
    assert!(rig.navigator.model::<Blank>(id).is_none());
    assert!(rig.navigator.model_mut::<Blank>(id).is_none());
    assert!(rig.navigator.entry_model_mut(id).is_some());
    let gone = EntryId::new(99);
    assert!(rig.navigator.model::<Probe>(gone).is_none());
    assert!(rig.navigator.model_mut::<Probe>(gone).is_none());
    assert!(rig.navigator.entry_model_mut(gone).is_none());
}

fn click(rig: &mut Rig, item: DrawerItem) {
    rig.navigator.select(item);
    rig.navigator.pump();
}

#[tokio::test]
async fn signing_in_replaces_the_gated_stack_with_the_start_destination() {
    let gated = Config {
        need_sign_in: true,
        launch_page: 2,
        ..CONFIG
    };
    let mut rig = rig_with(gated, None).unwrap();
    assert_eq!(rig.navigator.root.gate(), SignInGate::Closed);
    rig.navigator.navigate(Target::WebViewSignIn, false);
    rig.probes
        .control(0)
        .locked()
        .outbox
        .push(Command::SignedIn);
    rig.navigator.pump();
    assert_eq!(screens(&rig), [Screen::Whatshot]);
    assert_eq!(rig.navigator.shell().current(), Screen::Whatshot);
    assert_eq!(rig.navigator.root.gate(), SignInGate::Open);
    assert_eq!(rig.probes.count(), 3);

    rig.probes
        .control(2)
        .locked()
        .outbox
        .push(Command::SignedIn);
    rig.navigator.pump();
    assert_eq!(rig.probes.count(), 3);
}

#[tokio::test]
async fn signing_in_on_a_pushed_webview_returns_to_the_screen_below() {
    let mut rig = rig();
    rig.navigator.navigate(Target::SignIn, false);
    rig.navigator.navigate(Target::WebViewSignIn, false);
    assert_eq!(
        screens(&rig),
        [Screen::HomePage, Screen::SignIn, Screen::WebViewSignIn]
    );

    rig.probes
        .control(2)
        .locked()
        .outbox
        .push(Command::SignedIn);
    rig.navigator.pump();

    assert_eq!(screens(&rig), [Screen::HomePage]);
    assert_eq!(rig.navigator.root.gate(), SignInGate::Open);
}

#[tokio::test]
async fn signing_in_on_a_pushed_sign_in_screen_returns_to_the_screen_below() {
    let mut rig = rig();
    rig.navigator.navigate(Target::SignIn, false);
    assert_eq!(screens(&rig), [Screen::HomePage, Screen::SignIn]);

    rig.probes
        .control(1)
        .locked()
        .outbox
        .push(Command::SignedIn);
    rig.navigator.pump();

    assert_eq!(screens(&rig), [Screen::HomePage]);
    assert_eq!(rig.navigator.root.gate(), SignInGate::Open);
}

#[tokio::test]
async fn a_launch_page_outside_the_drawer_keeps_the_gate_closed() {
    let gated = Config {
        need_sign_in: true,
        launch_page: 9,
        ..CONFIG
    };
    let mut rig = rig_with(gated, None).unwrap();
    rig.probes
        .control(0)
        .locked()
        .outbox
        .push(Command::SignedIn);
    rig.navigator.pump();
    assert_eq!(screens(&rig), [Screen::SignIn]);
    assert_eq!(rig.navigator.root.gate(), SignInGate::Closed);
}

#[tokio::test]
async fn the_drawer_follows_the_screen_on_top() {
    let mut rig = rig_with(
        Config {
            launch_page: 7,
            ..CONFIG
        },
        None,
    )
    .unwrap();
    assert!(!rig.navigator.root_view().drawer.gestures);
    rig.navigator.navigate(Target::History, false);
    assert!(rig.navigator.root_view().drawer.gestures);
    rig.navigator.navigate(detail(1), false);
    assert!(!rig.navigator.root_view().drawer.gestures);
    assert!(rig.navigator.pop());
    assert!(rig.navigator.root_view().drawer.gestures);
    assert!(rig.navigator.pop());
    assert!(!rig.navigator.root_view().drawer.gestures);
}

#[tokio::test]
async fn the_drawer_gestures_are_disabled_while_reading() {
    let mut rig = rig();
    assert!(rig.navigator.root_view().drawer.gestures);
    rig.navigator.navigate(
        Target::Reader {
            gid: 1,
            token: "0123456789".to_owned(),
            page: 0,
        },
        false,
    );
    rig.navigator.pump();
    assert!(!rig.navigator.root_view().drawer.gestures);
    assert!(rig.navigator.pop());
    rig.navigator.pump();
    assert!(rig.navigator.root_view().drawer.gestures);
}

#[tokio::test]
async fn an_open_side_sheet_holds_the_drawer_gestures() {
    let mut rig = rig_with(
        Config {
            launch_page: 7,
            ..CONFIG
        },
        None,
    )
    .unwrap();
    rig.navigator.navigate(Target::History, false);
    rig.navigator.side_sheet_settled(true);
    assert!(!rig.navigator.root_view().drawer.gestures);
    rig.navigator.side_sheet_settled(false);
    assert!(rig.navigator.root_view().drawer.gestures);
}

#[tokio::test]
async fn a_screen_can_withdraw_from_the_drawer_and_take_it_back() {
    let mut rig = rig_with(
        Config {
            launch_page: 7,
            ..CONFIG
        },
        None,
    )
    .unwrap();
    rig.navigator.navigate(Target::History, false);
    let id = rig.probes.count() as u64 - 1;
    assert!(rig.navigator.root_view().drawer.gestures);
    rig.probes.control(id).locked().drawer_withdrawn = true;
    rig.navigator.pump();
    assert!(!rig.navigator.root_view().drawer.gestures);
    rig.probes.control(id).locked().drawer_withdrawn = false;
    rig.navigator.pump();
    assert!(rig.navigator.root_view().drawer.gestures);
    rig.probes.control(id).locked().drawer_withdrawn = true;
    rig.navigator.pump();
    assert!(rig.navigator.pop());
    assert!(!rig.navigator.root_view().drawer.gestures);
}

#[tokio::test]
async fn a_click_opens_the_destination_and_closes_the_drawer() {
    let mut rig = rig();
    rig.navigator.drawer_settled(true);
    let view = rig.navigator.root_view();
    assert!(view.drawer.open);
    assert!(view.back_enabled);
    click(&mut rig, DrawerItem::Settings);
    assert_eq!(screens(&rig), [Screen::HomePage, Screen::Settings]);
    let view = rig.navigator.root_view();
    assert!(!view.drawer.open);
    let selected: Vec<_> = view
        .drawer
        .items
        .iter()
        .filter(|entry| entry.selected)
        .map(|entry| entry.item)
        .collect();
    assert_eq!(selected, [DrawerItem::Settings]);
}

#[tokio::test]
async fn back_closes_the_drawer_then_pops_then_leaves_to_the_system() {
    let mut rig = rig();
    assert!(!rig.navigator.root_view().back_enabled);
    click(&mut rig, DrawerItem::Settings);
    rig.navigator.drawer_settled(true);
    assert!(rig.navigator.back());
    assert!(!rig.navigator.root_view().drawer.open);
    assert_eq!(screens(&rig).len(), 2);
    assert!(rig.navigator.back());
    assert_eq!(screens(&rig), [Screen::HomePage]);
    assert!(!rig.navigator.back());
}

#[tokio::test]
async fn a_screen_with_a_step_of_its_own_takes_back_first() {
    let mut rig = rig();
    click(&mut rig, DrawerItem::Settings);
    let top = rig.probes.control(1);
    top.locked().handles_back = true;
    top.locked().takes_back = true;
    assert!(rig.navigator.root_view().back_enabled);
    assert!(rig.navigator.back());
    assert_eq!((top.locked().backs, screens(&rig).len()), (1, 2));

    top.locked().takes_back = false;
    assert!(rig.navigator.back());
    assert_eq!((top.locked().backs, screens(&rig).len()), (2, 1));
}

#[tokio::test]
async fn intents_wait_for_the_content_then_navigate() {
    let mut rig = rig();
    rig.navigator.deliver(Intent::StartDownloadScene {
        clear_download_service: false,
    });
    assert_eq!(screens(&rig), [Screen::HomePage]);
    rig.navigator.initialized();
    assert_eq!(screens(&rig), [Screen::HomePage, Screen::Downloads]);
    rig.navigator.deliver(Intent::Send(Share::Text(
        "https://e-hentai.org/g/1/0123456789/".to_owned(),
    )));
    assert_eq!(rig.navigator.shell().current(), Screen::GalleryDetail);
}

#[tokio::test]
async fn the_ended_downloads_notification_clears_its_count_as_it_opens_the_downloads() {
    let mut rig = rig();
    rig.navigator.initialized();
    rig.navigator.deliver(Intent::StartDownloadScene {
        clear_download_service: false,
    });
    assert_eq!(rig.downloads.calls(), [] as [_; 0]);
    rig.navigator.pop();
    rig.navigator.deliver(Intent::StartDownloadScene {
        clear_download_service: true,
    });
    assert_eq!(screens(&rig), [Screen::HomePage, Screen::Downloads]);
    assert_eq!(
        rig.downloads.calls(),
        [crate::testing::DownloadCall::ForgetEnded]
    );
}

#[tokio::test]
async fn a_link_nobody_reads_is_offered_as_text_to_edit() {
    let mut rig = rig();
    rig.navigator.initialized();
    let other = |text: &str| {
        Intent::View(Uri::Other {
            text: text.to_owned(),
        })
    };
    rig.navigator.deliver(other("nonsense"));
    assert_eq!(
        rig.navigator.root_view().url_prompt.as_deref(),
        Some("nonsense")
    );
    rig.navigator.confirm_url_text("edited".to_owned());
    assert_eq!(rig.navigator.root_view().url_prompt, None);
    assert_eq!(
        rig.recorder.requests(),
        [Request::CopyText {
            text: "edited".to_owned(),
            sensitive: false
        }]
    );

    rig.navigator.deliver(other("again"));
    assert!(rig.navigator.root_view().url_prompt.is_some());
    rig.navigator.dismiss_dialog();
    assert_eq!(rig.navigator.root_view().url_prompt, None);
    rig.recorder.fail_with(Some(port::Error::NoHandler));
    rig.navigator.deliver(other("later"));
    rig.navigator.deliver(Intent::Main);
    assert_eq!(rig.navigator.root_view().url_prompt, None);

    rig.navigator.attached();
    rig.navigator.deliver(other("next"));
    assert_eq!(
        rig.navigator.root_view().url_prompt.as_deref(),
        Some("next")
    );
    rig.navigator.attached();
    assert_eq!(rig.navigator.root_view().url_prompt, None);
}

#[tokio::test(start_paused = true)]
async fn a_copy_is_announced_where_the_system_does_not() {
    let mut rig = rig();
    rig.navigator.initialized();
    let copy = |rig: &mut Rig| {
        rig.probes
            .control(0)
            .locked()
            .outbox
            .push(Command::Platform {
                request: Request::CopyText {
                    text: "magnet".to_owned(),
                    sensitive: false,
                },
                tag: 1,
            });
        rig.navigator.pump();
    };
    let shown = |rig: &mut Rig| {
        let toast = rig.navigator.root_view().toast;
        if let Some(toast) = &toast {
            rig.navigator.toast_shown(toast.id);
        }
        toast.map(|toast| toast.text)
    };

    copy(&mut rig);
    assert_eq!(shown(&mut rig), None);

    *rig.copied.locked() = Some("Copied".to_owned());
    copy(&mut rig);
    assert_eq!(shown(&mut rig).as_deref(), Some("Copied"));

    // The text the URL prompt puts on the clipboard is a copy too.
    rig.navigator.deliver(Intent::View(Uri::Other {
        text: "nonsense".to_owned(),
    }));
    rig.navigator.confirm_url_text("edited".to_owned());
    assert_eq!(shown(&mut rig).as_deref(), Some("Copied"));

    // A clipboard that refuses the text has nothing to announce.
    rig.recorder.fail_with(Some(port::Error::Failed));
    copy(&mut rig);
    assert_eq!(shown(&mut rig), None);
}

#[tokio::test(start_paused = true)]
async fn a_startup_dialog_replaces_the_url_prompt() {
    let mut rig = rig();
    rig.configuration.offer_release();
    rig.navigator.initialized();
    rig.navigator.deliver(Intent::View(Uri::Other {
        text: "nonsense".to_owned(),
    }));
    assert!(rig.navigator.root_view().url_prompt.is_some());
    // The download location check, then the update check, answer.
    for _ in 0..2 {
        tokio::task::yield_now().await;
        rig.navigator.pump();
    }
    let view = rig.navigator.root_view();
    assert!(matches!(
        view.dialog,
        Some(crate::root::Dialog::NewVersion(_))
    ));
    assert_eq!(view.url_prompt, None);
}

#[tokio::test(start_paused = true)]
async fn the_lock_covers_the_composed_application_until_the_user_authenticates() {
    let mut rig = rig();
    rig.recorder.set_authentication_supported(true);
    assert!(!rig.navigator.locked());
    rig.configuration
        .put_flag(ehviewer_domain::settings::catalog::SECURITY, true);
    rig.navigator.paused();
    tokio::time::advance(Duration::from_secs(1)).await;
    rig.navigator.resumed();
    assert!(!rig.navigator.locked());
    rig.navigator.initialized();
    assert!(rig.navigator.locked());

    let asked = |rig: &Rig| {
        rig.recorder
            .requests()
            .into_iter()
            .filter(|request| {
                matches!(
                    request,
                    Request::Authenticate { .. } | Request::MoveTaskToBack
                )
            })
            .collect::<Vec<_>>()
    };
    let prompt = Request::Authenticate {
        title: "Unlock".to_owned(),
    };
    rig.navigator.lock_focused("Unlock".to_owned());
    rig.navigator.pump();
    assert_eq!(asked(&rig), std::slice::from_ref(&prompt));
    rig.sink.send(Event::Authenticated {
        ticket: Ticket::new(0),
        succeeded: false,
    });
    rig.navigator.pump();
    assert!(rig.navigator.locked());
    assert_eq!(asked(&rig), [prompt.clone(), Request::MoveTaskToBack]);

    rig.navigator.lock_focused("Unlock".to_owned());
    rig.navigator.pump();
    rig.sink.send(Event::Authenticated {
        ticket: Ticket::new(1),
        succeeded: true,
    });
    rig.navigator.pump();
    assert!(!rig.navigator.locked());
    rig.navigator.lock_focused("Unlock".to_owned());
    rig.navigator.pump();
    assert_eq!(
        asked(&rig),
        [prompt.clone(), Request::MoveTaskToBack, prompt]
    );
}

#[tokio::test(start_paused = true)]
async fn the_lock_follows_what_the_device_can_authenticate_at_each_resume() {
    let mut rig = rig();
    rig.configuration
        .put_flag(ehviewer_domain::settings::catalog::SECURITY, true);
    rig.navigator.initialized();
    let away_and_back = async |rig: &mut Rig| {
        rig.navigator.paused();
        tokio::time::advance(Duration::from_secs(1)).await;
        rig.navigator.resumed();
        rig.navigator.lock_focused("Unlock".to_owned());
        rig.navigator.pump();
    };
    away_and_back(&mut rig).await;
    assert!(!rig.navigator.locked());

    // A screen lock added later locks the application.
    rig.recorder.set_authentication_supported(true);
    away_and_back(&mut rig).await;
    assert!(rig.navigator.locked());

    // One removed later opens it, and a late answer of its prompt does
    // nothing.
    rig.recorder.set_authentication_supported(false);
    away_and_back(&mut rig).await;
    assert!(!rig.navigator.locked());
    rig.sink.send(Event::Authenticated {
        ticket: Ticket::new(0),
        succeeded: false,
    });
    rig.navigator.pump();
    assert!(!rig.recorder.requests().contains(&Request::MoveTaskToBack));
}

#[tokio::test(start_paused = true)]
async fn a_device_that_cannot_authenticate_has_no_lock() {
    let mut rig = rig();
    rig.configuration
        .put_flag(ehviewer_domain::settings::catalog::SECURITY, true);
    rig.navigator.initialized();
    rig.navigator.paused();
    tokio::time::advance(Duration::from_secs(1)).await;
    rig.navigator.resumed();
    assert!(!rig.navigator.locked());
    rig.navigator.lock_focused("Unlock".to_owned());
    rig.navigator.pump();
    assert!(
        !rig.recorder
            .requests()
            .iter()
            .any(|request| matches!(request, Request::Authenticate { .. }))
    );
}

#[tokio::test]
async fn each_entry_counts_its_own_changes() {
    let mut rig = rig();
    rig.navigator.navigate(Target::History, false);
    let before = rig.navigator.entry_revisions();
    rig.navigator.pump();
    assert_eq!(rig.navigator.entry_revisions(), before);
    assert_eq!(before.len(), 2);
    assert!(rig.navigator.revision() > 0);
}

#[test]
fn a_blank_model_has_no_step_back_of_its_own() {
    let mut blank = Blank;
    assert!(!blank.handles_back());
    assert!(!blank.back());
}

#[tokio::test(start_paused = true)]
async fn changed_tag_translations_have_every_screen_read_again() {
    let mut rig = rig();
    click(&mut rig, DrawerItem::Favourites);
    let screens_before = screens(&rig);
    let revision = rig.navigator.revision();
    rig.navigator.translations_changed();
    assert_eq!(
        rig.navigator.revision(),
        revision + screens_before.len() as u64
    );
    assert_eq!(screens(&rig), screens_before);
}

/// A row with every optional field filled.
fn full_row() -> ehviewer_domain::contracts::GalleryItemSummary {
    ehviewer_domain::contracts::GalleryItemSummary {
        title_japanese: Some("題".to_owned()),
        uploader: Some("uploader".to_owned()),
        disowned: true,
        rating: -1.0,
        rated: true,
        tags: vec!["female:cat".to_owned()],
        language: Some("EN".to_owned()),
        favorite_slot: 3,
        favorite_name: Some("Favorites 3".to_owned()),
        favorite_note: Some("note".to_owned()),
        ..crate::testing::gallery(5)
    }
}

#[test]
fn every_saved_state_survives_its_text() {
    use ehviewer_domain::catalog_state::Navigation;
    use ehviewer_domain::download::DownloadState;
    use ehviewer_i18n::Str;
    use ehviewer_screen_rules::favorites::Category;
    use ehviewer_screen_rules::history::{Action as HistoryAction, State as HistoryState};
    use ehviewer_screen_rules::progress::State as ProgressState;
    use ehviewer_signin::state::LoginParts;

    use crate::downloads::FilterState;
    use crate::env::{Failure, FilterMode};
    use crate::favorites::FavoritesSaved;
    use crate::gallery_list::ListSaved;
    use crate::navigator::Query;

    let mut history = HistoryState::new();
    history.update(HistoryAction::SearchApplied("cat".to_owned()));
    let states = [
        Saved::Blank,
        Saved::SignIn(LoginParts {
            show_username_error: true,
            show_password_error: false,
            password_hidden: true,
            progress_indicator_visible: true,
            last_job_id: 2,
        }),
        Saved::GalleryList(ListSaved {
            query: Query {
                mode: 1,
                previous: None,
                next: Some("n".to_owned()),
                seek: Some("2024-01-01".to_owned()),
                range: 3,
                category: 8,
                keyword: Some("artist:a".to_owned()),
                image_hash: Some("hash".to_owned()),
                language: 2,
                advanced_search: 5,
                minimum_rating: 4,
                page_from: 10,
                page_to: 99,
            },
            search_text: "artist:a".to_owned(),
        }),
        Saved::ImageSearch(Some("content://picked".to_owned())),
        Saved::GalleryDetail {
            error: Some(Failure::keyed(Str::ErrorTimeout)),
            row: None,
        },
        Saved::GalleryDetail {
            error: Some(Failure::new("gone")),
            row: Some(Box::new(full_row())),
        },
        Saved::GalleryComments { commenting: true },
        Saved::Progress {
            state: ProgressState::new(7, "token", 3),
            failure: Some(Failure::keyed(Str::ErrorTimeout)),
        },
        Saved::Reader {
            gallery_id: Some(9),
            page: 12,
        },
        Saved::Reader {
            gallery_id: None,
            page: 0,
        },
        Saved::Downloads(FilterState {
            mode: FilterMode::Custom,
            label: None,
            state: Some(DownloadState::Failed),
            keyword: "k".to_owned(),
        }),
        Saved::Favorites(FavoritesSaved {
            category: Category::Cloud(3),
            keyword: Some("f".to_owned()),
            navigation: Navigation {
                previous: None,
                next: Some("n".to_owned()),
                seek: None,
                range: 2,
            },
            search_text: "f".to_owned(),
        }),
        Saved::History(history),
    ];
    for state in states {
        assert_eq!(Saved::decode(&state.encode()), Some(state));
    }
    assert_eq!(Saved::decode(""), None);
    assert_eq!(Saved::decode(r#"{"Reader":{}}"#), None);
    assert_eq!(
        Saved::decode(
            r#"{"GalleryDetail":{"error":{"key":"no_such_key","message":""},"row":null}}"#
        ),
        None
    );
}

#[tokio::test(start_paused = true)]
async fn host_effects_sync_settings_dialogs_toasts_and_updates_work_end_to_end() {
    use ehviewer_domain::settings::catalog;
    use ehviewer_screen_rules::shell::snackbar::Snackbar;

    let mut rig = rig_with(
        Config {
            app_link_verify_tip_shown: false,
            metered_warning: true,
            ..CONFIG
        },
        None,
    )
    .unwrap();
    rig.recorder.set_app_links_unverified(Some(true));
    rig.recorder.set_metered(true);
    rig.recorder
        .set_clipboard_url(Some("https://e-hentai.org/g/1/0123456789/"));
    rig.configuration.offer_release();
    rig.configuration
        .put_flag(catalog::BACKUP_BEFORE_UPDATE, true);
    rig.configuration
        .put_flag(catalog::METERED_NETWORK_WARNING, true);
    rig.configuration.put_flag(catalog::ENABLED_SECURITY, false);

    rig.navigator.initialized();
    tokio::task::yield_now().await;
    rig.navigator.pump();

    // The app-link dialog comes before the new-version one.
    assert!(matches!(
        rig.navigator.root_view().dialog,
        Some(crate::root::Dialog::AppLinks { .. })
    ));
    rig.navigator.check_app_link_box(true);
    rig.navigator.confirm_dialog();
    tokio::task::yield_now().await;
    rig.navigator.pump();
    assert!(matches!(
        rig.navigator.root_view().dialog,
        Some(crate::root::Dialog::NewVersion(_))
    ));
    rig.navigator.confirm_dialog();
    tokio::task::yield_now().await;
    rig.navigator.pump();
    rig.configuration.fail("backup");
    rig.configuration.offer_release();
    rig.navigator.run(vec![Effect::InstallNewVersion]);
    tokio::task::yield_now().await;
    rig.navigator.pump();
    rig.configuration.fail("download");
    rig.configuration.offer_release();
    rig.navigator.run(vec![Effect::InstallNewVersion]);
    tokio::task::yield_now().await;
    rig.navigator.pump();
    rig.configuration.fail("install");
    rig.configuration.offer_release();
    rig.navigator.run(vec![Effect::InstallNewVersion]);
    tokio::task::yield_now().await;
    rig.navigator.pump();
    let bogus_snackbar =
        Snackbar::plain(ehviewer_screen_rules::shell::snackbar::Message::MeteredNetwork);
    assert!(rig.navigator.host.failure_of(&bogus_snackbar).is_none());
    let uf_snackbar = Snackbar::plain(
        ehviewer_screen_rules::shell::snackbar::Message::UpdateFailed("x".to_owned()),
    );
    assert!(rig.navigator.host.failure_of(&uf_snackbar).is_none());

    rig.navigator.tip("toast-msg".to_owned(), true);
    let toast = rig.navigator.root_view().toast.expect("toast");
    rig.navigator.toast_shown(toast.id + 1);
    rig.navigator.toast_shown(toast.id);
    assert!(rig.navigator.root_view().toast.is_none());
    rig.navigator.tip("bar-msg".to_owned(), false);
    let bar_serial = rig.navigator.root_view().snackbar.expect("snackbar").serial;
    rig.navigator.snackbar_finished(bar_serial, true);
}

#[tokio::test(start_paused = true)]
async fn a_failed_update_check_shows_with_its_failure() {
    use ehviewer_screen_rules::shell::snackbar::Message;

    let mut rig = rig();
    rig.configuration.fail("check");
    rig.navigator.initialized();
    // The download location is checked before the update.
    for _ in 0..3 {
        rig.navigator.pump();
        tokio::task::yield_now().await;
    }
    rig.navigator.pump();

    let mut failed = Vec::new();
    while let Some(shown) = rig.navigator.root_view().snackbar {
        if let Message::UpdateFailed(text) = shown.snackbar.message {
            failed.push((text, shown.failure.map(|failure| failure.to_string())));
        }
        rig.navigator.snackbar_finished(shown.serial, false);
    }
    let [(text, failure)] = failed.as_slice() else {
        panic!("one failed update check: {failed:?}");
    };
    assert_eq!(failure.as_ref(), Some(text));
}

#[tokio::test(start_paused = true)]
async fn each_toast_has_its_own_number() {
    let mut rig = rig();
    rig.navigator.tip("a".to_owned(), true);
    let first = rig.navigator.root_view().toast.expect("toast").id;
    rig.navigator.toast_shown(first);
    rig.navigator.tip("b".to_owned(), true);
    assert_ne!(rig.navigator.root_view().toast.expect("toast").id, first);
}

#[tokio::test(start_paused = true)]
async fn host_effects_intents_clipboard_and_error_paths_work() {
    use ehviewer_domain::settings::catalog;

    let mut rig = rig_with(
        Config {
            metered_warning: true,
            ..CONFIG
        },
        None,
    )
    .unwrap();
    rig.recorder.set_metered(true);
    rig.recorder
        .set_clipboard_url(Some("https://e-hentai.org/g/1/0123456789/"));
    rig.configuration
        .put_flag(catalog::METERED_NETWORK_WARNING, true);
    rig.configuration.put_flag(catalog::ENABLED_SECURITY, false);
    rig.navigator.initialized();

    rig.navigator.deliver(Intent::View(Uri::Other {
        text: "nonsense".to_owned(),
    }));
    assert!(rig.navigator.root_view().url_prompt.is_some());
    rig.navigator
        .confirm_url_text("https://e-hentai.org/".to_owned());
    let img_ok = rig.searches.hashes.expect();
    rig.navigator
        .deliver(Intent::Send(Share::Image("content://img".to_owned())));
    img_ok.send(Ok("abcdef".to_owned())).unwrap();
    tokio::task::yield_now().await;
    rig.navigator.pump();
    let img_err = rig.searches.hashes.expect();
    rig.navigator
        .deliver(Intent::Send(Share::Image("content://bad".to_owned())));
    img_err.send(Err(crate::env::Failure::new("bad"))).unwrap();
    tokio::task::yield_now().await;
    rig.navigator.pump();
    rig.navigator.deliver(Intent::StartDownloadScene {
        clear_download_service: true,
    });

    rig.navigator.run(vec![
        Effect::ScheduleClipboardRead { delay_ms: 10 },
        Effect::CancelClipboardRead,
        Effect::ScheduleClipboardRead { delay_ms: 10 },
        Effect::ObserveSecureScreen,
        Effect::OpenApplicationDetails,
        Effect::OpenInternetPanel,
        Effect::SetSecureScreen(true),
        Effect::CopyToClipboard("clip".to_owned()),
        Effect::StoreClipboardHash(42),
        Effect::StoreAppLinkVerifyTip,
    ]);
    tokio::task::yield_now().await;
    tokio::time::advance(Duration::from_millis(200)).await;
    tokio::task::yield_now().await;
    rig.navigator.pump();
    rig.configuration
        .put_flag(catalog::METERED_NETWORK_WARNING, false);
    rig.configuration.put_flag(catalog::ENABLED_SECURITY, true);
    tokio::time::advance(Duration::from_millis(200)).await;
    rig.navigator.resumed();
    rig.navigator.pump();
    rig.navigator.paused();

    rig.configuration.fail("set");
    rig.recorder.fail_with(Some(port::Error::Failed));
    let mut no_offer = self::rig();
    no_offer.navigator.run(vec![Effect::InstallNewVersion]);
    assert!(rig.navigator.run(vec![
        Effect::LetSystemHandleBack,
        Effect::StoreAppLinkVerifyTip,
        Effect::StoreClipboardHash(7),
        Effect::OpenApplicationDetails,
    ]));
    rig.navigator.cancel_dialog();
    assert!(!rig.navigator.answer(EntryId::new(999_999), 1, Answer::Done));

    no_offer.navigator.initialized();
    no_offer
        .navigator
        .act(Action::DownloadLocationChecked { valid: false });
    assert_eq!(
        no_offer.navigator.root_view().dialog,
        Some(crate::root::Dialog::DownloadLocation)
    );
    let _ = no_offer.navigator.back();
}

#[tokio::test(start_paused = true)]
async fn an_attached_activity_gets_the_secure_screen_again() {
    use ehviewer_domain::settings::catalog;

    let mut rig = rig();
    rig.configuration.put_flag(catalog::ENABLED_SECURITY, true);
    rig.navigator.initialized();
    rig.navigator.pump();
    let before = rig.recorder.requests().len();
    rig.navigator.attached();
    rig.navigator.pump();
    assert_eq!(
        rig.recorder.requests()[before..],
        [Request::SetSecureScreen(true)]
    );
}

#[tokio::test]
async fn restored_entries_keep_their_identities_and_new_ones_get_none_of_them() {
    let mut rig = rig();
    rig.navigator.navigate(Target::History, false);
    rig.navigator.navigate(detail(1), false);
    rig.navigator.pop();
    rig.navigator.navigate(detail(2), false);
    let ids = |rig: &Rig| -> Vec<u64> {
        let stack = rig.navigator.stack();
        stack.iter().map(|entry| entry.id().number()).collect()
    };
    assert_eq!(ids(&rig), [0, 1, 3]);
    let mut again = rig_with(CONFIG, Some(rig.navigator.save())).unwrap();
    assert_eq!(ids(&again), [0, 1, 3]);
    again.navigator.navigate(detail(3), false);
    assert_eq!(ids(&again), [0, 1, 3, 4]);
}

#[tokio::test]
async fn an_entry_saved_without_an_identity_of_its_own_gets_a_new_one() {
    let entry = |id: Option<u64>| SavedEntry {
        id: id.map(EntryId::new),
        destination: Target::Settings,
        saved: None,
    };
    let stack = SavedStack::new(vec![entry(None), entry(Some(7)), entry(Some(7))]);
    let rig = rig_with(CONFIG, Some(stack)).unwrap();
    let ids: Vec<u64> = rig
        .navigator
        .stack()
        .iter()
        .map(|entry| entry.id().number())
        .collect();
    assert_eq!(ids, [8, 7, 9]);
}
