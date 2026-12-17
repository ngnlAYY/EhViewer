//! protobuf-lite's wire format for `PreferencesProto`: the stream parser the pinned
//! serializer reads with (`PreferenceMap.parseFrom(InputStream)`) and the
//! writer's encoding. [`super::preferences`] holds the rules on top of it.

use super::preferences::{Error, PreferenceSet, Value};
use crate::jvm_utf8;

/// Groups `CodedInputStream.skipField` may nest; map entries skip unknown fields.
const SKIPPED_GROUP_DEPTH: usize = 100;
/// Groups `UnknownFieldSetLiteSchema` may nest; other messages keep unknown fields.
const RETAINED_GROUP_DEPTH: usize = 99;

/// The map entries of a document in their key's first position with the last
/// value; `None` where that value set no known member.
pub(super) fn decode(bytes: &[u8]) -> Result<Vec<(String, Option<Value>)>, Error> {
    let mut reader = Reader {
        input: bytes,
        position: 0,
        limit: usize::MAX,
    };
    let mut entries: Vec<(String, Option<Value>)> = Vec::new();
    loop {
        let tag = reader.tag()?;
        if tag == 0 {
            break;
        }
        if tag == 10 {
            let (key, value) = reader.entry()?;
            match entries.iter_mut().find(|(existing, _)| *existing == key) {
                Some(entry) => entry.1 = value,
                None => entries.push((key, value)),
            }
        } else if !reader.skip(tag, 0, RETAINED_GROUP_DEPTH)? {
            // A stray end-group tag ends the top-level message.
            break;
        }
    }
    Ok(entries)
}

/// `PreferenceMap.writeTo`: each entry as a key and value, in the given order.
pub(super) fn encode<'a>(entries: impl Iterator<Item = (&'a str, &'a Value)>) -> Vec<u8> {
    let mut out = Vec::new();
    for (key, value) in entries {
        let mut entry = Vec::new();
        delimited(&mut entry, 10, key.as_bytes());
        delimited(&mut entry, 18, &encode_value(value));
        delimited(&mut out, 10, &entry);
    }
    out
}

/// protobuf-lite's `CodedInputStream` over an `InputStream`: reads past the
/// current limit or the end of input fail, but a tag read at either returns 0.
struct Reader<'a> {
    input: &'a [u8],
    position: usize,
    limit: usize,
}

impl<'a> Reader<'a> {
    fn end(&self) -> usize {
        self.limit.min(self.input.len())
    }

    fn at_end(&self) -> bool {
        self.position >= self.end()
    }

    fn take(&mut self, count: usize) -> Result<&'a [u8], Error> {
        if count > self.end() - self.position {
            return Err(Error::Unparsable);
        }
        let bytes = &self.input[self.position..self.position + count];
        self.position += count;
        Ok(bytes)
    }

    fn fixed<const N: usize>(&mut self) -> Result<[u8; N], Error> {
        let mut bytes = [0; N];
        bytes.copy_from_slice(self.take(N)?);
        Ok(bytes)
    }

    /// `readRawVarint64`: at most ten bytes; bits past 64 are dropped.
    fn varint(&mut self) -> Result<u64, Error> {
        let mut value = 0;
        for shift in (0..64).step_by(7) {
            let byte = self.take(1)?[0];
            value |= u64::from(byte & 0x7f) << shift;
            if byte & 0x80 == 0 {
                return Ok(value);
            }
        }
        Err(Error::Unparsable)
    }

    /// `readRawVarint32`: the low 32 bits of a varint of at most ten bytes.
    fn varint32(&mut self) -> Result<u32, Error> {
        let [first, second, third, fourth, ..] = self.varint()?.to_le_bytes();
        Ok(u32::from_le_bytes([first, second, third, fourth]))
    }

    /// `readTag`: 0 at the limit or end of input; field number 0 is invalid.
    fn tag(&mut self) -> Result<u32, Error> {
        if self.at_end() {
            return Ok(0);
        }
        let tag = self.varint32()?;
        if tag >> 3 == 0 {
            return Err(Error::Unparsable);
        }
        Ok(tag)
    }

    /// A length prefix, read as a signed 32-bit integer.
    fn length(&mut self) -> Result<usize, Error> {
        let length = i32::from_le_bytes(self.varint32()?.to_le_bytes());
        usize::try_from(length).map_err(|_| Error::Unparsable)
    }

    fn bytes(&mut self) -> Result<&'a [u8], Error> {
        let length = self.length()?;
        self.take(length)
    }

    /// `pushLimit`: a nested limit may pass the end of input but not its parent's.
    fn push_limit(&mut self, length: usize) -> Result<usize, Error> {
        let limit = self
            .position
            .checked_add(length)
            .filter(|limit| *limit <= self.limit)
            .ok_or(Error::Unparsable)?;
        Ok(std::mem::replace(&mut self.limit, limit))
    }

    /// Skips one field inside `groups` enclosing groups, allowing `limit` nested
    /// groups; `false` for an end-group tag, which ends the enclosing message or group.
    fn skip(&mut self, tag: u32, groups: usize, limit: usize) -> Result<bool, Error> {
        match tag & 7 {
            0 => {
                self.varint()?;
            }
            1 => {
                self.take(8)?;
            }
            2 => {
                self.bytes()?;
            }
            3 => {
                if groups >= limit {
                    return Err(Error::Unparsable);
                }
                let end = (tag & !7) | 4;
                loop {
                    let nested = self.tag()?;
                    if nested == 0 || !self.skip(nested, groups + 1, limit)? {
                        if nested != end {
                            return Err(Error::Unparsable);
                        }
                        break;
                    }
                }
            }
            4 => return Ok(false),
            5 => {
                self.take(4)?;
            }
            _ => return Err(Error::Unparsable),
        }
        Ok(true)
    }

    /// `CodedInputStreamReader.readMap`: no truncation check, and a tag read at the
    /// end of the entry or input is ignored.
    fn entry(&mut self) -> Result<(String, Option<Value>), Error> {
        let length = self.length()?;
        let parent = self.push_limit(length)?;
        let mut key = String::new();
        let mut value = None;
        loop {
            let tag = self.tag()?;
            if tag == 0 || self.at_end() {
                break;
            }
            match tag {
                10 => {
                    key =
                        String::from_utf8(self.bytes()?.to_vec()).map_err(|_| Error::Unparsable)?;
                }
                18 => value = self.message(Self::value)?,
                _ => {
                    if !self.skip(tag, 0, SKIPPED_GROUP_DEPTH)? {
                        return Err(Error::Unparsable);
                    }
                }
            }
        }
        self.limit = parent;
        Ok((key, value))
    }

    /// `mergeMessageFieldInternal`: the body ends at its limit or the end of input,
    /// without an end-group tag. Messages nest at most two deep here, far from
    /// protobuf-lite's limit.
    fn message<T>(
        &mut self,
        parse: impl FnOnce(&mut Self) -> Result<T, Error>,
    ) -> Result<T, Error> {
        let length = self.length()?;
        let parent = self.push_limit(length)?;
        let parsed = parse(self)?;
        self.limit = parent;
        Ok(parsed)
    }

    /// `PreferencesProto.Value`: the last oneof member wins; consecutive string sets merge.
    fn value(&mut self) -> Result<Option<Value>, Error> {
        let mut value = None;
        loop {
            let tag = self.tag()?;
            if tag == 0 {
                return Ok(value);
            }
            value = Some(match tag {
                8 => Value::Boolean(self.varint()? != 0),
                21 => Value::FloatBits(u32::from_le_bytes(self.fixed()?)),
                24 => Value::Integer(i32::from_le_bytes(self.varint32()?.to_le_bytes())),
                32 => Value::Long(i64::from_le_bytes(self.varint()?.to_le_bytes())),
                42 => Value::String(replacement_string(self.bytes()?)?),
                50 => {
                    let mut set = match value.take() {
                        Some(Value::StringSet(set)) => set,
                        _ => PreferenceSet::default(),
                    };
                    self.message(|reader| reader.string_set(&mut set))?;
                    Value::StringSet(set)
                }
                57 => Value::DoubleBits(u64::from_le_bytes(self.fixed()?)),
                66 => Value::Bytes(self.bytes()?.to_vec()),
                _ => {
                    if !self.skip(tag, 0, RETAINED_GROUP_DEPTH)? {
                        return Err(Error::Unparsable);
                    }
                    continue;
                }
            });
        }
    }

    /// `PreferencesProto.StringSet`: repeated strings, deduplicated like `toSet()`.
    fn string_set(&mut self, set: &mut PreferenceSet) -> Result<(), Error> {
        loop {
            let tag = self.tag()?;
            if tag == 0 {
                return Ok(());
            }
            if tag == 10 {
                set.insert(replacement_string(self.bytes()?)?);
            } else if !self.skip(tag, 0, RETAINED_GROUP_DEPTH)? {
                return Err(Error::Unparsable);
            }
        }
    }
}

/// `new String(bytes, UTF_8)`: valid UTF-8 as is, anything else with JVM replacement.
fn replacement_string(bytes: &[u8]) -> Result<String, Error> {
    match std::str::from_utf8(bytes) {
        Ok(text) => Ok(text.to_owned()),
        Err(_) => jvm_utf8::decode(bytes, jvm_utf8::MAX_OUTPUT_BYTES)
            .map(jvm_utf8::Decoded::into_string)
            .map_err(|_| Error::LimitExceeded),
    }
}

fn varint(out: &mut Vec<u8>, mut value: u64) {
    while value >= 0x80 {
        out.push(value.to_le_bytes()[0] | 0x80);
        value >>= 7;
    }
    out.push(value.to_le_bytes()[0]);
}

fn delimited(out: &mut Vec<u8>, tag: u8, bytes: &[u8]) {
    out.push(tag);
    varint(out, bytes.len() as u64);
    out.extend_from_slice(bytes);
}

fn encode_value(value: &Value) -> Vec<u8> {
    let mut out = Vec::new();
    match value {
        Value::Boolean(value) => {
            out.push(8);
            varint(&mut out, u64::from(*value));
        }
        Value::FloatBits(bits) => {
            out.push(21);
            out.extend_from_slice(&bits.to_le_bytes());
        }
        Value::Integer(value) => {
            out.push(24);
            varint(
                &mut out,
                u64::from_le_bytes(i64::from(*value).to_le_bytes()),
            );
        }
        Value::Long(value) => {
            out.push(32);
            varint(&mut out, u64::from_le_bytes(value.to_le_bytes()));
        }
        Value::String(text) => delimited(&mut out, 42, text.as_bytes()),
        Value::StringSet(set) => {
            let mut strings = Vec::new();
            for string in set.iter() {
                delimited(&mut strings, 10, string.as_bytes());
            }
            delimited(&mut out, 50, &strings);
        }
        Value::DoubleBits(bits) => {
            out.push(57);
            out.extend_from_slice(&bits.to_le_bytes());
        }
        Value::Bytes(bytes) => delimited(&mut out, 66, bytes),
    }
    out
}
