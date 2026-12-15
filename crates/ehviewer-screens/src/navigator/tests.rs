use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use ehviewer_domain::screen::shell::back::BackTarget;
use ehviewer_domain::screen::shell::destination::{DrawerItem, Screen};
use ehviewer_domain::screen::shell::intent::Intent;
use ehviewer_domain::screen::shell::{Action, Config, Effect, Error, Platform};
use ehviewer_effects::event::{Sink, channel};
use ehviewer_effects::port::{self, Effects};
use ehviewer_effects::recorder::Recorder;
use ehviewer_effects::request::Request;
use tokio::runtime::Handle;
use tokio::sync::oneshot;

use super::{
    Answer, Blanks, Command, Context, EntryId, Factory, Model, Navigator, Saved, SavedEntry,
    SavedStack, Target,
};
use crate::env::Env;
use crate::scope::{Scope, Slot};

struct Fake {
    effects: Arc<Recorder>,
}

impl Env for Fake {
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
        Arc::new(crate::testing::ScriptedSearches::default())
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
        Arc::new(crate::testing::ScriptedDownloads::default())
    }

    fn favorites(&self) -> Arc<dyn crate::env::Favorites> {
        Arc::new(crate::testing::ScriptedFavorites::default())
    }

    fn histories(&self) -> Arc<dyn crate::env::Histories> {
        Arc::new(crate::testing::ScriptedHistories::default())
    }

    fn configuration(&self) -> Arc<dyn crate::env::Configuration> {
        Arc::new(crate::testing::ScriptedConfiguration::default())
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
}

type Control = Arc<Mutex<Shared>>;

fn lock(control: &Control) -> MutexGuard<'_, Shared> {
    control.lock().unwrap_or_else(PoisonError::into_inner)
}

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
        let mut control = lock(&self.control);
        for job in control.jobs.drain(..) {
            self.scope.spawn(&self.slot, job);
        }
        while let Some(message) = self.scope.try_next() {
            control.received.push(message);
        }
        std::mem::take(&mut control.outbox)
    }

    fn answered(&mut self, tag: u64, answer: Answer) {
        lock(&self.control).answers.push((tag, answer));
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

fn config() -> Config {
    Config {
        need_sign_in: false,
        launch_page: 0,
        has_network: true,
        benchmark: false,
        authentication_supported: false,
        app_link_verify_tip_shown: true,
        metered_warning: false,
        platform: Platform {
            at_least_r: true,
            at_least_q: true,
            at_least_s: true,
        },
    }
}

struct Rig {
    navigator: Navigator,
    probes: Probes,
    recorder: Arc<Recorder>,
    sink: Sink,
}

fn rig_with(config: Config, restored: Option<SavedStack>) -> Result<Rig, Error> {
    let (sink, events) = channel();
    let recorder = Arc::new(Recorder::new(sink.clone()));
    let probes = Probes::default();
    let (navigator, _) = Navigator::start(
        Arc::new(Fake {
            effects: recorder.clone(),
        }),
        Box::new(probes.clone()),
        events,
        config,
        restored,
        Intent::Main,
    )?;
    Ok(Rig {
        navigator,
        probes,
        recorder,
        sink,
    })
}

fn rig() -> Rig {
    rig_with(config(), None).unwrap()
}

fn screens(rig: &Rig) -> Vec<Screen> {
    rig.navigator
        .view()
        .stack
        .iter()
        .map(|entry| entry.destination.screen())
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
            ..config()
        },
        None,
    )
    .unwrap();
    assert_eq!(screens(&sign_in), [Screen::SignIn]);

    let offline = rig_with(
        Config {
            has_network: false,
            ..config()
        },
        None,
    )
    .unwrap();
    assert_eq!(screens(&offline), [Screen::Downloads]);

    let page = rig_with(
        Config {
            launch_page: 6,
            ..config()
        },
        None,
    )
    .unwrap();
    assert_eq!(screens(&page), [Screen::Downloads]);

    let bad = rig_with(
        Config {
            launch_page: 8,
            ..config()
        },
        None,
    );
    assert!(matches!(bad, Err(Error::LaunchPageOutOfRange(8))));
}

#[tokio::test]
async fn a_saved_stack_is_restored_with_what_its_models_kept() {
    let stack = SavedStack::new(vec![
        SavedEntry {
            destination: Target::Favourites,
            saved: Some(Saved::Blank),
        },
        SavedEntry {
            destination: detail(5),
            saved: None,
        },
    ]);
    let rig = rig_with(config(), Some(stack.clone())).unwrap();
    assert_eq!(screens(&rig), [Screen::Favourites, Screen::GalleryDetail]);
    assert_eq!(rig.navigator.shell().current(), Screen::GalleryDetail);
    assert_eq!(rig.probes.saved(0), Some(Saved::Blank));
    assert_eq!(rig.probes.saved(1), None);
    assert_eq!(rig.navigator.save().entries[1].destination, detail(5));
}

#[tokio::test]
async fn a_stack_that_cannot_be_restored_falls_back_to_the_start() {
    let entry = SavedEntry {
        destination: Target::Settings,
        saved: None,
    };
    let old = SavedStack {
        version: SavedStack::VERSION + 1,
        entries: vec![entry],
    };
    let rig = rig_with(config(), Some(old)).unwrap();
    assert_eq!(screens(&rig), [Screen::HomePage]);
    let empty = rig_with(config(), Some(SavedStack::new(Vec::new()))).unwrap();
    assert_eq!(screens(&empty), [Screen::HomePage]);
}

#[tokio::test]
async fn saving_and_restoring_round_trips_the_stack() {
    let mut rig = rig();
    rig.navigator.navigate(Target::History, false);
    rig.navigator.navigate(detail(9), false);
    let saved = rig.navigator.save();
    assert!(saved.usable());
    let again = rig_with(config(), Some(saved.clone())).unwrap();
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
    assert!(!rig.navigator.pop_to(Screen::Settings));
    assert!(rig.navigator.pop_to(Screen::GalleryDetail));
    assert_eq!(screens(&rig).len(), 3);
    assert!(rig.navigator.pop_to(Screen::HomePage));
    assert_eq!(screens(&rig), [Screen::HomePage]);
    assert_eq!(rig.navigator.shell().current(), Screen::HomePage);
}

#[tokio::test]
async fn the_shell_drives_the_stack() {
    let mut rig = rig();
    let rest = rig
        .navigator
        .dispatch(Action::ItemClicked(DrawerItem::Settings));
    assert!(rest.is_empty());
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
    assert!(rig.navigator.open_url("https://e-hentai.org/?f_search=cat"));
    assert!(
        rig.navigator
            .open_url("https://e-hentai.org/g/1/0123456789/")
    );
    assert!(
        rig.navigator
            .open_url("https://exhentai.org/s/0123456789/1-3")
    );
    assert_eq!(
        screens(&rig),
        [
            Screen::HomePage,
            Screen::GalleryList,
            Screen::GalleryDetail,
            Screen::Progress
        ]
    );
    assert!(!rig.navigator.open_url(""));
    assert!(!rig.navigator.open_url("https://example.com/"));
    assert_eq!(screens(&rig).len(), 4);
}

#[tokio::test]
async fn the_view_revision_moves_and_wakes_subscribers() {
    let mut rig = rig();
    let mut receiver = rig.navigator.subscribe();
    let before = rig.navigator.view().revision;
    rig.navigator.navigate(Target::History, false);
    receiver.changed().await.unwrap();
    assert!(rig.navigator.view().revision > before);
}

#[tokio::test(start_paused = true)]
async fn a_platform_request_is_answered_now_or_later() {
    let mut rig = rig();
    let control = rig.probes.control(0);
    lock(&control).outbox.push(Command::Platform {
        request: Request::ShareText("hello".to_owned()),
        tag: 1,
    });
    rig.navigator.pump();
    assert_eq!(lock(&control).answers, [(1, Answer::Done)]);

    rig.recorder.fail_with(Some(port::Error::NoHandler));
    lock(&control).outbox.push(Command::Platform {
        request: Request::OpenUrl("https://e-hentai.org/".to_owned()),
        tag: 2,
    });
    rig.navigator.pump();
    assert_eq!(
        lock(&control).answers[1],
        (2, Answer::Failed(port::Error::NoHandler))
    );

    rig.recorder.fail_with(None);
    lock(&control).outbox.push(Command::Platform {
        request: Request::PickDirectory,
        tag: 3,
    });
    rig.navigator.pump();
    assert_eq!(lock(&control).answers.len(), 2);
    assert_eq!(rig.recorder.requests().len(), 3);
}

#[tokio::test(start_paused = true)]
async fn an_answer_reaches_only_the_screen_that_asked() {
    let mut rig = rig();
    rig.navigator.navigate(Target::History, false);
    let (bottom, top) = (rig.probes.control(0), rig.probes.control(1));
    lock(&bottom).outbox.push(Command::Platform {
        request: Request::PickDirectory,
        tag: 7,
    });
    lock(&top).outbox.push(Command::Platform {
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
    assert_eq!(lock(&bottom).answers, [(7, Answer::Event(answered))]);
    assert!(lock(&top).answers.is_empty());

    assert!(rig.navigator.pop());
    rig.sink.send(ehviewer_effects::event::Event::Picked {
        ticket: ehviewer_effects::event::Ticket::new(1),
        uri: None,
    });
    rig.navigator.pump();
    assert!(lock(&top).answers.is_empty());
}

#[tokio::test(start_paused = true)]
async fn a_model_navigates_and_pops_only_from_its_place() {
    let mut rig = rig();
    let home = rig.probes.control(0);
    lock(&home).outbox.push(Command::Pop);
    rig.navigator.pump();
    assert_eq!(screens(&rig).len(), 1);

    lock(&home).outbox.push(Command::Navigate {
        destination: detail(3),
        single_top: false,
    });
    rig.navigator.pump();
    assert_eq!(screens(&rig), [Screen::HomePage, Screen::GalleryDetail]);

    let top = rig.probes.control(1);
    lock(&home).outbox.push(Command::Pop);
    lock(&top).outbox.push(Command::Pop);
    rig.navigator.pump();
    assert_eq!(screens(&rig), [Screen::HomePage]);
}

#[tokio::test(start_paused = true)]
async fn a_command_of_an_entry_that_left_in_the_same_round_is_dropped() {
    let mut rig = rig();
    rig.navigator.navigate(detail(1), false);
    let (home, top) = (rig.probes.control(0), rig.probes.control(1));
    lock(&home).outbox.push(Command::Navigate {
        destination: detail(2),
        single_top: true,
    });
    lock(&top).outbox.push(Command::Platform {
        request: Request::PickDirectory,
        tag: 1,
    });
    rig.navigator.pump();
    assert!(rig.recorder.requests().is_empty());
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
        let mut control = lock(&control);
        control.jobs.push(Box::pin(async move {
            first.await.unwrap();
            1
        }));
    }
    rig.navigator.pump();
    {
        let mut control = lock(&control);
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
    assert_eq!(lock(&control).received, [2]);

    lock(&control).jobs.push(Box::pin(async move {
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
        Arc::new(Fake { effects: recorder }),
        Box::new(Blanks),
        events,
        config(),
        None,
        Intent::Main,
    )
    .unwrap();
    assert!(!setup.is_empty());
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

    let mut blank = super::Blank;
    blank.answered(0, Answer::Done);
    assert!(blank.pump().is_empty());
}

#[tokio::test]
async fn a_typed_model_is_reachable_by_its_entry() {
    let mut rig = rig();
    let id = rig.navigator.view().stack[0].id;
    assert!(rig.navigator.model::<Probe>(id).is_some());
    assert!(rig.navigator.model_mut::<Probe>(id).is_some());
    assert!(rig.navigator.model::<super::Blank>(id).is_none());
    assert!(rig.navigator.model_mut::<super::Blank>(id).is_none());
    let gone = EntryId::new(99);
    assert!(rig.navigator.model::<Probe>(gone).is_none());
    assert!(rig.navigator.model_mut::<Probe>(gone).is_none());
}
