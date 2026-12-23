//! The compiled resource tables and the keys generated from the base
//! resources.

use crate::plural::Category;
#[cfg(test)]
use crate::template::ArgKind;

/// The entries of one plural resource by category.
pub(crate) type Items = &'static [(Category, &'static str)];

/// The resources of one locale, sorted by key.
pub(crate) struct LocaleData {
    /// The strings by `Str` position.
    pub(crate) strings: &'static [(usize, &'static str)],
    /// The plurals by `Plural` position.
    pub(crate) plurals: &'static [(usize, Items)],
}

#[allow(clippy::pedantic, reason = "generated from the resource files")]
mod generated {
    #[cfg(test)]
    use super::ArgKind;
    use super::{Category, LocaleData};

    include!(concat!(env!("OUT_DIR"), "/resources.rs"));
}

#[cfg(test)]
pub(crate) use generated::DIRECTORIES;
pub(crate) use generated::LOCALES;
pub use generated::{Plural, Str};

#[cfg(test)]
mod tests;
