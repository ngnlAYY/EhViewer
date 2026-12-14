//! Small display and persisted-flag rules: rating buckets, archive option labels and
//! download sort flags. Android retains resources, Compose layout and `DataStore`.

/// Maximum primitive frame, including raw UTF-16 archive fields.
pub const MAX_FACTS: usize = 1024 * 1024;

/// Archive label: the original-resolution resource.
pub const NAME_ORIGINAL: i32 = 0;
/// Archive label: the resample resource.
pub const NAME_RESAMPLE: i32 = 1;
/// Archive label: the server-provided H@H name.
pub const NAME_SERVER: i32 = 2;
/// Archive cost: the localized free resource.
pub const COST_FREE: i32 = 0;
/// Archive cost: the server-provided cost text.
pub const COST_SERVER: i32 = 1;

/// Persisted download sort field codes (gid, title, time, pages).
pub const SORT_FIELDS: [i32; 4] = [0, 1, 2, 4];
/// Default sort field for unknown persisted codes: time.
pub const DEFAULT_SORT_FIELD: i32 = 2;

/// Fixed, input-free display failures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayError {
    /// The operation or frame shape is invalid.
    Input,
    /// Kotlin `roundToInt` rejects `NaN`.
    NotANumber,
}

impl DisplayError {
    /// Sanitized boundary diagnostic; the `NaN` text matches Kotlin's own message.
    #[must_use]
    pub const fn message(self) -> &'static str {
        match self {
            Self::Input => "Invalid display rule input",
            Self::NotANumber => "Cannot round NaN value.",
        }
    }
}

/// Java `Math.round(float)`: `floor(a + 1/2)` without intermediate float rounding,
/// saturating like the JVM narrowing conversion.
#[allow(
    clippy::cast_possible_truncation,
    reason = "the JVM narrowing conversion saturates exactly like Rust's float-to-int cast"
)]
fn java_round(value: f32) -> i32 {
    let bits = value.to_bits();
    let biased_exponent = ((bits >> 23) & 0xff).cast_signed();
    let shift = 149 - biased_exponent;
    if (0..32).contains(&shift) {
        let magnitude = i64::from((bits & 0x007f_ffff) | 0x0080_0000);
        let signed = if bits >> 31 == 1 {
            -magnitude
        } else {
            magnitude
        };
        i32::try_from(((signed >> shift) + 1) >> 1).unwrap_or(0)
    } else {
        value as i32
    }
}

/// Rating text bucket for `(rating * 2).roundToInt()`: 1..=10, or 0 for the none text.
///
/// # Errors
/// Rejects `NaN` exactly where Kotlin's `roundToInt` throws.
pub fn rating_bucket(rating: f32) -> Result<i32, DisplayError> {
    let doubled = rating * 2.0;
    if doubled.is_nan() {
        return Err(DisplayError::NotANumber);
    }
    let rounded = java_round(doubled);
    Ok(if (1..=10).contains(&rounded) {
        rounded
    } else {
        0
    })
}

/// Minimum selectable rating, Kotlin `coerceAtLeast(0.5f)`: `NaN` and larger values keep their bits.
#[must_use]
pub fn rating_at_least_half(rating: f32) -> f32 {
    if rating < 0.5 { 0.5 } else { rating }
}

/// One archive option's observations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArchiveFacts<'a> {
    /// H@H option.
    pub hath: bool,
    /// Raw UTF-16 resolution code.
    pub res: &'a [u16],
    /// Raw UTF-16 cost text.
    pub cost: &'a [u16],
}

const ORG: [u16; 3] = [111, 114, 103];
const FREE_REGULAR: [u16; 5] = [70, 114, 101, 101, 33];
const FREE_HATH: [u16; 4] = [70, 114, 101, 101];

/// Regular options first, then H@H, each in source order.
/// Returns the regular count and `(sourceIndex, nameKind, costKind)` per displayed option.
#[must_use]
pub fn archive_options(items: &[ArchiveFacts<'_>]) -> (usize, Vec<(usize, i32, i32)>) {
    let mut result = Vec::with_capacity(items.len());
    for hath in [false, true] {
        for (index, item) in items
            .iter()
            .enumerate()
            .filter(|(_, item)| item.hath == hath)
        {
            let name = if item.res == ORG {
                NAME_ORIGINAL
            } else if hath {
                NAME_SERVER
            } else {
                NAME_RESAMPLE
            };
            let free = if hath {
                &FREE_HATH[..]
            } else {
                &FREE_REGULAR[..]
            };
            let cost = if item.cost == free {
                COST_FREE
            } else {
                COST_SERVER
            };
            result.push((index, name, cost));
        }
    }
    (items.iter().filter(|item| !item.hath).count(), result)
}

/// Persisted download sort flag: `group shl 4 or (field shl 1) or order`.
///
/// # Errors
/// Rejects unknown fields, orders or group flags.
pub fn encode_sort(field: i32, order: i32, group: i32) -> Result<i32, DisplayError> {
    if !SORT_FIELDS.contains(&field) || !(0..=1).contains(&order) || !(0..=1).contains(&group) {
        return Err(DisplayError::Input);
    }
    Ok(group << 4 | field << 1 | order)
}

/// Decode `[field, order, group]`; unknown field codes fall back to time.
#[must_use]
pub fn decode_sort(flag: i32) -> [i32; 3] {
    let field = (flag & 0xf) >> 1;
    [
        if SORT_FIELDS.contains(&field) {
            field
        } else {
            DEFAULT_SORT_FIELD
        },
        flag & 1,
        i32::from(flag >> 4 == 1),
    ]
}

fn float(bits: i32) -> f32 {
    f32::from_bits(u32::from_ne_bytes(bits.to_ne_bytes()))
}

fn float_bits(value: f32) -> i32 {
    i32::from_ne_bytes(value.to_bits().to_ne_bytes())
}

fn archive_frame(facts: &[i32]) -> Result<Vec<i32>, DisplayError> {
    let (count, mut rest) = facts.split_first().ok_or(DisplayError::Input)?;
    let count = usize::try_from(*count).map_err(|_| DisplayError::Input)?;
    if count > MAX_FACTS {
        return Err(DisplayError::Input);
    }
    let mut owned = Vec::with_capacity(count);
    for _ in 0..count {
        let (hath, after) = rest.split_first().ok_or(DisplayError::Input)?;
        let mut fields = [Vec::new(), Vec::new()];
        rest = after;
        for field in &mut fields {
            let (length, after) = rest.split_first().ok_or(DisplayError::Input)?;
            let length = usize::try_from(*length).map_err(|_| DisplayError::Input)?;
            let (text, after) = after.split_at_checked(length).ok_or(DisplayError::Input)?;
            *field = text
                .iter()
                .map(|unit| u16::try_from(*unit).map_err(|_| DisplayError::Input))
                .collect::<Result<_, _>>()?;
            rest = after;
        }
        if !(0..=1).contains(hath) {
            return Err(DisplayError::Input);
        }
        owned.push((*hath == 1, fields));
    }
    if !rest.is_empty() {
        return Err(DisplayError::Input);
    }
    let items: Vec<_> = owned
        .iter()
        .map(|(hath, [res, cost])| ArchiveFacts {
            hath: *hath,
            res,
            cost,
        })
        .collect();
    let (regular, options) = archive_options(&items);
    let index = |value: usize| i32::try_from(value).map_err(|_| DisplayError::Input);
    let mut result = vec![index(regular)?];
    for (source, name, cost) in options {
        result.extend([index(source)?, name, cost]);
    }
    Ok(result)
}

/// V1 primitive frame.
/// - 0: `[ratingBits]` -> `[bucket]`
/// - 1: `[ratingBits]` -> `[clampedBits]`
/// - 2: `[count, (hath, resLength, res..., costLength, cost...)...]` -> archive plan
/// - 3: `[field, order, group]` -> `[flag]`
/// - 4: `[flag]` -> `[field, order, group]`
///
/// # Errors
/// Rejects unknown operations, malformed frames and `NaN` rating buckets.
pub fn plan(operation: i32, facts: &[i32]) -> Result<Vec<i32>, DisplayError> {
    if facts.len() > MAX_FACTS {
        return Err(DisplayError::Input);
    }
    match (operation, facts) {
        (0, [bits]) => Ok(vec![rating_bucket(float(*bits))?]),
        (1, [bits]) => Ok(vec![float_bits(rating_at_least_half(float(*bits)))]),
        (2, _) => archive_frame(facts),
        (3, [field, order, group]) => Ok(vec![encode_sort(*field, *order, *group)?]),
        (4, [flag]) => Ok(decode_sort(*flag).to_vec()),
        _ => Err(DisplayError::Input),
    }
}

#[cfg(test)]
mod tests;
