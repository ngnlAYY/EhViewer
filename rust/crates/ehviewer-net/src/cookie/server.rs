//! The response side: `splitSetCookieHeader`, `parseServerSetCookieHeader`
//! and `renderSetCookieHeader`.

use super::{
    Cookie, CookieEncoding, CookieError, CookieErrorKind, client::parse_client_cookies_header,
    codec, date,
};

/// The attribute names `parseServerSetCookieHeader` reads, lower case.
const PART_NAMES: [&str; 7] = [
    "max-age", "expires", "domain", "path", "secure", "httponly", "$x-enc",
];

/// The first code point of each block of ten decimal digits in the Basic
/// Multilingual Plane, as `Character.digit(c, 10)` reads them.
pub(super) const DIGIT_ZEROS: [u32; 37] = [
    0x30, 0x660, 0x6f0, 0x7c0, 0x966, 0x9e6, 0xa66, 0xae6, 0xb66, 0xbe6, 0xc66, 0xce6, 0xd66,
    0xde6, 0xe50, 0xed0, 0xf20, 0x1040, 0x1090, 0x17e0, 0x1810, 0x1946, 0x19d0, 0x1a80, 0x1a90,
    0x1b50, 0x1bb0, 0x1c40, 0x1c50, 0xa620, 0xa8d0, 0xa900, 0xa9d0, 0xa9f0, 0xaa50, 0xabf0, 0xff10,
];

/// `splitSetCookieHeader`: splits a folded header at commas that are
/// followed by a `name=` before any `;`, so a comma inside `Expires` stays.
#[must_use]
pub fn split_set_cookie_header(header: &str) -> Vec<&str> {
    let find = |needle: u8, from: usize| {
        header.as_bytes()[from.min(header.len())..]
            .iter()
            .position(|&byte| byte == needle)
            .map(|offset| from + offset)
    };
    let Some(mut comma) = find(b',', 0) else {
        return vec![header];
    };
    let mut result = Vec::new();
    let mut current = 0;
    let mut equals = find(b'=', comma);
    let mut semicolon = find(b';', comma);
    // Ktor's loop runs while `comma > 0`; a header that starts with a comma is
    // returned whole.
    while current < header.len() && comma > 0 {
        if equals.is_some_and(|equals| equals < comma) {
            equals = find(b'=', comma);
        }
        let mut next_comma = find(b',', comma + 1);
        while let Some(next) = next_comma.filter(|&next| equals.is_some_and(|equals| next < equals))
        {
            comma = next;
            next_comma = find(b',', next + 1);
        }
        if semicolon.is_some_and(|semicolon| semicolon < comma) {
            semicolon = find(b';', comma);
        }
        let Some(equals) = equals else {
            result.push(&header[current..]);
            return result;
        };
        if semicolon.is_none_or(|semicolon| semicolon > equals) {
            result.push(&header[current..comma]);
            current = comma + 1;
        }
        match next_comma {
            Some(next) => comma = next,
            None => break,
        }
    }
    if current < header.len() {
        result.push(&header[current..]);
    }
    result
}

/// `toLowerCasePreservingASCIIRules`, as far as equality with an ASCII name
/// goes: of the characters beyond ASCII only U+0130 and U+212A lower-case to
/// ASCII letters under `Character.toLowerCase`.
fn lowered_is(name: &str, part: &str) -> bool {
    let mut lowered = name.chars().map(|c| match c {
        '\u{130}' => 'i',
        '\u{212a}' => 'k',
        c => c.to_ascii_lowercase(),
    });
    part.chars()
        .all(|expected| lowered.next() == Some(expected))
        && lowered.next().is_none()
}

fn digit(c: char) -> Option<i64> {
    let code = u32::from(c);
    DIGIT_ZEROS
        .iter()
        .find(|&&zero| (zero..zero + 10).contains(&code))
        .map(|&zero| i64::from(code - zero))
}

/// `String.toIntClamping()`: `Long.parseLong`, then clamped to `0..=i32::MAX`.
fn to_int_clamping(text: &str) -> Result<i32, CookieError> {
    let invalid = || {
        CookieError::new(
            CookieErrorKind::NumberFormat,
            format!("For input string: \"{text}\""),
        )
    };
    let units: Vec<u16> = text.encode_utf16().collect();
    let (negative, digits) = match units.first().copied() {
        Some(sign) if sign < u16::from(b'0') => match sign {
            0x2d if units.len() > 1 => (true, &units[1..]),
            0x2b if units.len() > 1 => (false, &units[1..]),
            _ => return Err(invalid()),
        },
        Some(_) => (false, &units[..]),
        None => return Err(invalid()),
    };
    let mut value: i64 = 0;
    for &unit in digits {
        let digit = char::from_u32(u32::from(unit))
            .and_then(digit)
            .ok_or_else(invalid)?;
        value = value
            .checked_mul(10)
            .and_then(|value| {
                if negative {
                    value.checked_sub(digit)
                } else {
                    value.checked_add(digit)
                }
            })
            .ok_or_else(invalid)?;
    }
    Ok(i32::try_from(value.clamp(0, i64::from(i32::MAX))).unwrap_or(i32::MAX))
}

/// `parseServerSetCookieHeader(header)`.
///
/// # Errors
///
/// In Ktor's order: `NoSuchElementException` when every name starts with
/// `$`, `IllegalArgumentException` for an unknown `$x-enc`, the value
/// decoding's errors, then `NumberFormatException` for a `Max-Age` that is
/// not a long.
pub fn parse_server_set_cookie_header(header: &str) -> Result<Cookie, CookieError> {
    let parts = parse_client_cookies_header(header, false);
    let (name, encoded) = parts
        .iter()
        .find(|(name, _)| !name.starts_with('$'))
        .ok_or_else(|| {
            CookieError::new(
                CookieErrorKind::NoSuchElement,
                "Collection contains no element matching the predicate.",
            )
        })?;
    let encoding = match parts.iter().find(|(name, _)| name == "$x-enc") {
        Some((_, value)) => CookieEncoding::value_of(value)?,
        None => CookieEncoding::Raw,
    };
    // `loweredMap`: of names that lower-case alike, the last one's value.
    let lowered = |part: &str| {
        parts
            .iter()
            .rev()
            .find(|(name, _)| lowered_is(name, part))
            .map(|(_, value)| value)
    };
    let value = codec::decode_cookie_value(encoded, encoding)?;
    let max_age = lowered("max-age")
        .map(|text| to_int_clamping(text))
        .transpose()?;
    Ok(Cookie {
        name: name.clone(),
        value,
        encoding,
        max_age,
        expires: lowered("expires").and_then(|text| date::from_cookie_to_gmt_date(text)),
        domain: lowered("domain").cloned(),
        path: lowered("path").cloned(),
        secure: lowered("secure").is_some(),
        http_only: lowered("httponly").is_some(),
        extensions: parts
            .iter()
            .filter(|(key, _)| key != name && !PART_NAMES.iter().any(|part| lowered_is(key, part)))
            .cloned()
            .collect(),
    })
}

fn assert_cookie_name(name: &str) -> Result<&str, CookieError> {
    if name.chars().any(codec::should_escape_in_cookies) {
        Err(CookieError::new(
            CookieErrorKind::IllegalArgument,
            format!("Cookie name is not valid: {name}"),
        ))
    } else {
        Ok(name)
    }
}

/// `renderSetCookieHeader(cookie)`: the name and value, `Max-Age`, `Expires`,
/// `Domain`, `Path`, `Secure`, `HttpOnly`, the extensions and `$x-enc`,
/// joined by `; `.
///
/// # Errors
///
/// `IllegalArgumentException`, checked in this order: for a name that needs
/// escaping, a `DQUOTES` value holding a double quote, and an extension name
/// that needs escaping.
pub fn render_set_cookie_header(cookie: &Cookie) -> Result<String, CookieError> {
    let name = assert_cookie_name(&cookie.name)?;
    let mut parts = vec![format!(
        "{name}={}",
        codec::encode_cookie_value(&cookie.value, cookie.encoding)?
    )];
    if let Some(max_age) = cookie.max_age {
        parts.push(format!("Max-Age={max_age}"));
    }
    if let Some(expires) = &cookie.expires {
        parts.push(format!("Expires={}", expires.to_http_date()));
    }
    if let Some(domain) = &cookie.domain {
        parts.push(format!("Domain={domain}"));
    }
    if let Some(path) = &cookie.path {
        parts.push(format!("Path={path}"));
    }
    if cookie.secure {
        parts.push("Secure".to_owned());
    }
    if cookie.http_only {
        parts.push("HttpOnly".to_owned());
    }
    for (key, value) in &cookie.extensions {
        parts.push(format!("{}={value}", assert_cookie_name(key)?));
    }
    parts.push(format!("$x-enc={}", cookie.encoding.name()));
    Ok(parts.join("; "))
}

#[cfg(test)]
mod tests;
