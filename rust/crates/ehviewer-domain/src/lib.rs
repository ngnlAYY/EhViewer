//! Domain rules and shared types of the `EhViewer` application.
//!
//! This crate owns business-facing data structures and decisions shared by the
//! network, storage and UI crates. It has no dependency on a UI toolkit,
//! platform API, filesystem access or networking; dependencies point from those
//! crates toward this one.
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
pub mod gallery_versions;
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
