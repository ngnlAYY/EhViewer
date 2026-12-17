//! Removing credentials from text before it reaches a log or a report.

/// The names whose values are credentials: the account cookies, the sign-in
/// form fields and the Cloudflare clearance.
const SECRETS: [&str; 10] = [
    "ipb_member_id",
    "ipb_pass_hash",
    "igneous",
    "hath_perks",
    "cf_clearance",
    "sk",
    "username",
    "password",
    "set-cookie",
    "cookie",
];

const REDACTED: &str = "[redacted]";

/// `text` with the value of every credential replaced: after a credential name
/// that is followed by `=`, `:` or a quoted `:` the value runs to
/// the next separator (a quote, `;`, `&`, `,`, a bracket or a space); the value
/// of a `Cookie` or `Set-Cookie` header runs to the end of the line.
#[must_use]
pub fn redact(text: &str) -> String {
    let lower = text.to_ascii_lowercase();
    let mut result = String::with_capacity(text.len());
    let mut position = 0;
    while position < text.len() {
        if let Some((value_start, header)) = secret_at(&lower, position) {
            result.push_str(&text[position..value_start]);
            result.push_str(REDACTED);
            position = value_end(text, value_start, header);
        } else {
            let next = text[position..]
                .chars()
                .next()
                .map_or(text.len(), |character| position + character.len_utf8());
            result.push_str(&text[position..next]);
            position = next;
        }
    }
    result
}

/// The credential name that starts at `position` of `lower`: where its value
/// starts and whether the value is a header's.
fn secret_at(lower: &str, position: usize) -> Option<(usize, bool)> {
    let before = lower[..position].chars().next_back();
    if before.is_some_and(|character| character.is_ascii_alphanumeric() || character == '_') {
        return None;
    }
    let rest = &lower[position..];
    for name in SECRETS {
        let Some(after) = rest.strip_prefix(name) else {
            continue;
        };
        let mut cursor = position + name.len();
        let mut skipped = after;
        if let Some(stripped) = skipped.strip_prefix(['"', '\'']) {
            skipped = stripped;
            cursor += 1;
        }
        let spaces = skipped.len() - skipped.trim_start_matches(' ').len();
        skipped = &skipped[spaces..];
        cursor += spaces;
        let Some(stripped) = skipped.strip_prefix(['=', ':']) else {
            continue;
        };
        let mut value_start = cursor + (skipped.len() - stripped.len());
        let value = &lower[value_start..];
        let blanks = value.len() - value.trim_start_matches(' ').len();
        value_start += blanks;
        if lower[value_start..].starts_with(['"', '\'']) {
            value_start += 1;
        }
        return Some((value_start, name.ends_with("cookie")));
    }
    None
}

fn value_end(text: &str, start: usize, header: bool) -> usize {
    let rest = &text[start..];
    let length = if header {
        rest.find(['\r', '\n']).unwrap_or(rest.len())
    } else {
        rest.find(['"', '\'', ';', '&', ',', ' ', '\r', '\n', ')', ']', '}'])
            .unwrap_or(rest.len())
    };
    start + length
}

#[cfg(test)]
mod tests;
