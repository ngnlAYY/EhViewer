//! The EH settings screen's steps.
//!
//! The account row asks whether to sign out and shows the identity cookies;
//! when `ExHentai`'s cookie is set, the dialog's other button clears it
//! instead. The default favourites row lists "disabled", local favourites
//! and, signed in, the ten cloud slots, with the stored one checked, and its
//! summary names the stored slot. The news time row picks an hour and a
//! minute of the stored time and stores the picked one, without seconds.
//!
//! The other rows are preferences that `Settings` backs. The screen keeps
//! nothing between taps, so each answer depends only on the facts its action
//! carries. The cookies stay with the caller; only whether `ExHentai`'s is
//! set crosses.

use ehviewer_domain::entry_actions::LOCAL_FAVORITED;
use ehviewer_domain::settings::catalog::FAVORITE_SLOTS;
use std::fmt;

/// The cloud favourite slots.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    reason = "the site has ten categories"
)]
const SLOTS: i32 = FAVORITE_SLOTS as i32;
/// The picker's rows before the cloud slots: "disabled" and local favourites.
const FIXED_ROWS: i32 = 2;
const SECONDS_PER_HOUR: i32 = 3600;
const SECONDS_PER_MINUTE: i32 = 60;

/// What happened on the screen, or to an effect the caller ran.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Action {
    /// The default favourites row shows the stored slot.
    FavSlotShown {
        /// The stored default favourites slot.
        slot: i32,
    },
    /// The account row.
    AccountTapped {
        /// Whether `ExHentai`'s cookie is set.
        igneous: bool,
    },
    /// The user confirmed signing out.
    SignOutConfirmed,
    /// The dialog's button that clears `ExHentai`'s cookie.
    IgneousCleared,
    /// The default favourites row.
    FavSlotTapped {
        /// The stored default favourites slot.
        slot: i32,
        /// Whether the user is signed in.
        signed_in: bool,
    },
    /// The picker's row.
    FavSlotPicked {
        /// The picked row.
        index: i32,
    },
    /// The news time row.
    NewsTimeTapped {
        /// The stored time, in seconds of the day.
        second_of_day: i32,
    },
    /// A time was picked.
    NewsTimePicked {
        /// The picked hour.
        hour: i32,
        /// The picked minute.
        minute: i32,
    },
}

/// What the default favourites row's summary says.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FavSlotSummary {
    /// Local favourites.
    Local,
    /// The name of this cloud slot.
    Slot(i32),
    /// The warning about favourite notes, for any other value, "disabled"
    /// included.
    Warning,
}

/// What the caller runs.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Effect {
    /// Ask whether to sign out, showing the identity cookies; report
    /// `SignOutConfirmed` or `IgneousCleared`.
    ConfirmSignOut {
        /// Whether to offer the button that clears `ExHentai`'s cookie.
        clear_igneous: bool,
    },
    /// Sign out.
    SignOut,
    /// Clear `ExHentai`'s cookie.
    ClearIgneous,
    /// Pick from "disabled", local favourites and the first `favorites`
    /// cloud slots; report `FavSlotPicked`.
    PickFavSlot {
        /// How many cloud slots to list.
        favorites: i32,
        /// The checked row, which may be none of them.
        selected: i32,
    },
    /// Store `slot` as the default favourites slot.
    StoreFavSlot {
        /// The slot.
        slot: i32,
    },
    /// Pick a time, starting at `hour` and `minute`; report
    /// `NewsTimePicked`.
    PickNewsTime {
        /// The hour to start at.
        hour: i32,
        /// The minute to start at.
        minute: i32,
    },
    /// Store `second_of_day` as the news time.
    StoreNewsTime {
        /// The time, in seconds of the day.
        second_of_day: i32,
    },
}

/// What one action answers.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Plan {
    /// `FavSlotShown`: the row's summary.
    pub fav_slot: Option<FavSlotSummary>,
    /// What the caller runs, in order.
    pub effects: Vec<Effect>,
}

/// A value the platform or the user reported is out of range.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    /// The picker has no such row.
    FavSlotRow(i32),
    /// Not a time of day, in seconds.
    SecondOfDay(i32),
    /// Not a time of day, in hours and minutes.
    Time {
        /// The hour.
        hour: i32,
        /// The minute.
        minute: i32,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::FavSlotRow(index) => write!(f, "no favourites picker row {index}"),
            Self::SecondOfDay(second) => write!(f, "{second} is not a second of the day"),
            Self::Time { hour, minute } => write!(f, "{hour}:{minute} is not a time of day"),
        }
    }
}

impl std::error::Error for Error {}

/// Local favourites, a cloud slot (`0..9`, both ends included) or the
/// warning.
const fn summary(slot: i32) -> FavSlotSummary {
    match slot {
        LOCAL_FAVORITED => FavSlotSummary::Local,
        0..SLOTS => FavSlotSummary::Slot(slot),
        _ => FavSlotSummary::Warning,
    }
}

/// The answer to one action.
///
/// # Errors
///
/// Fails when a picked row or time is out of range.
pub fn update(action: Action) -> Result<Plan, Error> {
    let effect = match action {
        Action::FavSlotShown { slot } => {
            return Ok(Plan {
                fav_slot: Some(summary(slot)),
                effects: Vec::new(),
            });
        }
        Action::AccountTapped { igneous } => Effect::ConfirmSignOut {
            clear_igneous: igneous,
        },
        Action::SignOutConfirmed => Effect::SignOut,
        Action::IgneousCleared => Effect::ClearIgneous,
        Action::FavSlotTapped { slot, signed_in } => Effect::PickFavSlot {
            favorites: if signed_in { SLOTS } else { 0 },
            // The sum wraps: a slot the list does not have checks no row.
            selected: slot.wrapping_add(FIXED_ROWS),
        },
        Action::FavSlotPicked { index } => {
            if !(0..FIXED_ROWS + SLOTS).contains(&index) {
                return Err(Error::FavSlotRow(index));
            }
            Effect::StoreFavSlot {
                slot: index - FIXED_ROWS,
            }
        }
        Action::NewsTimeTapped { second_of_day } => {
            if !(0..24 * SECONDS_PER_HOUR).contains(&second_of_day) {
                return Err(Error::SecondOfDay(second_of_day));
            }
            Effect::PickNewsTime {
                hour: second_of_day / SECONDS_PER_HOUR,
                minute: second_of_day % SECONDS_PER_HOUR / SECONDS_PER_MINUTE,
            }
        }
        Action::NewsTimePicked { hour, minute } => {
            if !(0..24).contains(&hour) || !(0..60).contains(&minute) {
                return Err(Error::Time { hour, minute });
            }
            Effect::StoreNewsTime {
                second_of_day: hour * SECONDS_PER_HOUR + minute * SECONDS_PER_MINUTE,
            }
        }
    };
    Ok(Plan {
        fav_slot: None,
        effects: vec![effect],
    })
}

#[cfg(test)]
mod tests;
