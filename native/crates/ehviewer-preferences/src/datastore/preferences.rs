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

use super::wire;
use std::fmt;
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
        let entries = wire::decode(bytes)?
            .into_iter()
            .map(|(key, value)| Ok((key, value.ok_or(Error::ValueNotSet)?)))
            .collect::<Result<_, Error>>()?;
        Ok(Self { entries })
    }

    /// `PreferencesSerializer.writeTo`: every entry in insertion order.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        wire::encode(self.iter())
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
