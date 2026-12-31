//! An [`Effects`] implementation that records what it is asked and answers
//! as it is told, for the tests of the code that requests effects.

use std::fs::{File, OpenOptions};
use std::io;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

use crate::document::DocumentWriter;
use crate::event::{Event, Sink, Tickets};
use crate::gallery::NewImage;
use crate::language::AppLanguage;
use crate::port::{Effects, Error, Outcome, Result};
use crate::request::{Permission, Request, Uri};
use ehviewer_locks::Locked;

#[derive(Default)]
struct State {
    requests: Vec<Request>,
    failure: Option<Error>,
    ending_failure: Option<Error>,
    clipboard_url: Option<String>,
    metered: bool,
    app_links_unverified: Option<bool>,
    authentication: bool,
    authentication_unknown: bool,
    language: Option<AppLanguage>,
    granted: Vec<Permission>,
    pictures: Option<PathBuf>,
    document: Option<PathBuf>,
    close_refusal: Option<io::ErrorKind>,
    display_name: Option<String>,
    inserted: Vec<NewImage>,
    published: Vec<Uri>,
    deleted: Vec<Uri>,
    removed: Vec<Uri>,
}

/// Records every request and answers the queries from values it was given.
///
/// A request that waits for the user returns a ticket; the test sends the
/// answer through the [`Sink`] it keeps.
pub struct Recorder {
    sink: Sink,
    tickets: Tickets,
    state: Mutex<State>,
}

impl Recorder {
    /// A recorder that sends the answers it makes itself (a permission that
    /// is already granted) to `sink`.
    #[must_use]
    pub fn new(sink: Sink) -> Self {
        Self {
            sink,
            tickets: Tickets::default(),
            state: Mutex::new(State::default()),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.locked()
    }

    /// The requests made so far, in order.
    #[must_use]
    pub fn requests(&self) -> Vec<Request> {
        self.state().requests.clone()
    }

    /// Makes every later request and image call fail with `failure`, or
    /// succeed again with `None`.
    pub fn fail_with(&self, failure: Option<Error>) {
        self.state().failure = failure;
    }

    /// Makes publishing and removing an image fail with `failure` while the
    /// other calls succeed, or succeed again with `None`.
    pub fn fail_image_endings_with(&self, failure: Option<Error>) {
        self.state().ending_failure = failure;
    }

    /// Sets the clipboard's link text.
    pub fn set_clipboard_url(&self, text: Option<&str>) {
        self.state().clipboard_url = text.map(str::to_owned);
    }

    /// Sets whether the network is metered.
    pub fn set_metered(&self, metered: bool) {
        self.state().metered = metered;
    }

    /// Sets whether a host of the application's links is unverified.
    pub fn set_app_links_unverified(&self, unverified: Option<bool>) {
        self.state().app_links_unverified = unverified;
    }

    /// Sets whether authentication is supported; `None` when the platform
    /// cannot tell.
    pub fn set_authentication_supported(&self, supported: impl Into<Option<bool>>) {
        let supported = supported.into();
        let mut state = self.state();
        state.authentication = supported == Some(true);
        state.authentication_unknown = supported.is_none();
    }

    /// Sets the application's language.
    pub fn set_language(&self, language: AppLanguage) {
        self.state().language = Some(language);
    }

    /// Grants `permission`.
    pub fn grant(&self, permission: Permission) {
        self.state().granted.push(permission);
    }

    /// Sets the shared pictures directory.
    pub fn set_pictures_directory(&self, directory: Option<PathBuf>) {
        self.state().pictures = directory;
    }

    /// Sets the file that [`Effects::open_for_read`],
    /// [`Effects::open_for_write`] and [`Effects::delete_document`] act on,
    /// whatever the address.
    pub fn set_document_file(&self, path: Option<PathBuf>) {
        self.state().document = path;
    }

    /// Sets whether the provider of a document refuses it when the writer of
    /// [`Effects::open_for_write`] is finished.
    pub fn refuse_document_closes(&self, refused: bool) {
        self.state().close_refusal = refused.then_some(io::ErrorKind::Other);
    }

    /// Sets the name every document is shown by.
    pub fn set_display_name(&self, name: Option<&str>) {
        self.state().display_name = name.map(str::to_owned);
    }

    /// The images added to the media store.
    #[must_use]
    pub fn inserted(&self) -> Vec<NewImage> {
        self.state().inserted.clone()
    }

    /// The images published.
    #[must_use]
    pub fn published(&self) -> Vec<Uri> {
        self.state().published.clone()
    }

    /// The images removed.
    #[must_use]
    pub fn deleted(&self) -> Vec<Uri> {
        self.state().deleted.clone()
    }

    /// The documents removed.
    #[must_use]
    pub fn removed_documents(&self) -> Vec<Uri> {
        self.state().removed.clone()
    }

    fn failure(&self) -> Result<()> {
        self.state().failure.map_or(Ok(()), Err)
    }

    fn ending_failure(&self) -> Result<()> {
        self.failure()?;
        self.state().ending_failure.map_or(Ok(()), Err)
    }
}

impl Effects for Recorder {
    fn perform(&self, request: Request) -> Result<Outcome> {
        self.state().requests.push(request.clone());
        self.failure()?;
        match request {
            Request::RequestPermission(permission) => {
                let ticket = self.tickets.next();
                if self.state().granted.contains(&permission) {
                    self.sink.send(Event::PermissionAnswered {
                        ticket,
                        granted: true,
                    });
                }
                Ok(Outcome::Started(ticket))
            }
            Request::PickDirectory
            | Request::CreateDocument { .. }
            | Request::OpenDocument { .. }
            | Request::PickImage
            | Request::Authenticate { .. } => Ok(Outcome::Started(self.tickets.next())),
            _ => Ok(Outcome::Done),
        }
    }

    fn authentication_supported(&self) -> Option<bool> {
        let state = self.state();
        (!state.authentication_unknown).then_some(state.authentication)
    }

    fn clipboard_url(&self) -> Option<String> {
        self.state().clipboard_url.clone()
    }

    fn metered_network(&self) -> bool {
        self.state().metered
    }

    fn app_links_unverified(&self) -> Option<bool> {
        self.state().app_links_unverified
    }

    fn app_language(&self) -> AppLanguage {
        self.state().language.clone().unwrap_or(AppLanguage::System)
    }

    fn may_install_packages(&self) -> bool {
        false
    }

    fn pictures_directory(&self) -> Option<PathBuf> {
        self.state().pictures.clone()
    }

    fn insert_image(&self, image: &NewImage) -> Result<Uri> {
        self.failure()?;
        let mut state = self.state();
        state.inserted.push(image.clone());
        Ok(Uri::new(format!(
            "content://media/external/images/{}",
            state.inserted.len()
        )))
    }

    fn display_name(&self, _uri: &Uri) -> Option<String> {
        self.state().display_name.clone()
    }

    fn open_for_read(&self, _source: &Uri) -> io::Result<File> {
        let path = self
            .state()
            .document
            .clone()
            .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?;
        File::open(path)
    }

    fn open_for_write(&self, _target: &Uri) -> io::Result<DocumentWriter> {
        let path = self
            .state()
            .document
            .clone()
            .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?;
        let file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(path)?;
        let refusal = self.state().close_refusal;
        Ok(DocumentWriter::new(file, move |_| {
            refusal.map_or(Ok(()), |kind| Err(kind.into()))
        }))
    }

    fn delete_document(&self, target: &Uri) -> io::Result<()> {
        let path = self
            .state()
            .document
            .clone()
            .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?;
        std::fs::remove_file(path)?;
        self.state().removed.push(target.clone());
        Ok(())
    }

    fn publish_image(&self, image: &Uri) -> Result<()> {
        self.ending_failure()?;
        self.state().published.push(image.clone());
        Ok(())
    }

    fn delete_image(&self, image: &Uri) -> Result<()> {
        self.ending_failure()?;
        self.state().deleted.push(image.clone());
        Ok(())
    }
}

#[cfg(test)]
mod tests;
