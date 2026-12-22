use super::{Action, Effect, Error, FavSlotSummary, Plan, update};

use Action::{
    AccountTapped, FavSlotPicked, FavSlotShown, FavSlotTapped, IgneousCleared, NewsTimePicked,
    NewsTimeTapped, SignOutConfirmed,
};
use Effect::{
    ClearIgneous, ConfirmSignOut, PickFavSlot, PickNewsTime, SignOut, StoreFavSlot, StoreNewsTime,
};

/// 08:30:15.
const NEWS_TIME: i32 = 8 * 3600 + 30 * 60 + 15;

fn only_effect(action: Action) -> Effect {
    let plan = update(action).expect("a plan");
    assert_eq!(plan.fav_slot, None);
    assert_eq!(plan.effects.len(), 1, "{action:?}");
    plan.effects[0]
}

const fn tapped(slot: i32, signed_in: bool) -> Action {
    FavSlotTapped { slot, signed_in }
}

#[test]
fn the_summary_names_local_favourites_a_cloud_slot_or_warns() {
    let summary = |slot| update(FavSlotShown { slot });
    let says = |summary| {
        Ok(Plan {
            fav_slot: Some(summary),
            effects: Vec::new(),
        })
    };
    assert_eq!(summary(-1), says(FavSlotSummary::Local));
    assert_eq!(summary(0), says(FavSlotSummary::Slot(0)));
    assert_eq!(summary(9), says(FavSlotSummary::Slot(9)));
    // "Disabled" (the default, -2) shows the warning.
    for slot in [-2, 10, i32::MIN, i32::MAX] {
        assert_eq!(summary(slot), says(FavSlotSummary::Warning), "{slot}");
    }
}

#[test]
fn the_account_row_asks_and_offers_to_clear_igneous_when_set() {
    for igneous in [true, false] {
        assert_eq!(
            only_effect(AccountTapped { igneous }),
            ConfirmSignOut {
                clear_igneous: igneous
            }
        );
    }
    assert_eq!(only_effect(SignOutConfirmed), SignOut);
    assert_eq!(only_effect(IgneousCleared), ClearIgneous);
}

#[test]
fn the_favourites_picker_lists_the_cloud_slots_when_signed_in() {
    let pick = |favorites, selected| PickFavSlot {
        favorites,
        selected,
    };
    assert_eq!(only_effect(tapped(-2, true)), pick(10, 0));
    assert_eq!(only_effect(tapped(-1, false)), pick(0, 1));
    // A slot the list does not have checks no row; the sum wraps.
    assert_eq!(only_effect(tapped(9, false)), pick(0, 11));
    assert_eq!(only_effect(tapped(i32::MAX, true)), pick(10, i32::MIN + 1));
    let store = |slot| StoreFavSlot { slot };
    let picked = |index| FavSlotPicked { index };
    assert_eq!(only_effect(picked(0)), store(-2));
    assert_eq!(only_effect(picked(1)), store(-1));
    assert_eq!(only_effect(picked(11)), store(9));
    assert_eq!(update(picked(12)), Err(Error::FavSlotRow(12)));
    assert_eq!(update(picked(-1)), Err(Error::FavSlotRow(-1)));
}

#[test]
fn the_news_time_picks_hours_and_minutes_and_drops_the_seconds() {
    let pick = |hour, minute| PickNewsTime { hour, minute };
    let tapped = |second_of_day| NewsTimeTapped { second_of_day };
    assert_eq!(only_effect(tapped(NEWS_TIME)), pick(8, 30));
    assert_eq!(only_effect(tapped(0)), pick(0, 0));
    assert_eq!(only_effect(tapped(86_399)), pick(23, 59));
    assert_eq!(update(tapped(86_400)), Err(Error::SecondOfDay(86_400)));
    assert_eq!(update(tapped(-1)), Err(Error::SecondOfDay(-1)));
    let store = |second_of_day| StoreNewsTime { second_of_day };
    let picked = |hour, minute| NewsTimePicked { hour, minute };
    assert_eq!(only_effect(picked(8, 30)), store(30_600));
    assert_eq!(only_effect(picked(0, 0)), store(0));
    assert_eq!(only_effect(picked(23, 59)), store(86_340));
    for (hour, minute) in [(24, 0), (-1, 0), (0, 60), (0, -1)] {
        assert_eq!(
            update(picked(hour, minute)),
            Err(Error::Time { hour, minute })
        );
    }
}

#[test]
fn errors_say_what_was_out_of_range() {
    assert_eq!(
        Error::FavSlotRow(12).to_string(),
        "no favourites picker row 12"
    );
    assert_eq!(
        Error::SecondOfDay(-1).to_string(),
        "-1 is not a second of the day"
    );
    assert_eq!(
        Error::Time {
            hour: 24,
            minute: 0
        }
        .to_string(),
        "24:0 is not a time of day"
    );
}
