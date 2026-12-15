//! Screen decisions: each module owns one screen's decisions, as a typed
//! action in and the effects (or a state, a view and effects) out. The UI
//! calls them directly and runs the effects they return.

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
pub mod gallery_transfers;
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
pub mod shell;
pub mod web_view_sign_in;
