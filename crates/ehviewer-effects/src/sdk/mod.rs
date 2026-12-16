//! What the platform's API level decides.

/// An Android API level.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Sdk(u32);

impl Sdk {
    /// The API level `level`.
    #[must_use]
    pub const fn new(level: u32) -> Self {
        Self(level)
    }

    /// The level as a number.
    #[must_use]
    pub const fn level(self) -> u32 {
        self.0
    }

    /// Whether images are saved through scoped storage (Android 10 and
    /// later); before it the application asks for storage access.
    #[must_use]
    pub const fn scoped_storage(self) -> bool {
        self.0 >= 29
    }

    /// Whether the application announces a copy itself: the system announces
    /// it from Android 13.
    #[must_use]
    pub const fn announces_copy(self) -> bool {
        self.0 < 33
    }

    /// Whether the clipboard accepts the sensitive mark (Android 13 and
    /// later).
    #[must_use]
    pub const fn marks_sensitive_clips(self) -> bool {
        self.0 >= 33
    }

    /// Whether the system classifies clipboard text (Android 12 and later).
    #[must_use]
    pub const fn classifies_clipboard(self) -> bool {
        self.0 >= 31
    }

    /// Whether the internet connectivity panel exists (Android 10 and later).
    #[must_use]
    pub const fn internet_panel(self) -> bool {
        self.0 >= 29
    }

    /// Whether the open-by-default settings screen exists (Android 12 and
    /// later).
    #[must_use]
    pub const fn open_by_default_settings(self) -> bool {
        self.0 >= 31
    }

    /// Whether the platform keeps the verification state of the application's
    /// links (Android 12 and later).
    #[must_use]
    pub const fn verifies_app_links(self) -> bool {
        self.0 >= 31
    }

    /// Whether showing notifications needs the user's permission (Android 13
    /// and later).
    #[must_use]
    pub const fn requests_notification_permission(self) -> bool {
        self.0 >= 33
    }

    /// Whether writing the pictures directory needs the storage permission
    /// (before Android 10).
    #[must_use]
    pub const fn requests_storage_permission(self) -> bool {
        !self.scoped_storage()
    }
}

#[cfg(test)]
mod tests;
