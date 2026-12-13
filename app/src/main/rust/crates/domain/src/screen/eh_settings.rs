//! The EH settings screen's steps: the original `EhScreen.kt`.
//!
//! The account row asks whether to sign out and shows the identity cookies;
//! when `ExHentai`'s cookie is set, the dialog's other button clears it
//! instead. The default favourites row lists "disabled", local favourites
//! and, signed in, the ten cloud slots, with the stored one checked, and its
//! summary names the stored slot. The news time row picks an hour and a
//! minute of the stored time and stores the picked one, without seconds.
//!
//! The other rows are preferences that `Settings` backs (C3). The screen
//! keeps nothing between taps, so each answer depends only on the facts its
//! action carries. The cookies stay in Android; only whether `ExHentai`'s is
//! set crosses.

use serde::{Deserialize, Serialize};

use crate::contracts::{ApiEnvelope, RustError};

/// The V1 contract version.
pub const API_VERSION: u8 = 1;
/// The envelope's module name.
pub const MODULE: &str = "ehScreen";
/// The largest request accepted, in CBOR bytes: a version, an action and a
/// few numbers.
pub const MAX_REQUEST_BYTES: usize = 1024;
const INVALID_REQUEST: &str = "Invalid EH screen request";

/// The cloud favourite slots.
const FAVORITE_SLOTS: i32 = 10;
/// The stored slot of local favourites.
const LOCAL_SLOT: i32 = -1;
/// The picker's rows before the cloud slots: "disabled" and local favourites.
const FIXED_ROWS: i32 = 2;
const SECONDS_PER_HOUR: i32 = 3600;
const SECONDS_PER_MINUTE: i32 = 60;

/// What happened on the screen, or to an effect Android ran.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum EhScreenAction {
    /// The default favourites row shows the stored `slot`.
    FavSlotShown,
    /// The account row; `igneous` says whether `ExHentai`'s cookie is set.
    AccountTapped,
    /// The user confirmed signing out.
    SignOutConfirmed,
    /// The dialog's button that clears `ExHentai`'s cookie.
    IgneousCleared,
    /// The default favourites row, with the stored `slot` and `signedIn`.
    FavSlotTapped,
    /// The picker's row at `index`.
    FavSlotPicked,
    /// The news time row, with the stored `secondOfDay`.
    NewsTimeTapped,
    /// The picked `hour` and `minute`.
    NewsTimePicked,
}

/// A V1 request.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EhScreenRequest {
    /// Protocol version.
    pub version: u8,
    /// What happened.
    pub action: EhScreenAction,
    /// `favSlotShown`, `favSlotTapped`: the stored default favourites slot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slot: Option<i32>,
    /// `favSlotTapped`: whether the user is signed in.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub signed_in: bool,
    /// `accountTapped`: whether `ExHentai`'s cookie is set.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub igneous: bool,
    /// `favSlotPicked`: the picked row.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub index: Option<i32>,
    /// `newsTimeTapped`: the stored time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub second_of_day: Option<i32>,
    /// `newsTimePicked`: the picked hour.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hour: Option<i32>,
    /// `newsTimePicked`: the picked minute.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minute: Option<i32>,
}

/// What the default favourites row's summary says.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum FavSlotSummaryKind {
    /// Local favourites.
    Local,
    /// The name of the cloud slot `slot`.
    Slot,
    /// The warning about favourite notes, for any other value, "disabled"
    /// included.
    Warning,
}

/// The default favourites row's summary.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FavSlotSummary {
    /// What it says.
    pub kind: FavSlotSummaryKind,
    /// `slot`: the cloud slot it names.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slot: Option<i32>,
}

/// What Android runs.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum EhScreenEffectKind {
    /// Ask whether to sign out, showing the identity cookies, with the button
    /// that clears `ExHentai`'s cookie when `clearIgneous`; report
    /// `signOutConfirmed` or `igneousCleared`.
    ConfirmSignOut,
    /// Sign out.
    SignOut,
    /// Clear `ExHentai`'s cookie.
    ClearIgneous,
    /// Pick from "disabled", local favourites and the first `favorites`
    /// cloud slots, the row at `selected` checked; report `favSlotPicked`.
    PickFavSlot,
    /// Store `slot` as the default favourites slot.
    StoreFavSlot,
    /// Pick a time, starting at `hour` and `minute`; report
    /// `newsTimePicked`.
    PickNewsTime,
    /// Store `secondOfDay` as the news time.
    StoreNewsTime,
}

/// One effect.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EhScreenEffect {
    /// What to run.
    pub kind: EhScreenEffectKind,
    /// `confirmSignOut`: whether to offer clearing `ExHentai`'s cookie.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub clear_igneous: bool,
    /// `pickFavSlot`: how many cloud slots to list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub favorites: Option<i32>,
    /// `pickFavSlot`: the checked row, which may be none of them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selected: Option<i32>,
    /// `storeFavSlot`: the slot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slot: Option<i32>,
    /// `pickNewsTime`: the hour.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hour: Option<i32>,
    /// `pickNewsTime`: the minute.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minute: Option<i32>,
    /// `storeNewsTime`: the time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub second_of_day: Option<i32>,
}

/// A V1 answer.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EhScreenPlan {
    /// `favSlotShown`: the row's summary.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fav_slot: Option<FavSlotSummary>,
    /// What Android runs, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub effects: Vec<EhScreenEffect>,
}

/// Runs one V1 request.
#[must_use]
pub fn build_envelope(request: &EhScreenRequest) -> ApiEnvelope<EhScreenPlan> {
    match plan(request) {
        Some(plan) => ApiEnvelope::ok(API_VERSION, MODULE, plan),
        None => ApiEnvelope::err(
            API_VERSION,
            MODULE,
            RustError::Error(INVALID_REQUEST.to_owned()),
        ),
    }
}

/// Whether `request` carries exactly the fields its action reads.
fn carries_only_its_fields(request: &EhScreenRequest) -> bool {
    use EhScreenAction::{
        AccountTapped, FavSlotPicked, FavSlotShown, FavSlotTapped, IgneousCleared, NewsTimePicked,
        NewsTimeTapped, SignOutConfirmed,
    };
    let fields = (
        request.slot.is_some(),
        request.index.is_some(),
        request.second_of_day.is_some(),
        request.hour.is_some(),
        request.minute.is_some(),
    );
    (request.action == AccountTapped || !request.igneous)
        && (request.action == FavSlotTapped || !request.signed_in)
        && match request.action {
            FavSlotShown | FavSlotTapped => fields == (true, false, false, false, false),
            AccountTapped | SignOutConfirmed | IgneousCleared => {
                fields == (false, false, false, false, false)
            }
            FavSlotPicked => fields == (false, true, false, false, false),
            NewsTimeTapped => fields == (false, false, true, false, false),
            NewsTimePicked => fields == (false, false, false, true, true),
        }
}

/// The original's `when`: local favourites, a cloud slot (`0..9`, both
/// ends included) or the warning.
fn summary(slot: i32) -> FavSlotSummary {
    match slot {
        LOCAL_SLOT => FavSlotSummary {
            kind: FavSlotSummaryKind::Local,
            slot: None,
        },
        0..FAVORITE_SLOTS => FavSlotSummary {
            kind: FavSlotSummaryKind::Slot,
            slot: Some(slot),
        },
        _ => FavSlotSummary {
            kind: FavSlotSummaryKind::Warning,
            slot: None,
        },
    }
}

/// An effect without fields; the effects with some fill them in.
const fn effect(kind: EhScreenEffectKind) -> EhScreenEffect {
    EhScreenEffect {
        kind,
        clear_igneous: false,
        favorites: None,
        selected: None,
        slot: None,
        hour: None,
        minute: None,
        second_of_day: None,
    }
}

fn plan(request: &EhScreenRequest) -> Option<EhScreenPlan> {
    if request.version != API_VERSION || !carries_only_its_fields(request) {
        return None;
    }
    let mut plan = EhScreenPlan::default();
    let next = match request.action {
        EhScreenAction::FavSlotShown => {
            plan.fav_slot = Some(summary(request.slot?));
            None
        }
        EhScreenAction::AccountTapped => Some(EhScreenEffect {
            clear_igneous: request.igneous,
            ..effect(EhScreenEffectKind::ConfirmSignOut)
        }),
        EhScreenAction::SignOutConfirmed => Some(effect(EhScreenEffectKind::SignOut)),
        EhScreenAction::IgneousCleared => Some(effect(EhScreenEffectKind::ClearIgneous)),
        EhScreenAction::FavSlotTapped => Some(EhScreenEffect {
            favorites: Some(if request.signed_in { FAVORITE_SLOTS } else { 0 }),
            // Kotlin's `Int` addition, which wraps.
            selected: Some(request.slot?.wrapping_add(FIXED_ROWS)),
            ..effect(EhScreenEffectKind::PickFavSlot)
        }),
        EhScreenAction::FavSlotPicked => {
            let index = request.index?;
            if !(0..FIXED_ROWS + FAVORITE_SLOTS).contains(&index) {
                return None;
            }
            Some(EhScreenEffect {
                slot: Some(index - FIXED_ROWS),
                ..effect(EhScreenEffectKind::StoreFavSlot)
            })
        }
        EhScreenAction::NewsTimeTapped => {
            // `LocalTime.fromSecondOfDay` takes a time of day only.
            let second = request.second_of_day?;
            if !(0..24 * SECONDS_PER_HOUR).contains(&second) {
                return None;
            }
            Some(EhScreenEffect {
                hour: Some(second / SECONDS_PER_HOUR),
                minute: Some(second % SECONDS_PER_HOUR / SECONDS_PER_MINUTE),
                ..effect(EhScreenEffectKind::PickNewsTime)
            })
        }
        EhScreenAction::NewsTimePicked => {
            let (hour, minute) = (request.hour?, request.minute?);
            if !(0..24).contains(&hour) || !(0..60).contains(&minute) {
                return None;
            }
            Some(EhScreenEffect {
                second_of_day: Some(hour * SECONDS_PER_HOUR + minute * SECONDS_PER_MINUTE),
                ..effect(EhScreenEffectKind::StoreNewsTime)
            })
        }
    };
    plan.effects.extend(next);
    Some(plan)
}

#[cfg(test)]
mod tests;
