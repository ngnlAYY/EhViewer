//! The screen models: the stateful layer between the screen decisions of
//! `ehviewer-screen-rules` and a renderer.
//!
//! The crate depends on no UI toolkit and no platform. A renderer reads
//! plain, semantic view data and sends typed actions; the host supplies its
//! runtime and platform effects through the [`Env`](env::Env) port.

pub mod account_button;
pub mod base;
pub mod downloads;
pub mod env;
pub mod factory;
pub mod favorites;
pub mod gallery_actions;
pub mod gallery_comments;
pub mod gallery_detail;
pub mod gallery_list;
pub mod gallery_update;
pub mod history;
pub mod image_search;
pub mod navigator;
pub mod progress;
pub mod reader;
pub mod root;
pub mod router;
pub mod scope;
pub mod search_bar;
pub mod settings;
pub mod sign_in;
pub mod version_check;
pub mod view;
pub mod web_view_sign_in;

#[cfg(test)]
mod testing;
