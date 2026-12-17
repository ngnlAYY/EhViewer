//! Sign-in response parsing.

use ehviewer_domain::contracts::SignInIdentity;

use crate::Error;

const INVALID_RESPONSE: &str = "unrecognized sign-in response";

/// Parses the forum sign-in response into the authenticated identity.
///
/// # Errors
///
/// Returns [`Error::Failed`] with the server-provided message when sign-in is
/// rejected. An unrecognized response also returns [`Error::Failed`] and must
/// be presented without logging its HTML.
pub fn parse(html: &str) -> Result<SignInIdentity, Error> {
    if let Some(captures) = regex!(r"<p>You are now logged in as: (.+?)<").captures(html) {
        return Ok(SignInIdentity {
            username: captures[1].to_owned(),
        });
    }

    let error = regex!(
        r#"<h4>The error returned was:</h4>\s*<p>(.+?)</p>|<span class="postcolor">(.+?)</span>"#
    )
    .captures(html)
    .and_then(|captures| captures.get(1).or_else(|| captures.get(2)))
    .map(|capture| capture.as_str().to_owned());
    Err(Error::Failed(
        error.unwrap_or_else(|| INVALID_RESPONSE.to_owned()),
    ))
}

#[cfg(test)]
mod tests {
    use super::parse;
    use crate::Error;

    const SUCCESS: &str = include_str!("../../test_data/auth/sign_in_success.html");
    const PRIMARY_ERROR: &str = include_str!("../../test_data/auth/sign_in_error.html");
    const SECONDARY_ERROR: &str = include_str!("../../test_data/auth/sign_in_error_secondary.html");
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
            Err(Error::Failed("Wrong password".to_owned()))
        );
        assert_eq!(
            parse(SECONDARY_ERROR),
            Err(Error::Failed("Account temporarily locked".to_owned()))
        );
    }

    #[test]
    fn rejects_unknown_response_without_copying_html_into_the_error() {
        let html = "<!doctype html><html><body>unexpected secret body</body></html>";
        let error = parse(html).expect_err("unknown response must fail");
        assert_eq!(
            error,
            Error::Failed("unrecognized sign-in response".to_owned())
        );
        assert!(!error.to_string().contains("secret body"));
    }
}
