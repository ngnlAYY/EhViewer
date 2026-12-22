use std::sync::{Arc, Mutex};

use crate::services::testing::{closed_origin, desktop, start};
use crate::services::{Desktop, Host, Services};

/// A desktop platform whose effects are a recorder.
struct Effecting {
    desktop: Desktop,
    recorder: Mutex<Option<Arc<ehviewer_effects::recorder::Recorder>>>,
}

impl Host for Effecting {
    fn environment(&self) -> &crate::services::Environment {
        self.desktop.environment()
    }

    fn cookies(&self) -> Arc<dyn ehviewer_http::CookieJar> {
        self.desktop.cookies()
    }

    fn identity(&self) -> Arc<dyn crate::services::Identity> {
        self.desktop.identity()
    }

    fn zone(&self) -> Arc<dyn ehviewer_data::clock::Zone> {
        self.desktop.zone()
    }

    fn download_location(
        &self,
        target: &crate::services::Target,
    ) -> std::io::Result<Arc<dyn ehviewer_download::Location>> {
        self.desktop.download_location(target)
    }

    fn effects(
        &self,
        sink: ehviewer_effects::event::Sink,
    ) -> Arc<dyn ehviewer_effects::port::Effects> {
        let recorder = Arc::new(ehviewer_effects::recorder::Recorder::new(sink));
        *self.recorder.lock().unwrap() = Some(Arc::clone(&recorder));
        recorder
    }
}

#[test]
fn the_host_supplies_the_effects_and_their_answers_arrive_as_events() {
    use ehviewer_effects::event::Event;
    use ehviewer_effects::port::Outcome;
    use ehviewer_effects::request::{Permission, Request};

    let root = tempfile::tempdir().unwrap();
    let host = Effecting {
        desktop: desktop(root.path(), &closed_origin()),
        recorder: Mutex::new(None),
    };
    let services = Services::start(&host).unwrap();
    services.wait_for_background();
    let recorder = host.recorder.lock().unwrap().clone().unwrap();
    recorder.grant(Permission::Notifications);

    let Ok(Outcome::Started(ticket)) = services
        .effects
        .perform(Request::RequestPermission(Permission::Notifications))
    else {
        panic!("the permission request waits for an answer");
    };
    let mut events = services.take_events().expect("the events of the services");
    assert_eq!(
        events.try_recv(),
        Some(Event::PermissionAnswered {
            ticket,
            granted: true
        })
    );
    assert!(services.take_events().is_none());
    assert_eq!(
        recorder.requests(),
        vec![Request::RequestPermission(Permission::Notifications)]
    );
}

#[test]
fn a_host_without_effects_answers_every_request_with_unsupported() {
    use ehviewer_effects::port::Error as EffectError;
    use ehviewer_effects::request::Request;

    let root = tempfile::tempdir().unwrap();
    let services = start(root.path()).unwrap();
    assert_eq!(
        services.effects.perform(Request::OpenUrl(String::new())),
        Err(EffectError::Unsupported)
    );
    assert_eq!(
        services.effects.perform(Request::PickDirectory),
        Err(EffectError::Unsupported)
    );
}

/// A desktop platform with a `WebView` for the sign-in page.
struct Paged {
    desktop: Desktop,
}

struct Pages;

impl ehviewer_screens::env::WebPages for Pages {
    fn open(&self, _events: ehviewer_screens::env::Sink) -> Option<ehviewer_screens::env::WebPage> {
        None
    }
}

impl Host for Paged {
    fn environment(&self) -> &crate::services::Environment {
        self.desktop.environment()
    }

    fn cookies(&self) -> Arc<dyn ehviewer_http::CookieJar> {
        self.desktop.cookies()
    }

    fn identity(&self) -> Arc<dyn crate::services::Identity> {
        self.desktop.identity()
    }

    fn zone(&self) -> Arc<dyn ehviewer_data::clock::Zone> {
        self.desktop.zone()
    }

    fn download_location(
        &self,
        target: &crate::services::Target,
    ) -> std::io::Result<Arc<dyn ehviewer_download::Location>> {
        self.desktop.download_location(target)
    }

    fn web_pages(&self) -> Option<Arc<dyn ehviewer_screens::env::WebPages>> {
        Some(Arc::new(Pages))
    }
}

#[test]
fn the_host_supplies_the_sign_in_page() {
    let root = tempfile::tempdir().unwrap();
    let plain = start(root.path()).unwrap();
    assert!(plain.web_pages.is_none());

    let other = tempfile::tempdir().unwrap();
    let services = Services::start(&Paged {
        desktop: desktop(other.path(), &closed_origin()),
    })
    .unwrap();
    assert!(services.web_pages.is_some());
}

#[test]
fn a_host_without_effects_refuses_every_request() {
    use ehviewer_effects::port::Error as EffectError;
    use ehviewer_effects::request::Request;

    let (sink, _events) = ehviewer_effects::event::channel();
    let plain = Paged {
        desktop: desktop(tempfile::tempdir().unwrap().path(), &closed_origin()),
    };
    assert_eq!(
        plain.effects(sink).perform(Request::PickImage),
        Err(EffectError::Unsupported)
    );
}
