//! The daily check of the event pane as background work.
//!
//! The rules run on every target and are tested on the host; the platform
//! calls are `cfg(target_os = "android")`.
//!
//! - `outcome`: [`Outcome`], what a run reports to the scheduler.
//! - `notice`: [`Notice`] and the constants of the notification a found event
//!   pane becomes.
//! - `run`: [`run`] runs one check and posts its notice through a [`Notifier`].
//! - `work` and `notifier` reach the platform through JNI: `WorkManager` for
//!   the unique periodic job (its [`Schedule` ](ehviewer_data::dawn::Schedule) is
//!   planned by `ehviewer-data`), `NotificationManagerCompat` for the notice. The
//!   Java class `DailyCheckWorker` only calls the native method the
//!   application exports.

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
