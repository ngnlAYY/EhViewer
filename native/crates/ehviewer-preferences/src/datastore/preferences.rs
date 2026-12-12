//! `DataStore` Preferences 1.2.1's file format, as `PreferencesSerializer` reads and writes it.
//!
//! Reading follows the pinned serializer over protobuf-lite's stream parser
//! (`PreferenceMap.parseFrom(InputStream)`): map entries keep the position of
//! their key's first occurrence and the last value (`LinkedHashMap.put`), map keys
//! must be UTF-8 while string values and set members decode with the JVM's
//! replacement rules, unknown fields are skipped, and an entry whose effective
//! value has no known member is `CorruptionException("Value not set.")`. The
//! stream parser's tolerances are reproduced: a map entry or nested message may
//! stop at the end of input before its limit, a tag read at the end of a map
//! entry is ignored, and a stray end-group tag ends the top-level message.
//! Writing emits entries in insertion order (`MutablePreferences`'s
//! `LinkedHashMap`), each with its key and value, so a document the JVM wrote is
//! reproduced byte for byte. [`Preferences`] equality is `MutablePreferences.equals`,
//! which `DataStore` uses to skip writes. `native/parity/datastore-serializer`
//! records the oracle cases the tests replay.
//!
//! Bounds are protobuf-lite's: unknown groups nest at most 99 deep where a message
//! keeps them and 100 deep where a map entry skips them. The one bound of this
//! crate's own is the replacement decoder's one MiB for a string value or set
//! member that is not UTF-8, which the JVM, writing only UTF-8, never produces.

use crate::jvm_utf8;
use std::fmt;

/// Groups `CodedInputStream.skipField` may nest; map entries skip unknown fields.
const SKIPPED_GROUP_DEPTH: usize = 100;
/// Groups `UnknownFieldSetLiteSchema` may nest; other messages keep unknown fields.
const RETAINED_GROUP_DEPTH: usize = 99;

/// Why a document could not be read; never contains keys, values or paths.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    /// `CorruptionException("Unable to parse preferences proto.")`: truncated or
    /// malformed wire data, a non-UTF-8 map key, or groups nested too deep.
    Unparsable,
    /// `CorruptionException("Value not set.")`: an effective value with no known member.
    ValueNotSet,
    /// A string that is not UTF-8 and is longer than the JVM replacement
    /// decoder's one-MiB bound.
    LimitExceeded,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Unparsable => "Unable to parse preferences proto.",
            Self::ValueNotSet => "Value not set.",
            Self::LimitExceeded => "Preference string exceeds the decoder bound.",
        })
    }
}

impl std::error::Error for Error {}

/// A string set in first-occurrence order, like Kotlin's `toSet()`.
///
/// Equality ignores order, like `Set.equals`.
#[derive(Clone, Default)]
pub struct PreferenceSet {
    strings: Vec<String>,
}

impl fmt::Debug for PreferenceSet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PreferenceSet([redacted])")
    }
}

impl PartialEq for PreferenceSet {
    fn eq(&self, other: &Self) -> bool {
        self.strings.len() == other.strings.len()
            && self
                .strings
                .iter()
                .all(|string| other.strings.contains(string))
    }
}

impl Eq for PreferenceSet {}

impl FromIterator<String> for PreferenceSet {
    fn from_iter<I: IntoIterator<Item = String>>(strings: I) -> Self {
        let mut set = Self::default();
        for string in strings {
            set.insert(string);
        }
        set
    }
}

impl PreferenceSet {
    /// Appends a member unless present; returns whether it was added.
    pub fn insert(&mut self, string: String) -> bool {
        if self.strings.contains(&string) {
            return false;
        }
        self.strings.push(string);
        true
    }

    /// Members in insertion order.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = &str> {
        self.strings.iter().map(String::as_str)
    }

    /// Number of members.
    #[must_use]
    pub fn len(&self) -> usize {
        self.strings.len()
    }

    /// Whether the set has no members.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.strings.is_empty()
    }
}

/// A typed preference value. Float and double keep their raw bits.
///
/// Equality is Kotlin's `areEqual` on the boxed values: types must match,
/// floats and doubles compare like `Float.equals`/`Double.equals` (all NaNs
/// equal, `0.0 != -0.0`), byte arrays by content and sets ignoring order.
#[derive(Clone)]
pub enum Value {
    /// `Boolean`, oneof field 1.
    Boolean(bool),
    /// `Float` bits, oneof field 2.
    FloatBits(u32),
    /// `Int`, oneof field 3.
    Integer(i32),
    /// `Long`, oneof field 4.
    Long(i64),
    /// `String`, oneof field 5.
    String(String),
    /// `Set<String>`, oneof field 6.
    StringSet(PreferenceSet),
    /// `Double` bits, oneof field 7.
    DoubleBits(u64),
    /// `ByteArray`, oneof field 8.
    Bytes(Vec<u8>),
}

impl fmt::Debug for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Value([redacted])")
    }
}

/// `Float.floatToIntBits`: every NaN becomes the canonical one.
const fn float_identity(bits: u32) -> u32 {
    if bits & 0x7f80_0000 == 0x7f80_0000 && bits & 0x007f_ffff != 0 {
        0x7fc0_0000
    } else {
        bits
    }
}

/// `Double.doubleToLongBits`: every NaN becomes the canonical one.
const fn double_identity(bits: u64) -> u64 {
    if bits & 0x7ff0_0000_0000_0000 == 0x7ff0_0000_0000_0000 && bits & 0x000f_ffff_ffff_ffff != 0 {
        0x7ff8_0000_0000_0000
    } else {
        bits
    }
}

impl PartialEq for Value {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Boolean(left), Self::Boolean(right)) => left == right,
            (Self::FloatBits(left), Self::FloatBits(right)) => {
                float_identity(*left) == float_identity(*right)
            }
            (Self::Integer(left), Self::Integer(right)) => left == right,
            (Self::Long(left), Self::Long(right)) => left == right,
            (Self::String(left), Self::String(right)) => left == right,
            (Self::StringSet(left), Self::StringSet(right)) => left == right,
            (Self::DoubleBits(left), Self::DoubleBits(right)) => {
                double_identity(*left) == double_identity(*right)
            }
            (Self::Bytes(left), Self::Bytes(right)) => left == right,
            _ => false,
        }
    }
}

impl Eq for Value {}

/// Preferences in insertion order; equality ignores order (`MutablePreferences.equals`).
#[derive(Clone, Default)]
pub struct Preferences {
    entries: Vec<(String, Value)>,
}

impl fmt::Debug for Preferences {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Preferences([redacted])")
    }
}

impl PartialEq for Preferences {
    fn eq(&self, other: &Self) -> bool {
        self.entries.len() == other.entries.len()
            && self
                .entries
                .iter()
                .all(|(key, value)| other.get(key) == Some(value))
    }
}

impl Eq for Preferences {}

/// `LinkedHashMap.put` for each pair: a repeated key keeps its first position.
impl FromIterator<(String, Value)> for Preferences {
    fn from_iter<I: IntoIterator<Item = (String, Value)>>(pairs: I) -> Self {
        let mut preferences = Self::default();
        for (key, value) in pairs {
            preferences.set(key, value);
        }
        preferences
    }
}

impl Preferences {
    /// `PreferencesSerializer.readFrom` over the whole file content.
    ///
    /// # Errors
    /// [`Error::Unparsable`] where the parser throws, [`Error::ValueNotSet`]
    /// where the serializer does, [`Error::LimitExceeded`] for a string past the
    /// replacement decoder's bound.
    pub fn decode(bytes: &[u8]) -> Result<Self, Error> {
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
        let entries = entries
            .into_iter()
            .map(|(key, value)| Ok((key, value.ok_or(Error::ValueNotSet)?)))
            .collect::<Result<_, Error>>()?;
        Ok(Self { entries })
    }

    /// `PreferencesSerializer.writeTo`: every entry in insertion order.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        for (key, value) in &self.entries {
            let mut entry = Vec::new();
            delimited(&mut entry, 10, key.as_bytes());
            delimited(&mut entry, 18, &encode_value(value));
            delimited(&mut out, 10, &entry);
        }
        out
    }

    /// The value stored under `key`.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.entries
            .iter()
            .find(|(existing, _)| existing == key)
            .map(|(_, value)| value)
    }

    /// Entries in insertion order.
    #[must_use]
    pub fn iter(&self) -> impl ExactSizeIterator<Item = (&str, &Value)> {
        self.entries
            .iter()
            .map(|(key, value)| (key.as_str(), value))
    }

    /// `MutablePreferences.set`: a present key keeps its position, a new one goes last.
    pub fn set(&mut self, key: String, value: Value) {
        match self
            .entries
            .iter_mut()
            .find(|(existing, _)| *existing == key)
        {
            Some(entry) => entry.1 = value,
            None => self.entries.push((key, value)),
        }
    }

    /// `MutablePreferences.remove`: returns the removed value.
    pub fn remove(&mut self, key: &str) -> Option<Value> {
        let index = self
            .entries
            .iter()
            .position(|(existing, _)| existing == key)?;
        Some(self.entries.remove(index).1)
    }

    /// Number of entries.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether there are no entries.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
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

    /// A length prefix, read as Java's signed `int`.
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
