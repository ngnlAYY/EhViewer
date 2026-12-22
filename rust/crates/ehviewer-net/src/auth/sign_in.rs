//! Sign-in response parsing.

use ehviewer_domain::contracts::SignInIdentity;

use crate::Error;

const INVALID_RESPONSE: &str = "unrecognized sign-in response";

/// Parses the forum sign-in response into the authenticated identity.
///
/// # Errors
///
/// Returns [`Error::Invalid`] with the server-provided message when sign-in is
/// rejected. An unrecognized response also returns [`Error::Invalid`] and must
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
    Err(Error::Invalid(
        error.unwrap_or_else(|| INVALID_RESPONSE.to_owned()),
    ))
}

#[cfg(test)]
mod tests;
