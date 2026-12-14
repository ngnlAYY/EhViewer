//! The actions of the app shortcuts.

use ehviewer_download::service::Command;

/// What an app shortcut does to the downloads.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Shortcut {
    /// Starts every idle or failed download.
    StartAll,
    /// Stops every download.
    StopAll,
}

impl Shortcut {
    /// The action of the intent the shortcut starts `ShortcutsActivity` with.
    #[must_use]
    pub const fn action(self) -> &'static str {
        match self {
            Self::StartAll => "start_all",
            Self::StopAll => "stop_all",
        }
    }

    /// The shortcut an intent action names; `None` for any other action.
    #[must_use]
    pub fn from_action(action: &str) -> Option<Self> {
        [Self::StartAll, Self::StopAll]
            .into_iter()
            .find(|shortcut| shortcut.action() == action)
    }

    /// The download service command the shortcut sends.
    #[must_use]
    pub const fn command(self) -> Command {
        match self {
            Self::StartAll => Command::StartAll,
            Self::StopAll => Command::StopAll,
        }
    }
}
