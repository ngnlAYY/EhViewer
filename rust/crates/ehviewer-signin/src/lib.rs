//! `SignIn` behavior: the interaction reducer and the `WebView` sign-in page.
//!
//! No platform and no I/O. No credentials, HTTP or session authority; the
//! `WebView` page reaches the cookie store only through a trait.

pub mod state;
pub mod web_page;
