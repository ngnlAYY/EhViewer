//! The updater's configuration: the release server and the installed build.

use ehviewer_updater::{Endpoint, Installed};

use super::Environment;

const GITHUB: &str = "https://github.com/";

/// The GitHub API of the repository the package metadata names.
#[must_use]
pub fn endpoint() -> Endpoint {
    let repository = env!("CARGO_PKG_REPOSITORY");
    Endpoint::github(repository.strip_prefix(GITHUB).unwrap_or(repository))
}

/// The installed build: the package's id and version name of the
/// environment, for the running library's ABI.
#[must_use]
pub fn installed(environment: &Environment) -> Installed {
    Installed::new(&environment.package.name, &environment.package.version_name)
}

#[cfg(test)]
mod tests;
