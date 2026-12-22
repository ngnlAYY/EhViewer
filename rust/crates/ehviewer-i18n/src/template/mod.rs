// The java.util.Formatter subset the resources use: parsing, checking and
// rendering. The build script includes this file to check every template.

use std::fmt;

// Textual, so the build script's copy of this file takes it too.
include!("fixed.rs");

/// The kind of value a conversion takes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ArgKind {
    /// `%s`: text, or an integer shown as its digits.
    Text,
    /// `%d`: an integer.
    Int,
    /// `%f`: a floating point number.
    Float,
}

/// One argument of a formatted string.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Arg<'a> {
    /// Text for `%s`.
    Text(&'a str),
    /// An integer for `%d` and `%s`.
    Int(i64),
    /// A floating point number for `%f`.
    Float(f64),
}

impl<'a> From<&'a str> for Arg<'a> {
    fn from(value: &'a str) -> Self {
        Self::Text(value)
    }
}

impl From<i64> for Arg<'_> {
    fn from(value: i64) -> Self {
        Self::Int(value)
    }
}

impl From<i32> for Arg<'_> {
    fn from(value: i32) -> Self {
        Self::Int(i64::from(value))
    }
}

impl From<u32> for Arg<'_> {
    fn from(value: u32) -> Self {
        Self::Int(i64::from(value))
    }
}

impl From<f64> for Arg<'_> {
    fn from(value: f64) -> Self {
        Self::Float(value)
    }
}

/// The argument a template takes at one position.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(
    not(test),
    allow(
        dead_code,
        reason = "the build script and the tests check templates with it"
    )
)]
pub struct Placeholder {
    /// The 1-based position among the arguments.
    pub index: usize,
    /// The kind of value.
    pub kind: ArgKind,
}

/// Why a template is outside the supported subset.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ParseError {
    /// The template ends inside a conversion.
    Truncated,
    /// The conversion character is not `s`, `d`, `f`, `%` or `n`.
    Conversion(char),
    /// The flag is not `-` or `0`, or does not fit the conversion.
    Flag(char),
    /// The argument index is zero or too large.
    Index,
    /// `-` or `0` without a width.
    Width,
    /// A precision on a conversion that takes none.
    Precision,
    /// The same argument is used as two kinds.
    Conflict(usize),
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Truncated => f.write_str("the template ends inside a conversion"),
            Self::Conversion(c) => write!(f, "unsupported conversion '{c}'"),
            Self::Flag(c) => write!(f, "unsupported flag '{c}'"),
            Self::Index => f.write_str("invalid argument index"),
            Self::Width => f.write_str("a flag needs a width"),
            Self::Precision => f.write_str("this conversion takes no precision"),
            Self::Conflict(index) => write!(f, "argument {index} is used as two kinds"),
        }
    }
}

impl std::error::Error for ParseError {}

/// Why a template cannot be rendered with the given arguments.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FormatError {
    /// The template is outside the supported subset.
    Template(ParseError),
    /// The template uses an argument that was not given.
    Missing {
        /// The 1-based position.
        index: usize,
    },
    /// The argument does not fit its conversion.
    Mismatch {
        /// The 1-based position.
        index: usize,
        /// The kind the conversion takes.
        expected: ArgKind,
    },
}

impl fmt::Display for FormatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Template(error) => error.fmt(f),
            Self::Missing { index } => write!(f, "argument {index} is missing"),
            Self::Mismatch { index, expected } => {
                write!(f, "argument {index} is not {expected:?}")
            }
        }
    }
}

impl std::error::Error for FormatError {}

impl From<ParseError> for FormatError {
    fn from(error: ParseError) -> Self {
        Self::Template(error)
    }
}

#[derive(Debug, Eq, PartialEq)]
struct Spec {
    index: usize,
    kind: ArgKind,
    left: bool,
    zero: bool,
    width: usize,
    precision: Option<usize>,
}

#[derive(Debug, Eq, PartialEq)]
enum Piece<'a> {
    Literal(&'a str),
    Conversion(Spec),
}

fn digits(bytes: &[u8], at: &mut usize) -> Option<usize> {
    let start = *at;
    let mut value = 0usize;
    while let Some(&digit) = bytes.get(*at).filter(|byte| byte.is_ascii_digit()) {
        value = value
            .saturating_mul(10)
            .saturating_add(usize::from(digit - b'0'));
        *at += 1;
    }
    (*at > start).then_some(value)
}

/// Reads the conversion that starts at `at`, just past its `%`; `None` for
/// `%%` and `%n`. Every byte read before the conversion character is ASCII, so
/// `at` stays on a character boundary.
fn conversion(
    text: &str,
    at: &mut usize,
    ordinary: &mut usize,
) -> Result<Option<Spec>, ParseError> {
    let bytes = text.as_bytes();
    let start = *at;
    let mut index = None;
    if let Some(value) = digits(bytes, at) {
        if bytes.get(*at) == Some(&b'$') {
            *at += 1;
            if value == 0 || value > usize::from(u16::MAX) {
                return Err(ParseError::Index);
            }
            index = Some(value);
        } else {
            *at = start;
        }
    }
    let (mut left, mut zero) = (false, false);
    while let Some(&flag) = bytes.get(*at) {
        match flag {
            b'-' => left = true,
            b'0' => zero = true,
            b'#' | b'+' | b' ' | b',' | b'(' | b'<' => {
                return Err(ParseError::Flag(char::from(flag)));
            }
            _ => break,
        }
        *at += 1;
    }
    let width = digits(bytes, at);
    let precision = if bytes.get(*at) == Some(&b'.') {
        *at += 1;
        Some(digits(bytes, at).ok_or(ParseError::Truncated)?)
    } else {
        None
    };
    let letter = text[*at..].chars().next().ok_or(ParseError::Truncated)?;
    *at += letter.len_utf8();
    let kind = match letter {
        's' => ArgKind::Text,
        'd' => ArgKind::Int,
        'f' => ArgKind::Float,
        '%' | 'n' => {
            let plain = index.is_none() && !left && !zero && width.is_none() && precision.is_none();
            return if plain {
                Ok(None)
            } else {
                Err(ParseError::Flag(letter))
            };
        }
        other => return Err(ParseError::Conversion(other)),
    };
    if (left || zero) && width.is_none() {
        return Err(ParseError::Width);
    }
    if zero && (left || kind == ArgKind::Text) {
        return Err(ParseError::Flag('0'));
    }
    if precision.is_some() && kind == ArgKind::Int {
        return Err(ParseError::Precision);
    }
    let index = index.unwrap_or_else(|| {
        *ordinary += 1;
        *ordinary
    });
    let precision = if kind == ArgKind::Float {
        precision.or(Some(6))
    } else {
        precision
    };
    Ok(Some(Spec {
        index,
        kind,
        left,
        zero,
        width: width.unwrap_or(0),
        precision,
    }))
}

/// The pieces of a template in order, read as they are asked for; the
/// literals borrow from the template.
struct Pieces<'a> {
    rest: &'a str,
    ordinary: usize,
}

impl<'a> Iterator for Pieces<'a> {
    type Item = Result<Piece<'a>, ParseError>;

    fn next(&mut self) -> Option<Self::Item> {
        let rest = self.rest;
        if rest.is_empty() {
            return None;
        }
        let Some(after) = rest.strip_prefix('%') else {
            let (literal, rest) = rest.split_at(rest.find('%').unwrap_or(rest.len()));
            self.rest = rest;
            return Some(Ok(Piece::Literal(literal)));
        };
        let mut at = 0;
        match conversion(after, &mut at, &mut self.ordinary) {
            Ok(spec) => {
                self.rest = &after[at..];
                Some(Ok(match spec {
                    Some(spec) => Piece::Conversion(spec),
                    None => Piece::Literal(if after.starts_with('n') { "\n" } else { "%" }),
                }))
            }
            Err(error) => {
                self.rest = "";
                Some(Err(error))
            }
        }
    }
}

fn pieces(template: &str) -> Pieces<'_> {
    Pieces {
        rest: template,
        ordinary: 0,
    }
}

/// The arguments a template takes, by position.
///
/// # Errors
///
/// Returns why the template is outside the supported subset, or uses one
/// argument as two kinds.
#[cfg_attr(
    not(test),
    allow(
        dead_code,
        reason = "the build script and the tests check templates with it"
    )
)]
pub fn placeholders(template: &str) -> Result<Vec<Placeholder>, ParseError> {
    let mut found: Vec<Placeholder> = Vec::new();
    for piece in pieces(template) {
        let Piece::Conversion(spec) = piece? else {
            continue;
        };
        match found
            .iter()
            .find(|placeholder| placeholder.index == spec.index)
        {
            Some(known) if known.kind != spec.kind => return Err(ParseError::Conflict(spec.index)),
            Some(_) => {}
            None => found.push(Placeholder {
                index: spec.index,
                kind: spec.kind,
            }),
        }
    }
    found.sort_by_key(|placeholder| placeholder.index);
    Ok(found)
}

/// Whether a template with several arguments numbers all of them, so a
/// translation may reorder them (the resource compiler's check).
#[must_use]
#[cfg_attr(
    not(test),
    allow(
        dead_code,
        reason = "the build script and the tests check templates with it"
    )
)]
pub fn positions_are_explicit(template: &str) -> bool {
    let bytes = template.as_bytes();
    let (mut arguments, mut implicit, mut at) = (0usize, false, 0usize);
    while at < bytes.len() {
        if bytes[at] != b'%' || at + 1 >= bytes.len() {
            at += 1;
            continue;
        }
        at += 1;
        if matches!(bytes[at], b'%' | b'n') {
            at += 1;
            continue;
        }
        arguments += 1;
        let digits = bytes[at..]
            .iter()
            .take_while(|b| b.is_ascii_digit())
            .count();
        if digits > 0 {
            at += digits;
            implicit |= at < bytes.len() && bytes[at] != b'$';
        } else if bytes[at] == b'<' {
            implicit = true;
            at += 1;
            if bytes.get(at) == Some(&b'$') {
                at += 1;
            }
        } else {
            implicit = true;
        }
        while at < bytes.len() && (b"-#+ ,(".contains(&bytes[at]) || bytes[at].is_ascii_digit()) {
            at += 1;
        }
        if at < bytes.len() && b"DFKMWZkmwyz".contains(&bytes[at]) {
            return true;
        }
        at += 1;
    }
    arguments <= 1 || !implicit
}

/// Appends `sign` and `body` filled to the width of `spec`: with zeros between
/// them when `zero` is set, else with spaces on the side `spec` names.
fn push_padded(out: &mut String, spec: &Spec, zero: bool, sign: &str, body: &str) {
    let missing = spec.width.saturating_sub(sign.len() + body.chars().count());
    let (before, zeros, after) = if zero {
        (0, missing, 0)
    } else if spec.left {
        (0, 0, missing)
    } else {
        (missing, 0, 0)
    };
    out.extend(std::iter::repeat_n(' ', before));
    out.push_str(sign);
    out.extend(std::iter::repeat_n('0', zeros));
    out.push_str(body);
    out.extend(std::iter::repeat_n(' ', after));
}

fn render_float(out: &mut String, value: f64, spec: &Spec, separator: char) {
    if value.is_nan() {
        push_padded(out, spec, false, "", "NaN");
        return;
    }
    let sign = if value.is_sign_negative() { "-" } else { "" };
    if value.is_infinite() {
        push_padded(out, spec, false, sign, "Infinity");
        return;
    }
    let body =
        fixed(value, spec.precision.unwrap_or(6)).replace('.', separator.encode_utf8(&mut [0; 4]));
    push_padded(out, spec, spec.zero, sign, &body);
}

/// `value` with `precision` decimals after `separator`, rounded as the `%f`
/// conversion rounds.
#[must_use]
pub fn decimal(value: f64, precision: usize, separator: char) -> String {
    let spec = Spec {
        index: 1,
        kind: ArgKind::Float,
        left: false,
        zero: false,
        width: 0,
        precision: Some(precision),
    };
    let mut out = String::new();
    render_float(&mut out, value, &spec, separator);
    out
}

/// Renders a template the way `String.format` does for a locale whose decimal
/// separator is `separator`. Surplus arguments are ignored.
///
/// # Errors
///
/// Returns the template's parse error, a missing argument or an argument that
/// does not fit its conversion.
pub fn render(template: &str, args: &[Arg<'_>], separator: char) -> Result<String, FormatError> {
    let mut out = String::with_capacity(template.len());
    for piece in pieces(template) {
        let spec = match piece? {
            Piece::Literal(text) => {
                out.push_str(text);
                continue;
            }
            Piece::Conversion(spec) => spec,
        };
        let arg = *args
            .get(spec.index - 1)
            .ok_or(FormatError::Missing { index: spec.index })?;
        let mismatch = FormatError::Mismatch {
            index: spec.index,
            expected: spec.kind,
        };
        match (spec.kind, arg) {
            (ArgKind::Text, Arg::Text(text)) => push_text(&mut out, &spec, text),
            (ArgKind::Text, Arg::Int(value)) => push_text(&mut out, &spec, &value.to_string()),
            (ArgKind::Int, Arg::Int(value)) => {
                let sign = if value < 0 { "-" } else { "" };
                let body = value.unsigned_abs().to_string();
                push_padded(&mut out, &spec, spec.zero, sign, &body);
            }
            (ArgKind::Float, Arg::Float(value)) => {
                render_float(&mut out, value, &spec, separator);
            }
            _ => return Err(mismatch),
        }
    }
    Ok(out)
}

/// Appends `text`, cut to the precision of `spec`, filled to its width.
fn push_text(out: &mut String, spec: &Spec, text: &str) {
    let end = spec
        .precision
        .and_then(|limit| text.char_indices().nth(limit))
        .map_or(text.len(), |(end, _)| end);
    push_padded(out, spec, false, "", &text[..end]);
}

#[cfg(test)]
mod tests;
