//! `DataStore` Preferences compatibility: wire format, synthetic file runtime,
//! descriptor locks and the pinned JVM UTF-8 replacement decoder.
//!
//! No application storage path discovery, migration or settings defaults.

mod codec;
mod datastore;

pub use codec::jvm_utf8;
pub use datastore::{preference_lock, preferences};
