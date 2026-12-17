//! The files of the pages that failed to parse.
//!
//! While the `save_parse_error_body` setting is on, a response body the engine
//! cannot parse is written into the parse-error directory as
//! `<yyyy-MM-dd-HH-mm-ss-SSS>.txt`: the cause, a line feed, then the body as
//! received. The setting is read when the failure happens.

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use ehviewer_data::clock::{Clock, format_file_time};
use ehviewer_domain::settings::catalog;
use ehviewer_engine::ParseErrorSink;
use ehviewer_preferences::shared::SharedPreferences;

use crate::services::stored::boolean;

const SAVE_PARSE_ERROR_BODY: &str = catalog::SAVE_PARSE_ERROR_BODY.key;

/// Writes the bodies of unparsable responses into one directory.
pub struct ParseErrorFiles {
    directory: PathBuf,
    settings: SharedPreferences,
    clock: Arc<dyn Clock>,
}

impl ParseErrorFiles {
    /// A sink that writes into `directory`, naming files by the time of
    /// `clock` and reading the `save_parse_error_body` switch from
    /// `settings` (on when absent or unusable).
    #[must_use]
    pub fn new(directory: PathBuf, settings: SharedPreferences, clock: Arc<dyn Clock>) -> Self {
        Self {
            directory,
            settings,
            clock,
        }
    }

    fn enabled(&self) -> bool {
        self.settings
            .read()
            .ok()
            .and_then(|preferences| boolean(&preferences, SAVE_PARSE_ERROR_BODY, true).ok())
            .unwrap_or(true)
    }
}

impl ParseErrorSink for ParseErrorFiles {
    fn record(&self, cause: &str, body: &[u8]) {
        if !self.enabled() {
            return;
        }
        let name = format_file_time(&*self.clock, self.clock.now_millis());
        let mut content = Vec::with_capacity(cause.len() + 1 + body.len());
        content.extend_from_slice(cause.as_bytes());
        content.push(b'\n');
        content.extend_from_slice(body);
        let result = fs::create_dir_all(&self.directory)
            .and_then(|()| fs::write(self.directory.join(format!("{name}.txt")), content));
        if let Err(error) = result {
            log::warn!("parse error body not saved: {error}");
        }
    }
}

#[cfg(test)]
mod tests;
