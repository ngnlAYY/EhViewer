use std::sync::Arc;

use crate::services::testing::{TestHost, closed_origin, desktop, start};
use crate::services::{Host, Services};

#[test]
fn the_host_supplies_the_effects_and_their_answers_arrive_as_events() {
    use ehviewer_effects::event::Event;
    use ehviewer_effects::port::Outcome;
    use ehviewer_effects::request::{Permission, Request};

    let root = tempfile::tempdir().unwrap();
    let host = TestHost {
        record_effects: true,
        ..TestHost::new(desktop(root.path(), &closed_origin()))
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

/// A sign-in page that never opens.
struct Pages;

impl ehviewer_screens::env::WebPages for Pages {
    fn open(&self, _events: ehviewer_screens::env::Sink) -> Option<ehviewer_screens::env::WebPage> {
        None
    }
}

#[test]
fn the_host_supplies_the_sign_in_page() {
    let root = tempfile::tempdir().unwrap();
    let plain = start(root.path()).unwrap();
    assert!(plain.web_pages.is_none());

    let other = tempfile::tempdir().unwrap();
    let services = Services::start(&TestHost {
        web_pages: Some(Arc::new(Pages)),
        ..TestHost::new(desktop(other.path(), &closed_origin()))
    })
    .unwrap();
    assert!(services.web_pages.is_some());
}

#[test]
fn a_host_without_effects_refuses_every_request() {
    use ehviewer_effects::port::Error as EffectError;
    use ehviewer_effects::request::Request;

    let (sink, _events) = ehviewer_effects::event::channel();
    let plain = desktop(tempfile::tempdir().unwrap().path(), &closed_origin());
    assert_eq!(
        plain.effects(sink).perform(Request::PickImage),
        Err(EffectError::Unsupported)
    );
}
