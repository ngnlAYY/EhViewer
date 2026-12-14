use crate::cookie::corpus;

#[test]
fn the_oracle_cases_match() {
    assert!(corpus::replay(|op| op.ends_with(":BASE64_ENCODING")) > 0);
}
