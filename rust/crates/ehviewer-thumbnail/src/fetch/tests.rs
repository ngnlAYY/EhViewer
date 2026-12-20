use super::*;

#[test]
fn a_body_of_known_length_reserves_that_length() {
    assert_eq!(reserved(Some(4096), 1 << 20), 4096);
}

#[test]
fn a_body_of_unknown_length_reserves_nothing() {
    assert_eq!(reserved(None, 1 << 20), 0);
}

#[test]
fn a_length_over_the_limit_reserves_the_limit() {
    assert_eq!(reserved(Some(1 << 30), 1 << 20), 1 << 20);
    assert_eq!(reserved(Some(u64::MAX), 100), 100);
}
