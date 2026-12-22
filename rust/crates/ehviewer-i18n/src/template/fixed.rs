// The digits of the `%f` conversion; `mod.rs` includes this file.

/// A fixed-point rendering of `value` with `precision` decimals, rounded half
/// up from the shortest decimal digits that identify the value, as Java does.
fn fixed(value: f64, precision: usize) -> String {
    let scientific = format!("{:e}", value.abs());
    let (mantissa, exponent) = scientific.split_once('e').unwrap_or((&scientific, "0"));
    let exponent: i64 = exponent.parse().unwrap_or(0);
    let all: Vec<u8> = mantissa
        .bytes()
        .filter(u8::is_ascii_digit)
        .map(|b| b - b'0')
        .collect();
    let keep = exponent + 1 + i64::try_from(precision).unwrap_or(0);
    let mut scaled: Vec<u8> = Vec::new();
    let mut round_up = false;
    if let Ok(keep) = usize::try_from(keep) {
        scaled = all.iter().copied().take(keep).collect();
        scaled.resize(keep, 0);
        round_up = all.get(keep).is_some_and(|digit| *digit >= 5);
    }
    if round_up {
        if let Some(last) = scaled.iter().rposition(|digit| *digit != 9) {
            scaled[last] += 1;
            scaled[last + 1..].fill(0);
        } else {
            scaled.fill(0);
            scaled.insert(0, 1);
        }
    }
    let mut text: String = scaled
        .iter()
        .map(|digit| char::from(b'0' + digit))
        .collect();
    text = text.trim_start_matches('0').to_owned();
    let text = format!("{text:0>width$}", width = precision + 1);
    let (whole, fraction) = text.split_at(text.len() - precision);
    if precision == 0 {
        whole.to_owned()
    } else {
        format!("{whole}.{fraction}")
    }
}
