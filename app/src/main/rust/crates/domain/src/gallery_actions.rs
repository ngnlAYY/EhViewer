//! Comment and tag action menus, vote feedback, vote-status rows and comment anchors.
//! Android retains resource text, dialogs, HTML/Spanned rendering, HTTP execution and the
//! server-authoritative refreshes that follow every vote.
use std::collections::HashSet;

/// Maximum UTF-16 units per tag, translation, vote status or anchor URL.
pub const MAX_TEXT: usize = 128 * 1024;
/// Maximum primitive frame, including raw UTF-16 and JVM whitespace observations.
pub const MAX_FACTS: usize = 1024 * 1024;
/// Maximum comment ids searched for one anchor.
pub const MAX_IDS: usize = 1024 * 1024;

/// Copy the comment text.
pub const COMMENT_COPY: i32 = 0;
/// Block the commenter.
pub const COMMENT_BLOCK: i32 = 1;
/// Edit the comment.
pub const COMMENT_EDIT: i32 = 2;
/// Vote up.
pub const COMMENT_VOTE_UP: i32 = 3;
/// Cancel an up vote.
pub const COMMENT_CANCEL_VOTE_UP: i32 = 4;
/// Vote down.
pub const COMMENT_VOTE_DOWN: i32 = 5;
/// Cancel a down vote.
pub const COMMENT_CANCEL_VOTE_DOWN: i32 = 6;
/// Show the vote status rows.
pub const COMMENT_VOTE_STATUS: i32 = 7;

/// Search the tag.
pub const TAG_SEARCH: i32 = 0;
/// Copy the tag.
pub const TAG_COPY: i32 = 1;
/// Copy the translation.
pub const TAG_COPY_TRANSLATION: i32 = 2;
/// Open the definition of the raw value.
pub const TAG_DEFINITION: i32 = 3;
/// Add a tag filter.
pub const TAG_FILTER: i32 = 4;
/// Vote the tag up.
pub const TAG_VOTE_UP: i32 = 5;
/// Vote the tag down.
pub const TAG_VOTE_DOWN: i32 = 6;
/// Withdraw an existing tag vote.
pub const TAG_WITHDRAW: i32 = 7;

/// Not a `#c` comment anchor; the URL continues to ordinary navigation.
pub const NOT_ANCHOR: i32 = -2;
/// A `#c` anchor whose id does not parse or is not in the list.
pub const ANCHOR_MISSING: i32 = -1;

/// Fixed, input-free failure for malformed observations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidInput;

impl InvalidInput {
    /// Sanitized boundary diagnostic.
    #[must_use]
    pub const fn message(self) -> &'static str {
        "Invalid gallery action input"
    }
}

/// Comment facts read from the parsed comment.
#[allow(
    clippy::struct_excessive_bools,
    reason = "each flag mirrors one server-provided comment capability"
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CommentFacts {
    /// Uploader comment.
    pub uploader: bool,
    /// Editable by the current user.
    pub editable: bool,
    /// Up vote available.
    pub vote_up_able: bool,
    /// Already voted up.
    pub vote_up_ed: bool,
    /// Down vote available.
    pub vote_down_able: bool,
    /// Already voted down.
    pub vote_down_ed: bool,
    /// Vote state text is non-null and non-empty.
    pub has_vote_state: bool,
}

/// Ordered comment menu actions.
#[must_use]
pub fn comment_menu(facts: CommentFacts) -> Vec<i32> {
    let mut actions = vec![COMMENT_COPY];
    if !facts.uploader && !facts.editable {
        actions.push(COMMENT_BLOCK);
    }
    if facts.editable {
        actions.push(COMMENT_EDIT);
    }
    if facts.vote_up_able {
        actions.push(if facts.vote_up_ed {
            COMMENT_CANCEL_VOTE_UP
        } else {
            COMMENT_VOTE_UP
        });
    }
    if facts.vote_down_able {
        actions.push(if facts.vote_down_ed {
            COMMENT_CANCEL_VOTE_DOWN
        } else {
            COMMENT_VOTE_DOWN
        });
    }
    if facts.has_vote_state {
        actions.push(COMMENT_VOTE_STATUS);
    }
    actions
}

/// Vote value sent for one comment direction.
#[must_use]
pub const fn comment_vote(up: bool) -> i32 {
    if up { 1 } else { -1 }
}

/// Feedback after the vote and the refresh both succeed:
/// 0 voted up, 1 cancelled up, 2 voted down, 3 cancelled down.
#[must_use]
pub const fn comment_vote_message(up: bool, result_vote: i32) -> i32 {
    match (up, result_vote != 0) {
        (true, true) => 0,
        (true, false) => 1,
        (false, true) => 2,
        (false, false) => 3,
    }
}

/// Tag menu: UTF-16 start of the raw value after the first colon, then (action, vote) pairs.
///
/// # Errors
/// Rejects an unknown vote status (0 none, 1 up, 2 down).
pub fn tag_menu(
    tag: &[u16],
    translation: &[u16],
    signed_in: bool,
    vote: i32,
) -> Result<(usize, Vec<[i32; 2]>), InvalidInput> {
    if !(0..=2).contains(&vote) {
        return Err(InvalidInput);
    }
    let raw = tag
        .iter()
        .position(|unit| *unit == 58)
        .map_or(0, |index| index + 1);
    let mut actions = vec![[TAG_SEARCH, 0], [TAG_COPY, 0]];
    if tag[raw..] != *translation {
        actions.push([TAG_COPY_TRANSLATION, 0]);
    }
    actions.extend([[TAG_DEFINITION, 0], [TAG_FILTER, 0]]);
    if signed_in {
        match vote {
            0 => actions.extend([[TAG_VOTE_UP, 1], [TAG_VOTE_DOWN, -1]]),
            1 => actions.push([TAG_WITHDRAW, -1]),
            _ => actions.push([TAG_WITHDRAW, 1]),
        }
    }
    Ok((raw, actions))
}

fn trim(text: &[u16], whitespace: &HashSet<u16>, mut start: usize, mut end: usize) -> [usize; 2] {
    while start < end && whitespace.contains(&text[start]) {
        start += 1;
    }
    while end > start && whitespace.contains(&text[end - 1]) {
        end -= 1;
    }
    [start, end]
}

/// Vote-status rows as `[nameStart, nameEnd, voteStart, voteEnd]` UTF-16 ranges.
/// Splits on every comma (keeping empty segments), trims JVM whitespace, then splits each
/// segment at its last ASCII space; a segment without one keeps an empty vote.
///
/// # Errors
/// Rejects oversized text.
pub fn vote_status(text: &[u16], whitespace: &[u16]) -> Result<Vec<usize>, InvalidInput> {
    if text.len() > MAX_TEXT {
        return Err(InvalidInput);
    }
    let whitespace: HashSet<u16> = whitespace.iter().copied().collect();
    let mut rows = Vec::new();
    let mut start = 0;
    for end in (0..=text.len()).filter(|index| *index == text.len() || text[*index] == 44) {
        let [segment_start, segment_end] = trim(text, &whitespace, start, end);
        let segment = &text[segment_start..segment_end];
        match segment.iter().rposition(|unit| *unit == 32) {
            None => rows.extend([segment_start, segment_end, segment_end, segment_end]),
            Some(space) => {
                let space = segment_start + space;
                rows.extend(trim(text, &whitespace, segment_start, space));
                rows.extend(trim(text, &whitespace, space + 1, segment_end));
            }
        }
        start = end + 1;
    }
    Ok(rows)
}

fn valid_digit_facts(text: &[u16], digits: &[u8]) -> bool {
    text.len() <= MAX_TEXT
        && text.len() == digits.len()
        && digits
            .iter()
            .all(|fact| fact & !31 == 0 && matches!(fact & 15, 0..=9 | 15))
}

/// Kotlin `String.toLongOrNull()` over raw UTF-16 with platform `Character.digit` facts.
fn long_value(text: &[u16], digits: &[u8]) -> Option<i64> {
    let first = *text.first()?;
    let (negative, start) = if first < 48 {
        if text.len() == 1 {
            return None;
        }
        match first {
            45 => (true, 1),
            43 => (false, 1),
            _ => return None,
        }
    } else {
        (false, 0)
    };
    let limit: u64 = if negative { 1 << 63 } else { (1 << 63) - 1 };
    let mut value = 0_u64;
    for fact in &digits[start..] {
        let digit = fact & 15;
        if digit > 9 {
            return None;
        }
        value = value.checked_mul(10)?.checked_add(u64::from(digit))?;
        if value > limit {
            return None;
        }
    }
    let signed = if negative {
        -i128::from(value)
    } else {
        i128::from(value)
    };
    i64::try_from(signed).ok()
}

/// Resolve a clicked comment URL: [`NOT_ANCHOR`], [`ANCHOR_MISSING`] or the first list index.
///
/// # Errors
/// Rejects oversized text or id lists and malformed digit facts.
pub fn comment_anchor(url: &[u16], digits: &[u8], ids: &[i64]) -> Result<i32, InvalidInput> {
    if !valid_digit_facts(url, digits) || ids.len() > MAX_IDS {
        return Err(InvalidInput);
    }
    if !url.starts_with(&[35, 99]) {
        return Ok(NOT_ANCHOR);
    }
    let Some(id) = long_value(&url[2..], &digits[2..]) else {
        return Ok(ANCHOR_MISSING);
    };
    Ok(ids
        .iter()
        .position(|value| *value == id)
        .map_or(ANCHOR_MISSING, |index| {
            i32::try_from(index).unwrap_or(ANCHOR_MISSING)
        }))
}

fn units(values: &[i32]) -> Result<Vec<u16>, InvalidInput> {
    values
        .iter()
        .map(|value| u16::try_from(*value).map_err(|_| InvalidInput))
        .collect()
}

fn bit(value: i32) -> Result<bool, InvalidInput> {
    match value {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(InvalidInput),
    }
}

fn index(value: usize) -> Result<i32, InvalidInput> {
    i32::try_from(value).map_err(|_| InvalidInput)
}

/// V1 primitive frame.
/// - 0: seven comment flags -> ordered actions
/// - 1: `[up]` -> `[vote]`
/// - 2: `[up, resultVote]` -> `[message]`
/// - 3: `[signedIn, vote, tagLength, tag..., translation...]` -> `[rawStart, (action, vote)...]`
/// - 4: `[textLength, text..., whitespace...]` -> vote-status ranges
///
/// # Errors
/// Rejects unknown operations and malformed frames without echoing input.
pub fn plan(operation: i32, facts: &[i32]) -> Result<Vec<i32>, InvalidInput> {
    if facts.len() > MAX_FACTS {
        return Err(InvalidInput);
    }
    match (operation, facts) {
        (
            0,
            [
                uploader,
                editable,
                up_able,
                up_ed,
                down_able,
                down_ed,
                state,
            ],
        ) => Ok(comment_menu(CommentFacts {
            uploader: bit(*uploader)?,
            editable: bit(*editable)?,
            vote_up_able: bit(*up_able)?,
            vote_up_ed: bit(*up_ed)?,
            vote_down_able: bit(*down_able)?,
            vote_down_ed: bit(*down_ed)?,
            has_vote_state: bit(*state)?,
        })),
        (1, [up]) => Ok(vec![comment_vote(bit(*up)?)]),
        (2, [up, result]) => Ok(vec![comment_vote_message(bit(*up)?, *result)]),
        (3, [signed_in, vote, length, rest @ ..]) => {
            let length = usize::try_from(*length).map_err(|_| InvalidInput)?;
            let (tag, translation) = rest.split_at_checked(length).ok_or(InvalidInput)?;
            let (tag, translation) = (units(tag)?, units(translation)?);
            if tag.len() > MAX_TEXT || translation.len() > MAX_TEXT {
                return Err(InvalidInput);
            }
            let (raw, actions) = tag_menu(&tag, &translation, bit(*signed_in)?, *vote)?;
            let mut result = vec![index(raw)?];
            result.extend(actions.into_iter().flatten());
            Ok(result)
        }
        (4, [length, rest @ ..]) => {
            let length = usize::try_from(*length).map_err(|_| InvalidInput)?;
            let (text, whitespace) = rest.split_at_checked(length).ok_or(InvalidInput)?;
            vote_status(&units(text)?, &units(whitespace)?)?
                .into_iter()
                .map(index)
                .collect()
        }
        _ => Err(InvalidInput),
    }
}

#[cfg(test)]
mod tests;
