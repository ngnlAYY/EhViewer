//! The settings screens: the hub and its pages, with the rows they show.
//!
//! A row is typed view data (`Row`): an id the renderer maps to its text, a
//! summary, and a kind (switch, list choice, slider, action, link). Rows
//! backed by a stored setting read and write it through
//! [`Configuration`](crate::env::Configuration); what a change does beyond
//! the stored value (the gallery site, the daily event check, the crash log
//! switch) runs through the same port.

pub mod about;
pub mod advanced;
pub mod download;
pub mod eh;
pub mod filter;
pub mod hub;
pub mod licenses;
pub mod lock;
mod page;
pub mod privacy;
mod rows;
pub mod site_page;
mod store;

pub use about::AboutModel;
pub use advanced::AdvancedModel;
pub use download::DownloadModel;
pub use eh::EhModel;
pub use filter::FilterModel;
pub use hub::SettingsModel;
pub use licenses::LicensesModel;
pub use lock::Lock;
pub use page::{Notices, PageBase, StoredRows};
pub use privacy::PrivacyModel;
pub use rows::{Choice, Id, Kind, Label, Row, Summary};
pub use site_page::{SitePage, SitePageModel};

#[cfg(test)]
mod about_tests;
#[cfg(test)]
mod advanced_tests;
#[cfg(test)]
mod download_tests;
#[cfg(test)]
mod eh_tests;
#[cfg(test)]
mod filter_tests;
#[cfg(test)]
mod hub_tests;
#[cfg(test)]
mod licenses_tests;
#[cfg(test)]
mod lock_tests;
#[cfg(test)]
mod privacy_tests;
#[cfg(test)]
mod site_page_tests;
#[cfg(test)]
mod store_tests;
#[cfg(test)]
mod support;
