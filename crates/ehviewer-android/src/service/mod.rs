//! The foreground service of the downloads.
//!
//! The rules run on every target and are tested on the host; the platform
//! calls are `cfg(target_os = "android")`.
//!
//! - `intent`: the requests the service receives and the targets of the
//!   notification intents.
//! - `permission`: whether the screen layer must ask for the notification
//!   permission.
//! - `pacing`: one post per slot and interval, the latest winning.
//! - `adapter`: [`Platform`], the calls the adapter makes, and [`Adapter`],
//!   which applies the steps of the download service to a platform: paced
//!   notifications, the wake lock and the stop.
//! - `controller`: [`Controller`] follows the events through the life of
//!   the service and queues the commands the screens send.
//! - `text`: notification texts rendered from string and plural resources.
//! - `native`, `system`, `builder` and `resources` reach the platform
//!   through JNI; the Java class `DownloadService` only forwards its
//!   lifecycle to the registered native methods.

mod adapter;
mod controller;
mod intent;
mod pacing;
mod permission;
mod text;

#[cfg(target_os = "android")]
mod builder;
#[cfg(target_os = "android")]
mod native;
#[cfg(target_os = "android")]
mod resources;
#[cfg(target_os = "android")]
mod system;

pub use adapter::{Adapter, Platform};
pub use controller::{Controller, Downloads};
pub use intent::{
    ACTIVITY_CLASS, CLEAR_EXTRA, GALLERY_ID_EXTRA, OPEN_DOWNLOADS_ACTION, OpenDownloads, Request,
    SERVICE_CLASS, Target, target,
};
pub use pacing::{Pacer, slot};
pub use permission::{FIRST_RUNTIME_SDK, POST_NOTIFICATIONS, Requirement, requirement};
pub use text::{Argument, Name, Resources, Unit, render};

#[cfg(target_os = "android")]
pub use native::{AndroidController, controller, install};
#[cfg(target_os = "android")]
pub use system::System;

#[cfg(test)]
mod tests;
