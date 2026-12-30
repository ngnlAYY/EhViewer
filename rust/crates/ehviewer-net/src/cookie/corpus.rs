//! The Ktor 3.5.0 oracle cases that `tools/parity/ktor-cookies` generates,
//! replayed against the ports. Each module's tests replay the operations it
//! owns, so every owner's coverage comes from its own tests.

use std::fmt::Write as _;

use super::{Cookie, CookieEncoding, CookieError, client, codec, date, server};

const CASES: &str = include_str!("../../test_data/ktor_cookies.tsv");

/// Cases where the port deliberately answers differently from the oracle, or
/// returns where Ktor never does: operation, escaped input and the port's
/// escaped outputs.
const KNOWN: &[(&str, &str, &[&str])] = &[
    // Each maximal subpart of an encoded surrogate becomes its own U+FFFD; the
    // oracle replaces the sequence with one.
    ("decode", "%ED%A0%80", &[r"ok:\uFFFD\uFFFD\uFFFD"]),
    ("decode", "%ED%BF%BF", &[r"ok:\uFFFD\uFFFD\uFFFD"]),
    ("decode", "%ED%A0", &[r"ok:\uFFFD\uFFFD"]),
    ("decode", "%41%ED%A0%80%41", &[r"ok:A\uFFFD\uFFFD\uFFFDA"]),
    // A Rust string cannot hold the lone surrogate the message cuts out.
    (
        "decode",
        r"%a\uD83D\uDE00",
        &[r"err:URLDecodeException:Wrong HEX escape: %a\uFFFD, in %a\uD83D\uDE00, at 0"],
    ),
    // `\s` is read as Unicode White_Space; the oracle's is ASCII.
    ("client", r"\u00A0a=1", &["a", "1", "=>", "ok:a=1"]),
    ("client", r"a\u00A0=1", &["a", "1", "=>", "ok:a=1"]),
    (
        "client",
        r"a=b;\u2003c=d",
        &["a", "b", "c", "d", "=>", "ok:a=b; c=d"],
    ),
    ("client", r"a\u2003=b", &["a", "b", "=>", "ok:a=b"]),
    ("client", r"a=\u0085b", &["a", "b", "=>", "ok:a=b"]),
    (
        "client",
        r"a=b;\u0085c=d",
        &["a", "b", "c", "d", "=>", "ok:a=b; c=d"],
    ),
    (
        "setcookie",
        r"a=b; \u00A0Path=/",
        &[
            "a",
            "b",
            "RAW",
            "~",
            "~",
            "~",
            "+/",
            "false",
            "false",
            "0",
            "ok:a=b; Path=/; $x-enc=RAW",
        ],
    ),
    (
        "setcookie",
        r"a=b;\u3000Secure",
        &[
            "a",
            "b",
            "RAW",
            "~",
            "~",
            "~",
            "~",
            "true",
            "false",
            "0",
            "ok:a=b; Secure; $x-enc=RAW",
        ],
    ),
    // Ktor's RFC 6265 date lexer never moves past a character above U+00FF.
    ("date", r"Sun, 06 Nov 1994 08:49:37 GMT \u65E5", &["~"]),
    (
        "setcookie",
        r"a=b; Expires=Sun, 06 Nov 1994 08:49:37 GMT \u65E5",
        &[
            "a",
            "b",
            "RAW",
            "~",
            "~",
            "~",
            "~",
            "false",
            "false",
            "0",
            "ok:a=b; $x-enc=RAW",
        ],
    ),
];

/// Backslash escapes for `\\`, tab, LF and CR, and `\\uXXXX` for every other
/// UTF-16 unit outside U+0020 to U+007E, as `Oracle.escape` writes them.
pub(super) fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for unit in text.encode_utf16() {
        match unit {
            0x5c => escaped.push_str("\\\\"),
            0x09 => escaped.push_str("\\t"),
            0x0a => escaped.push_str("\\n"),
            0x0d => escaped.push_str("\\r"),
            0x20..=0x7e => escaped.extend(char::from_u32(u32::from(unit))),
            _ => {
                let _ = write!(escaped, "\\u{unit:04X}");
            }
        }
    }
    escaped
}

/// `Oracle.unescape`; the inputs are well-formed UTF-16.
pub(super) fn unescape(text: &str) -> String {
    let mut units = Vec::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        let unit = if c == '\\' {
            match chars.next() {
                Some('t') => '\t',
                Some('n') => '\n',
                Some('r') => '\r',
                Some('u') => {
                    let hex: String = chars.by_ref().take(4).collect();
                    assert!(
                        hex.len() == 4 && hex.bytes().all(|byte| byte.is_ascii_hexdigit()),
                        "four hexadecimal digits in {text}"
                    );
                    units.push(u16::from_str_radix(&hex, 16).expect("four hexadecimal digits"));
                    continue;
                }
                Some(other) => other,
                None => panic!("dangling backslash in {text}"),
            }
        } else {
            c
        };
        units.extend_from_slice(unit.encode_utf16(&mut [0; 2]));
    }
    String::from_utf16(&units).expect("well-formed UTF-16")
}

fn attempt(result: Result<String, CookieError>) -> String {
    match result {
        Ok(value) => format!("ok:{value}"),
        Err(error) => format!("err:{}:{}", error.kind.class_name(), error.message),
    }
}

fn optional<T: std::fmt::Display>(value: Option<T>) -> String {
    value.map_or_else(|| "~".to_owned(), |value| format!("+{value}"))
}

fn http_date(value: Option<&date::GmtDate>) -> String {
    value.map_or_else(
        || "~".to_owned(),
        |value| format!("+{}", value.to_http_date()),
    )
}

fn encoding(op: &str, prefix: &str) -> Option<CookieEncoding> {
    op.strip_prefix(prefix)
        .map(|name| CookieEncoding::value_of(name).expect("a known encoding"))
}

/// The outputs `Oracle.compute` writes for one case.
fn run(op: &str, input: &str) -> Vec<String> {
    if let Some(encoding) = encoding(op, "encval:") {
        return vec![attempt(codec::encode_cookie_value(input, encoding))];
    }
    if let Some(encoding) = encoding(op, "decval:") {
        return vec![attempt(codec::decode_cookie_value(input, encoding))];
    }
    match op {
        "encode" => vec![codec::encode_url_parameter(input)],
        "decode" => vec![attempt(codec::decode_url_query_component(input))],
        "date" => vec![http_date(date::from_cookie_to_gmt_date(input).as_ref())],
        "client" => client(input),
        "split" => server::split_set_cookie_header(input)
            .into_iter()
            .map(str::to_owned)
            .collect(),
        "setcookie" => server(input),
        "digits" => server::DIGIT_ZEROS
            .iter()
            .map(|zero| format!("{zero:x}"))
            .collect(),
        _ => panic!("unknown op {op}"),
    }
}

fn client(input: &str) -> Vec<String> {
    let parsed = client::parse_client_cookies_header(input, true);
    let mut outputs: Vec<String> = parsed
        .iter()
        .flat_map(|(name, value)| [name.clone(), value.clone()])
        .collect();
    outputs.push("=>".to_owned());
    outputs.push(if parsed.is_empty() {
        "~".to_owned()
    } else {
        let cookies: Vec<Cookie> = parsed
            .into_iter()
            .map(|(name, value)| Cookie::new(name, value))
            .collect();
        attempt(client::render_client_cookies(&cookies))
    });
    outputs
}

fn server(input: &str) -> Vec<String> {
    let parsed: Result<Vec<Cookie>, CookieError> = server::split_set_cookie_header(input)
        .into_iter()
        .map(server::parse_server_set_cookie_header)
        .collect();
    let cookies = match parsed {
        Ok(cookies) => cookies,
        Err(error) => return vec![format!("!{}:{}", error.kind.class_name(), error.message)],
    };
    let mut outputs = Vec::new();
    for cookie in cookies {
        outputs.extend([
            cookie.name.clone(),
            cookie.value.clone(),
            cookie.encoding.name().to_owned(),
            optional(cookie.max_age),
            http_date(cookie.expires.as_ref()),
            optional(cookie.domain.as_ref()),
            optional(cookie.path.as_ref()),
            cookie.secure.to_string(),
            cookie.http_only.to_string(),
            cookie.extensions.len().to_string(),
        ]);
        outputs.extend(
            cookie
                .extensions
                .iter()
                .flat_map(|(key, value)| [key.clone(), value.clone()]),
        );
        outputs.push(attempt(server::render_set_cookie_header(&cookie)));
    }
    outputs
}

fn line(op: &str, input: &str, outputs: impl IntoIterator<Item = String>) -> String {
    outputs
        .into_iter()
        .fold(format!("{op}\t{input}"), |line, output| {
            format!("{line}\t{output}")
        })
}

/// Every case of the operations `owned` accepts: the oracle's line, or the
/// known difference, which must still differ from the oracle. Returns how many
/// cases ran.
pub(super) fn replay(owned: impl Fn(&str) -> bool) -> usize {
    let mut lines = CASES.lines();
    assert!(
        lines
            .next()
            .is_some_and(|header| header.starts_with("# op\tinput\toutputs"))
    );
    let mut failures = Vec::new();
    let mut used = vec![false; KNOWN.len()];
    let mut count = 0;
    for oracle in lines {
        let mut fields = oracle.splitn(3, '\t');
        let (Some(op), Some(input)) = (fields.next(), fields.next()) else {
            panic!("malformed case {oracle}");
        };
        if !owned(op) {
            continue;
        }
        count += 1;
        let actual = line(
            op,
            input,
            run(op, &unescape(input))
                .iter()
                .map(|output| escape(output)),
        );
        let known = KNOWN
            .iter()
            .position(|&(known_op, known_input, _)| known_op == op && known_input == input);
        let expected = known.map_or_else(
            || oracle.to_owned(),
            |index| {
                line(
                    op,
                    input,
                    KNOWN[index].2.iter().map(|&output| output.to_owned()),
                )
            },
        );
        if let Some(index) = known {
            used[index] = true;
            if expected == oracle {
                failures.push(format!("now matches the oracle: {oracle}"));
            }
        }
        if actual != expected {
            failures.push(format!("oracle {oracle}\nport   {actual}"));
        }
    }
    for (&(op, input, _), used) in KNOWN.iter().zip(used) {
        if owned(op) && !used {
            failures.push(format!("no oracle case for known difference {op} {input}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    count
}

pub(super) fn ops() -> impl Iterator<Item = &'static str> {
    CASES
        .lines()
        .skip(1)
        .filter_map(|line| line.split('\t').next())
}
