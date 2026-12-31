//! The platform effects the screens request, independent of the UI toolkit.

pub mod clipboard;
pub mod document;
pub mod event;
pub mod gallery;
pub mod language;
pub mod mime;
pub mod port;
#[cfg(any(test, feature = "testing"))]
pub mod recorder;
pub mod request;
pub mod sdk;
pub mod settings;
pub mod share;
pub mod window;
