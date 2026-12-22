//! The session controller against a store of its own and the site's pages.

use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use ehviewer_data::Error;
use ehviewer_data::session::{Profile, SessionController, SessionStore};
use ehviewer_domain::session::GallerySite as SessionSite;
use ehviewer_domain::session::lifecycle::{SessionLifecycleSnapshot, SessionMode};
use ehviewer_locks::Locked;
use ehviewer_net::gallery::GallerySite;
use ehviewer_preferences::preferences::Value;
use ehviewer_testing::{Recorded, Reply};

use crate::support::{Harness, fixture};

#[derive(Default)]
struct Stored {
    signed_in: bool,
    name: Option<String>,
    avatar: Option<String>,
    site: Option<SessionSite>,
}

#[derive(Default)]
struct Store {
    stored: Mutex<Stored>,
    flushes: AtomicUsize,
}

impl Store {
    fn signed_in(name: &str) -> Arc<Self> {
        let store = Self::default();
        *store.stored.lock().unwrap() = Stored {
            signed_in: true,
            name: Some(name.to_owned()),
            avatar: Some("https://example.invalid/old.png".to_owned()),
            site: Some(SessionSite::Public),
        };
        Arc::new(store)
    }

    fn name(&self) -> Option<String> {
        self.stored.lock().unwrap().name.clone()
    }
}

impl SessionStore for Store {
    fn snapshot(&self) -> Result<SessionLifecycleSnapshot, Error> {
        let stored = self.stored.locked();
        Ok(SessionLifecycleSnapshot {
            // The identity cookies of the account are present for the whole test.
            has_auth_cookies: true,
            stored_signed_in: stored.signed_in,
            sign_in_required: !stored.signed_in,
            username: stored.name.clone(),
            site: stored.site.unwrap_or(SessionSite::Public),
        })
    }

    fn has_auth_cookies(&self) -> bool {
        true
    }

    fn clear_cookies(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(async {})
    }

    fn flush_cookies(&self) {
        self.flushes.fetch_add(1, Ordering::SeqCst);
    }

    fn set_profile(&self, profile: Option<&Profile>) -> Result<(), Error> {
        let mut stored = self.stored.lock().unwrap();
        stored.name = profile.map(|profile| profile.display_name.clone());
        stored.avatar = profile.and_then(|profile| profile.avatar.clone());
        Ok(())
    }

    fn publish(&self, mode: SessionMode, site: SessionSite) -> Result<(), Error> {
        let mut stored = self.stored.lock().unwrap();
        stored.signed_in = mode == SessionMode::Authenticated;
        stored.site = Some(site);
        Ok(())
    }
}

fn shared(name: &str) -> String {
    std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test_data")
            .join(name),
    )
    .expect("shared fixture")
}

/// Whether the request is for the restricted site's page.
fn restricted(request: &Recorded) -> bool {
    // The jar adds the content-warning cookie to the public site's requests only.
    request
        .header("Cookie")
        .is_none_or(|cookie| !cookie.contains("nw=1"))
}

/// The account pages: the forums index, the profile, the news and the settings.
fn account(request: &Recorded) -> Reply {
    match request.path() {
        "/" => Reply::ok(shared("profile_url.html")),
        "/index.php" => Reply::ok(fixture("auth/profile.html")),
        "/news.php" => Reply::ok(fixture("news.html")),
        "/uconfig.php" => Reply::ok(fixture("user_config.html")),
        _ => Reply::status(404, ""),
    }
}

fn profile() -> Profile {
    Profile::from(
        ehviewer_net::auth::profile::parse(&fixture("auth/profile.html")).expect("profile"),
    )
}

fn count(harness: &Harness, path: &str) -> usize {
    harness
        .server
        .requests()
        .iter()
        .filter(|request| request.path() == path)
        .count()
}

#[tokio::test]
async fn a_sign_in_runs_every_follow_up_request_and_commits_the_account() {
    let harness = Harness::with(&[], account).await;
    let store = Store::signed_in("typed");
    let controller = SessionController::new(Arc::clone(&store) as Arc<dyn SessionStore>);
    let attempt = controller.begin_sign_in().await.unwrap();

    let committed = controller
        .post_login(&harness.data, attempt, Some("typed"))
        .await
        .unwrap();

    assert!(committed);
    let expected = profile();
    let stored = store.stored.lock().unwrap();
    assert!(stored.signed_in);
    assert_eq!(stored.name.as_deref(), Some(expected.display_name.as_str()));
    assert_eq!(stored.avatar, expected.avatar);
    assert_eq!(stored.site, Some(SessionSite::ExHentai));
    drop(stored);
    assert_eq!(count(&harness, "/"), 1);
    assert_eq!(count(&harness, "/index.php"), 1);
    assert_eq!(count(&harness, "/news.php"), 1);
    assert_eq!(count(&harness, "/uconfig.php"), 2);
    assert_eq!(store.flushes.load(Ordering::SeqCst), 2);
    let expected = ehviewer_net::user_config::parse(&fixture("user_config.html")).names;
    assert_eq!(
        harness.data.settings().favorite_categories().unwrap(),
        expected
    );
}

#[tokio::test]
async fn a_failed_probe_is_the_public_site_and_failed_steps_do_not_fail_the_sign_in() {
    let harness = Harness::with(&[], |request| match request.path() {
        "/uconfig.php" if restricted(request) => Reply::ok(""),
        "/news.php" => Reply::status(500, "down"),
        _ => account(request),
    })
    .await;
    let store = Store::signed_in("typed");
    let controller = SessionController::new(Arc::clone(&store) as Arc<dyn SessionStore>);
    let attempt = controller.begin_sign_in().await.unwrap();

    assert!(
        controller
            .post_login(&harness.data, attempt, Some("typed"))
            .await
            .unwrap()
    );

    let stored = store.stored.lock().unwrap();
    assert_eq!(stored.site, Some(SessionSite::Public));
    assert_eq!(
        stored.name.as_deref(),
        Some(profile().display_name.as_str())
    );
    drop(stored);
    assert_eq!(store.flushes.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn without_a_profile_the_name_the_site_reported_is_stored() {
    let harness = Harness::with(&[], |request| match request.path() {
        "/" | "/index.php" => Reply::status(500, "down"),
        _ => account(request),
    })
    .await;
    let store = Store::signed_in("old");
    let controller = SessionController::new(Arc::clone(&store) as Arc<dyn SessionStore>);
    let attempt = controller.begin_sign_in().await.unwrap();

    assert!(
        controller
            .post_login(&harness.data, attempt, Some("typed"))
            .await
            .unwrap()
    );

    assert_eq!(store.name().as_deref(), Some("typed"));
    assert_eq!(store.stored.lock().unwrap().avatar, None);
}

#[tokio::test]
async fn a_sign_out_during_the_follow_up_leaves_the_account_signed_out() {
    let harness = Harness::with(&[], account).await;
    let store = Store::signed_in("typed");
    let controller = Arc::new(SessionController::new(
        Arc::clone(&store) as Arc<dyn SessionStore>
    ));
    let attempt = controller.begin_sign_in().await.unwrap();
    let signing_out = Arc::clone(&controller);
    let completion = controller.post_login(&harness.data, attempt, None);
    tokio::pin!(completion);
    // The first poll starts the requests; the sign-out then supersedes them.
    tokio::select! {
        biased;
        _ = &mut completion => panic!("the requests have not been answered"),
        () = std::future::ready(()) => {}
    }
    signing_out.sign_out().await.unwrap();

    assert!(!completion.await.unwrap());
    assert!(!store.stored.lock().unwrap().signed_in);
}

#[tokio::test]
async fn the_profile_refresh_stores_the_new_profile_for_a_signed_in_account() {
    let harness = Harness::with(&[], account).await;
    let store = Store::signed_in("old");
    let controller = SessionController::new(Arc::clone(&store) as Arc<dyn SessionStore>);

    assert!(controller.refresh_account(&harness.data).await);

    assert_eq!(
        store.name().as_deref(),
        Some(profile().display_name.as_str())
    );
    assert_eq!(store.stored.lock().unwrap().avatar, profile().avatar);
}

#[tokio::test]
async fn a_failed_profile_refresh_is_logged_and_changes_nothing() {
    let harness = Harness::with(&[], |_| Reply::status(500, "down")).await;
    let store = Store::signed_in("old");
    let controller = SessionController::new(Arc::clone(&store) as Arc<dyn SessionStore>);

    assert!(!controller.refresh_account(&harness.data).await);

    assert_eq!(store.name().as_deref(), Some("old"));
}

#[tokio::test]
async fn only_a_missing_avatar_refreshes_the_profile() {
    let harness = Harness::with(&[], account).await;
    let store = Store::signed_in("old");
    let controller = SessionController::new(Arc::clone(&store) as Arc<dyn SessionStore>);

    assert!(!controller.avatar_failed(&harness.data, Some(500)).await);
    assert!(!controller.avatar_failed(&harness.data, None).await);
    assert_eq!(count(&harness, "/"), 0);
    assert!(controller.avatar_failed(&harness.data, Some(404)).await);
    assert_eq!(count(&harness, "/"), 1);
}

#[tokio::test]
async fn the_settings_page_names_are_stored_in_the_favorite_category_keys() {
    let harness = Harness::with(&[], account).await;

    harness.data.user_config(GallerySite::Public).await.unwrap();

    let expected = ehviewer_net::user_config::parse(&fixture("user_config.html")).names;
    assert_eq!(
        harness.data.settings().favorite_categories().unwrap(),
        expected
    );
}

#[tokio::test]
async fn a_settings_page_without_ten_names_stores_nothing() {
    let harness = Harness::with(&[("fav_cat_0", Value::String("Kept".to_owned()))], |_| {
        Reply::ok("<html><body>no categories</body></html>")
    })
    .await;

    let result = harness.data.user_config(GallerySite::Public).await;

    assert!(matches!(result, Err(Error::FavoriteCategories)));
    assert_eq!(
        harness.data.settings().favorite_category(0).unwrap(),
        "Kept"
    );
}
