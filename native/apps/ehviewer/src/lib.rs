//! Assembly root of the full Rust application. Not a replacement for the production
//! application.
//!
//! The bootstrap has no HTTP client, persistence, credentials, or JNI core routing.
//! Its core integration is an in-process call to the existing URL parser. The standalone
//! login interaction reducer freezes original behavior, but is not an authentication runtime.

mod bootstrap;

pub use bootstrap::run;
