use std::borrow::Cow;

use quick_xml::escape::{EscapeError, resolve_xml_entity, unescape_with};

const ENTITIES: [(&str, &str); 7] = [
    ("&amp;", "&"),
    ("&lt;", "<"),
    ("&gt;", ">"),
    ("&quot;", "\""),
    ("&#039;", "'"),
    ("&nbsp;", " "),
    ("&times;", "×"),
];

pub(crate) fn unescape(raw: &str) -> Result<Cow<'_, str>, EscapeError> {
    unescape_with(raw, resolve_entity)
}

/// Decodes the entities the site uses ([`ENTITIES`]) in one pass, borrowing
/// when no `&` is present.
///
/// Unknown entities stay unchanged, and replacement output is never scanned again.
pub(crate) fn unescape_site_entities(input: &str) -> Cow<'_, str> {
    let Some(first) = input.find('&') else {
        return Cow::Borrowed(input);
    };
    let mut output = String::with_capacity(input.len());
    output.push_str(&input[..first]);
    let mut remainder = &input[first..];
    while let Some(offset) = remainder.find('&') {
        output.push_str(&remainder[..offset]);
        remainder = &remainder[offset..];
        if let Some((entity, replacement)) = ENTITIES
            .iter()
            .find(|(entity, _)| remainder.starts_with(entity))
        {
            output.push_str(replacement);
            remainder = &remainder[entity.len()..];
        } else {
            output.push('&');
            remainder = &remainder[1..];
        }
    }
    output.push_str(remainder);
    Cow::Owned(output)
}

/// A number written with grouping commas; zero when it is none or does not fit.
pub(crate) fn grouped_i32(value: &str) -> i32 {
    value.replace(',', "").parse().unwrap_or(0)
}

/// The number in an `N pages` or `1 page` text.
pub(crate) fn page_total(text: &str) -> Option<i32> {
    text.strip_suffix(" pages")
        .or_else(|| text.strip_suffix(" page"))?
        .parse()
        .ok()
}

/// The lowercase hexadecimal digits of `bytes`.
#[must_use]
pub fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        text.push(char::from(DIGITS[usize::from(byte >> 4)]));
        text.push(char::from(DIGITS[usize::from(byte & 0x0f)]));
    }
    text
}

#[inline]
const fn resolve_entity(entity: &str) -> Option<&'static str> {
    match entity.as_bytes() {
        b"nbsp" => Some(" "),
        b"times" => Some("×"),
        _ => resolve_xml_entity(entity),
    }
}
