//! The system settings screens the application opens.

use crate::sdk::Sdk;

/// A system settings screen.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Screen {
    /// The application's open-by-default (app links) settings.
    OpenByDefault,
    /// The application's details.
    ApplicationDetails,
    /// The internet connectivity panel.
    InternetPanel,
}

impl Screen {
    /// The intent action that opens the screen.
    #[must_use]
    pub const fn action(self) -> &'static str {
        match self {
            Self::OpenByDefault => "android.settings.APP_OPEN_BY_DEFAULT_SETTINGS",
            Self::ApplicationDetails => "android.settings.APPLICATION_DETAILS_SETTINGS",
            Self::InternetPanel => "android.settings.panel.action.INTERNET_CONNECTIVITY",
        }
    }

    /// The intent data for the application `package`: the screens of one
    /// application name it; the panel takes none.
    #[must_use]
    pub fn data(self, package: &str) -> Option<String> {
        match self {
            Self::OpenByDefault | Self::ApplicationDetails => Some(format!("package:{package}")),
            Self::InternetPanel => None,
        }
    }

    /// Whether the platform at `sdk` has the screen.
    #[must_use]
    pub const fn available(self, sdk: Sdk) -> bool {
        match self {
            Self::OpenByDefault => sdk.open_by_default_settings(),
            Self::ApplicationDetails => true,
            Self::InternetPanel => sdk.internet_panel(),
        }
    }
}

#[cfg(test)]
mod tests;
