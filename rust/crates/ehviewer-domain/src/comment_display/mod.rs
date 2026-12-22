//! The comment link, image URL and HTML entity grammar.
//!
//! A comment shows the `http` and `https` URLs written in its text as links
//! ([`links`]), and an image URL carries its source and target size in its
//! file name. Digits are the Unicode decimal digits, so a port or a dimension
//! may be written in any script's digits.

use regex_lite::Regex;
use std::fmt;
use std::ops::Range;
use std::sync::LazyLock;

/// Code points that start each run of ten consecutive Unicode decimal
/// digits (general category Nd), in ascending order.
const DIGIT_ZEROS: [u32; 77] = [
    0x30, 0x660, 0x6f0, 0x7c0, 0x966, 0x9e6, 0xa66, 0xae6, 0xb66, 0xbe6, 0xc66, 0xce6, 0xd66,
    0xde6, 0xe50, 0xed0, 0xf20, 0x1040, 0x1090, 0x17e0, 0x1810, 0x1946, 0x19d0, 0x1a80, 0x1a90,
    0x1b50, 0x1bb0, 0x1c40, 0x1c50, 0xa620, 0xa8d0, 0xa900, 0xa9d0, 0xa9f0, 0xaa50, 0xabf0, 0xff10,
    0x104a0, 0x10d30, 0x10d40, 0x11066, 0x110f0, 0x11136, 0x111d0, 0x112f0, 0x11450, 0x114d0,
    0x11650, 0x116c0, 0x116d0, 0x116da, 0x11730, 0x118e0, 0x11950, 0x11bf0, 0x11c50, 0x11d50,
    0x11da0, 0x11de0, 0x11f50, 0x16130, 0x16a60, 0x16ac0, 0x16b50, 0x16d70, 0x1ccf0, 0x1d7ce,
    0x1d7d8, 0x1d7e2, 0x1d7ec, 0x1d7f6, 0x1e140, 0x1e2f0, 0x1e4f0, 0x1e5f1, 0x1e950, 0x1fbf0,
];

/// The character the HTML entity at the start of `text` names and the entity's
/// length in bytes: `&amp;`, `&lt;`, `&gt;`, `&quot;`, `&apos;`, `&nbsp;` or a
/// numeric one, closed by a `;` within the first ten bytes.
#[must_use]
pub fn entity(text: &str) -> Option<(char, usize)> {
    let rest = text.strip_prefix('&')?;
    // ';' is ASCII, so its position is a character boundary whatever
    // surrounds it.
    let end = rest.bytes().take(9).position(|byte| byte == b';')?;
    let name = &rest[..end];
    let decoded = match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => ' ',
        _ => {
            let number = name.strip_prefix('#')?;
            let code = match number.strip_prefix(['x', 'X']) {
                Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                None => number.parse().ok()?,
            };
            char::from_u32(code)?
        }
    };
    Some((decoded, end + 2))
}

/// The value of a Unicode decimal digit, `None` for any other character.
#[must_use]
pub fn decimal_digit(unit: char) -> Option<u8> {
    let code = u32::from(unit);
    let run = DIGIT_ZEROS.partition_point(|zero| *zero <= code);
    let zero = *DIGIT_ZEROS.get(run.checked_sub(1)?)?;
    u8::try_from(code - zero).ok().filter(|value| *value < 10)
}

/// Parses a signed 64-bit integer: an optional `+` or `-` and at least one
/// decimal digit of any script, nothing else. `None` when the text is not
/// such an integer or does not fit.
#[must_use]
pub fn parse_integer(text: &str) -> Option<i64> {
    let (negative, digits) = match text.chars().next()? {
        '-' => (true, &text[1..]),
        '+' => (false, &text[1..]),
        _ => (false, text),
    };
    if digits.is_empty() {
        return None;
    }
    let mut value = 0_i64;
    for unit in digits.chars() {
        let digit = i64::from(decimal_digit(unit)?);
        value = value.checked_mul(10)?;
        value = if negative {
            value.checked_sub(digit)?
        } else {
            value.checked_add(digit)?
        };
    }
    Some(value)
}

fn host(unit: char) -> bool {
    matches!(unit, '%' | '-' | '0'..='9' | 'A'..='Z' | 'a'..='z')
}

fn path(unit: char) -> bool {
    host(unit)
        || matches!(
            unit,
            '_' | '~'
                | ':'
                | '#'
                | '@'
                | '!'
                | '&'
                | '\''
                | ','
                | ';'
                | '='
                | '/'
                | '*'
                | '.'
                | '?'
                | '+'
                | '$'
                | '['
                | ']'
                | '('
                | ')'
        )
}

/// What follows the host characters `text` starts with; `None` without any.
fn after_label(text: &str) -> Option<&str> {
    let rest = text.trim_start_matches(host);
    (rest.len() < text.len()).then_some(rest)
}

/// The length in bytes of the link `text` starts with.
fn link_len(text: &str) -> Option<usize> {
    let authority = text
        .strip_prefix("http://")
        .or_else(|| text.strip_prefix("https://"))?;
    let mut rest = after_label(authority)?;
    let mut dotted = false;
    while let Some(next) = rest.strip_prefix('.').and_then(after_label) {
        rest = next;
        dotted = true;
    }
    if !dotted {
        return None;
    }
    if let Some(port) = rest.strip_prefix(':') {
        let digits: usize = port
            .chars()
            .take(5)
            .take_while(|unit| decimal_digit(*unit).is_some())
            .map(char::len_utf8)
            .sum();
        if digits > 0 {
            rest = &port[digits..];
        }
    }
    if let Some(after) = rest.strip_prefix('/') {
        rest = after.trim_start_matches(path);
    }
    Some(text.len() - rest.len())
}

/// The non-overlapping links of `text` as byte ranges, left to right. A
/// link is `http://` or `https://`, a host of at least two dot-separated
/// labels, an optional port of one to five digits and an optional path.
#[must_use]
pub fn links(text: &str) -> Vec<Range<usize>> {
    let mut result: Vec<Range<usize>> = Vec::new();
    for (start, _) in text.match_indices("http") {
        if result.last().is_some_and(|link| start < link.end) {
            continue;
        }
        if let Some(length) = link_len(&text[start..]) {
            result.push(start..start + length);
        }
    }
    result
}

/// A comment image's source and target size.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageSize {
    /// Source width.
    pub width: i32,
    /// Source height.
    pub height: i32,
    /// Target width.
    pub target_width: i32,
    /// Target height: half the target width, rounded toward zero, times
    /// three, wrapping on overflow.
    pub target_height: i32,
}

/// The target width of an image whose name carries none.
const DEFAULT_TARGET_WIDTH: i32 = 200;

/// A source image dimension that does not fit a signed 32-bit integer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DimensionOverflow;

impl fmt::Display for DimensionOverflow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("comment image dimension does not fit a 32-bit integer")
    }
}

impl std::error::Error for DimensionOverflow {}

/// Reads an image URL's sizes. The grammar is two dash-terminated fields,
/// the width and height digits separated by dashes, a field up to the next
/// underscore, then the target width field up to the next dot. A target
/// that is not a 32-bit integer is 200 wide. `Ok(None)` when the text does
/// not match the grammar.
///
/// # Errors
/// A width or height that does not fit a signed 32-bit integer.
#[allow(
    clippy::missing_panics_doc,
    reason = "the fixed grammar always supplies its three captures"
)]
pub fn image_size(text: &str) -> Result<Option<ImageSize>, DimensionOverflow> {
    static GRAMMAR: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?:[^-]+-){2}([0-9]+)-([0-9]+)-[^_]+_([^.]+)").expect("fixed image grammar")
    });
    let units: Vec<char> = text.chars().collect();
    // One ASCII character per source character keeps capture offsets as
    // character indexes; only the grammar's punctuation and the digit class
    // matter to the match.
    let mapped: String = units
        .iter()
        .map(|unit| match unit {
            '-' | '_' | '.' => *unit,
            _ if decimal_digit(*unit).is_some() => '0',
            _ => 'x',
        })
        .collect();
    let Some(captures) = GRAMMAR.captures(&mapped) else {
        return Ok(None);
    };
    let value = |index| {
        let group = captures.get(index).expect("fixed capture");
        let field: String = units[group.range()].iter().collect();
        parse_integer(&field).and_then(|value| i32::try_from(value).ok())
    };
    let width = value(1).ok_or(DimensionOverflow)?;
    let height = value(2).ok_or(DimensionOverflow)?;
    let target_width = value(3).unwrap_or(DEFAULT_TARGET_WIDTH);
    Ok(Some(ImageSize {
        width,
        height,
        target_width,
        target_height: (target_width / 2).wrapping_mul(3),
    }))
}

/// The size, in pixels, a comment shows an image at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisplaySize {
    /// The width.
    pub width: u32,
    /// The height.
    pub height: u32,
}

/// The size of an image whose name carries no sizes.
const DEFAULT_DISPLAY: DisplaySize = DisplaySize {
    width: 200,
    height: 300,
};

/// The size a comment shows the image at `url`: its source size scaled to fit
/// the target size its name carries, keeping its aspect, or 200 × 300 when
/// [`image_size`] reads no sizes. A side that scales below zero or is
/// undefined is empty.
#[must_use]
pub fn display_size(url: &str) -> DisplaySize {
    let Ok(Some(size)) = image_size(url) else {
        return DEFAULT_DISPLAY;
    };
    let scale = (f64::from(size.target_width) / f64::from(size.width))
        .min(f64::from(size.target_height) / f64::from(size.height));
    DisplaySize {
        width: pixels(f64::from(size.width) * scale),
        height: pixels(f64::from(size.height) * scale),
    }
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the cast saturates: a negative or undefined side is empty, a huge one the largest"
)]
fn pixels(side: f64) -> u32 {
    side.round() as u32
}

#[cfg(test)]
mod tests;
