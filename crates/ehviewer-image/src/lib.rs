//! Host-testable image analysis for the `EhViewer` Rust application.
//!
//! This crate owns pixel-format normalization, CPU-only image algorithms, and
//! validated byte-row region copies. It has no platform dependency: callers lend
//! pixel storage as a borrowed [`image::ImageBuffer`] or bounded byte slices and
//! delegate computation here. Raw pointers and platform bitmaps never enter this
//! crate.
//!
//! # Example
//!
//! ```
//! use ehviewer_image::border::DetectBorder;
//! use ehviewer_image::pixel::{ImageConsumer, Rgba8888};
//! use image::ImageBuffer;
//!
//! let pixels = [0_u8; 4];
//! let image = ImageBuffer::<Rgba8888, _>::from_raw(1, 1, pixels.as_slice())
//!     .expect("the example buffer has one RGBA pixel");
//! let bounds = DetectBorder.apply(&image).expect("the image is non-empty");
//! assert_eq!(bounds.len(), 4);
//! ```

pub mod border;
pub mod crop_policy;
pub mod gif;
pub mod pixel;
pub mod region;
pub mod webp;
