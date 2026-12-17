//! CLDR cardinal plural rules for the shipped languages, for integer counts.

/// A plural category.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Category {
    /// `zero`.
    Zero,
    /// `one`.
    One,
    /// `two`.
    Two,
    /// `few`.
    Few,
    /// `many`.
    Many,
    /// `other`: the category every plural resource defines.
    Other,
}

/// The cardinal rule of a language.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Rule {
    /// Japanese, Korean, Thai and Chinese: every count is `other`.
    Other,
    /// English, German, Norwegian Bokmål and Turkish: 1 is `one`.
    One,
    /// French: 0 and 1 are `one`; multiples of a million are `many`.
    French,
    /// Spanish: 1 is `one`; multiples of a million are `many`.
    Spanish,
}

impl Rule {
    /// The category of `count`.
    #[must_use]
    pub fn select(self, count: u64) -> Category {
        let one = match self {
            Self::Other => false,
            Self::One | Self::Spanish => count == 1,
            Self::French => count <= 1,
        };
        let many = matches!(self, Self::French | Self::Spanish)
            && count != 0
            && count.is_multiple_of(1_000_000);
        if one {
            Category::One
        } else if many {
            Category::Many
        } else {
            Category::Other
        }
    }
}

#[cfg(test)]
mod tests;
