//! The spelling of a path segment in a document address.

use std::fmt::Write as _;

/// The punctuation `Uri.encode` leaves as it is.
const UNRESERVED: &[u8] = b"_-!.~'()*";

/// Appends `segment` to `out` as `android.net.Uri.encode` spells it: ASCII
/// letters, digits and `_-!.~'()*` stay, every other byte of the UTF-8 text
/// becomes `%XX` with upper-case digits.
///
/// Spelling the address here saves the platform calls that build it for every
/// child of a listed directory.
pub fn encode_uri_segment(out: &mut String, segment: &str) {
    for byte in segment.bytes() {
        if byte.is_ascii_alphanumeric() || UNRESERVED.contains(&byte) {
            out.push(char::from(byte));
        } else {
            // Writing to a `String` does not fail.
            let _ = write!(out, "%{byte:02X}");
        }
    }
}

#[cfg(test)]
mod tests;
