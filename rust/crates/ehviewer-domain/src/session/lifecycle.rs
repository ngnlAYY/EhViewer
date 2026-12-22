//! Session restore, authentication handoff, guest and logout planning.
//!
//! The caller owns credentials, HTTP, the web view, the cookie store, persisted
//! settings and profile presentation. This module receives only sanitized state
//! facts and returns one complete plan to apply.

use std::fmt;

use super::GallerySite;

/// A successful authentication was reported without both identity cookies.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NeedLogin;

impl fmt::Display for NeedLogin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("sign-in required")
    }
}

impl std::error::Error for NeedLogin {}

/// Canonical navigation and authentication mode of the session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionMode {
    /// The application must present an authentication choice before remote browsing.
    SignInRequired,
    /// The user explicitly selected anonymous public-gallery access.
    Guest,
    /// A login completed and both required identity cookies are present.
    Authenticated,
}

/// Canonical session state produced by the lifecycle planner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionLifecycleState {
    /// Current navigation and authentication mode.
    pub mode: SessionMode,
    /// Account display name when known; non-authenticated states always use `None`.
    pub username: Option<String>,
}

/// Sanitized facts used to plan one lifecycle command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionLifecycleSnapshot {
    /// Whether the cookie store currently contains both identity cookies.
    pub has_auth_cookies: bool,
    /// Persisted signed-in flag.
    pub stored_signed_in: bool,
    /// Persisted sign-in-required flag, which has safety precedence on restore.
    pub sign_in_required: bool,
    /// Last known display name; no cookie value or credential is accepted here.
    pub username: Option<String>,
    /// Last selected gallery-site category.
    pub site: GallerySite,
}

/// One lifecycle event already observed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionLifecycleCommand {
    /// Reconcile persisted flags with current identity-cookie presence at startup.
    Restore,
    /// Complete a successful password or web-view authentication.
    SignInSucceeded {
        /// Canonical server/profile username when available.
        username: Option<String>,
        /// Site selected after the restricted-site probe.
        site: GallerySite,
    },
    /// Enter anonymous public browsing and discard any authenticated identity.
    EnterGuest,
    /// End the active account session and require a new login choice.
    SignOut,
}

/// Profile mutation applied after a lifecycle transition is accepted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionProfileUpdate {
    /// Preserve the current profile because no fresher value is available.
    Keep,
    /// Replace the display name with a value confirmed by the remote service.
    Set {
        /// Display name to persist. It must never be copied into diagnostics.
        username: String,
    },
    /// Remove display name and avatar data for a non-authenticated state.
    Clear,
}

/// Complete lifecycle plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionLifecyclePlan {
    /// Canonical state to publish after required effects succeed.
    pub state: SessionLifecycleState,
    /// Canonical gallery-site category to persist.
    pub site: GallerySite,
    /// Whether cookie removal must complete before publishing the state.
    pub clear_cookies: bool,
    /// Profile mutation to apply with the state transition.
    pub profile_update: SessionProfileUpdate,
}

/// Plans one sanitized lifecycle command without accessing state or secrets.
///
/// # Errors
///
/// Returns [`NeedLogin`] when a successful authentication handoff is reported
/// without both required identity cookies.
pub fn plan_session_lifecycle(
    snapshot: &SessionLifecycleSnapshot,
    command: SessionLifecycleCommand,
) -> Result<SessionLifecyclePlan, NeedLogin> {
    match command {
        SessionLifecycleCommand::Restore => Ok(plan_restore(snapshot)),
        SessionLifecycleCommand::SignInSucceeded { username, site } => {
            if !snapshot.has_auth_cookies {
                return Err(NeedLogin);
            }

            let profile_update = username
                .as_ref()
                .map_or(SessionProfileUpdate::Keep, |username| {
                    SessionProfileUpdate::Set {
                        username: username.clone(),
                    }
                });
            Ok(authenticated(
                username.or_else(|| snapshot.username.clone()),
                site,
                profile_update,
            ))
        }
        SessionLifecycleCommand::EnterGuest => Ok(non_authenticated(SessionMode::Guest, true)),
        SessionLifecycleCommand::SignOut => {
            Ok(non_authenticated(SessionMode::SignInRequired, true))
        }
    }
}

fn plan_restore(snapshot: &SessionLifecycleSnapshot) -> SessionLifecyclePlan {
    if snapshot.sign_in_required {
        non_authenticated(SessionMode::SignInRequired, snapshot.has_auth_cookies)
    } else if snapshot.stored_signed_in && snapshot.has_auth_cookies {
        authenticated(
            snapshot.username.clone(),
            snapshot.site,
            SessionProfileUpdate::Keep,
        )
    } else if snapshot.stored_signed_in {
        non_authenticated(SessionMode::SignInRequired, false)
    } else {
        non_authenticated(SessionMode::Guest, snapshot.has_auth_cookies)
    }
}

fn authenticated(
    username: Option<String>,
    site: GallerySite,
    profile_update: SessionProfileUpdate,
) -> SessionLifecyclePlan {
    SessionLifecyclePlan {
        state: SessionLifecycleState {
            mode: SessionMode::Authenticated,
            username,
        },
        site,
        clear_cookies: false,
        profile_update,
    }
}

fn non_authenticated(mode: SessionMode, clear_cookies: bool) -> SessionLifecyclePlan {
    SessionLifecyclePlan {
        state: SessionLifecycleState {
            mode,
            username: None,
        },
        site: GallerySite::Public,
        clear_cookies,
        profile_update: SessionProfileUpdate::Clear,
    }
}

#[cfg(test)]
mod tests;
