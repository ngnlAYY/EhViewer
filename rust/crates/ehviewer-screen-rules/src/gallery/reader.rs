//! The reader's own steps.
//!
//! When the first pages show, the navigation overlay shows over them for a
//! new user or when it is set to show on every start, and the reader
//! forgets that the user is new. An archive that needs a password asks for
//! one: a blank password is rejected before the archive tries it, a wrong
//! one is rejected after, and dismissing the dialog leaves the reader.
//!
//! The password never reaches this module: an action says only whether it is
//! blank and whether the archive accepted it. Which source a gallery opens is
//! `ehviewer_domain::reader_navigation`'s to decide; the reader's settings are preferences
//! that `Settings` backs. Nothing is kept between steps: each action carries
//! the facts its step reads.

/// What happened in the reader, or to an effect the caller ran.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Action {
    /// The first pages show, with the overlay's settings.
    Opened {
        /// Whether the user is new to the reader.
        new_user: bool,
        /// Whether the overlay shows on every start.
        on_start: bool,
    },
    /// The password dialog's button.
    PasswordEntered {
        /// Whether the text is blank.
        blank: bool,
    },
    /// The archive tried the password.
    PasswordTried {
        /// Whether the archive accepted it.
        accepted: bool,
    },
    /// The password dialog was dismissed.
    PasswordDismissed,
}

/// What the caller runs.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Effect {
    /// Show the navigation overlay over the first pages.
    ShowOverlay,
    /// Forget that the user is new, so the overlay does not show again.
    ForgetNewUser,
    /// Say the password cannot be empty and keep the dialog open.
    RejectEmpty,
    /// Let the archive try the password; report [`Action::PasswordTried`].
    TryPassword,
    /// Say the password is wrong and keep the dialog open.
    RejectWrong,
    /// Leave the reader.
    Leave,
}

/// The effects to run for one action, in order; none accepts a tried
/// password.
#[must_use]
pub fn update(action: Action) -> Vec<Effect> {
    match action {
        Action::Opened { new_user, on_start } => {
            let mut effects = Vec::new();
            if new_user || on_start {
                effects.push(Effect::ShowOverlay);
            }
            if new_user {
                effects.push(Effect::ForgetNewUser);
            }
            effects
        }
        Action::PasswordEntered { blank: true } => vec![Effect::RejectEmpty],
        Action::PasswordEntered { blank: false } => vec![Effect::TryPassword],
        Action::PasswordTried { accepted: true } => vec![],
        Action::PasswordTried { accepted: false } => vec![Effect::RejectWrong],
        Action::PasswordDismissed => vec![Effect::Leave],
    }
}

#[cfg(test)]
mod tests;
