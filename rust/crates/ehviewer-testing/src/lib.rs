//! What the tests of the workspace share: a loopback HTTP server, a fake gallery
//! site and scratch directories.
//!
//! [`Server::start`] takes a handler that turns each [`Recorded`] request into
//! a [`Reply`]. The server keeps the requests, so a test asks it what arrived
//! or waits until something did; it stops when it is dropped. [`site::Site`] is a
//! handler that plays the gallery site. [`until`] waits for an event, and
//! [`scratch`] is a directory that goes with the test's thread.

mod events;
mod reply;
mod request;
mod scratch;
mod server;
pub mod site;

pub use events::until;
pub use reply::{Chunk, Reply};
pub use request::Recorded;
pub use scratch::scratch;
pub use server::{Server, closed_origin};
