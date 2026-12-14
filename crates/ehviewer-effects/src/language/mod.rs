//! The application's language.

/// The setting value that follows the system's language.
const SYSTEM: &str = "system";

/// The language the application shows its text in.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AppLanguage {
    /// The system's language.
    System,
    /// A language tag such as `ja` or `zh-CN`.
    Tag(String),
}

impl AppLanguage {
    /// The language a stored setting names: `system` or a tag.
    #[must_use]
    pub fn from_setting(setting: &str) -> Self {
        if setting == SYSTEM {
            Self::System
        } else {
            Self::Tag(setting.to_owned())
        }
    }

    /// The setting value of the language.
    #[must_use]
    pub fn setting(&self) -> &str {
        match self {
            Self::System => SYSTEM,
            Self::Tag(tag) => tag,
        }
    }

    /// The language of the first application locale: none is the system's,
    /// Chinese and Norwegian Bokmal keep their country (`zh-CN`, `nb-NO`),
    /// any other language is its code alone.
    #[must_use]
    pub fn from_locale(language: Option<&str>, country: &str) -> Self {
        match language {
            None => Self::System,
            Some(language @ ("zh" | "nb")) if !country.is_empty() => {
                Self::Tag(format!("{language}-{country}"))
            }
            Some(language) => Self::Tag(language.to_owned()),
        }
    }

    /// The tag to hand to the platform, or `None` for the system's language.
    #[must_use]
    pub const fn tag(&self) -> Option<&str> {
        match self {
            Self::System => None,
            Self::Tag(tag) => Some(tag.as_str()),
        }
    }
}

#[cfg(test)]
mod tests;
