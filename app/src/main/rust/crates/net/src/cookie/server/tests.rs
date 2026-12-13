use crate::cookie::corpus;

#[test]
fn the_oracle_cases_match() {
    assert!(corpus::replay(|op| matches!(op, "split" | "setcookie" | "digits")) > 0);
}
