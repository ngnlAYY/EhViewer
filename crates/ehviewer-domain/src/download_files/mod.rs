//! Download page naming, the fixed URL hash grammar and post-archive page
//! selection.

use crate::InvalidInput;

/// Formats the wrapped one-based page file name: the index plus one in the
/// digits that start at `zero_digit`, padded to eight characters including
/// the sign, a dot and `extension`.
///
/// The index addition wraps at the 32-bit limit, so `i32::MAX` names page
/// `-2147483648`.
///
/// # Errors
/// Returns [`InvalidInput`] when the ten digits from `zero_digit` are not all
/// valid characters.
pub fn page_filename(
    index: i32,
    zero_digit: char,
    extension: &str,
) -> Result<String, InvalidInput> {
    let zero = u32::from(zero_digit);
    let digit = |value: u32| char::from_u32(zero + value).ok_or(InvalidInput);
    digit(9)?;
    let number = index.wrapping_add(1);
    let digits = number.unsigned_abs().to_string();
    let negative = usize::from(number < 0);
    let mut name = String::with_capacity(extension.len() + 12);
    if number < 0 {
        name.push('-');
    }
    name.extend(std::iter::repeat_n(
        zero_digit,
        8_usize.saturating_sub(digits.len() + negative),
    ));
    for byte in digits.bytes() {
        name.push(digit(u32::from(byte - b'0'))?);
    }
    name.push('.');
    name.push_str(extension);
    Ok(name)
}

/// Finds the first `/h/` followed by forty lowercase hexadecimal digits.
///
/// Characters after the forty digits are not part of the match, and the
/// match is not tied to a host.
#[must_use]
pub fn expected_image_hash(url: &str) -> Option<String> {
    url.as_bytes()
        .windows(43)
        .find(|window| {
            window.starts_with(b"/h/")
                && window[3..]
                    .iter()
                    .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
        })
        .map(|window| window[3..].iter().map(|byte| char::from(*byte)).collect())
}

/// Selects the page slots whose file name matched, in slot order.
///
/// The caller reports one flag per slot; deleting the files stays with it.
#[must_use]
pub fn post_archive_pages(matches: &[bool]) -> Vec<usize> {
    matches
        .iter()
        .enumerate()
        .filter(|(_, matched)| **matched)
        .map(|(index, _)| index)
        .collect()
}

#[cfg(test)]
mod tests;
