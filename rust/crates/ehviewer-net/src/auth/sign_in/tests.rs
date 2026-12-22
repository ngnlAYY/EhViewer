use super::parse;
use crate::Error;

const SUCCESS: &str = include_str!("../../../test_data/auth/sign_in_success.html");
const PRIMARY_ERROR: &str = include_str!("../../../test_data/auth/sign_in_error.html");
const SECONDARY_ERROR: &str = include_str!("../../../test_data/auth/sign_in_error_secondary.html");
#[test]
fn parses_success_and_both_server_error_shapes() {
    assert_eq!(
        parse(SUCCESS)
            .expect("success fixture should parse")
            .username,
        "Reader"
    );
    assert_eq!(
        parse(PRIMARY_ERROR),
        Err(Error::Invalid("Wrong password".to_owned()))
    );
    assert_eq!(
        parse(SECONDARY_ERROR),
        Err(Error::Invalid("Account temporarily locked".to_owned()))
    );
}

#[test]
fn rejects_unknown_response_without_copying_html_into_the_error() {
    let html = "<!doctype html><html><body>unexpected secret body</body></html>";
    let error = parse(html).expect_err("unknown response must fail");
    assert_eq!(
        error,
        Error::Invalid("unrecognized sign-in response".to_owned())
    );
    assert!(!error.to_string().contains("secret body"));
}
