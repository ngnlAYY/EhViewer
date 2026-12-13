//! The request side: `parseClientCookiesHeader` and `renderCookieHeader`.

use super::{Cookie, CookieError, codec};

/// `parseClientCookiesHeader(header, skipEscaped)`: every `name=value` the
/// pattern finds, in first-seen order. A repeated name keeps its first position
/// and takes the last value, as Kotlin's `toMap` does. A value quoted at both
/// ends loses the quotes; a name without `=` has an empty value.
///
/// Ktor's pattern is `(^|;)\s*([^;=\{\}\s]+)\s*(=\s*("[^"]*"|[^;]*))?`.
/// Android's `java.util.regex` is ICU, where `\s` is Unicode `White_Space`
/// (the host JDK's is ASCII only); the class below spells that set out.
#[must_use]
pub fn parse_client_cookies_header(header: &str, skip_escaped: bool) -> Vec<(String, String)> {
    let pattern = regex!(
        r#"(^|;)[\t-\r \x{85}\x{A0}\x{1680}\x{2000}-\x{200A}\x{2028}\x{2029}\x{202F}\x{205F}\x{3000}]*([^;=\{\}\t-\r \x{85}\x{A0}\x{1680}\x{2000}-\x{200A}\x{2028}\x{2029}\x{202F}\x{205F}\x{3000}]+)[\t-\r \x{85}\x{A0}\x{1680}\x{2000}-\x{200A}\x{2028}\x{2029}\x{202F}\x{205F}\x{3000}]*(=[\t-\r \x{85}\x{A0}\x{1680}\x{2000}-\x{200A}\x{2028}\x{2029}\x{202F}\x{205F}\x{3000}]*("[^"]*"|[^;]*))?"#
    );
    let mut cookies: Vec<(String, String)> = Vec::new();
    for captures in pattern.captures_iter(header) {
        let name = captures.get(2).map_or("", |name| name.as_str());
        if skip_escaped && name.starts_with('$') {
            continue;
        }
        let value = captures.get(4).map_or("", |value| value.as_str());
        let value = if value.starts_with('"') && value.ends_with('"') {
            codec::remove_quotes(value)
        } else {
            value
        };
        match cookies.iter_mut().find(|(known, _)| known == name) {
            Some(entry) => value.clone_into(&mut entry.1),
            None => cookies.push((name.to_owned(), value.to_owned())),
        }
    }
    cookies
}

/// `renderCookieHeader(cookie)`: `name=` and the encoded value.
///
/// # Errors
///
/// `IllegalArgumentException` for a `DQUOTES` value holding a double quote.
pub fn render_cookie_header(cookie: &Cookie) -> Result<String, CookieError> {
    Ok(format!(
        "{}={}",
        cookie.name,
        codec::encode_cookie_value(&cookie.value, cookie.encoding)?
    ))
}

/// `HttpCookies`' `renderClientCookies`: the cookies joined by `; `.
///
/// # Errors
///
/// The first error of [`render_cookie_header`].
pub fn render_client_cookies(cookies: &[Cookie]) -> Result<String, CookieError> {
    cookies
        .iter()
        .map(render_cookie_header)
        .collect::<Result<Vec<_>, _>>()
        .map(|parts| parts.join("; "))
}

#[cfg(test)]
mod tests;
