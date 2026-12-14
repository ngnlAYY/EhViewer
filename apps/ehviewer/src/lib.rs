//! Assembly root of the full Rust application. Not a replacement for the production
//! application.
//!
//! The bootstrap has no HTTP client, persistence, or credentials; on Android it
//! prepares TLS trust at startup.
//! Its core integration is an in-process call to the existing URL parser. The standalone
//! login interaction reducer freezes behavior, but is not an authentication runtime.

mod bootstrap;

pub use bootstrap::run;
