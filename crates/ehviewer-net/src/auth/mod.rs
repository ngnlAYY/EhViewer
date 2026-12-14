//! Sign-in and account-profile response parsing.
//!
//! Credentials and cookies never enter these APIs: they only interpret the
//! remote responses.

pub mod profile;
pub mod sign_in;
