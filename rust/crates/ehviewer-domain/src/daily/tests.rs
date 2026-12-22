use super::decide;

#[test]
fn checks_only_signed_in_users_on_a_new_utc_day() {
    let now = 11 * 86_400;
    assert!(!decide(false, 10, now).should_check);
    assert!(decide(true, 10, now).should_check);
    assert!(!decide(true, 11, now).should_check);
}

#[test]
fn epoch_day_truncates_toward_zero() {
    assert_eq!(decide(true, -1, -1).today, 0);
}
