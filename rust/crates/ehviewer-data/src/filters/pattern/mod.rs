//! The regular expressions users write, compiled with an engine that has
//! lookaround and backreferences.

use fancy_regex::Regex;

use crate::error::Error;

pub(crate) struct Pattern(Regex);

impl Pattern {
    pub(crate) fn new(pattern: &str) -> Result<Self, Error> {
        Regex::new(pattern).map(Self).map_err(|_| Error::Pattern)
    }

    /// Whether the expression finds a match anywhere in `text`. A search that
    /// exceeds the engine's backtracking limit finds none.
    pub(crate) fn is_match(&self, text: &str) -> bool {
        self.0.is_match(text).unwrap_or(false)
    }
}

#[cfg(test)]
mod tests;
