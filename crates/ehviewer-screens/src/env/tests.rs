use std::sync::Arc;

use ehviewer_effects::port::{Effects, Unsupported};
use tokio::runtime::Handle;

use super::Env;

struct Host;

impl Env for Host {
    fn handle(&self) -> Handle {
        Handle::current()
    }

    fn effects(&self) -> Arc<dyn Effects> {
        Arc::new(Unsupported)
    }
}

#[tokio::test]
async fn a_shared_host_is_a_host() {
    let shared: Arc<dyn Env> = Arc::new(Host);
    let again = Arc::new(shared);
    assert!(again.effects().clipboard_url().is_none());
    assert_eq!(again.handle().spawn(async { 3 }).await.unwrap(), 3);
}
