//! The host's side of the screens.

use std::sync::Arc;

use ehviewer_effects::port::Effects;
use tokio::runtime::Handle;

/// What the screen models need from the host. The host implements it over
/// its services; tests implement it over fakes.
pub trait Env: Send + Sync {
    /// The runtime every screen's work runs on.
    fn handle(&self) -> Handle;

    /// The platform effects the screens request.
    fn effects(&self) -> Arc<dyn Effects>;
}

impl<E: Env + ?Sized> Env for Arc<E> {
    fn handle(&self) -> Handle {
        (**self).handle()
    }

    fn effects(&self) -> Arc<dyn Effects> {
        (**self).effects()
    }
}

#[cfg(test)]
mod tests;
