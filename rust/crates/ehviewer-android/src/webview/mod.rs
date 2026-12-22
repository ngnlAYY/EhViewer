//! The sign-in page's `WebView`, owned by the activity.
//!
//! `Listeners` routes the page events of each `WebView` to the sink its owner
//! gave. On Android, `AndroidSurface` is the
//! [`ehviewer_signin::web_page::Surface`]: it creates the `WebView` on the
//! Java main thread, adds it to the activity's content over the native
//! surface in the area Rust gives in pixels, moves, navigates and removes it.
//! An empty area hides it, and a new activity gets a new `WebView` on the page
//! the old one showed. `WebPageClient`, a Java class of the APK, reports the
//! page callbacks through registered native methods, and `JarCookies` is the
//! cookie store the sign-in reads.

mod listeners;

#[cfg(target_os = "android")]
mod calls;
#[cfg(target_os = "android")]
mod native;
#[cfg(target_os = "android")]
mod surface;

pub use listeners::{Listeners, Sink};
#[cfg(target_os = "android")]
pub use surface::{AndroidSurface, JarCookies};
