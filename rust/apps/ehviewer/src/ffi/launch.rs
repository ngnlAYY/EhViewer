//! The start of the process's services and of the navigator over them.

use std::sync::Arc;

use ehviewer_reader::picture::Renderer;
use ehviewer_screen_rules::shell::intent::Intent;
use ehviewer_screens::navigator::{Navigator, SavedStack};
use tokio::runtime::Handle;

use crate::screens::{Facts, shell_config, start_navigator};
use crate::services::Services;

/// A started navigator and the runtime its work runs on.
pub struct Started {
    /// The services the navigator runs over.
    pub services: Arc<Services>,
    /// The navigator.
    pub navigator: Navigator,
    /// The services' runtime.
    pub handle: Handle,
}

/// The services of the running process, started with the Android platform
/// when no one started them.
#[cfg(target_os = "android")]
fn services() -> Result<Arc<Services>, String> {
    use crate::services::android::Android;
    use crate::services::process;

    process()
        .services(|| {
            let host = Android::installed()?;
            Services::start(&host)
        })
        .map(Arc::clone)
        .map_err(ToString::to_string)
}

/// A host without a platform has no services to start.
#[cfg(not(target_os = "android"))]
fn services() -> Result<Arc<Services>, String> {
    Err("the application's platform services exist on Android only".to_owned())
}

/// Starts the services and the navigator over them; the pixels of the
/// reader's still pages go to `renderer`.
pub(super) fn start(
    facts: Facts,
    restored: Option<SavedStack>,
    renderer: Arc<dyn Renderer>,
) -> Result<Started, String> {
    let services = services()?;
    services.loaders.render_with(renderer);
    begin(&services, facts, restored)
}

/// Starts the navigator over `services`: it takes the platform's answers, so
/// one navigator exists per process.
pub(super) fn begin(
    services: &Arc<Services>,
    facts: Facts,
    restored: Option<SavedStack>,
) -> Result<Started, String> {
    let config = shell_config(services, facts).map_err(|error| format!("{error:?}"))?;
    let (navigator, _setup) = start_navigator(services, config, restored, Intent::Main)
        .map_err(|error| format!("{error:?}"))?;
    Ok(Started {
        services: Arc::clone(services),
        navigator,
        handle: services.handle(),
    })
}

/// Hands the intents the activities delivered to the navigator, and the
/// shortcuts that waited for the download service to the service: the
/// services are up when the navigator exists.
#[cfg(target_os = "android")]
pub(super) fn receive(navigator: &mut Navigator) {
    if let Some(entries) = ehviewer_android::entry::entries() {
        for intent in entries.take_shell() {
            navigator.deliver(intent);
        }
    }
    ehviewer_android::entry::apply_shortcuts();
}

/// A host without activities receives no intents.
#[cfg(not(target_os = "android"))]
pub(super) fn receive(_navigator: &mut Navigator) {}
