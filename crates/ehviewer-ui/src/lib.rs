//! egui presentation owned by Rust: diagnostic screens and original artwork.
//!
//! Depends on egui only. Window, backend and platform selection belong to the
//! assembly root; platform services enter through ports such as
//! [`diagnostics::ImeProbe`].

pub mod diagnostics;
pub mod signin;
