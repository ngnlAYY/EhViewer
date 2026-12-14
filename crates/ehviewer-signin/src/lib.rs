//! `SignIn` behavior: interaction reducer, logical-dp layout and the `WebView`
//! sign-in page.
//!
//! No platform and no I/O. No credentials, HTTP or session authority; the
//! `WebView` page reads only the cookie store's facts through a trait.

pub mod layout;
pub mod state;
pub mod web_page;
