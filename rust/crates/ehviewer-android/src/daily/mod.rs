//! The daily check of the event pane as background work.
//!
//! The rules run on every target and are tested on the host; the platform
//! calls are `cfg(target_os = "android")`.
//!
//! A run ([`run`]) checks for an event pane and posts the [`Notice`] it becomes
//! through a [`Notifier`]; its [`Outcome`] goes to the scheduler. On Android,
//! `WorkManager` runs the unique periodic job (its schedule is planned by
//! `ehviewer_data::dawn::Schedule`) and `NotificationManagerCompat` shows the
//! notice. The Java class `DailyCheckWorker` only calls the native method the
//! application exports.

mod notice;
mod outcome;
mod run;

#[cfg(target_os = "android")]
mod notifier;
#[cfg(target_os = "android")]
mod work;

pub use notice::{CHANNEL_ID, CHANNEL_IMPORTANCE, NOTIFICATION_ID, Notice};
pub use outcome::Outcome;
pub use run::{Notifier, run};

#[cfg(target_os = "android")]
pub use notifier::{Notifications, Text};
#[cfg(target_os = "android")]
pub use work::{WORK_NAME, WORKER_CLASS, update};

#[cfg(test)]
mod tests;
