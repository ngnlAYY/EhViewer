//! What the licenses page needs of the host: the libraries the application
//! is built from.

/// One library of the application.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Library {
    /// The library's name.
    pub name: String,
    /// The version in use.
    pub version: String,
    /// The licenses it is offered under, as their identifiers.
    pub licenses: Vec<String>,
    /// Its web page, when it has one.
    pub website: Option<String>,
}

/// The licenses page's side of the host.
pub trait Libraries: Send + Sync {
    /// The libraries, sorted by name.
    fn libraries(&self) -> Vec<Library>;
}
