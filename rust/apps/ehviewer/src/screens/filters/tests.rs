use std::sync::Arc;

use ehviewer_screen_rules::filter::Mode;
use ehviewer_screens::env::{Env, Filters};
use tokio::runtime::Runtime;

use super::Stored;
use crate::services::testing::{Reply, Server, routes};
use crate::services::{Desktop, Services};

fn services(runtime: &Runtime, root: &std::path::Path) -> (Arc<Services>, Server) {
    let server = runtime.block_on(Server::start(|_| Reply::status(404, "")));
    let services =
        Services::start(&Desktop::new(root).with_routes(routes(&server.origin()))).unwrap();
    services.wait_for_background();
    (Arc::new(services), server)
}

#[test]
fn the_filters_are_added_listed_flipped_and_deleted() {
    let runtime = Runtime::new().unwrap();
    let root = tempfile::tempdir().unwrap();
    let (services, _server) = services(&runtime, root.path());
    let filters = Stored {
        data: Arc::clone(&services.data),
    };

    assert_eq!(runtime.block_on(filters.load()).unwrap(), [] as [_; 0]);
    let modes = [
        Mode::Title,
        Mode::Uploader,
        Mode::Tag,
        Mode::TagNamespace,
        Mode::Commenter,
        Mode::Comment,
    ];
    let mut ids = Vec::new();
    for mode in modes {
        let id = runtime
            .block_on(filters.add(mode, "text".to_owned()))
            .unwrap();
        ids.push(id.expect("a new filter has an id"));
    }
    assert_eq!(
        runtime
            .block_on(filters.add(Mode::Tag, "text".to_owned()))
            .unwrap(),
        None
    );
    let listed = runtime.block_on(filters.load()).unwrap();
    assert_eq!(
        listed.iter().map(|filter| filter.mode).collect::<Vec<_>>(),
        modes
    );
    assert!(
        listed
            .iter()
            .all(|filter| filter.enable && filter.text == "text")
    );
    assert_eq!(
        listed.iter().map(|filter| filter.id).collect::<Vec<_>>(),
        ids
    );

    assert!(!runtime.block_on(filters.toggle(ids[0])).unwrap());
    assert!(runtime.block_on(filters.toggle(ids[0])).unwrap());
    runtime.block_on(filters.delete(ids[0])).unwrap();
    assert_eq!(runtime.block_on(filters.load()).unwrap().len(), 5);
    assert!(runtime.block_on(filters.toggle(ids[0])).is_err());
    assert!(runtime.block_on(filters.delete(ids[0])).is_err());

    let env: Arc<dyn Env> = services;
    assert_eq!(runtime.block_on(env.filters().load()).unwrap().len(), 5);
}

#[test]
fn a_comment_filter_that_does_not_compile_is_not_stored() {
    let runtime = Runtime::new().unwrap();
    let root = tempfile::tempdir().unwrap();
    let (services, _server) = services(&runtime, root.path());
    let filters = Stored {
        data: Arc::clone(&services.data),
    };

    assert!(
        runtime
            .block_on(filters.add(Mode::Comment, "(".to_owned()))
            .is_err()
    );
    assert_eq!(runtime.block_on(filters.load()).unwrap(), [] as [_; 0]);
    // Only comment filters are expressions.
    runtime
        .block_on(filters.add(Mode::Commenter, "(".to_owned()))
        .unwrap()
        .expect("a new filter has an id");
}
