//! The sign-in page the site serves, shown in a platform `WebView`.
//!
//! The platform owns the `WebView`; this module owns every decision about it:
//! where it sits ([`Area`]), how it is configured ([`Settings`]), what the
//! page's events mean ([`Page`]), when the user is signed in and what the
//! screen does next ([`Screen`], which runs the reducer of
//! `ehviewer_screen_rules::web_view_sign_in`).

mod page;
mod screen;

pub use page::{Area, Event, Page, SIGN_IN_URL, Settings};
pub use screen::{Cookies, Request, Screen, Surface};
