//! Clean RFC 8259 JSON parser (`std`-only).

use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
    Array(Vec<Json>),
    Object(BTreeMap<String, Json>),
}

impl Json {
    pub fn as_object(&self) -> Option<&BTreeMap<String, Json>> {
        match self {
            Self::Object(map) => Some(map),
            _ => None,
        }
    }

    pub fn as_array(&self) -> Option<&[Json]> {
        match self {
            Self::Array(items) => Some(items),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::Str(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Self::Int(v) => Some(*v),
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Self::Int(v) => Some(*v as f64),
            Self::Float(v) => Some(*v),
            _ => None,
        }
    }

    pub fn get(&self, key: &str) -> Option<&Json> {
        self.as_object()?.get(key)
    }
}

pub fn parse(input: &str) -> Result<Json, String> {
    parse_with_options(input, false)
}

pub fn parse_unique(input: &str) -> Result<Json, String> {
    parse_with_options(input, true)
}

fn parse_with_options(input: &str, reject_duplicate_keys: bool) -> Result<Json, String> {
    let mut parser = Parser {
        bytes: input.as_bytes(),
        pos: 0,
        reject_duplicate_keys,
    };
    let value = parser.parse_value(0)?;
    parser.skip_ws();
    if parser.pos != parser.bytes.len() {
        return Err(format!("trailing JSON content at byte {}", parser.pos));
    }
    Ok(value)
}

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
    reject_duplicate_keys: bool,
}

impl<'a> Parser<'a> {
    fn skip_ws(&mut self) {
        while let Some(&b) = self.bytes.get(self.pos) {
            if matches!(b, b' ' | b'\t' | b'\r' | b'\n') {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn next(&mut self) -> Result<u8, String> {
        let b = self
            .bytes
            .get(self.pos)
            .copied()
            .ok_or_else(|| format!("unexpected EOF at byte {}", self.pos))?;
        self.pos += 1;
        Ok(b)
    }

    fn parse_value(&mut self, depth: usize) -> Result<Json, String> {
        if depth > 256 {
            return Err("JSON nesting depth exceeds limit".to_owned());
        }
        self.skip_ws();
        let b = self
            .peek()
            .ok_or_else(|| format!("unexpected EOF at byte {}", self.pos))?;
        match b {
            b'n' => self.expect_bytes(b"null").map(|()| Json::Null),
            b't' => self.expect_bytes(b"true").map(|()| Json::Bool(true)),
            b'f' => self.expect_bytes(b"false").map(|()| Json::Bool(false)),
            b'"' => self.parse_string().map(Json::Str),
            b'[' => self.parse_array(depth + 1),
            b'{' => self.parse_object(depth + 1),
            b'-' | b'0'..=b'9' => self.parse_number(),
            other => Err(format!(
                "unexpected byte 0x{other:02x} at byte {}",
                self.pos
            )),
        }
    }

    fn expect_bytes(&mut self, lit: &[u8]) -> Result<(), String> {
        if self.bytes[self.pos..].starts_with(lit) {
            self.pos += lit.len();
            Ok(())
        } else {
            Err(format!("invalid literal at byte {}", self.pos))
        }
    }

    fn parse_string(&mut self) -> Result<String, String> {
        let open = self.next()?;
        if open != b'"' {
            return Err(format!("expected '\"' at byte {}", self.pos - 1));
        }
        let start = self.pos;
        // Fast path for unescaped strings.
        while let Some(&b) = self.bytes.get(self.pos) {
            if b == b'"' {
                let s = std::str::from_utf8(&self.bytes[start..self.pos])
                    .map_err(|e| format!("invalid UTF-8: {e}"))?;
                self.pos += 1;
                return Ok(s.to_owned());
            }
            if b == b'\\' || b < 0x20 {
                break;
            }
            self.pos += 1;
        }
        let prefix = std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|e| format!("invalid UTF-8: {e}"))?;
        let mut out = String::from(prefix);
        loop {
            let b = self.next()?;
            match b {
                b'"' => return Ok(out),
                b'\\' => {
                    let esc = self.next()?;
                    match esc {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{0008}'),
                        b'f' => out.push('\u{000C}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let code = self.parse_hex4()?;
                            if (0xD800..=0xDBFF).contains(&code) {
                                if self.bytes.get(self.pos..self.pos + 2) != Some(b"\\u") {
                                    return Err("unpaired high surrogate in JSON string".to_owned());
                                }
                                self.pos += 2;
                                let low = self.parse_hex4()?;
                                if !(0xDC00..=0xDFFF).contains(&low) {
                                    return Err("invalid low surrogate in JSON string".to_owned());
                                }
                                let cp = 0x10000
                                    + ((u32::from(code) - 0xD800) << 10)
                                    + (u32::from(low) - 0xDC00);
                                let ch = char::from_u32(cp)
                                    .ok_or_else(|| "invalid surrogate pair".to_owned())?;
                                out.push(ch);
                            } else if (0xDC00..=0xDFFF).contains(&code) {
                                return Err("unpaired low surrogate in JSON string".to_owned());
                            } else {
                                let ch = char::from_u32(u32::from(code))
                                    .ok_or_else(|| "invalid unicode escape".to_owned())?;
                                out.push(ch);
                            }
                        }
                        _ => return Err(format!("invalid escape at byte {}", self.pos - 1)),
                    }
                }
                0x00..=0x1F => {
                    return Err(format!(
                        "unescaped control character at byte {}",
                        self.pos - 1
                    ));
                }
                first => {
                    let width = utf8_char_width(first)
                        .ok_or_else(|| format!("invalid UTF-8 lead byte at {}", self.pos - 1))?;
                    let char_start = self.pos - 1;
                    let char_end = char_start + width;
                    if char_end > self.bytes.len() {
                        return Err("truncated UTF-8 sequence in JSON string".to_owned());
                    }
                    let slice = std::str::from_utf8(&self.bytes[char_start..char_end])
                        .map_err(|e| format!("invalid UTF-8: {e}"))?;
                    out.push_str(slice);
                    self.pos = char_end;
                }
            }
        }
    }

    fn parse_hex4(&mut self) -> Result<u16, String> {
        if self.pos + 4 > self.bytes.len() {
            return Err("truncated \\u escape".to_owned());
        }
        let hex = std::str::from_utf8(&self.bytes[self.pos..self.pos + 4])
            .map_err(|_| "invalid \\u escape".to_owned())?;
        self.pos += 4;
        u16::from_str_radix(hex, 16).map_err(|_| "invalid hex in \\u escape".to_owned())
    }

    fn parse_array(&mut self, depth: usize) -> Result<Json, String> {
        self.pos += 1; // '['
        self.skip_ws();
        let mut items = Vec::new();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(Json::Array(items));
        }
        loop {
            items.push(self.parse_value(depth)?);
            self.skip_ws();
            match self.next()? {
                b',' => continue,
                b']' => return Ok(Json::Array(items)),
                _ => return Err(format!("expected ',' or ']' at byte {}", self.pos - 1)),
            }
        }
    }

    fn parse_object(&mut self, depth: usize) -> Result<Json, String> {
        self.pos += 1; // '{'
        self.skip_ws();
        let mut map = BTreeMap::new();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(Json::Object(map));
        }
        loop {
            self.skip_ws();
            if self.peek() != Some(b'"') {
                return Err(format!("expected string key at byte {}", self.pos));
            }
            let key = self.parse_string()?;
            self.skip_ws();
            if self.next()? != b':' {
                return Err(format!("expected ':' at byte {}", self.pos - 1));
            }
            let value = self.parse_value(depth)?;
            if map.insert(key, value).is_some() && self.reject_duplicate_keys {
                return Err("duplicate JSON key".to_owned());
            }
            self.skip_ws();
            match self.next()? {
                b',' => continue,
                b'}' => return Ok(Json::Object(map)),
                _ => return Err(format!("expected ',' or '}}' at byte {}", self.pos - 1)),
            }
        }
    }

    fn parse_number(&mut self) -> Result<Json, String> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        match self.peek() {
            Some(b'0') => {
                self.pos += 1;
                if matches!(self.peek(), Some(b'0'..=b'9')) {
                    return Err(format!("leading zero in JSON number at byte {start}"));
                }
            }
            Some(b'1'..=b'9') => {
                while matches!(self.peek(), Some(b'0'..=b'9')) {
                    self.pos += 1;
                }
            }
            _ => return Err(format!("invalid JSON number at byte {start}")),
        }
        let mut is_float = false;
        if self.peek() == Some(b'.') {
            is_float = true;
            self.pos += 1;
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(format!("invalid fraction in JSON number at byte {start}"));
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            is_float = true;
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(format!("invalid exponent in JSON number at byte {start}"));
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        let raw = std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|e| format!("invalid UTF-8: {e}"))?;
        if is_float {
            let v: f64 = raw
                .parse()
                .map_err(|_| format!("invalid float at byte {start}"))?;
            Ok(Json::Float(v))
        } else if let Ok(v) = raw.parse::<i64>() {
            Ok(Json::Int(v))
        } else {
            let v: f64 = raw
                .parse()
                .map_err(|_| format!("invalid number at byte {start}"))?;
            Ok(Json::Float(v))
        }
    }
}

fn utf8_char_width(b: u8) -> Option<usize> {
    match b {
        0x00..=0x7F => Some(1),
        0xC2..=0xDF => Some(2),
        0xE0..=0xEF => Some(3),
        0xF0..=0xF4 => Some(4),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{Json, parse, parse_unique};

    #[test]
    fn parses_types_and_escapes() {
        let doc = parse(r#"{"a": [1, -2.5, true, false, null], "b": "hi\n\u0041\ud83d\ude00"}"#)
            .expect("valid json");
        assert_eq!(doc.get("b").and_then(Json::as_str), Some("hi\nA😀"));
        let arr = doc.get("a").and_then(Json::as_array).expect("array");
        assert_eq!(arr[0].as_i64(), Some(1));
        assert_eq!(arr[1].as_f64(), Some(-2.5));
        assert_eq!(arr[2], Json::Bool(true));
        assert_eq!(arr[3], Json::Bool(false));
        assert_eq!(arr[4], Json::Null);
    }

    #[test]
    fn rejects_duplicate_keys_when_requested() {
        assert!(parse(r#"{"a": 1, "a": 2}"#).is_ok());
        let err = parse_unique(r#"{"a": 1, "a": 2}"#).unwrap_err();
        assert!(err.contains("duplicate"));
    }

    #[test]
    fn rejects_malformed_json() {
        for bad in ["", "{", r#"{"a": 01}"#, r#"{"a": 1} extra"#, r#""\uD800""#] {
            assert!(parse(bad).is_err(), "expected error for {bad}");
        }
    }
}
