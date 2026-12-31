//! Image decoding of the `EhViewer` Rust application.
//!
//! [`decode`] turns the bytes of an image file into [`Content`](picture::Content),
//! the pixels an [`Image`](picture::Image) holds for a renderer. Beside them the
//! crate owns the border crop of reader pages, the WebP codec and the frame by
//! frame decoding of animated GIF and WebP. It has no platform dependency:
//! callers lend or pass bytes, never raw pointers or platform bitmaps.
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
pub mod decode;
pub mod gif;
pub mod picture;
pub mod webp;
