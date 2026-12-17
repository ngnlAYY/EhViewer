//! The reader's stored options as typed values: the screen orientation and
//! the tap inversion.

/// The screen orientation the reader asks for.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Orientation {
    /// The system's choice.
    Default,
    /// Free rotation.
    Free,
    /// Portrait, following the sensor.
    Portrait,
    /// Landscape, following the sensor.
    Landscape,
    /// Portrait, locked.
    LockedPortrait,
    /// Landscape, locked.
    LockedLandscape,
    /// Portrait upside down.
    ReversePortrait,
}

impl Orientation {
    /// Every orientation, in the order of its stored value.
    pub const ALL: [Self; 7] = [
        Self::Default,
        Self::Free,
        Self::Portrait,
        Self::Landscape,
        Self::LockedPortrait,
        Self::LockedLandscape,
        Self::ReversePortrait,
    ];

    /// The orientation a stored value names; any other value is
    /// [`Orientation::Default`].
    #[must_use]
    pub fn from_preference(value: i32) -> Self {
        usize::try_from(value)
            .ok()
            .and_then(|index| Self::ALL.get(index))
            .copied()
            .unwrap_or(Self::Default)
    }

    /// The value the orientation is stored as.
    #[must_use]
    pub const fn preference(self) -> i32 {
        match self {
            Self::Default => 0,
            Self::Free => 1,
            Self::Portrait => 2,
            Self::Landscape => 3,
            Self::LockedPortrait => 4,
            Self::LockedLandscape => 5,
            Self::ReversePortrait => 6,
        }
    }

    /// The Android `requestedOrientation` value that applies the orientation.
    #[must_use]
    pub fn requested_orientation(self) -> i32 {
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

/// Which tap zones swap sides.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TapInversion {
    /// No zone swaps.
    None,
    /// Left and right swap.
    Horizontal,
    /// Top and bottom swap.
    Vertical,
    /// Both pairs swap.
    Both,
}

impl TapInversion {
    /// The inversion a stored value names; `None` outside `0..=3`.
    #[must_use]
    pub fn from_preference(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::None),
            1 => Some(Self::Horizontal),
            2 => Some(Self::Vertical),
            3 => Some(Self::Both),
            _ => None,
        }
    }

    /// Whether left and right swap.
    #[must_use]
    pub fn horizontal(self) -> bool {
        matches!(self, Self::Horizontal | Self::Both)
    }

    /// Whether top and bottom swap.
    #[must_use]
    pub fn vertical(self) -> bool {
        matches!(self, Self::Vertical | Self::Both)
    }
}

#[cfg(test)]
mod tests;
