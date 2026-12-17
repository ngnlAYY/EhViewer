//! The window's orientation and brightness.

/// The orientation the reader asks for.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Orientation {
    /// The system's default.
    Default,
    /// Rotation follows the sensor.
    Free,
    /// Portrait, following the sensor between the two portraits.
    Portrait,
    /// Landscape, following the sensor between the two landscapes.
    Landscape,
    /// Portrait only.
    LockedPortrait,
    /// Landscape only.
    LockedLandscape,
    /// Portrait upside down.
    ReversePortrait,
}

impl Orientation {
    /// The orientation a stored preference value names; an unknown value is
    /// the default.
    #[must_use]
    pub const fn from_preference(value: i32) -> Self {
        match value {
            1 => Self::Free,
            2 => Self::Portrait,
            3 => Self::Landscape,
            4 => Self::LockedPortrait,
            5 => Self::LockedLandscape,
            6 => Self::ReversePortrait,
            _ => Self::Default,
        }
    }

    /// The platform's requested-orientation constant
    /// (`ActivityInfo.SCREEN_ORIENTATION_*`).
    #[must_use]
    pub const fn flag(self) -> i32 {
        match self {
            Self::Default | Self::Free => -1,
            Self::Portrait => 7,
            Self::Landscape => 6,
            Self::LockedPortrait => 1,
            Self::LockedLandscape => 0,
            Self::ReversePortrait => 9,
        }
    }
}

/// The window brightness of the reader's setting, which runs from -75 to
/// 100.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Brightness {
    /// The system's brightness (the setting 0).
    System,
    /// The minimum brightness (a negative setting); the dimming overlay is
    /// the screen's.
    Minimum,
    /// A percentage of the full brightness, 1 to 100.
    Percent(u8),
}

impl Brightness {
    /// The brightness a setting value names.
    #[must_use]
    pub fn from_setting(value: i32) -> Self {
        match value {
            ..0 => Self::Minimum,
            0 => Self::System,
            _ => Self::Percent(u8::try_from(value.min(100)).unwrap_or(100)),
        }
    }

    /// The window's `screenBrightness`: -1 gives the system's, otherwise a
    /// fraction of the full brightness.
    #[must_use]
    pub fn window_value(self) -> f32 {
        match self {
            Self::System => -1.0,
            Self::Minimum => 0.01,
            Self::Percent(percent) => f32::from(percent) / 100.0,
        }
    }
}

#[cfg(test)]
mod tests;
