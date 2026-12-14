//! What the foreground service of the downloads decides, as data.
//!
//! A [`Service`] receives the commands the platform delivers (intents of
//! notifications, screens and the download buttons), runs them on the manager,
//! turns the manager's events into notification operations and answers after
//! each step whether the process must stay alive. The platform adapter owns
//! the foreground service, the notifications and any wake lock; it holds the
//! lock and the foreground state exactly while the answer is [`Keep::Hold`] and
//! restarts the service after the system killed it.

use std::sync::{Arc, Mutex};

use ehviewer_domain::contracts::GalleryItemSummary;

use crate::error::Error;
use crate::event::Event;
use crate::locks::Locked;
use crate::notification::{Notifier, Operation};
use crate::queue::Manager;

/// A command the service receives.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    /// Starts a gallery under a label, adding it to the list when needed.
    Start {
        /// The gallery.
        gallery: Box<GalleryItemSummary>,
        /// The label of a new download.
        label: Option<String>,
    },
    /// Starts the selected galleries.
    StartRange(Vec<i64>),
    /// Starts every idle or failed download.
    StartAll,
    /// Stops every download.
    StopAll,
    /// Forgets the downloads the notification of ended downloads counts.
    Clear,
}

/// Whether the service must keep the process alive.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Keep {
    /// A download runs or waits: stay in the foreground and hold the wake
    /// lock.
    Hold,
    /// Nothing runs or waits: release the lock and stop the service.
    Release,
}

/// What a step of the service asks of the platform.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    /// The notification operations, in order.
    pub operations: Vec<Operation>,
    /// Whether the service stays alive.
    pub keep: Keep,
}

/// The decisions of the download service.
pub struct Service {
    manager: Arc<Manager>,
    notifier: Mutex<Notifier>,
}

impl Service {
    /// A service over `manager`.
    #[must_use]
    pub fn new(manager: Arc<Manager>) -> Self {
        Self {
            manager,
            notifier: Mutex::new(Notifier::new()),
        }
    }

    /// The manager the commands run on.
    #[must_use]
    pub fn manager(&self) -> &Arc<Manager> {
        &self.manager
    }

    /// Whether to stay alive now: while a download runs or waits.
    #[must_use]
    pub fn keep(&self) -> Keep {
        if self.manager.is_idle() {
            Keep::Release
        } else {
            Keep::Hold
        }
    }

    /// The step of the service starting: the foreground notification that
    /// names the service.
    #[must_use]
    pub fn created(&self) -> Step {
        Step {
            operations: vec![self.notifier.locked().created()],
            keep: Keep::Hold,
        }
    }

    /// Runs `command` and decides whether to stay alive.
    ///
    /// # Errors
    /// The error of the manager.
    pub async fn handle(&self, command: Command) -> Result<Keep, Error> {
        match command {
            Command::Start { gallery, label } => {
                self.manager
                    .start_download(&gallery, label.as_deref())
                    .await?;
            }
            Command::StartRange(gallery_ids) => self.manager.start_range(&gallery_ids).await?,
            Command::StartAll => self.manager.start_all().await?,
            Command::StopAll => self.manager.stop_all().await?,
            Command::Clear => self.notifier.locked().clear(),
        }
        Ok(self.keep())
    }

    /// The operations an event of the manager asks for, and whether to stay
    /// alive.
    #[must_use]
    pub fn on_event(&self, event: &Event) -> Step {
        let prefer_japanese = self
            .manager
            .library()
            .settings()
            .is_ok_and(|settings| settings.japanese_title);
        Step {
            operations: self.notifier.locked().handle(event, prefer_japanese),
            keep: self.keep(),
        }
    }
}
