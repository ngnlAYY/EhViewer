//! The application root: what the navigator holds besides the entries of the
//! back stack.
//!
//! - **Sign-in gate.** An application whose session needs a sign-in starts on
//!   the sign-in screen. The gate lifts when the session signs in or enters
//!   guest mode; the stack then becomes the start destination a launch
//!   without the gate has.
//! - **Drawer.** The screens that registered for the drawer (the gallery
//!   lists, the favourites, the history and the downloads) enable its
//!   gestures; the shell's state keeps whether it is open.
//! - **Notifications.** The permission to post notifications is asked through
//!   `ehviewer-effects` where the platform asks for it, once, and its answer
//!   is kept.
//! - **URL prompt.** A link the site grammars reject is offered as text to
//!   edit; the edited text goes to the clipboard.
//! - **Snackbar, toast and startup dialogs.** The snackbar showing carries a
//!   number that is new for each one; the startup checks' dialogs and the
//!   toast to show are part of the view.

use ehviewer_domain::screen::shell::DrawerEntry;
use ehviewer_domain::screen::shell::destination::Screen;
use ehviewer_domain::screen::shell::snackbar::Snackbar;
use ehviewer_effects::event::Event;
use ehviewer_effects::request::{Permission, Request};

use crate::env::{Failure, Offer};
use crate::navigator::{Answer, Tag};

/// The tag of the notification permission request.
pub const NOTIFICATIONS_TAG: Tag = Tag::MAX;

/// Whether a screen registers for the drawer while it is on the stack.
#[must_use]
pub const fn drawer_screen(screen: Screen) -> bool {
    matches!(
        screen,
        Screen::HomePage
            | Screen::Subscription
            | Screen::Whatshot
            | Screen::Toplist
            | Screen::GalleryList
            | Screen::Favourites
            | Screen::History
            | Screen::Downloads
    )
}

/// Whether the session lets the application past the sign-in screen.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SignInGate {
    /// The session needs a sign-in: the stack starts on the sign-in screen.
    Closed,
    /// The session is signed in or browses as a guest.
    Open,
}

/// How far the permission to post notifications is.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Notifications {
    /// Not asked.
    NotAsked,
    /// The platform's question is open.
    Asking,
    /// Granted, or the platform needs no permission.
    Granted,
    /// Refused, or the request failed.
    Denied,
}

/// The drawer as the renderer shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawer {
    /// The rows in order, the one of the current screen selected.
    pub items: [DrawerEntry; 8],
    /// Whether the drawer is open.
    pub open: bool,
    /// Whether a swipe opens or closes it.
    pub gestures: bool,
}

/// A dialog of the startup checks.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Dialog {
    /// The download location is not an existing directory; its button opens
    /// the download settings.
    DownloadLocation,
    /// A host of the application's links is unverified; the button opens the
    /// system's link settings and the box silences the question for good.
    AppLinks {
        /// The "don't show again" box is checked.
        checked: bool,
    },
    /// A newer release exists.
    NewVersion(Offer),
}

/// The snackbar showing. The serial is new for every snackbar, so a renderer
/// that shows one knows when another replaces it.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    /// The snackbar's number.
    pub serial: u64,
    /// The snackbar.
    pub snackbar: Snackbar,
    /// The failure a failed update's snackbar reports, shown as its text in
    /// the renderer's locale.
    pub failure: Option<Failure>,
}

/// A text the platform shows briefly outside the window's content.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Toast {
    /// The toast's number; the renderer reports it when the toast was shown.
    pub id: u64,
    /// The text.
    pub text: String,
}

/// What the application root shows.
#[derive(Clone, Debug, PartialEq)]
pub struct View {
    /// The navigation drawer.
    pub drawer: Drawer,
    /// The sign-in gate.
    pub gate: SignInGate,
    /// The notification permission.
    pub notifications: Notifications,
    /// The text of the URL prompt, while it is open.
    pub url_prompt: Option<String>,
    /// Whether Back does something in the application: it closes the drawer,
    /// goes back inside a screen or pops the stack.
    pub back_enabled: bool,
    /// The startup dialog on screen.
    pub dialog: Option<Dialog>,
    /// The snackbar showing.
    pub snackbar: Option<Shown>,
    /// The bottom padding floating buttons keep to clear the snackbar host,
    /// in dp.
    pub snackbar_padding_dp: f32,
    /// The toast to show.
    pub toast: Option<Toast>,
}

/// The root's own state.
#[derive(Debug)]
pub struct Root {
    gate: SignInGate,
    notifications: Notifications,
    prompt: Option<String>,
}

impl Root {
    /// A root whose session needs a sign-in when `sign_in_required`.
    #[must_use]
    pub const fn new(sign_in_required: bool) -> Self {
        Self {
            gate: if sign_in_required {
                SignInGate::Closed
            } else {
                SignInGate::Open
            },
            notifications: Notifications::NotAsked,
            prompt: None,
        }
    }

    /// The sign-in gate.
    #[must_use]
    pub const fn gate(&self) -> SignInGate {
        self.gate
    }

    /// Lifts the gate; `true` when it was closed.
    pub const fn signed_in(&mut self) -> bool {
        let was = matches!(self.gate, SignInGate::Closed);
        self.gate = SignInGate::Open;
        was
    }

    /// The notification permission.
    #[must_use]
    pub const fn notifications(&self) -> Notifications {
        self.notifications
    }

    /// The request that asks for the permission; `None` when it was asked
    /// or granted. `asks` is whether the platform asks at all: when it does
    /// not, the permission counts as granted.
    pub const fn ask_notifications(&mut self, asks: bool) -> Option<Request> {
        match self.notifications {
            Notifications::NotAsked | Notifications::Denied => {
                if asks {
                    self.notifications = Notifications::Asking;
                    Some(Request::RequestPermission(Permission::Notifications))
                } else {
                    self.notifications = Notifications::Granted;
                    None
                }
            }
            Notifications::Asking | Notifications::Granted => None,
        }
    }

    /// The end of the permission request.
    pub fn answered(&mut self, tag: Tag, answer: &Answer) {
        if tag != NOTIFICATIONS_TAG || self.notifications != Notifications::Asking {
            return;
        }
        let granted = matches!(
            answer,
            Answer::Done | Answer::Event(Event::PermissionAnswered { granted: true, .. })
        );
        self.notifications = if granted {
            Notifications::Granted
        } else {
            Notifications::Denied
        };
    }

    /// Opens the URL prompt on `text`.
    pub fn prompt(&mut self, text: String) {
        self.prompt = Some(text);
    }

    /// Closes the URL prompt.
    pub fn close_prompt(&mut self) {
        self.prompt = None;
    }

    /// The text of the open URL prompt.
    #[must_use]
    pub fn url_prompt(&self) -> Option<&str> {
        self.prompt.as_deref()
    }
}

#[cfg(test)]
mod tests;
