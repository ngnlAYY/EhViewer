//! Ktor's percent codec and cookie value encodings, with the text rules they
//! rely on.

use super::{CookieEncoding, CookieError, CookieErrorKind, base64};

const HEX: &[u8; 16] = b"0123456789ABCDEF";

/// Ktor's whitespace set: the Unicode `White_Space` and space-separator
/// characters plus the ASCII separators. Unlike Rust's `char::is_whitespace` it includes
/// U+001C to U+001F and excludes U+0085.
#[must_use]
pub fn is_whitespace(c: char) -> bool {
    matches!(
        c,
        '\t'..='\r'
            | '\u{1c}'..=' '
            | '\u{a0}'
            | '\u{1680}'
            | '\u{2000}'..='\u{200a}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{202f}'
            | '\u{205f}'
            | '\u{3000}'
    )
}

/// Trims Ktor's whitespace from both ends.
#[must_use]
pub fn trim(text: &str) -> &str {
    text.trim_matches(is_whitespace)
}

/// Removes one pair of surrounding double quotes.
pub(crate) fn remove_quotes(text: &str) -> &str {
    if text.len() >= 2 && text.starts_with('"') && text.ends_with('"') {
        &text[1..text.len() - 1]
    } else {
        text
    }
}

/// Ktor's `shouldEscapeInCookies`.
pub(crate) fn should_escape_in_cookies(c: char) -> bool {
    is_whitespace(c) || c < ' ' || matches!(c, ';' | ',' | '"')
}

fn push_percent(output: &mut String, byte: u8) {
    output.push('%');
    output.push(char::from(HEX[usize::from(byte >> 4)]));
    output.push(char::from(HEX[usize::from(byte & 0xf)]));
}

/// `String.encodeURLParameter(spaceToPlus)`: letters, digits and `-._~` stay,
/// every other UTF-8 byte is percent-encoded in upper case.
#[must_use]
pub fn encode_url_parameter(value: &str, space_to_plus: bool) -> String {
    let mut output = String::with_capacity(value.len());
    for &byte in value.as_bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            output.push(char::from(byte));
        } else if space_to_plus && byte == b' ' {
            output.push('+');
        } else {
            push_percent(&mut output, byte);
        }
    }
    output
}

fn hex_digit(unit: u16) -> Option<u8> {
    let unit = u8::try_from(unit).ok()?;
    char::from(unit)
        .to_digit(16)
        .and_then(|digit| u8::try_from(digit).ok())
}

/// `String.decodeURLQueryComponent(plusIsSpace)`. Indexes in messages count
/// UTF-16 units.
///
/// # Errors
///
/// `URLDecodeException` for a truncated or non-hexadecimal escape.
pub fn decode_url_query_component(value: &str, plus_is_space: bool) -> Result<String, CookieError> {
    let units: Vec<u16> = value.encode_utf16().collect();
    let is_escape =
        |unit: u16| unit == u16::from(b'%') || (plus_is_space && unit == u16::from(b'+'));
    let Some(prefix) = units.iter().position(|&unit| is_escape(unit)) else {
        return Ok(value.to_owned());
    };
    let end = units.len();
    let mut output = units[..prefix].to_vec();
    let mut index = prefix;
    while index < end {
        let unit = units[index];
        if plus_is_space && unit == u16::from(b'+') {
            output.push(u16::from(b' '));
            index += 1;
        } else if unit == u16::from(b'%') {
            let mut bytes = Vec::new();
            while index < end && units[index] == u16::from(b'%') {
                if index + 2 >= end {
                    return Err(CookieError::new(
                        CookieErrorKind::UrlDecode,
                        format!(
                            "Incomplete trailing HEX escape: {}, in {value} at {index}",
                            String::from_utf16_lossy(&units[index..])
                        ),
                    ));
                }
                let (Some(high), Some(low)) =
                    (hex_digit(units[index + 1]), hex_digit(units[index + 2]))
                else {
                    return Err(CookieError::new(
                        CookieErrorKind::UrlDecode,
                        format!(
                            "Wrong HEX escape: %{}, in {value}, at {index}",
                            String::from_utf16_lossy(&units[index + 1..index + 3])
                        ),
                    ));
                };
                bytes.push(high * 16 + low);
                index += 3;
            }
            output.extend(String::from_utf8_lossy(&bytes).encode_utf16());
        } else {
            output.push(unit);
            index += 1;
        }
    }
    Ok(String::from_utf16_lossy(&output))
}

/// `encodeCookieValue(value, encoding)`.
///
/// # Errors
///
/// `IllegalArgumentException` for a `DQUOTES` value holding a double quote.
pub fn encode_cookie_value(value: &str, encoding: CookieEncoding) -> Result<String, CookieError> {
    Ok(match encoding {
        CookieEncoding::Raw => value.to_owned(),
        CookieEncoding::Dquotes => {
            if value.contains('"') {
                return Err(CookieError::new(
                    CookieErrorKind::IllegalArgument,
                    "The cookie value contains characters that cannot be encoded in DQUOTES format. \
                     Consider URL_ENCODING mode",
                ));
            }
            if value.chars().any(should_escape_in_cookies) {
                format!("\"{value}\"")
            } else {
                value.to_owned()
            }
        }
        CookieEncoding::Base64Encoding => base64::encode(value.as_bytes()),
        CookieEncoding::UriEncoding => encode_url_parameter(value, true),
    })
}

/// `decodeCookieValue(encodedValue, encoding)`.
///
/// # Errors
///
/// `URLDecodeException` for a bad escape in a URI-encoded value, and
/// `IllegalArgumentException` for a value the Base64 decoder refuses.
pub fn decode_cookie_value(encoded: &str, encoding: CookieEncoding) -> Result<String, CookieError> {
    match encoding {
        CookieEncoding::Raw | CookieEncoding::Dquotes => {
            let quoted = encoded.trim_start_matches(is_whitespace).starts_with('"')
                && encoded.trim_end_matches(is_whitespace).ends_with('"');
            Ok(if quoted {
                remove_quotes(trim(encoded)).to_owned()
            } else {
                encoded.to_owned()
            })
        }
        CookieEncoding::UriEncoding => decode_url_query_component(encoded, true),
        CookieEncoding::Base64Encoding => {
            base64::decode(encoded).map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        }
    }
}

#[cfg(test)]
mod tests;
