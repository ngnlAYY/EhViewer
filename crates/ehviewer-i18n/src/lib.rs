//! The application's string catalog.
//!
//! [`Str`] and [`Plural`] name every string and plural resource of the
//! application; [`Catalog`] gives their text for one [`Locale`]. The catalog
//! knows no UI toolkit: a renderer holds a `Catalog` and maps its typed view
//! data to keys. See the crate README.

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
pub use resources::{Entry, Plural, Span, Str};
pub use template::{Arg, ArgKind, FormatError, ParseError};
