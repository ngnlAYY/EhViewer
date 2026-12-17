//! The one set of services of the process.

use std::sync::{Arc, OnceLock};

use crate::services::{Error, Services};

/// The services of one process: the first caller starts them, every caller
/// gets the same ones, and a start that failed stays failed.
#[derive(Default)]
pub struct Process {
    services: OnceLock<Result<Arc<Services>, Error>>,
}

/// The process of the running application.
static PROCESS: Process = Process::new();

/// The services of the running application's process.
#[must_use]
pub fn process() -> &'static Process {
    &PROCESS
}

impl Process {
    /// A process that has not started its services.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            services: OnceLock::new(),
        }
    }

    /// The services of this process. The first call runs `start`; callers that
    /// arrive meanwhile wait for it, and later calls return its outcome without
    /// running their own.
    ///
    /// # Errors
    /// The [`Error`] the first start failed with.
    pub fn services(
        &self,
        start: impl FnOnce() -> Result<Services, Error>,
    ) -> Result<&Arc<Services>, &Error> {
        self.services.get_or_init(|| start().map(Arc::new)).as_ref()
    }

    /// The services if a start has run, whatever its outcome.
    #[must_use]
    pub fn started(&self) -> Option<Result<&Arc<Services>, &Error>> {
        self.services.get().map(Result::as_ref)
    }
}

#[cfg(test)]
mod tests;
