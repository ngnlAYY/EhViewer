//! The window's brightness.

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
