//! The reader's page loaders, independent of any UI toolkit.
//!
//! A [`PageLoader`](loader::PageLoader) owns the pages of one gallery or archive: their
//! states, the preload window, a cache of decoded images bounded by bytes, and
//! the decode jobs. The bytes of a page come from a [`PageSource`](loader::PageSource):
//! [`EhPageLoader`](eh::EhPageLoader) over the spider's queen for a gallery,
//! [`ArchivePageLoader`](archive::ArchivePageLoader) over a ZIP, 7z, RAR or TAR
//! archive file. Decoded pages are [`Image`](picture::Image) values a renderer
//! uploads.

pub mod archive;
pub mod decode;
pub mod eh;
pub mod loader;
pub mod memory;
pub mod page;
pub mod picture;
