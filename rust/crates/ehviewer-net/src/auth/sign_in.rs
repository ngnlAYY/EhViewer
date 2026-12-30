//! Sign-in response parsing.

use ehviewer_domain::contracts::SignInIdentity;

use crate::Error;
use crate::text::unescape;

const INVALID_RESPONSE: &str = "unrecognized sign-in response";

/// Parses the forum sign-in response into the authenticated identity.
///
/// The user name and the server message have their entities decoded and are
/// trimmed; a text whose entities do not decode is kept as sent.
///
/// # Errors
///
/// Returns [`Error::Other`] with the server-provided message when sign-in is
/// rejected, or with a fixed message for an unrecognized response.
pub fn parse(html: &str) -> Result<SignInIdentity, Error> {
    if let Some(captures) = regex!(r"<p>You are now logged in as: (.+?)<").captures(html) {
        return Ok(SignInIdentity {
            username: decoded(&captures[1]),
        });
    }

    let error = regex!(
        r#"(?s)<h4>The error returned was:</h4>\s*<p>(.+?)</p>|<span class="postcolor">(.+?)</span>"#
    )
    .captures(html)
    .and_then(|captures| captures.get(1).or_else(|| captures.get(2)))
    .map(|capture| decoded(capture.as_str()));
    Err(Error::Other(
        error.unwrap_or_else(|| INVALID_RESPONSE.to_owned()),
    ))
}

/// `raw` with its entities decoded and trimmed.
fn decoded(raw: &str) -> String {
    unescape(raw).as_deref().unwrap_or(raw).trim().to_owned()
}

#[cfg(test)]
mod tests;
