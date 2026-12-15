// The java.util.Formatter subset the resources use: parsing, checking and
// rendering. The build script includes this file to check every template.

use std::fmt;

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
enum Piece {
    Literal(String),
    Conversion(Spec),
}

fn digits(chars: &[char], at: &mut usize) -> Option<usize> {
    let start = *at;
    let mut value = 0usize;
    while let Some(digit) = chars.get(*at).and_then(|c| c.to_digit(10)) {
        value = value.saturating_mul(10).saturating_add(digit as usize);
        *at += 1;
    }
    (*at > start).then_some(value)
}

fn conversion(
    chars: &[char],
    at: &mut usize,
    ordinary: &mut usize,
) -> Result<Option<Spec>, ParseError> {
    let start = *at;
    let mut index = None;
    if let Some(value) = digits(chars, at) {
        if chars.get(*at) == Some(&'$') {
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
    while let Some(&flag) = chars.get(*at) {
        match flag {
            '-' => left = true,
            '0' => zero = true,
            '#' | '+' | ' ' | ',' | '(' | '<' => return Err(ParseError::Flag(flag)),
            _ => break,
        }
        *at += 1;
    }
    let width = digits(chars, at);
    let precision = if chars.get(*at) == Some(&'.') {
        *at += 1;
        Some(digits(chars, at).ok_or(ParseError::Truncated)?)
    } else {
        None
    };
    let letter = *chars.get(*at).ok_or(ParseError::Truncated)?;
    *at += 1;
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

fn parse(template: &str) -> Result<Vec<Piece>, ParseError> {
    let chars: Vec<char> = template.chars().collect();
    let mut pieces = Vec::new();
    let mut literal = String::new();
    let (mut at, mut ordinary) = (0, 0);
    while let Some(&c) = chars.get(at) {
        at += 1;
        if c != '%' {
            literal.push(c);
            continue;
        }
        let letter = chars.get(at).copied();
        match conversion(&chars, &mut at, &mut ordinary)? {
            Some(spec) => {
                if !literal.is_empty() {
                    pieces.push(Piece::Literal(std::mem::take(&mut literal)));
                }
                pieces.push(Piece::Conversion(spec));
            }
            None => literal.push(if letter == Some('n') { '\n' } else { '%' }),
        }
    }
    if !literal.is_empty() {
        pieces.push(Piece::Literal(literal));
    }
    Ok(pieces)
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
    for piece in parse(template)? {
        let Piece::Conversion(spec) = piece else {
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

fn pad(text: String, spec: &Spec) -> String {
    let missing = spec.width.saturating_sub(text.chars().count());
    if missing == 0 {
        text
    } else if spec.left {
        text + &" ".repeat(missing)
    } else {
        " ".repeat(missing) + &text
    }
}

fn zero_pad(negative: bool, body: &str, spec: &Spec) -> String {
    let sign = if negative { "-" } else { "" };
    if spec.zero {
        let missing = spec.width.saturating_sub(body.chars().count() + sign.len());
        format!("{sign}{}{body}", "0".repeat(missing))
    } else {
        pad(format!("{sign}{body}"), spec)
    }
}

/// A fixed-point rendering of `value` with `precision` decimals, rounded half
/// up from the shortest decimal digits that identify the value, as Java does.
fn fixed(value: f64, precision: usize) -> String {
    let scientific = format!("{:e}", value.abs());
    let (mantissa, exponent) = scientific.split_once('e').unwrap_or((&scientific, "0"));
    let exponent: i64 = exponent.parse().unwrap_or(0);
    let all: Vec<u8> = mantissa
        .bytes()
        .filter(u8::is_ascii_digit)
        .map(|b| b - b'0')
        .collect();
    let keep = exponent + 1 + i64::try_from(precision).unwrap_or(0);
    let mut scaled: Vec<u8> = Vec::new();
    let mut round_up = false;
    if let Ok(keep) = usize::try_from(keep) {
        scaled = all.iter().copied().take(keep).collect();
        scaled.resize(keep, 0);
        round_up = all.get(keep).is_some_and(|digit| *digit >= 5);
    }
    if round_up {
        if let Some(last) = scaled.iter().rposition(|digit| *digit != 9) {
            scaled[last] += 1;
            scaled[last + 1..].fill(0);
        } else {
            scaled.fill(0);
            scaled.insert(0, 1);
        }
    }
    let mut text: String = scaled
        .iter()
        .map(|digit| char::from(b'0' + digit))
        .collect();
    text = text.trim_start_matches('0').to_owned();
    let text = format!("{text:0>width$}", width = precision + 1);
    let (whole, fraction) = text.split_at(text.len() - precision);
    if precision == 0 {
        whole.to_owned()
    } else {
        format!("{whole}.{fraction}")
    }
}

fn render_float(value: f64, spec: &Spec, decimal: char) -> String {
    if value.is_nan() {
        return pad("NaN".to_owned(), spec);
    }
    let negative = value.is_sign_negative();
    if value.is_infinite() {
        return pad(format!("{}Infinity", if negative { "-" } else { "" }), spec);
    }
    let body = fixed(value, spec.precision.unwrap_or(6)).replace('.', &decimal.to_string());
    zero_pad(negative, &body, spec)
}

/// Renders a template the way `String.format` does for a locale whose decimal
/// separator is `decimal`. Surplus arguments are ignored.
///
/// # Errors
///
/// Returns the template's parse error, a missing argument or an argument that
/// does not fit its conversion.
pub fn render(template: &str, args: &[Arg<'_>], decimal: char) -> Result<String, FormatError> {
    let mut out = String::new();
    for piece in parse(template)? {
        let spec = match piece {
            Piece::Literal(text) => {
                out.push_str(&text);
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
            (ArgKind::Text, Arg::Text(text)) => {
                let shown: String = match spec.precision {
                    Some(limit) => text.chars().take(limit).collect(),
                    None => text.to_owned(),
                };
                out.push_str(&pad(shown, &spec));
            }
            (ArgKind::Text, Arg::Int(value)) => {
                let shown = value.to_string();
                let shown = match spec.precision {
                    Some(limit) => shown.chars().take(limit).collect(),
                    None => shown,
                };
                out.push_str(&pad(shown, &spec));
            }
            (ArgKind::Int, Arg::Int(value)) => {
                out.push_str(&zero_pad(
                    value < 0,
                    &value.unsigned_abs().to_string(),
                    &spec,
                ));
            }
            (ArgKind::Float, Arg::Float(value)) => {
                out.push_str(&render_float(value, &spec, decimal));
            }
            _ => return Err(mismatch),
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests;
