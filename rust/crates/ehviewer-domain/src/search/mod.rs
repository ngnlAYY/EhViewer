//! Search-query normalization and tag-keyword formatting.
//!
//! The caller owns text-field state, search history, tag suggestions and the
//! translation database. This module receives resolved strings and returns one
//! formatted value without effects.

/// Trims the query and collapses runs of ASCII whitespace (space, tab, line
/// feed, vertical tab, form feed, carriage return) to one space.
#[must_use]
pub fn normalize_query(input: &str) -> String {
    let mut output = String::with_capacity(input.len());
    let mut in_whitespace_run = false;
    for character in input.trim().chars() {
        if matches!(
            character,
            ' ' | '\t' | '\n' | '\u{000b}' | '\u{000c}' | '\r'
        ) {
            if !in_whitespace_run {
                output.push(' ');
                in_whitespace_run = true;
            }
        } else {
            output.push(character);
            in_whitespace_run = false;
        }
    }
    output
}

/// Formats one tag keyword for remote gallery search.
///
/// `translation` is the resolved namespace and tag translation, when the
/// translated form is wanted.
#[must_use]
pub fn wrap_tag_keyword(input: &str, translation: Option<(&str, &str)>) -> String {
    if let Some((prefix, tag)) = translation {
        return format!("{prefix}：{tag}");
    }
    let (prefix, tag) = input.split_once(':').unwrap_or(("", input));
    if input.contains(' ') {
        format!("{prefix}:\"{tag}$\"")
    } else {
        format!("{input}$")
    }
}

#[cfg(test)]
mod tests;
