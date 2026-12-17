//! What the download list groups by.

use ehviewer_domain::download_catalog::DownloadFilterMode;

/// The grouping of the download list: by label or by artist.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Deserialize, serde::Serialize)]
pub enum FilterMode {
    /// Downloads are grouped by their label.
    Custom,
    /// Downloads are grouped by their artists.
    Artist,
}

impl FilterMode {
    /// The mode a new installation starts with.
    pub const DEFAULT: Self = Self::Artist;

    /// The stored flag.
    #[must_use]
    pub const fn flag(self) -> i32 {
        match self {
            Self::Custom => 0,
            Self::Artist => 1,
        }
    }

    /// The mode of a stored flag; `None` for an unknown flag.
    #[must_use]
    pub const fn from_flag(flag: i32) -> Option<Self> {
        match flag {
            0 => Some(Self::Custom),
            1 => Some(Self::Artist),
            _ => None,
        }
    }
}

impl From<FilterMode> for DownloadFilterMode {
    fn from(mode: FilterMode) -> Self {
        match mode {
            FilterMode::Custom => Self::Custom,
            FilterMode::Artist => Self::Artist,
        }
    }
}

#[cfg(test)]
mod tests;
