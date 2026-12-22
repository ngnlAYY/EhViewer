use super::{Effect, Load, update};

use Effect::{GoToPage, IndexAfter, IndexBefore, LoadLinkedPage, LoadNumberedPage};

const REFRESH: Load = Load::Refresh { keyed: false };
const KEYED_REFRESH: Load = Load::Refresh { keyed: true };

#[test]
fn a_toplist_goes_to_the_page_its_key_numbers() {
    for load in [KEYED_REFRESH, Load::Prepend, Load::Append] {
        assert_eq!(
            update(load, true),
            vec![GoToPage, LoadNumberedPage],
            "{load:?}"
        );
    }
}

#[test]
fn a_toplists_first_load_stays_on_the_querys_page() {
    assert_eq!(update(REFRESH, true), vec![LoadNumberedPage]);
}

#[test]
fn a_linked_list_moves_before_or_after_the_key() {
    assert_eq!(
        update(Load::Prepend, false),
        vec![IndexBefore, LoadLinkedPage]
    );
    assert_eq!(
        update(Load::Append, false),
        vec![IndexAfter, LoadLinkedPage]
    );
    // A reload with a key starts before it, as a load before it does.
    assert_eq!(
        update(KEYED_REFRESH, false),
        vec![IndexBefore, LoadLinkedPage]
    );
}

#[test]
fn a_linked_lists_first_load_loads_the_query_as_it_is() {
    assert_eq!(update(REFRESH, false), vec![LoadLinkedPage]);
}
