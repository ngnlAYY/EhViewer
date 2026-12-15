//! ICU `like()` as Android's platform `SQLite` registers it (`SQLITE_ENABLE_ICU`).
//!
//! Implements `icuLikeFunc`/`icuLikeCompare` of `ext/icu/icu.c` in the bundled
//! `SQLite` 3.55.0 amalgamation. Characters are read like
//! `SQLITE_ICU_READ_UTF8` (overlong, surrogate and U+FFFE/U+FFFF results become
//! U+FFFD), compared after Unicode 16.0.0 simple case folding
//! (`u_foldCase(c, U_FOLD_CASE_DEFAULT)`), and operands end at their first NUL
//! like the C strings. The `%` recursion runs on an explicit stack so the
//! 50,000-byte pattern limit cannot exhaust the calling thread's stack.

mod folding;

use rusqlite::{
    Connection,
    functions::{Context, FunctionFlags},
    types::ValueRef,
};
use std::borrow::Cow;

/// `SQLITE_MAX_LIKE_PATTERN_LENGTH`.
const MAX_PATTERN_BYTES: usize = 50_000;
const MATCH_ALL: u8 = b'%';
const MATCH_ONE: u8 = b'_';

/// `icuUtf8Trans1`: payload bits of a lead byte at or above 0xC0.
const LEAD_PAYLOAD: [u8; 64] = [
    0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d, 0x0e, 0x0f,
    0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1a, 0x1b, 0x1c, 0x1d, 0x1e, 0x1f,
    0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d, 0x0e, 0x0f,
    0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x00, 0x01, 0x02, 0x03, 0x00, 0x01, 0x00, 0x00,
];

/// Registers `like(pattern, string)` and `like(pattern, string, escape)` with
/// ICU's flags, replacing `SQLite`'s ASCII-only built-in on this connection.
pub(crate) fn register(connection: &Connection) -> rusqlite::Result<()> {
    let flags = FunctionFlags::SQLITE_UTF8
        | FunctionFlags::SQLITE_DETERMINISTIC
        | FunctionFlags::SQLITE_INNOCUOUS;
    connection.create_scalar_function("like", 2, flags, like)?;
    connection.create_scalar_function("like", 3, flags, like)
}

/// Whether `string` matches the `LIKE` `pattern` with no escape character, as
/// the registered `like()` answers `string LIKE pattern`. A pattern over
/// `SQLITE_MAX_LIKE_PATTERN_LENGTH` matches nothing, where the query fails.
#[must_use]
pub fn matches(pattern: &str, string: &str) -> bool {
    pattern.len() <= MAX_PATTERN_BYTES && compare(pattern.as_bytes(), string.as_bytes(), 0)
}

fn failure(message: &str) -> rusqlite::Error {
    rusqlite::Error::UserFunctionError(message.into())
}

/// `sqlite3_value_text` bytes; REAL operands fail closed instead of being
/// formatted with `SQLite`'s `%!.15g`.
fn operand(value: ValueRef<'_>) -> rusqlite::Result<Option<Cow<'_, [u8]>>> {
    match value {
        ValueRef::Null => Ok(None),
        ValueRef::Text(bytes) | ValueRef::Blob(bytes) => Ok(Some(Cow::Borrowed(bytes))),
        ValueRef::Integer(number) => Ok(Some(Cow::Owned(number.to_string().into_bytes()))),
        ValueRef::Real(_) => Err(failure("ICU LIKE does not format REAL operands")),
    }
}

fn like(context: &mut Context<'_>) -> rusqlite::Result<Option<bool>> {
    let pattern = operand(context.get_raw(0))?;
    let string = operand(context.get_raw(1))?;
    if pattern.as_deref().map_or(0, <[u8]>::len) > MAX_PATTERN_BYTES {
        return Err(failure("LIKE or GLOB pattern too complex"));
    }
    let mut escape = 0;
    if context.len() == 3 {
        let Some(bytes) = operand(context.get_raw(2))? else {
            return Ok(None);
        };
        escape = single_character(&bytes)
            .ok_or_else(|| failure("ESCAPE expression must be a single character"))?;
    }
    Ok(pattern
        .zip(string)
        .map(|(pattern, string)| compare(&pattern, &string, escape)))
}

/// `U8_NEXT` consuming every byte. Ill-formed escapes fail closed; ICU would
/// turn a lone ill-formed sequence into `U_SENTINEL`, which matches nothing.
fn single_character(bytes: &[u8]) -> Option<u32> {
    let mut characters = std::str::from_utf8(bytes).ok()?.chars();
    let character = characters.next()?;
    characters.next().is_none().then_some(u32::from(character))
}

/// The byte at `index`, or the C terminator past the end.
fn at(bytes: &[u8], index: usize) -> u8 {
    bytes.get(index).copied().unwrap_or(0)
}

/// `SQLITE_ICU_READ_UTF8`.
fn read(bytes: &[u8], index: &mut usize) -> u32 {
    let lead = at(bytes, *index);
    *index += 1;
    if lead < 0xC0 {
        return u32::from(lead);
    }
    let mut character = u32::from(LEAD_PAYLOAD[usize::from(lead - 0xC0)]);
    while at(bytes, *index) & 0xC0 == 0x80 {
        character = (character << 6) + u32::from(at(bytes, *index) & 0x3F);
        *index += 1;
    }
    if character < 0x80 || character & 0xFFFF_F800 == 0xD800 || character & 0xFFFF_FFFE == 0xFFFE {
        character = 0xFFFD;
    }
    character
}

/// `SQLITE_ICU_SKIP_UTF8`.
fn skip(bytes: &[u8], index: &mut usize) {
    let lead = at(bytes, *index);
    *index += 1;
    if lead >= 0xC0 {
        while at(bytes, *index) & 0xC0 == 0x80 {
            *index += 1;
        }
    }
}

/// `u_foldCase(c, U_FOLD_CASE_DEFAULT)`; values without a mapping fold to themselves.
fn fold(character: u32) -> u32 {
    folding::SIMPLE
        .binary_search_by_key(&character, |&(source, _)| source)
        .map_or(character, |index| folding::SIMPLE[index].1)
}

/// How one `icuLikeCompare` activation ended.
enum Outcome {
    Matched,
    Failed,
    /// Reached an unescaped `%` with more pattern and string left: the `%`
    /// loop tries the rest of the pattern from each remaining character.
    Star {
        pattern: usize,
        string: usize,
    },
}

/// One activation of `icuLikeCompare` until it returns or enters its `%` loop.
fn activation(pattern: &[u8], string: &[u8], mut p: usize, mut s: usize, escape: u32) -> Outcome {
    let mut previous_escape = false;
    loop {
        let character = read(pattern, &mut p);
        if character == 0 {
            return if at(string, s) == 0 {
                Outcome::Matched
            } else {
                Outcome::Failed
            };
        }
        if character == u32::from(MATCH_ALL) && !previous_escape && character != escape {
            // Runs of '%' and '_' are skipped by raw byte, ignoring the escape.
            loop {
                let next = at(pattern, p);
                if next != MATCH_ALL && next != MATCH_ONE {
                    break;
                }
                if next == MATCH_ONE {
                    if at(string, s) == 0 {
                        return Outcome::Failed;
                    }
                    skip(string, &mut s);
                }
                p += 1;
            }
            if at(pattern, p) == 0 {
                return Outcome::Matched;
            }
            if at(string, s) == 0 {
                return Outcome::Failed;
            }
            return Outcome::Star {
                pattern: p,
                string: s,
            };
        } else if character == u32::from(MATCH_ONE) && !previous_escape && character != escape {
            if at(string, s) == 0 {
                return Outcome::Failed;
            }
            skip(string, &mut s);
        } else if character == escape && !previous_escape {
            previous_escape = true;
        } else {
            if fold(read(string, &mut s)) != fold(character) {
                return Outcome::Failed;
            }
            previous_escape = false;
        }
    }
}

/// `icuLikeCompare(pattern, string, escape)` without native recursion.
fn compare(pattern: &[u8], string: &[u8], escape: u32) -> bool {
    // Suspended '%' loops, innermost last: pattern rest and string position tried.
    let mut stars: Vec<(usize, usize)> = Vec::new();
    let mut outcome = activation(pattern, string, 0, 0, escape);
    loop {
        match outcome {
            Outcome::Matched => return true,
            Outcome::Star {
                pattern: rest,
                string: position,
            } => {
                stars.push((rest, position));
                outcome = activation(pattern, string, rest, position, escape);
            }
            Outcome::Failed => loop {
                // The innermost loop moves on; an exhausted loop fails its caller.
                let Some((rest, position)) = stars.last_mut() else {
                    return false;
                };
                skip(string, position);
                if at(string, *position) != 0 {
                    outcome = activation(pattern, string, *rest, *position, escape);
                    break;
                }
                stars.pop();
            },
        }
    }
}

#[cfg(test)]
mod tests;
