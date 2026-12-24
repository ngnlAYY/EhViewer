//! The platform side of the services.

use std::io;
use std::pin::Pin;
use std::sync::Arc;

use ehviewer_data::clock::Zone;
use ehviewer_download::service::Command;
use ehviewer_download::{Location, Manager};
use ehviewer_effects::event::Sink;
use ehviewer_effects::port::{Effects, Unsupported};
use ehviewer_http::{CookieJar, ProxySource, TrustStore};
use ehviewer_reader::decode::PlatformDecoder;
use ehviewer_screens::env::WebPages;
use ehviewer_updater::Endpoint;
use tokio::runtime::Handle;

use super::daily::{DailyScheduler, EventNotices};
use super::location::{FileLocations, Locations, Target};
use super::session::Identity;
use super::system_log::SystemLog;
use super::{Environment, Error, update};

/// Runs a command that starts downloads through the platform, which keeps the
/// process alive for them, and answers with its outcome.
pub type Starter = Arc<
    dyn Fn(Command) -> Pin<Box<dyn Future<Output = Result<(), ehviewer_download::Error>> + Send>>
        + Send
        + Sync,
>;

/// The platform side of the services: where files live, which cookie store the
/// transport uses, how a download location is reached and which time zone the
/// device is in.
pub trait Host {
    /// The directories and device facts.
    fn environment(&self) -> &Environment;

    /// The cookie store of the transport; every call returns the same store.
    fn cookies(&self) -> Arc<dyn CookieJar>;

    /// The proxy of the transport's connections; a host without a system
    /// proxy setting names none.
    fn proxy(&self) -> Option<Arc<dyn ProxySource>> {
        None
    }

    /// The trust store whose system roots every server chain must reach, or
    /// `None` where the platform verifier alone decides. Every host answers:
    /// there is no default.
    fn trust_store(&self) -> Option<Arc<dyn TrustStore>>;

    /// The account the cookie store holds.
    fn identity(&self) -> Arc<dyn Identity>;

    /// The time zone of the device.
    fn zone(&self) -> Arc<dyn Zone>;

    /// The download directories of `target`, as [`Locations::reach`] reaches
    /// them.
    ///
    /// # Errors
    /// Any failure to reach or create the location.
    fn download_location(&self, target: &Target) -> io::Result<Arc<dyn Location>> {
        self.locations().reach(target)
    }

    /// The server that publishes the application's releases; the
    /// repository's GitHub API unless a host says otherwise.
    fn update_endpoint(&self) -> Endpoint {
        update::endpoint()
    }

    /// The decoder of the formats only the platform reads, when the device
    /// has one.
    fn platform_decoder(&self) -> Option<Arc<dyn PlatformDecoder>> {
        None
    }

    /// Connects the platform to the download manager, such as the foreground
    /// service that keeps downloads alive; `handle` runs its tasks. Returns how
    /// downloads are started on a host that has such a service; a host without
    /// one starts them on the manager.
    ///
    /// # Errors
    /// [`Error::PlatformCall`] when the platform refuses.
    fn attach_downloads(
        &self,
        _downloads: &Arc<Manager>,
        _handle: &Handle,
    ) -> Result<Option<Starter>, Error> {
        Ok(None)
    }

    /// The platform's scheduler of the daily event check, when it has one.
    fn daily_scheduler(&self) -> Option<Arc<dyn DailyScheduler>> {
        None
    }

    /// The platform's notification of an event pane, found by the daily check
    /// at the start or on a detail page; a host without notifications drops
    /// the pane.
    fn event_notices(&self) -> Option<Arc<dyn EventNotices>> {
        None
    }

    /// The platform's `WebView` of the site's sign-in page, when it has one.
    fn web_pages(&self) -> Option<Arc<dyn WebPages>> {
        None
    }

    /// How the platform grants a download location; plain directories unless
    /// a host says otherwise.
    fn locations(&self) -> Arc<dyn Locations> {
        Arc::new(FileLocations)
    }

    /// The platform's log of the whole device, which the log dump of the
    /// settings includes; none where there is no such log.
    fn system_log(&self) -> Option<Arc<dyn SystemLog>> {
        None
    }

    /// The platform effects the screens request; the answers that come later are
    /// sent to `sink`. A host without them answers every request with
    /// `Unsupported`.
    fn effects(&self, sink: Sink) -> Arc<dyn Effects> {
        drop(sink);
        Arc::new(Unsupported)
    }
}

#[cfg(test)]
mod tests;
