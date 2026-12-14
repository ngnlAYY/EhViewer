use super::InvalidInput;

#[test]
fn the_error_displays_a_fixed_message() {
    assert_eq!(InvalidInput.to_string(), "invalid input");
}
