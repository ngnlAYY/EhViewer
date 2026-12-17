//! The serialized changes of the session.

use std::future::Future;
use std::sync::Arc;

use ehviewer_domain::session::lifecycle::{
    SessionLifecycleCommand, SessionLifecyclePlan, SessionProfileUpdate, plan_session_lifecycle,
};
use tokio::sync::{Mutex, OwnedMutexGuard};

use super::{Profile, SessionAuthentication, SessionStore};
use crate::error::Error;

/// The token that authorizes exactly one completion of a sign-in.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SessionAttempt(u64);

#[derive(Debug, Default)]
struct Counters {
    generation: u64,
    profile_generation: u64,
}

impl Counters {
    fn advance(&mut self) -> u64 {
        self.generation += 1;
        self.profile_generation += 1;
        self.generation
    }
}

/// Serializes restore, sign-in, guest mode, sign-out and profile commits around
/// one generation counter. The remote work of a sign-in or a profile read runs
/// outside the lock; a later change makes it unable to commit.
pub struct SessionController {
    store: Arc<dyn SessionStore>,
    counters: Arc<Mutex<Counters>>,
}

impl SessionController {
    /// A controller over `store`.
    #[must_use]
    pub fn new(store: Arc<dyn SessionStore>) -> Self {
        Self {
            store,
            counters: Arc::default(),
        }
    }

    /// The store the controller changes.
    #[must_use]
    pub fn store(&self) -> &Arc<dyn SessionStore> {
        &self.store
    }

    /// Reconciles the stored flags with the cookies before navigation starts.
    ///
    /// # Errors
    /// The store's errors; [`Error::Interrupted`] when the runtime ended first.
    pub async fn restore(&self) -> Result<(), Error> {
        self.replace(SessionLifecycleCommand::Restore).await
    }

    /// Clears the previous identity and returns the one-shot token of a new
    /// sign-in.
    ///
    /// # Errors
    /// As [`Self::restore`].
    pub async fn begin_sign_in(&self) -> Result<SessionAttempt, Error> {
        let mut counters = self.lock().await;
        let attempt = SessionAttempt(counters.advance());
        self.transition(counters, SessionLifecycleCommand::SignOut, None)
            .await?;
        Ok(attempt)
    }

    /// Runs `load` and commits what it found if `attempt` is still current:
    /// `true` when this attempt committed, `false` when a sign-out or another
    /// sign-in superseded it, or when the attempt was used before. The attempt
    /// is consumed before the commit is planned, so a failed commit cannot be
    /// replayed.
    ///
    /// # Errors
    /// [`Error::NeedLogin`] when the sign-in left no identity cookies; the
    /// store's errors; [`Error::Interrupted`] when the runtime ended first.
    pub async fn finish_sign_in(
        &self,
        attempt: SessionAttempt,
        load: impl Future<Output = SessionAuthentication>,
    ) -> Result<bool, Error> {
        if attempt.0 != self.lock().await.generation {
            return Ok(false);
        }
        let authentication = load.await;
        let mut counters = self.lock().await;
        if attempt.0 != counters.generation {
            return Ok(false);
        }
        counters.advance();
        let command = SessionLifecycleCommand::SignInSucceeded {
            username: authentication.username.clone(),
            site: authentication.site,
        };
        self.transition(counters, command, Some(authentication))
            .await?;
        Ok(true)
    }

    /// Selects anonymous public browsing and invalidates every outstanding
    /// sign-in and profile read.
    ///
    /// # Errors
    /// As [`Self::restore`].
    pub async fn enter_guest(&self) -> Result<(), Error> {
        self.replace(SessionLifecycleCommand::EnterGuest).await
    }

    /// Clears the identity and invalidates every outstanding sign-in and
    /// profile read.
    ///
    /// # Errors
    /// As [`Self::restore`].
    pub async fn sign_out(&self) -> Result<(), Error> {
        self.replace(SessionLifecycleCommand::SignOut).await
    }

    /// Stores the profile `load` returns, only if the account is signed in
    /// before and after the read and no other change or profile read began in
    /// between. `load` does not run for an account that is not signed in.
    /// Returns whether the profile was stored.
    ///
    /// # Errors
    /// The errors of `load` and of the store.
    pub async fn refresh_profile<F, Fut>(&self, load: F) -> Result<bool, Error>
    where
        F: FnOnce() -> Fut,
        Fut: Future<Output = Result<Profile, Error>>,
    {
        let accepted = {
            let mut counters = self.lock().await;
            if !self.store.snapshot()?.stored_signed_in {
                return Ok(false);
            }
            counters.profile_generation += 1;
            (counters.generation, counters.profile_generation)
        };
        let profile = load().await?;
        let counters = self.lock().await;
        if accepted != (counters.generation, counters.profile_generation)
            || !self.store.snapshot()?.stored_signed_in
        {
            return Ok(false);
        }
        let store = Arc::clone(&self.store);
        uninterrupted(counters, async move { store.set_profile(Some(&profile)) }).await?;
        Ok(true)
    }

    async fn replace(&self, command: SessionLifecycleCommand) -> Result<(), Error> {
        let mut counters = self.lock().await;
        counters.advance();
        self.transition(counters, command, None).await
    }

    async fn lock(&self) -> OwnedMutexGuard<Counters> {
        Arc::clone(&self.counters).lock_owned().await
    }

    /// Plans `command` over the stored state and applies the plan, holding the
    /// lock until it is applied.
    async fn transition(
        &self,
        counters: OwnedMutexGuard<Counters>,
        command: SessionLifecycleCommand,
        authentication: Option<SessionAuthentication>,
    ) -> Result<(), Error> {
        let store = Arc::clone(&self.store);
        uninterrupted(counters, async move {
            let snapshot = store.snapshot()?;
            let plan = plan_session_lifecycle(&snapshot, command).map_err(|_| Error::NeedLogin)?;
            commit(&*store, &plan, authentication.as_ref()).await
        })
        .await
    }
}

/// Runs `work` in a task that holds `counters`' lock and does not stop when
/// the caller is dropped.
async fn uninterrupted<T: Send + 'static>(
    counters: OwnedMutexGuard<Counters>,
    work: impl Future<Output = Result<T, Error>> + Send + 'static,
) -> Result<T, Error> {
    let task = tokio::spawn(async move {
        let _counters = counters;
        work.await
    });
    match task.await {
        Ok(result) => result,
        Err(error) if error.is_panic() => std::panic::resume_unwind(error.into_panic()),
        Err(_) => Err(Error::Interrupted),
    }
}

async fn commit(
    store: &dyn SessionStore,
    plan: &SessionLifecyclePlan,
    authentication: Option<&SessionAuthentication>,
) -> Result<(), Error> {
    if plan.clear_cookies {
        store.clear_cookies().await;
    }
    match &plan.profile_update {
        SessionProfileUpdate::Keep => {}
        SessionProfileUpdate::Set { username } => store.set_profile(Some(&Profile {
            display_name: username.clone(),
            avatar: authentication
                .and_then(|authentication| authentication.profile.as_ref())
                .and_then(|profile| profile.avatar.clone()),
        }))?,
        SessionProfileUpdate::Clear => store.set_profile(None)?,
    }
    store.publish(plan.state.mode, plan.site)
}
