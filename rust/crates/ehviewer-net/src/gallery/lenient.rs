//! The quoted or plain numbers the response APIs send.

use std::fmt;

use serde::de::{self, Deserialize, Deserializer, Visitor};
use serde_json::Value;

/// A signed integer from a JSON number or its quoted form.
pub(super) struct LenientI64(pub(super) i64);

impl<'de> Deserialize<'de> for LenientI64 {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct I64Visitor;
        impl Visitor<'_> for I64Visitor {
            type Value = LenientI64;
            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("an integer or numeric string")
            }
            fn visit_i64<E: de::Error>(self, value: i64) -> Result<Self::Value, E> {
                Ok(LenientI64(value))
            }
            fn visit_u64<E: de::Error>(self, value: u64) -> Result<Self::Value, E> {
                i64::try_from(value)
                    .map(LenientI64)
                    .map_err(|_| E::custom("integer overflow"))
            }
            fn visit_str<E: de::Error>(self, value: &str) -> Result<Self::Value, E> {
                value
                    .parse::<i64>()
                    .map(LenientI64)
                    .map_err(|_| E::custom("invalid integer string"))
            }
        }
        deserializer.deserialize_any(I64Visitor)
    }
}

/// A floating-point value from a JSON number or its quoted form.
pub(super) struct LenientF64(pub(super) f64);

impl<'de> Deserialize<'de> for LenientF64 {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct F64Visitor;
        impl Visitor<'_> for F64Visitor {
            type Value = LenientF64;
            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a number or numeric string")
            }
            fn visit_i64<E: de::Error>(self, value: i64) -> Result<Self::Value, E> {
                #[allow(
                    clippy::cast_precision_loss,
                    reason = "API ratings are small decimal numbers"
                )]
                Ok(LenientF64(value as f64))
            }
            fn visit_u64<E: de::Error>(self, value: u64) -> Result<Self::Value, E> {
                #[allow(
                    clippy::cast_precision_loss,
                    reason = "API ratings are small decimal numbers"
                )]
                Ok(LenientF64(value as f64))
            }
            fn visit_f64<E: de::Error>(self, value: f64) -> Result<Self::Value, E> {
                Ok(LenientF64(value))
            }
            fn visit_str<E: de::Error>(self, value: &str) -> Result<Self::Value, E> {
                value
                    .parse::<f64>()
                    .map(LenientF64)
                    .map_err(|_| E::custom("invalid float string"))
            }
        }
        deserializer.deserialize_any(F64Visitor)
    }
}

/// The [`LenientI64`] of a decoded JSON value.
pub(super) fn lenient_i64(value: &Value) -> Option<i64> {
    LenientI64::deserialize(value).ok().map(|number| number.0)
}

/// The [`LenientF64`] of a decoded JSON value.
pub(super) fn lenient_f64(value: &Value) -> Option<f64> {
    LenientF64::deserialize(value).ok().map(|number| number.0)
}
