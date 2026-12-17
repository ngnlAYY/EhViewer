//! `DataStore` Preferences 1.2.1 compatibility: the file format as the pinned
//! serializer reads and writes it, the single-process file store and the JVM
//! UTF-8 replacement decoder string values use.
//!
//! No application storage path discovery or settings defaults.

mod codec;
mod datastore;

pub use codec::jvm_utf8;
pub use datastore::{preferences, shared, store};
