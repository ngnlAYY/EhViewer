use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use ehviewer_domain::session::lifecycle::SessionMode;
use ehviewer_locks::Locked;
use tokio::sync::{Notify, oneshot};

use super::*;

#[derive(Clone)]
struct State {
    has_cookies: bool,
    signed_in: bool,
    sign_in_required: bool,
    name: Option<String>,
    avatar: Option<String>,
    site: GallerySite,
    clears: usize,
    flushes: usize,
    log: Vec<String>,
}

struct Fake {
    state: Mutex<State>,
    fail_snapshot: AtomicBool,
    panic_snapshot: AtomicBool,
    gated: AtomicBool,
    entered: Notify,
    release: Notify,
}

impl Fake {
    fn with(has_cookies: bool, signed_in: bool, required: bool, name: Option<&str>) -> Arc<Self> {
        Arc::new(Self {
            state: Mutex::new(State {
                has_cookies,
                signed_in,
                sign_in_required: required,
                name: name.map(str::to_owned),
                avatar: name.map(|_| "avatar".to_owned()),
                site: if name.is_some() {
                    GallerySite::ExHentai
                } else {
                    GallerySite::Public
                },
                clears: 0,
                flushes: 0,
                log: Vec::new(),
            }),
            fail_snapshot: AtomicBool::new(false),
            panic_snapshot: AtomicBool::new(false),
            gated: AtomicBool::new(false),
            entered: Notify::new(),
            release: Notify::new(),
        })
    }

    /// A first start: no account, no cookies, a sign-in required.
    fn fresh() -> Arc<Self> {
        Self::with(false, false, true, None)
    }

    /// A signed-in account with its cookies.
    fn signed_in() -> Arc<Self> {
        Self::with(true, true, false, Some("reader"))
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.locked()
    }
}

impl SessionStore for Fake {
    fn snapshot(&self) -> Result<SessionLifecycleSnapshot, Error> {
        assert!(!self.panic_snapshot.load(Ordering::SeqCst), "store panic");
        if self.fail_snapshot.load(Ordering::SeqCst) {
            return Err(Error::SettingType("has_signed_in".to_owned()));
        }
        let state = self.state();
        Ok(SessionLifecycleSnapshot {
            has_auth_cookies: state.has_cookies,
            stored_signed_in: state.signed_in,
            sign_in_required: state.sign_in_required,
            username: state.name.clone(),
            site: state.site,
        })
    }

    fn has_auth_cookies(&self) -> bool {
        self.state().has_cookies
    }

    fn clear_cookies(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(async {
            self.state().clears += 1;
            self.entered.notify_one();
            if self.gated.load(Ordering::SeqCst) {
                self.release.notified().await;
            }
            let mut state = self.state();
            state.has_cookies = false;
            state.log.push("clear".to_owned());
        })
    }

    fn flush_cookies(&self) {
        self.state().flushes += 1;
    }

    fn set_profile(&self, profile: Option<&Profile>) -> Result<(), Error> {
        let mut state = self.state();
        state.name = profile.map(|profile| profile.display_name.clone());
        state.avatar = profile.and_then(|profile| profile.avatar.clone());
        state.log.push("profile".to_owned());
        Ok(())
    }

    fn publish(&self, mode: SessionMode, site: GallerySite) -> Result<(), Error> {
        let mut state = self.state();
        state.site = site;
        state.signed_in = mode == SessionMode::Authenticated;
        state.sign_in_required = mode == SessionMode::SignInRequired;
        state.log.push(format!("publish {mode:?}"));
        Ok(())
    }
}

fn controller(store: &Arc<Fake>) -> SessionController {
    SessionController::new(Arc::clone(store) as Arc<dyn SessionStore>)
}

fn authentication(username: &str, site: GallerySite) -> SessionAuthentication {
    SessionAuthentication {
        username: Some(username.to_owned()),
        profile: Some(Profile {
            display_name: username.to_owned(),
            avatar: Some("avatar".to_owned()),
        }),
        site,
    }
}

#[tokio::test]
async fn restore_and_authentication_commit_canonical_state() {
    let store = Fake::with(true, false, true, Some("stale"));
    store.state().avatar = Some("stale-avatar".to_owned());
    let controller = controller(&store);

    controller.restore().await.unwrap();

    let state = store.state().clone();
    assert_eq!(state.clears, 1);
    assert!(!state.signed_in);
    assert!(state.sign_in_required);
    assert_eq!((state.name, state.avatar), (None, None));
    assert_eq!(state.site, GallerySite::Public);

    let attempt = controller.begin_sign_in().await.unwrap();
    let committed = controller
        .finish_sign_in(attempt, async {
            store.state().has_cookies = true;
            authentication("profile", GallerySite::ExHentai)
        })
        .await
        .unwrap();

    assert!(committed);
    let state = store.state().clone();
    assert!(state.signed_in);
    assert!(!state.sign_in_required);
    assert_eq!(state.name.as_deref(), Some("profile"));
    assert_eq!(state.avatar.as_deref(), Some("avatar"));
    assert_eq!(state.site, GallerySite::ExHentai);
}

#[tokio::test]
async fn a_sign_in_without_a_profile_keeps_no_avatar() {
    let store = Fake::fresh();
    let controller = controller(&store);
    let attempt = controller.begin_sign_in().await.unwrap();
    store.state().has_cookies = true;
    let found = SessionAuthentication {
        username: Some("typed".to_owned()),
        profile: None,
        site: GallerySite::Public,
    };
    assert!(
        controller
            .finish_sign_in(attempt, async { found })
            .await
            .unwrap()
    );
    let state = store.state().clone();
    assert_eq!(state.name.as_deref(), Some("typed"));
    assert_eq!(state.avatar, None);
}

#[tokio::test]
async fn a_sign_in_that_found_no_name_keeps_the_stored_one() {
    let store = Fake::fresh();
    let controller = controller(&store);
    let attempt = controller.begin_sign_in().await.unwrap();
    store.state().has_cookies = true;
    store.state().name = Some("kept".to_owned());
    let found = SessionAuthentication {
        username: None,
        profile: None,
        site: GallerySite::Public,
    };
    assert!(
        controller
            .finish_sign_in(attempt, async { found })
            .await
            .unwrap()
    );
    assert_eq!(store.state().name.as_deref(), Some("kept"));
    assert!(store.state().signed_in);
}

#[tokio::test]
async fn guest_and_sign_out_apply_distinct_modes() {
    let store = Fake::signed_in();
    let controller = controller(&store);

    controller.enter_guest().await.unwrap();

    let state = store.state().clone();
    assert!(!state.signed_in);
    assert!(!state.sign_in_required);
    assert_eq!((state.name, state.avatar), (None, None));
    assert_eq!(state.site, GallerySite::Public);

    {
        let mut state = store.state();
        state.has_cookies = true;
        state.signed_in = true;
        state.name = Some("reader".to_owned());
        state.avatar = Some("avatar".to_owned());
    }
    controller.sign_out().await.unwrap();

    let state = store.state().clone();
    assert!(!state.signed_in);
    assert!(state.sign_in_required);
    assert_eq!((state.name, state.avatar), (None, None));
    assert_eq!(state.clears, 2);
}

#[tokio::test]
async fn sign_out_supersedes_a_sign_in_while_its_follow_up_loads() {
    let store = Fake::fresh();
    let controller = controller(&store);
    let attempt = controller.begin_sign_in().await.unwrap();
    store.state().has_cookies = true;
    let (started, started_rx) = oneshot::channel();
    let (release, release_rx) = oneshot::channel::<()>();
    let completion = controller.finish_sign_in(attempt, async {
        started.send(()).unwrap();
        release_rx.await.unwrap();
        authentication("old", GallerySite::Public)
    });
    let logout = async {
        started_rx.await.unwrap();
        controller.sign_out().await.unwrap();
        release.send(()).unwrap();
    };

    let (completed, ()) = tokio::join!(completion, logout);

    assert!(!completed.unwrap());
    assert!(!store.state().signed_in);
    assert!(store.state().sign_in_required);
}

#[tokio::test]
async fn a_failed_change_still_invalidates_the_older_attempt() {
    let store = Fake::fresh();
    let controller = controller(&store);
    let attempt = controller.begin_sign_in().await.unwrap();
    store.state().has_cookies = true;
    let (started, started_rx) = oneshot::channel();
    let (release, release_rx) = oneshot::channel::<()>();
    let completion = controller.finish_sign_in(attempt, async {
        started.send(()).unwrap();
        release_rx.await.unwrap();
        authentication("old", GallerySite::Public)
    });
    let failing = async {
        started_rx.await.unwrap();
        store.fail_snapshot.store(true, Ordering::SeqCst);
        let result = controller.sign_out().await;
        store.fail_snapshot.store(false, Ordering::SeqCst);
        release.send(()).unwrap();
        result
    };

    let (completed, failed) = tokio::join!(completion, failing);

    assert!(matches!(failed, Err(Error::SettingType(_))));
    assert!(!completed.unwrap());
}

#[tokio::test]
async fn a_failed_authentication_plan_consumes_its_attempt() {
    let store = Fake::fresh();
    let controller = controller(&store);
    let attempt = controller.begin_sign_in().await.unwrap();
    let loads = Mutex::new(0);
    let found = || async {
        *loads.lock().unwrap() += 1;
        authentication("reader", GallerySite::Public)
    };

    let failure = controller.finish_sign_in(attempt, found()).await;
    let replayed = controller.finish_sign_in(attempt, found()).await;

    assert!(matches!(failure, Err(Error::NeedLogin)));
    assert!(!replayed.unwrap());
    assert_eq!(*loads.lock().unwrap(), 1);
}

#[tokio::test]
async fn a_newer_profile_refresh_wins_over_an_older_response() {
    let store = Fake::signed_in();
    let controller = controller(&store);
    let (started, started_rx) = oneshot::channel();
    let (release, release_rx) = oneshot::channel::<()>();
    let first = controller.refresh_profile(|| async {
        started.send(()).unwrap();
        release_rx.await.unwrap();
        Ok(Profile {
            display_name: "old".to_owned(),
            avatar: Some("old-avatar".to_owned()),
        })
    });
    let second = async {
        started_rx.await.unwrap();
        let accepted = controller
            .refresh_profile(|| async {
                Ok(Profile {
                    display_name: "new".to_owned(),
                    avatar: Some("new-avatar".to_owned()),
                })
            })
            .await
            .unwrap();
        release.send(()).unwrap();
        accepted
    };

    let (first, second) = tokio::join!(first, second);

    assert!(second);
    assert!(!first.unwrap());
    assert_eq!(store.state().name.as_deref(), Some("new"));
    assert_eq!(store.state().avatar.as_deref(), Some("new-avatar"));
}

#[tokio::test]
async fn a_profile_read_that_outlives_the_account_is_dropped() {
    let store = Fake::signed_in();
    let controller = controller(&store);
    let (started, started_rx) = oneshot::channel();
    let (release, release_rx) = oneshot::channel::<()>();
    let refresh = controller.refresh_profile(|| async {
        started.send(()).unwrap();
        release_rx.await.unwrap();
        Ok(Profile {
            display_name: "late".to_owned(),
            avatar: None,
        })
    });
    let leave = async {
        started_rx.await.unwrap();
        controller.sign_out().await.unwrap();
        release.send(()).unwrap();
    };
    let (refreshed, ()) = tokio::join!(refresh, leave);
    assert!(!refreshed.unwrap());
    assert_eq!(store.state().name, None);
}

#[tokio::test]
async fn a_signed_out_account_loads_no_profile() {
    let store = Fake::fresh();
    let controller = controller(&store);
    let refreshed = controller
        .refresh_profile(|| async { unreachable!("a signed-out profile must not load") })
        .await;
    assert!(!refreshed.unwrap());
}

#[tokio::test]
async fn an_account_that_signed_out_without_a_change_is_not_refreshed_after_the_read() {
    let store = Fake::signed_in();
    let controller = controller(&store);
    let refreshed = controller
        .refresh_profile(|| async {
            store.state().signed_in = false;
            Ok(Profile {
                display_name: "late".to_owned(),
                avatar: None,
            })
        })
        .await;
    assert!(!refreshed.unwrap());
    assert_eq!(store.state().name.as_deref(), Some("reader"));
}

#[tokio::test]
async fn a_failed_profile_read_is_the_callers_error() {
    let store = Fake::signed_in();
    let controller = controller(&store);
    let refreshed = controller
        .refresh_profile(|| async { Err(Error::InvalidInput) })
        .await;
    assert!(matches!(refreshed, Err(Error::InvalidInput)));
    assert_eq!(store.state().name.as_deref(), Some("reader"));
}

#[tokio::test]
async fn store_failures_propagate_before_any_state_is_committed() {
    let store = Fake::signed_in();
    let controller = controller(&store);
    store.fail_snapshot.store(true, Ordering::SeqCst);

    let signed_out = controller.sign_out().await;
    let refreshed = controller
        .refresh_profile(|| async { Err(Error::InvalidInput) })
        .await;

    assert!(matches!(signed_out, Err(Error::SettingType(_))));
    assert!(matches!(refreshed, Err(Error::SettingType(_))));
    let state = store.state().clone();
    assert_eq!(state.clears, 0);
    assert!(state.signed_in);
    assert!(!state.sign_in_required);
}

#[tokio::test]
async fn a_change_the_caller_drops_is_still_committed() {
    let store = Fake::signed_in();
    store.gated.store(true, Ordering::SeqCst);
    let controller = controller(&store);
    {
        let sign_out = controller.sign_out();
        tokio::pin!(sign_out);
        tokio::select! {
            biased;
            result = &mut sign_out => panic!("the removal is held: {result:?}"),
            () = store.entered.notified() => {}
        }
    }

    store.release.notify_one();
    store.gated.store(false, Ordering::SeqCst);
    controller.enter_guest().await.unwrap();

    let log = store.state().log.clone();
    assert_eq!(
        log,
        [
            "clear",
            "profile",
            "publish SignInRequired",
            "clear",
            "profile",
            "publish Guest",
        ]
    );
}

#[tokio::test]
#[should_panic(expected = "store panic")]
async fn a_panic_in_a_change_reaches_its_caller() {
    let store = Fake::signed_in();
    store.panic_snapshot.store(true, Ordering::SeqCst);
    let _ = controller(&store).sign_out().await;
}

#[test]
fn a_profile_is_the_accounts_name_and_avatar() {
    let profile = Profile::from(AccountProfile {
        display_name: "reader".to_owned(),
        avatar: None,
    });
    assert_eq!(
        profile,
        Profile {
            display_name: "reader".to_owned(),
            avatar: None
        }
    );
    let store = Fake::fresh();
    let controller = controller(&store);
    assert!(Arc::ptr_eq(
        controller.store(),
        &(Arc::clone(&store) as Arc<dyn SessionStore>)
    ));
    store.flush_cookies();
    assert_eq!(store.state().flushes, 1);
}
