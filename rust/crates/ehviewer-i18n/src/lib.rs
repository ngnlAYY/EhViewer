//! The application's string catalog.
//!
//! [`Str`] and [`Plural`] name every string and plural resource of the
//! application; [`Catalog`] gives their text for one [`Locale`]. The catalog
//! knows no UI toolkit.

mod catalog;
#[cfg(test)]
mod compile;
mod locale;
mod plural;
mod resources;
mod template;

pub use catalog::Catalog;
pub use locale::Locale;
pub use plural::{Category, Rule};
pub use resources::{Plural, Str};
pub use template::{Arg, ArgKind, FormatError, ParseError};
