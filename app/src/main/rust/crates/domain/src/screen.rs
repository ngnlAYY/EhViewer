//! Screen state (C5, [ADR 0009]): Rust owns each screen's state machine;
//! Compose renders the snapshot it returns, reports intents and runs the
//! effects that need Android.
//!
//! [ADR 0009]: ../../../../../../docs/rewrite/adr/0009-compose-rendering-rust-core.md

pub mod about;
pub mod advanced;
pub mod common_operations;
pub mod download;
pub mod eh_settings;
pub mod favorites;
pub mod filter;
pub mod gallery_comments;
pub mod gallery_detail;
pub mod gallery_detail_body;
pub mod gallery_list;
pub mod history;
pub mod image_limits;
pub mod image_search;
pub mod list_paging;
pub mod list_pull;
pub mod list_selection;
pub mod page_actions;
pub mod privacy;
pub mod progress;
pub mod quick_searches;
pub mod reader;
pub mod search_bar;
pub mod security;
pub mod sign_in;
pub mod web_view_sign_in;
