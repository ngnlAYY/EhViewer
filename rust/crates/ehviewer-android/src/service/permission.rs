//! The permission that lets the service post notifications.

/// The runtime permission to post notifications.
pub const POST_NOTIFICATIONS: &str = "android.permission.POST_NOTIFICATIONS";

/// The first SDK level that asks the user for [`POST_NOTIFICATIONS`].
pub const FIRST_RUNTIME_SDK: u32 = 33;

/// What the screen layer does about the notification permission.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Requirement {
    /// The SDK level has no runtime permission; the notification settings of
    /// the system decide.
    NotRequested,
    /// The permission is granted.
    Granted,
    /// The screen layer asks the user for this permission before the first
    /// download starts.
    Ask(&'static str),
}

/// The requirement on `sdk` when the permission `granted` or not.
#[must_use]
pub const fn requirement(sdk: u32, granted: bool) -> Requirement {
    if sdk < FIRST_RUNTIME_SDK {
        Requirement::NotRequested
    } else if granted {
        Requirement::Granted
    } else {
        Requirement::Ask(POST_NOTIFICATIONS)
    }
}
