use std::sync::Arc;

use ehviewer_domain::catalog_state::Navigation;
use ehviewer_domain::contracts::GalleryItemSummary;
use ehviewer_domain::favorite_batch::{Action, Plan};
use ehviewer_preferences::preferences::Value;
use ehviewer_screens::env::{CloudQuery, Env, LOCAL_PAGE_SIZE};
use tokio::runtime::Runtime;

use crate::services::testing::{Reply, Server, closed_origin, routes};
use crate::services::{Desktop, Services};

const FAVORITES: &str =
    include_str!("../../../../../crates/ehviewer-net/test_data/gallery_favorites.html");
const LIST: &str = include_str!("../../../../../crates/ehviewer-net/test_data/gallery_list.html");

struct Rig {
    runtime: Runtime,
    services: Arc<Services>,
    server: Server,
    _root: tempfile::TempDir,
}

fn rig_over(origin: impl FnOnce(&Runtime) -> Server) -> Rig {
    let runtime = Runtime::new().unwrap();
    let server = origin(&runtime);
    let root = tempfile::tempdir().unwrap();
    let services =
        Services::start(&Desktop::new(root.path()).with_routes(routes(&server.origin()))).unwrap();
    services.wait_for_background();
    Rig {
        runtime,
        services: Arc::new(services),
        server,
        _root: root,
    }
}

fn rig() -> Rig {
    rig_over(|runtime| {
        runtime.block_on(Server::start(|request| {
            let target = request.target.as_str();
            if target.starts_with("/favorites.php") {
                Reply::ok(FAVORITES.replace("ir irr", "ir"))
            } else {
                Reply::status(404, "")
            }
        }))
    })
}

fn galleries() -> Vec<GalleryItemSummary> {
    ehviewer_net::gallery::list::parse(LIST).unwrap().items
}

fn query(category: i32, keyword: Option<&str>) -> CloudQuery {
    CloudQuery {
        category,
        keyword: keyword.map(str::to_owned),
        navigation: Navigation::default(),
    }
}

#[test]
fn the_remembered_category_starts_on_the_local_favorites_and_is_stored() {
    let rig = rig();
    let favorites = rig.services.favorites();
    assert_eq!(favorites.recent_category(), -2);
    favorites.set_recent_category(4);
    assert_eq!(favorites.recent_category(), 4);
    assert_eq!(
        rig.services
            .settings
            .with(Clone::clone)
            .unwrap()
            .get("recent_fav_cat"),
        Some(&Value::Integer(4))
    );
    rig.services
        .settings
        .change(|preferences| preferences.set("recent_fav_cat".to_owned(), Value::Boolean(true)))
        .unwrap();
    assert_eq!(favorites.recent_category(), -2);
}

#[test]
fn a_guest_is_not_signed_in_until_the_setting_says_so() {
    let rig = rig();
    let favorites = rig.services.favorites();
    assert!(!favorites.signed_in());
    rig.services
        .settings
        .change(|preferences| preferences.set("has_signed_in".to_owned(), Value::Boolean(true)))
        .unwrap();
    assert!(favorites.signed_in());
    rig.services
        .settings
        .change(|preferences| preferences.set("has_signed_in".to_owned(), Value::Integer(1)))
        .unwrap();
    assert!(!favorites.signed_in());
}

#[test]
fn a_cloud_page_lists_galleries_and_its_categories_are_remembered_on_request() {
    let rig = rig();
    let favorites = rig.services.favorites();
    assert_eq!(favorites.cloud_count(), 0);
    assert_eq!(favorites.names()[0], "Favorites 0");
    let page = rig
        .runtime
        .block_on(favorites.cloud(query(-1, Some("word"))))
        .unwrap();
    assert_ne!(page.page.items, [] as [_; 0]);
    assert!(
        rig.server
            .targets()
            .iter()
            .any(|target| target.starts_with("/favorites.php") && target.contains("word"))
    );
    assert_eq!(favorites.cloud_count(), 0);
    favorites.remember(&page);
    assert_eq!(favorites.names(), page.categories);
    assert_eq!(favorites.counts(), page.counts);
    assert_eq!(favorites.cloud_count(), page.counts.iter().sum::<i32>());

    let mut short = page;
    short.categories.pop();
    favorites.remember(&short);
    assert_eq!(favorites.counts().len(), 10);
}

#[test]
fn an_unreachable_site_is_a_failure() {
    let root = tempfile::tempdir().unwrap();
    let services =
        Services::start(&Desktop::new(root.path()).with_routes(routes(&closed_origin()))).unwrap();
    services.wait_for_background();
    let services = Arc::new(services);
    let loaded = services
        .handle()
        .block_on(services.favorites().cloud(query(2, None)));
    assert_ne!(loaded.unwrap_err().message(), "");
}

#[test]
fn local_favorites_page_search_and_shuffle() {
    let rig = rig();
    let favorites = rig.services.favorites();
    assert_eq!(favorites.local_count(), 0);
    assert!(favorites.random_local().is_none());
    let listed = galleries();
    rig.services.data.add_local_favorites(&listed).unwrap();
    assert_eq!(favorites.local_count(), listed.len());
    let page = rig
        .runtime
        .block_on(favorites.local(None, 0, LOCAL_PAGE_SIZE))
        .unwrap();
    assert_eq!(page.galleries.len(), listed.len().min(20));
    assert!(favorites.random_local().is_some());
    let word = listed[0]
        .title
        .split_whitespace()
        .max_by_key(|word| word.len())
        .unwrap();
    let found = rig
        .runtime
        .block_on(favorites.local(Some(word.to_owned()), 0, LOCAL_PAGE_SIZE))
        .unwrap();
    assert_ne!(found.galleries, [] as [_; 0]);
    let broken = rig
        .runtime
        .block_on(favorites.local(Some("\"".to_owned()), 0, LOCAL_PAGE_SIZE));
    assert!(broken.is_err());
}

#[test]
fn a_batch_changes_the_local_favorites_and_asks_the_site_for_the_cloud_ones() {
    let rig = rig();
    let favorites = rig.services.favorites();
    let listed = galleries();
    let save = Plan {
        action: Action::SaveLocal,
        refresh: true,
    };
    rig.runtime
        .block_on(favorites.run_batch(save, listed.clone(), 1, Some(-2)))
        .unwrap();
    assert_eq!(favorites.local_count(), listed.len());
    let delete = Plan {
        action: Action::DeleteLocal,
        refresh: true,
    };
    rig.runtime
        .block_on(favorites.run_batch(delete, listed.clone(), -2, None))
        .unwrap();
    assert_eq!(favorites.local_count(), 0);

    let remove = Plan {
        action: Action::DeleteCloud,
        refresh: true,
    };
    rig.runtime
        .block_on(favorites.run_batch(remove, listed.clone(), 1, None))
        .unwrap();
    assert!(
        rig.server
            .targets()
            .iter()
            .any(|target| target.starts_with("/favorites.php"))
    );
    let invalid = Plan {
        action: Action::MoveCloud,
        refresh: true,
    };
    let refused = rig
        .runtime
        .block_on(favorites.run_batch(invalid, listed, 1, None));
    assert!(refused.is_err());
}
