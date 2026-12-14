//! The reader's page loaders, independent of any UI toolkit.
//!
//! A [`PageLoader`](loader::PageLoader) owns the pages of one gallery or archive: their
//! states, the preload window, a cache of decoded images bounded by bytes, and
//! the decode jobs. The bytes of a page come from a [`PageSource`](loader::PageSource):
//! [`EhPageLoader`](eh::EhPageLoader) over the spider's queen for a gallery,
//! [`ArchivePageLoader`](archive::ArchivePageLoader) over a ZIP, 7z, RAR or TAR archive file. Decoded
//! pages are [`Image`](picture::Image) values a renderer uploads.
//!
//! - [`loader`]: [`PageLoader`](loader::PageLoader), [`PageSource`](loader::PageSource), [`Config`](loader::Config).
//! - [`page`]: [`Page`](page::Page) and [`PageStatus`](page::PageStatus).
//! - [`memory`]: [`MemoryPolicy`](memory::MemoryPolicy) and the retry after a trim.
//! - [`decode`]: image decoding, its limits and the residency decision.
//! - [`picture`]: the decoded [`Image`](picture::Image).
//! - [`eh`], [`archive`]: the two page sources.

pub mod archive;
pub mod decode;
pub mod eh;
pub mod loader;
mod locks;
pub mod memory;
pub mod page;
pub mod picture;
