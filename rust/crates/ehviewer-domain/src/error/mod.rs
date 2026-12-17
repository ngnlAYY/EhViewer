//! The shared failure for rejected input.

use std::fmt;

/// Input that violates a documented domain rule, such as an inconsistent
/// counter or an out-of-range size reported by the platform.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InvalidInput;

impl fmt::Display for InvalidInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("invalid input")
    }
}

impl std::error::Error for InvalidInput {}

#[cfg(test)]
mod tests;
