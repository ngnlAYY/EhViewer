//! The settings the services read where they are used: each source returns
//! the value stored now.

use std::sync::{Arc, Mutex, PoisonError};

use ehviewer_data::settings::Settings;
use ehviewer_domain::settings::catalog;
use ehviewer_download::{Library, SiteSource};
use ehviewer_http::CookieJar;
use ehviewer_preferences::shared::SharedPreferences;
use ehviewer_spider::{Config, Source};

use crate::services::Error;
use crate::services::session;
use crate::services::stored::boolean;

const DESKTOP_SITE: &str = catalog::DESKTOP_SITE.key;

/// The spider settings of `library`'s preferences: the site, the workers, the
/// delay, the image kind and the transfer speed level, and the multi-page
/// viewer flag of the account `cookies` hold. A read that fails returns the
/// last settings that could be read.
///
/// # Errors
/// The error of the first read.
pub fn spider(
    library: Arc<Library>,
    settings: Arc<Settings>,
    cookies: Arc<dyn CookieJar>,
) -> Result<Source, Error> {
    let read = move || -> Result<Config, Error> {
        let site = settings.gallery_site()?;
        Ok(library.settings()?.spider_config(
            site,
            &Config {
                mpv_available: session::mpv_available(&*cookies),
                ..Config::new(site)
            },
        ))
    };
    let last = Mutex::new(read()?);
    Ok(Arc::new(move || {
        let mut last = last.lock().unwrap_or_else(PoisonError::into_inner);
        match read() {
            Ok(config) => *last = config,
            Err(error) => log::warn!("spider settings unreadable: {error}"),
        }
        last.clone()
    }))
}

/// The gallery site of `settings`; a read that fails returns the last site
/// that could be read.
///
/// # Errors
/// The error of the first read.
pub fn site(settings: Arc<Settings>) -> Result<SiteSource, Error> {
    let last = Mutex::new(settings.gallery_site()?);
    Ok(Arc::new(move || {
        let mut last = last.lock().unwrap_or_else(PoisonError::into_inner);
        match settings.gallery_site() {
            Ok(site) => *last = site,
            Err(error) => log::warn!("gallery site unreadable: {error}"),
        }
        *last
    }))
}

/// Whether requests carry the desktop `User-Agent` by `settings` (default
/// `true`, also when the stored value cannot be used).
#[must_use]
pub fn desktop_site(settings: SharedPreferences) -> Arc<dyn Fn() -> bool + Send + Sync> {
    Arc::new(move || {
        settings
            .read()
            .ok()
            .and_then(|preferences| boolean(&preferences, DESKTOP_SITE, true).ok())
            .unwrap_or(true)
    })
}

#[cfg(test)]
mod tests;
