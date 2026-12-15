//! The compiled resource tables and the keys generated from the base
//! resources.

use crate::plural::Category;
use crate::template::ArgKind;

/// A span over a string's text, in UTF-16 units.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Span {
    /// The span's name (`b`, `i`, `u`, `strike`), followed by
    /// `;attribute=value` for each attribute of the element.
    pub name: &'static str,
    /// The first unit.
    pub first: u32,
    /// The last unit.
    pub last: u32,
}

/// A compiled resource: the plain text and its spans.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Entry {
    /// The text.
    pub text: &'static str,
    /// The spans of the markup.
    pub spans: &'static [Span],
}

/// The entries of one plural resource by category.
pub(crate) type Items = &'static [(Category, Entry)];

/// The resources of one locale, sorted by key.
pub(crate) struct LocaleData {
    /// The strings by `Str` position.
    pub(crate) strings: &'static [(usize, Entry)],
    /// The plurals by `Plural` position.
    pub(crate) plurals: &'static [(usize, Items)],
}

#[allow(clippy::pedantic, reason = "generated from the resource files")]
mod generated {
    use super::{ArgKind, Category, Entry, LocaleData, Span};

    include!(concat!(env!("OUT_DIR"), "/resources.rs"));
}

#[cfg(test)]
pub(crate) use generated::DIRECTORIES;
pub(crate) use generated::LOCALES;
pub use generated::{Plural, Str};

#[cfg(test)]
mod tests;
