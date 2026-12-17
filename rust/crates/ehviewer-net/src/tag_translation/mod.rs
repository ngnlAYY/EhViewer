//! Ordered tag translation dictionaries and suggestion scoring.
//!
//! A [`TagIndex`] is built once from the remote dataset or the cached
//! prefix/name map and then queried; queries return only the displayed top-N
//! rows.

use std::collections::HashMap;
use std::fmt;
use std::io::{self, Read};

use serde::de::{MapAccess, Visitor};
use serde::{Deserialize, Deserializer};

use crate::Error;

/// The most bytes of dictionary JSON an index is built from.
pub const MAX_INPUT_BYTES: u64 = 64 * 1024 * 1024;
/// The most rows one query returns.
pub const MAX_SUGGESTIONS: usize = 50;
/// The longest keyword, in bytes, a query accepts.
pub const MAX_KEYWORD_BYTES: usize = 16 * 1024;

/// One query against an index.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Query {
    /// Exact input including optional search modifiers.
    pub keyword: String,
    /// Whether matching translated hints is enabled by the locale and settings.
    pub translate: bool,
    /// Number of visible rows requested.
    pub limit: usize,
}

/// One scored row in stable source order when scores tie.
#[derive(Clone, Debug, PartialEq)]
pub struct TagSuggestion {
    /// Search-ready tag including modifiers and namespace prefix.
    pub tag: String,
    /// Translation shown when translated matching is enabled.
    pub hint: Option<String>,
    /// Single-precision score based on UTF-16 lengths.
    pub score: f32,
}

/// Immutable ordered dictionary, safe to share across concurrent translation and query calls.
#[derive(Debug)]
pub struct TagIndex {
    groups: Vec<Group>,
    positions: HashMap<String, usize>,
}

#[derive(Debug)]
struct Group {
    prefix: String,
    tags: Vec<(String, String)>,
    positions: HashMap<String, usize>,
}

// serde_json's default object map sorts keys. Insertion order and last-value-wins duplicates
// are kept instead, for a stable suggestion tie ordering.
struct OrderedMap<T> {
    entries: Vec<(String, T)>,
    positions: HashMap<String, usize>,
}
impl<'de, T: Deserialize<'de>> Deserialize<'de> for OrderedMap<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct OrderedVisitor<T>(std::marker::PhantomData<T>);
        impl<'de, T: Deserialize<'de>> Visitor<'de> for OrderedVisitor<T> {
            type Value = OrderedMap<T>;
            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("an ordered string-keyed object")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut access: A) -> Result<Self::Value, A::Error> {
                let mut entries = Vec::new();
                let mut positions = HashMap::<String, usize>::new();
                while let Some((key, value)) = access.next_entry::<String, T>()? {
                    if let Some(&index) = positions.get(&key) {
                        entries[index] = (key, value);
                    } else {
                        positions.insert(key.clone(), entries.len());
                        entries.push((key, value));
                    }
                }
                Ok(OrderedMap { entries, positions })
            }
        }
        deserializer.deserialize_map(OrderedVisitor(std::marker::PhantomData))
    }
}

#[derive(Deserialize)]
struct RemoteDictionary {
    data: Vec<RemoteGroup>,
}
#[derive(Deserialize)]
struct RemoteGroup {
    namespace: String,
    data: OrderedMap<RemoteTag>,
}
#[derive(Deserialize)]
struct RemoteTag {
    name: String,
}

impl Query {
    /// Rejects a keyword longer than [`MAX_KEYWORD_BYTES`] and a limit above
    /// [`MAX_SUGGESTIONS`]; callers validate before they query.
    ///
    /// # Errors
    /// Returns the body-free input error.
    pub fn validate(&self) -> Result<(), Error> {
        if self.keyword.len() > MAX_KEYWORD_BYTES || self.limit > MAX_SUGGESTIONS {
            return Err(invalid());
        }
        Ok(())
    }
}

/// A reader that fails once more than its budget has been read.
struct Bounded<R> {
    inner: R,
    remaining: u64,
}

impl<R: Read> Read for Bounded<R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let read = self.inner.read(buffer)?;
        let read_bytes = u64::try_from(read).unwrap_or(u64::MAX);
        self.remaining = self
            .remaining
            .checked_sub(read_bytes)
            .ok_or_else(|| io::Error::other("tag translation input exceeds its budget"))?;
        Ok(read)
    }
}

impl TagIndex {
    /// Parses the remote dataset, or the cached prefix/name map when `remote` is false.
    /// Input longer than [`MAX_INPUT_BYTES`] is rejected.
    ///
    /// # Errors
    /// Returns one body-free error for malformed JSON, oversized input or an
    /// unsupported remote namespace.
    pub fn parse(reader: impl Read, remote: bool) -> Result<Self, Error> {
        Self::parse_within(reader, remote, MAX_INPUT_BYTES)
    }

    fn parse_within(reader: impl Read, remote: bool, budget: u64) -> Result<Self, Error> {
        let reader = Bounded {
            inner: reader,
            remaining: budget,
        };
        let groups = if remote {
            let source: RemoteDictionary =
                serde_json::from_reader(reader).map_err(|_| invalid())?;
            source
                .data
                .into_iter()
                .map(|group| {
                    let prefix = namespace(&group.namespace).ok_or_else(invalid)?;
                    let tags = group
                        .data
                        .entries
                        .into_iter()
                        .map(|(tag, value)| (tag, value.name))
                        .collect();
                    Ok((prefix.to_owned(), tags, group.data.positions))
                })
                .collect::<Result<Vec<_>, Error>>()?
        } else {
            let source: OrderedMap<OrderedMap<String>> =
                serde_json::from_reader(reader).map_err(|_| invalid())?;
            source
                .entries
                .into_iter()
                .map(|(prefix, tags)| (prefix, tags.entries, tags.positions))
                .collect()
        };
        let mut index = Self {
            groups: Vec::new(),
            positions: HashMap::new(),
        };
        for (prefix, tags, positions) in groups {
            if prefix.len() > 128
                || tags
                    .iter()
                    .any(|(tag, hint)| tag.len() > 4096 || hint.len() > 64 * 1024)
            {
                return Err(invalid());
            }
            let group = Group {
                prefix: prefix.clone(),
                tags,
                positions,
            };
            if let Some(&position) = index.positions.get(&prefix) {
                index.groups[position] = group;
            } else {
                index.positions.insert(prefix, index.groups.len());
                index.groups.push(group);
            }
        }
        Ok(index)
    }

    /// Looks up and trims one translation without copying dictionary storage.
    #[must_use]
    pub fn translation(&self, prefix: &str, tag: &str) -> Option<&str> {
        let group = &self.groups[*self.positions.get(prefix)?];
        let value = group.tags[*group.positions.get(tag)?]
            .1
            .trim_matches(is_trim_whitespace);
        (!value.is_empty()).then_some(value)
    }

    /// Returns the best-scored rows of the query, at most `limit`.
    #[must_use]
    pub fn suggest(&self, request: &Query) -> Vec<TagSuggestion> {
        let mut keyword = request.keyword.as_str();
        for prefix in ["-", "~", "tag:", "weak:"] {
            keyword = keyword.strip_prefix(prefix).unwrap_or(keyword);
        }
        if keyword.is_empty() || request.limit == 0 {
            return Vec::new();
        }
        let modifier = &request.keyword[..request.keyword.len() - keyword.len()];
        let (name, tag) = keyword.split_once(':').unwrap_or((keyword, ""));
        let prefix = namespace(name).unwrap_or(name);
        let specific = if !tag.is_empty() && prefix != "n" {
            self.positions.get(prefix).copied()
        } else {
            None
        };
        let mut rows = Vec::new();
        if let Some(position) = specific {
            append_matches(
                &mut rows,
                &self.groups[position],
                tag,
                modifier,
                request.translate,
                false,
                request.limit,
            );
        } else {
            for group in &self.groups {
                append_matches(
                    &mut rows,
                    group,
                    keyword,
                    modifier,
                    request.translate,
                    true,
                    request.limit,
                );
            }
        }
        rows.truncate(request.limit);
        rows
    }
}

fn append_matches(
    rows: &mut Vec<TagSuggestion>,
    group: &Group,
    keyword: &str,
    modifier: &str,
    translate: bool,
    weighted: bool,
    limit: usize,
) {
    for (tag, hint) in &group.tags {
        let score = if starts_ignore_case(tag, keyword) {
            utf16_length(tag)
        } else if contains_space_prefixed_ignore_case(tag, keyword) {
            utf16_length(tag) * 2.0
        } else if translate {
            if starts_ignore_case(hint, keyword) {
                utf16_length(hint)
            } else if contains_ignore_case(hint, keyword) {
                utf16_length(hint) * 2.0
            } else {
                0.0
            }
        } else {
            0.0
        };
        if score == 0.0 {
            continue;
        }
        let namespace_row = weighted && group.prefix == "n";
        let score = if namespace_row {
            0.0
        } else if weighted {
            score / namespace_score(&group.prefix)
        } else {
            score
        };
        // Upper-bound insertion preserves source order for equal scores. Only top-N rows allocate.
        let position = rows.partition_point(|row| row.score <= score);
        if position >= limit {
            continue;
        }
        let text = if namespace_row {
            format!("{modifier}{tag}:")
        } else {
            format!("{modifier}{}:{tag}", group.prefix)
        };
        rows.insert(
            position,
            TagSuggestion {
                tag: text,
                hint: translate.then(|| hint.clone()),
                score,
            },
        );
        rows.truncate(limit);
    }
}

/// The prefix a namespace's tags are stored under in the dictionary
/// (`female` is `f`), `None` for a name that is not a namespace.
#[must_use]
pub fn namespace(value: &str) -> Option<&'static str> {
    match value {
        "rows" => Some("n"),
        "artist" => Some("a"),
        "cosplayer" => Some("cos"),
        "character" => Some("c"),
        "female" => Some("f"),
        "group" => Some("g"),
        "language" => Some("l"),
        "location" => Some("loc"),
        "male" => Some("m"),
        "mixed" => Some("x"),
        "other" => Some("o"),
        "parody" => Some("p"),
        "reclass" => Some("r"),
        _ => None,
    }
}
fn namespace_score(value: &str) -> f32 {
    match value {
        "loc" | "o" => 10.0,
        "f" => 9.0,
        "m" => 8.5,
        "x" => 8.0,
        "p" => 3.3,
        "c" => 2.8,
        "a" => 2.5,
        "cos" => 2.4,
        "g" => 2.2,
        "l" => 2.0,
        _ => 1.0,
    }
}
#[allow(
    clippy::cast_precision_loss,
    reason = "scores are single-precision UTF-16 lengths"
)]
fn utf16_length(value: &str) -> f32 {
    value.encode_utf16().count() as f32
}
fn simple_fold(value: char) -> char {
    let mut upper = value.to_uppercase();
    let first = upper.next().unwrap();
    let upper = if upper.next().is_none() { first } else { value };
    upper.to_lowercase().next().unwrap()
}
fn starts_ignore_case(value: &str, query: &str) -> bool {
    let mut values = value.chars();
    query.chars().all(|query| {
        values
            .next()
            .is_some_and(|value| simple_fold(value) == simple_fold(query))
    })
}
fn contains_ignore_case(value: &str, query: &str) -> bool {
    value
        .char_indices()
        .any(|(offset, _)| starts_ignore_case(&value[offset..], query))
}
fn contains_space_prefixed_ignore_case(value: &str, query: &str) -> bool {
    value
        .match_indices(' ')
        .any(|(offset, _)| starts_ignore_case(&value[offset + 1..], query))
}
fn is_trim_whitespace(value: char) -> bool {
    (value.is_whitespace() && value != '\u{0085}') || matches!(value, '\u{001c}'..='\u{001f}')
}
fn invalid() -> Error {
    Error::failed("Invalid tag translation input")
}

#[cfg(test)]
mod tests;
