//! The event pane the site shows on its pages, and the daily check for it.

use ehviewer_domain::daily::decide;

mod schedule;

pub use schedule::{OutOfDay, PERIOD, Schedule};

use crate::data::{Data, Handles, blocking};
use crate::error::Error;

/// The text of the event pane that announces a monster of the Hentai@Home
/// event.
const MONSTER_EVENT: &str = "You have encountered a monster!";

impl Data {
    /// The notice an event pane `html` becomes: the pane itself, unless the
    /// settings hide the monster event and the pane announces it.
    ///
    /// # Errors
    /// The error of reading the settings.
    pub fn event_notice(&self, html: String) -> Result<Option<String>, Error> {
        self.handles().event_notice(html)
    }

    /// Runs the daily event check: when the account is signed in (the stored
    /// setting, else `session_signed_in`) and no event pane was seen on the
    /// current UTC day, reads the news page. A news page with an event pane
    /// stores today as the day it was seen and yields its notice.
    ///
    /// # Errors
    /// The errors of the news read and of the settings.
    pub async fn check_dawn(&self, session_signed_in: bool) -> Result<Option<String>, Error> {
        let handles = self.handles();
        let decision = blocking(move || -> Result<_, Error> {
            Ok(decide(
                handles.settings.has_signed_in(session_signed_in)?,
                handles.settings.last_dawn_days()?,
                handles.clock.now_millis().div_euclid(1000),
            ))
        })
        .await??;
        if !decision.should_check {
            return Ok(None);
        }
        match self.engine.news(true).await? {
            Some(html) => {
                let handles = self.handles();
                blocking(move || {
                    handles.settings.set_last_dawn_days(decision.today)?;
                    handles.event_notice(html)
                })
                .await?
            }
            None => Ok(None),
        }
    }
}

impl Handles {
    pub(crate) fn event_notice(&self, html: String) -> Result<Option<String>, Error> {
        if self.settings.hide_hv_events()? && html.contains(MONSTER_EVENT) {
            Ok(None)
        } else {
            Ok(Some(html))
        }
    }

    /// Stores today as the day an event pane was seen and returns its notice.
    pub(crate) fn note_event(&self, html: String) -> Result<Option<String>, Error> {
        let today = decide(false, 0, self.clock.now_millis().div_euclid(1000)).today;
        self.settings.set_last_dawn_days(today)?;
        self.event_notice(html)
    }
}
