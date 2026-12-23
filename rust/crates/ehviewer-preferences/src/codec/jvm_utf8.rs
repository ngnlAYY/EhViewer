//! Bounded UTF8 decoding with `OpenJDK`'s replacement rules, as `DataStore`
//! 1.2.1 parsing applies them to string values and set members; map keys are
//! strict UTF8. The reference is a pinned host JDK, not a device runtime.
//!
//! Unlike Rust's lossy conversion, one complete UTF8-encoded surrogate consumes
//! three bytes and produces one replacement character. Incomplete or interrupted
//! sequences consume only their valid prefix; invalid range bytes are retried.

use std::fmt;

/// Hard input ceiling.
pub const MAX_INPUT_BYTES: usize = 1_048_576;
/// Hard canonical UTF8 output ceiling, including replacement expansion.
pub const MAX_OUTPUT_BYTES: usize = 1_048_576;

/// Failure categories; they carry no input.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    /// Input or requested/actual output exceeds its byte ceiling.
    LimitExceeded,
    /// Bounded output allocation failed.
    AllocationFailed,
}
impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::LimitExceeded => "JVM UTF8 limit exceeded",
            Self::AllocationFailed => "JVM UTF8 allocation failed",
        })
    }
}
impl std::error::Error for Error {}

/// Decoded text with the UTF16 units the JDK decoder gives; debug output is
/// redacted.
#[derive(Clone, Eq, PartialEq)]
pub struct Decoded(String);
impl fmt::Debug for Decoded {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Decoded([redacted])")
    }
}
impl Decoded {
    /// The decoded text, without another allocation. Its byte length includes
    /// all replacement expansion.
    #[must_use]
    pub fn into_string(self) -> String {
        self.0
    }
}

/// Decode all bytes using the JVM replacement and byte-consumption rules.
///
/// `output_limit` is a budget in UTF8 bytes, not UTF16 units. Both input and
/// output have one-MiB hard ceilings. The output size is checked before
/// allocating, so no partial text is returned.
///
/// # Errors
/// Returns `LimitExceeded` or `AllocationFailed`.
pub fn decode(input: &[u8], output_limit: usize) -> Result<Decoded, Error> {
    if input.len() > MAX_INPUT_BYTES || output_limit > MAX_OUTPUT_BYTES {
        return Err(Error::LimitExceeded);
    }
    let mut output_bytes = 0;
    let mut remaining = input;
    while !remaining.is_empty() {
        let (character, consumed) = next(remaining);
        output_bytes += character.len_utf8();
        if output_bytes > output_limit {
            return Err(Error::LimitExceeded);
        }
        remaining = &remaining[consumed..];
    }
    let mut output = String::new();
    if output.try_reserve_exact(output_bytes).is_err() {
        return Err(Error::AllocationFailed);
    }
    remaining = input;
    while !remaining.is_empty() {
        let (character, consumed) = next(remaining);
        output.push(character);
        remaining = &remaining[consumed..];
    }
    Ok(Decoded(output))
}

// `input` is nonempty. Range checks match JVM malformed prefix consumption,
// including delayed surrogate rejection after byte three.
fn next(input: &[u8]) -> (char, usize) {
    let first = input[0];
    if first < 0x80 {
        return (char::from(first), 1);
    }
    let (width, mut scalar) = match first {
        0xc2..=0xdf => (2, u32::from(first & 0x1f)),
        0xe0..=0xef => (3, u32::from(first & 0x0f)),
        0xf0..=0xf4 => (4, u32::from(first & 0x07)),
        _ => return ('\u{fffd}', 1),
    };
    for offset in 1..width {
        let Some(&byte) = input.get(offset) else {
            return ('\u{fffd}', offset);
        };
        if !(0x80..=0xbf).contains(&byte)
            || (offset == 1
                && ((first == 0xe0 && byte < 0xa0)
                    || (first == 0xf0 && byte < 0x90)
                    || (first == 0xf4 && byte > 0x8f)))
        {
            return ('\u{fffd}', offset);
        }
        scalar = (scalar << 6) | u32::from(byte & 0x3f);
    }
    // Only nonscalar admitted by prefix checks is a complete encoded surrogate.
    (char::from_u32(scalar).unwrap_or('\u{fffd}'), width)
}
