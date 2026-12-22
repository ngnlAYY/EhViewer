//! The port on a desktop host: the clipboard and opening a URL through the
//! programs of the host, and removing a file. Every other effect is
//! unsupported.

mod process;
mod tools;

use std::fs::File;
use std::io;
use std::path::PathBuf;

pub use process::{Process, Runner};
pub use tools::{Command, Os};

use crate::gallery::NewImage;
use crate::language::AppLanguage;
use crate::port::{Effects, Error, Outcome, Result, Unsupported, Visible};
use crate::request::{Permission, Request, Uri};

/// The desktop implementation of [`Effects`]: copying text and opening a
/// `http` or `https` address, each by running the host's program.
#[derive(Debug)]
pub struct Desktop<R = Process> {
    os: Os,
    runner: R,
}

impl Desktop {
    /// The desktop of the running host: its system and display decide the
    /// programs.
    #[must_use]
    pub fn host() -> Self {
        Self::new(
            Os::detect(std::env::consts::OS, &|name| std::env::var(name).ok()),
            Process,
        )
    }
}

impl<R: Runner> Desktop<R> {
    /// A desktop of the system `os` that runs its programs with `runner`.
    #[must_use]
    pub const fn new(os: Os, runner: R) -> Self {
        Self { os, runner }
    }

    fn run(&self, command: Option<Command>) -> Result<Outcome> {
        let command = command.ok_or(Error::Unsupported)?;
        match self.runner.run(&command) {
            Ok(()) => Ok(Outcome::Done),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Err(Error::NoHandler),
            Err(_) => Err(Error::Failed),
        }
    }
}

impl<R: Runner> Effects for Desktop<R> {
    fn perform(&self, request: Request) -> Result<Outcome> {
        match request {
            Request::CopyText { text, .. } => self.run(tools::copy_text(self.os, &text)),
            Request::OpenUrl(url) if url.is_empty() => Ok(Outcome::Done),
            Request::OpenUrl(url) => self.run(tools::open_url(self.os, &url)),
            other => Unsupported.perform(other),
        }
    }

    fn authentication_supported(&self) -> bool {
        Unsupported.authentication_supported()
    }

    fn clipboard_url(&self) -> Option<String> {
        Unsupported.clipboard_url()
    }

    fn metered_network(&self) -> bool {
        Unsupported.metered_network()
    }

    fn app_links_unverified(&self) -> Option<bool> {
        Unsupported.app_links_unverified()
    }

    fn app_language(&self) -> AppLanguage {
        Unsupported.app_language()
    }

    fn bars_visible(&self) -> Option<Visible> {
        Unsupported.bars_visible()
    }

    fn permission_granted(&self, permission: Permission) -> bool {
        Unsupported.permission_granted(permission)
    }

    fn may_install_packages(&self) -> bool {
        Unsupported.may_install_packages()
    }

    fn pictures_directory(&self) -> Option<PathBuf> {
        Unsupported.pictures_directory()
    }

    fn insert_image(&self, image: &NewImage) -> Result<Uri> {
        Unsupported.insert_image(image)
    }

    fn display_name(&self, uri: &Uri) -> Option<String> {
        Unsupported.display_name(uri)
    }

    fn open_for_read(&self, source: &Uri) -> io::Result<File> {
        Unsupported.open_for_read(source)
    }

    fn open_for_write(&self, target: &Uri) -> io::Result<File> {
        Unsupported.open_for_write(target)
    }

    fn delete_document(&self, target: &Uri) -> io::Result<()> {
        let text = target.as_str();
        std::fs::remove_file(text.strip_prefix("file://").unwrap_or(text))
    }

    fn publish_image(&self, image: &Uri) -> Result<()> {
        Unsupported.publish_image(image)
    }

    fn delete_image(&self, image: &Uri) -> Result<()> {
        Unsupported.delete_image(image)
    }
}

#[cfg(test)]
mod tests;
