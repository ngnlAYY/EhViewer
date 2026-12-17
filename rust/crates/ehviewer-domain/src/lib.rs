//! Domain rules and shared types of the `EhViewer` application.
//!
//! This crate owns business-facing data structures and decisions shared by the
//! network, storage and UI crates. It has no dependency on a UI toolkit,
//! platform API, filesystem access or networking; dependencies point from those
//! crates toward this one.
//!
//! - [`contracts`]: the page and detail values the network parsers return.
//! - [`destination`], [`system_bars`]: navigation targets, link grammars and
//!   system-bar contracts shared across the network, effects and UI layers.
//! - [`download`], [`download_catalog`], [`download_metadata`],
//!   [`download_startup`]: the download queue, catalog ordering, metadata
//!   backfill and restart normalization.
//! - [`spider_info`], [`download_files`], [`thumbnail_flow`],
//!   [`transfer_speed`]: the download metadata file, page file naming,
//!   thumbnail phases and rolling transfer speed.
//! - [`reader`], [`reader_policy`], [`reader_navigation`], [`preview_tokens`]:
//!   page scheduling, image fetch transitions, reader policy, taps, keys and
//!   reading modes, and preview token planning.
//! - [`entry_actions`], [`favorite_batch`]: download and favourite entry
//!   decisions, and favourite batches across the local and cloud stores.
//! - [`session`]: lifecycle transitions, sign-in follow-up and the
//!   classification of failed responses.
//! - [`library`], [`backup_import`], [`label_rules`], [`list_order`],
//!   [`quick_search`], [`storage_rules`]: persistence-facing plans.
//! - [`gallery_filter`], [`gallery_rules`], [`gallery_enrichment`],
//!   [`catalog_state`], [`search`], [`daily`], [`settings`],
//!   [`update_policy`]: catalog, search and settings rules.
//! - [`gallery_actions`], [`comment_display`], [`display_rules`],
//!   [`preview_paging`]: gallery detail menus, comment links, display labels
//!   and preview paging.
//! - [`reader_options`]: the reader's stored orientation and tap inversion.
//! - [`readable_time`]: how long ago an instant was, spans and dates.
//! - [`bbcode`], [`text_spans`], [`file_rules`], [`comic_info`],
//!   [`comic_info_policy`]: text, file name and archive metadata rules.
//!
//! Inputs that violate a rule are reported as [`InvalidInput`] or a
//! module-specific error enum; the modules never log or echo the input.
//!
//! # Example
//!
//! ```
//! use ehviewer_domain::download::DownloadState;
//!
//! assert_eq!(DownloadState::Waiting.after_process_restart(), DownloadState::None);
//! ```

mod error;

pub mod backup_import;
pub mod bbcode;
pub mod catalog_state;
pub mod comic_info;
pub mod comic_info_policy;
pub mod comment_display;
pub mod contracts;
pub mod daily;
pub mod destination;
pub mod display_rules;
pub mod download;
pub mod download_catalog;
pub mod download_files;
pub mod download_metadata;
pub mod download_startup;
pub mod entry_actions;
pub mod favorite_batch;
pub mod file_rules;
pub mod gallery_actions;
pub mod gallery_enrichment;
pub mod gallery_filter;
pub mod gallery_rules;
pub mod label_rules;
pub mod library;
pub mod list_order;
pub mod preview_paging;
pub mod preview_tokens;
pub mod quick_search;
pub mod readable_time;
pub mod reader;
pub mod reader_navigation;
pub mod reader_options;
pub mod reader_policy;
pub mod search;
pub mod session;
pub mod settings;
pub mod spider_info;
pub mod storage_rules;
pub mod system_bars;
pub mod text_spans;
pub mod thumbnail_flow;
pub mod transfer_speed;
pub mod update_policy;

pub use error::InvalidInput;
