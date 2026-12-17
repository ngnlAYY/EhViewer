use std::sync::Arc;

use ehviewer_http::{Config, MemoryJar};

use super::*;

#[test]
fn clones_share_the_transport_and_the_cookie_jar() {
    let jar: Arc<dyn CookieJar> = Arc::new(MemoryJar::new());
    let engine = Engine::new(Config::new("141.0.1"), Arc::clone(&jar)).unwrap();
    let clone = engine.clone();
    assert!(Arc::ptr_eq(engine.jar(), &jar));
    assert!(Arc::ptr_eq(clone.jar(), &jar));
    assert!(std::ptr::eq(engine.transport(), clone.transport()));
    clone.follow_desktop_site(Arc::new(|| false));
}

#[test]
fn a_transport_that_cannot_be_built_is_an_error() {
    let mut config = Config::new("141.0.1");
    config.extra_roots.push(b"not a certificate".to_vec());
    assert!(Engine::new(config, Arc::new(MemoryJar::new())).is_err());
}
