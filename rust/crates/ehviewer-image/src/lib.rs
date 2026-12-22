//! Image algorithms of the `EhViewer` Rust application.
//!
//! This crate owns the border crop of reader pages, the GIF short frame delay
//! rewrite and animated WebP decoding. It has no platform dependency: callers
//! lend or pass bytes, and raw pointers and platform bitmaps never enter this
//! crate.
//!
//! # Example
//!
//! ```
//! use ehviewer_image::border::content_rect;
//!
//! // One black pixel has no border to crop.
//! assert_eq!(content_rect(&[0, 0, 0, 255], 1, 1), None);
//! ```

pub mod border;
pub mod gif;
pub mod webp;
