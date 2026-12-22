//! The sign-in page the site serves, shown in a platform `WebView`.
//!
//! The platform owns the `WebView`; this module owns every decision about it:
//! where it sits ([`Area`]), how it is configured ([`Settings`]), what the
//! page's events mean ([`Page`]), when the user is signed in and what the
//! screen does next ([`Screen`], which runs the reducer of
//! `ehviewer_screen_rules::web_view_sign_in`).
//!
//! The `WebView` is shown once the session attempt began and the UI gave an
//! area, moved when the area changes (an empty one hides it) and removed when
//! the sign-in ended. Back
//! navigates inside the page while it has history. The page's loading state
//! feeds the reducer each time it changes between loading and finished; the
//! cookie store's facts are read only when a page finished.

mod page;
mod screen;

pub use page::{Area, Event, Page, SIGN_IN_URL, Settings};
pub use screen::{Cookies, Request, Screen, Surface};
