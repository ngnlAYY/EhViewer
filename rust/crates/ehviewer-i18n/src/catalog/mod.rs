//! The catalog: strings and plurals of one locale.

use crate::locale::Locale;
use crate::plural::Category;
use crate::resources::{Entry, Items, LOCALES, Plural, Span, Str};
use crate::template::{self, Arg, FormatError};

/// What a lookup yields when no locale of the chain defines the key, which
/// the base never allows.
const MISSING: Entry = Entry {
    text: "",
    spans: &[],
};

/// The strings and plurals of one locale, with the base behind it.
///
/// A catalog holds no state beyond its locale; copy it freely.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Catalog {
    locale: Locale,
}

impl Catalog {
    /// The catalog of a resource locale.
    #[must_use]
    pub const fn new(locale: Locale) -> Self {
        Self { locale }
    }

    /// The catalog for an ordered locale list of BCP 47 tags (see
    /// [`Locale::resolve`]).
    #[must_use]
    pub fn for_tags<S: AsRef<str>>(tags: &[S]) -> Self {
        Self::new(Locale::resolve(tags))
    }

    /// The catalog for the application language setting (see
    /// [`Locale::for_setting`]); `device` is the device's locale list.
    #[must_use]
    pub fn for_setting<S: AsRef<str>>(setting: &str, device: &[S]) -> Self {
        Self::new(Locale::for_setting(setting, device))
    }

    /// The catalog's locale.
    #[must_use]
    pub const fn locale(&self) -> Locale {
        self.locale
    }

    fn table(locale: Locale) -> &'static crate::resources::LocaleData {
        &LOCALES[locale as usize]
    }

    fn find(self, key: Str) -> Option<Entry> {
        self.locale
            .chain()
            .iter()
            .find_map(|locale| Self::own(*locale, key))
    }

    fn own(locale: Locale, key: Str) -> Option<Entry> {
        let strings = Self::table(locale).strings;
        let at = strings
            .binary_search_by_key(&(key as usize), |(position, _)| *position)
            .ok()?;
        Some(strings[at].1)
    }

    /// The text of a string, with its placeholders unexpanded: the
    /// locale's, else the first fallback locale's (the base last).
    #[must_use]
    pub fn text(&self, key: Str) -> &'static str {
        self.find(key).unwrap_or(MISSING).text
    }

    /// The spans of the string's markup, over [`Catalog::text`] in UTF-16
    /// units.
    #[must_use]
    pub fn spans(&self, key: Str) -> &'static [Span] {
        self.find(key).unwrap_or(MISSING).spans
    }

    /// Whether the catalog's own locale defines the string.
    #[must_use]
    pub fn is_localized(&self, key: Str) -> bool {
        Self::own(self.locale, key).is_some()
    }

    /// A string with its placeholders filled in as `String.format` does for
    /// the catalog's locale. Surplus arguments are ignored.
    ///
    /// # Errors
    ///
    /// Returns [`FormatError`] when an argument is missing or of the wrong
    /// kind (see [`Str::arguments`]).
    pub fn format(&self, key: Str, args: &[Arg<'_>]) -> Result<String, FormatError> {
        template::render(self.text(key), args, self.locale.decimal_separator())
    }

    /// `value` with one decimal, as `String.format("%.1f", value)` spells it
    /// for the catalog's locale.
    #[must_use]
    pub fn one_decimal(&self, value: f64) -> String {
        template::decimal(value, 1, self.locale.decimal_separator())
    }

    /// `bytes` as `N B` below 1 KiB, else with one decimal of the catalog's
    /// locale and the largest binary prefix that keeps the value under 1024.
    #[must_use]
    #[allow(
        clippy::cast_precision_loss,
        reason = "the value is shown with one decimal"
    )]
    pub fn byte_count(&self, bytes: i64) -> String {
        const PREFIXES: [char; 6] = ['K', 'M', 'G', 'T', 'P', 'E'];
        let mut prefix = None;
        let mut value = bytes as f64;
        while value >= 1024.0 && prefix.is_none_or(|index| index + 1 < PREFIXES.len()) {
            prefix = Some(prefix.map_or(0, |index| index + 1));
            value /= 1024.0;
        }
        match prefix {
            None => format!("{bytes} B"),
            Some(index) => format!("{} {}iB", self.one_decimal(value), PREFIXES[index]),
        }
    }

    /// The category the catalog's language gives a count.
    #[must_use]
    pub fn category(&self, count: u64) -> Category {
        self.locale.plural_rule().select(count)
    }

    /// The text of a plural for a count, with its placeholders unexpanded: the
    /// item of the count's category, else the `other` item, from the first
    /// locale of the fallback chain that defines the plural.
    #[must_use]
    pub fn plural_text(&self, key: Plural, count: u64) -> &'static str {
        self.plural_entry(key, count).text
    }

    fn own_plural(locale: Locale, key: Plural) -> Option<Items> {
        let plurals = Self::table(locale).plurals;
        let at = plurals
            .binary_search_by_key(&(key as usize), |(position, _)| *position)
            .ok()?;
        Some(plurals[at].1)
    }

    /// Whether the catalog's own locale defines the plural.
    #[must_use]
    pub fn is_plural_localized(&self, key: Plural) -> bool {
        Self::own_plural(self.locale, key).is_some()
    }

    fn plural_entry(self, key: Plural, count: u64) -> Entry {
        let category = self.category(count);
        let items = self
            .locale
            .chain()
            .iter()
            .find_map(|locale| Self::own_plural(*locale, key));
        let item = |wanted: Category| {
            items?
                .iter()
                .find(|(category, _)| *category == wanted)
                .map(|(_, entry)| *entry)
        };
        item(category)
            .or_else(|| item(Category::Other))
            .unwrap_or(MISSING)
    }

    /// A plural for a count with its placeholders filled in; `args` are the
    /// arguments of the template, normally including the count.
    ///
    /// # Errors
    ///
    /// Returns [`FormatError`] when an argument is missing or of the wrong
    /// kind.
    pub fn plural(&self, key: Plural, count: u64, args: &[Arg<'_>]) -> Result<String, FormatError> {
        template::render(
            self.plural_text(key, count),
            args,
            self.locale.decimal_separator(),
        )
    }
}

#[cfg(test)]
mod tests;
