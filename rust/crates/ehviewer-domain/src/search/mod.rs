//! Search-query normalization and tag-keyword formatting.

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

/// A tag keyword as remote search takes it: ending in `$`, the tag quoted when
/// it holds a space.
///
/// Given `translation`, the translated namespace and tag, the result is instead
/// the text a title shows: `namespace：tag`.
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
