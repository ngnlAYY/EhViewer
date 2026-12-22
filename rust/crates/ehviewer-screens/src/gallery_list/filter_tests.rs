use ehviewer_domain::destination::Destination;

use super::step_tests::loaded;
use super::{AdvancedFlag, Dialog, PageRangeError, query};
use crate::search_bar::Searching as _;
use crate::testing::{Host, settle};

#[tokio::test(start_paused = true)]
async fn the_filter_starts_with_every_category_and_no_options() {
    let host = Host::new();
    let list = loaded(&host, &Destination::HomePage, 0..2, None).await;
    let filter = list.filter();
    assert_eq!(filter.categories.len(), 10);
    assert!(filter.categories.iter().all(|chip| chip.selected));
    assert_eq!(
        (
            filter.language,
            filter.rating_index,
            filter.page_from,
            filter.page_to
        ),
        (-1, 0, 0, 0)
    );
    assert_eq!(filter.flags, [] as [_; 0]);
    assert_eq!(list.view().filter, filter);
}

#[tokio::test(start_paused = true)]
async fn a_category_chip_flips_and_the_selected_ones_come_first() {
    let host = Host::new();
    let mut list = loaded(&host, &Destination::HomePage, 0..2, None).await;
    list.toggle_category(0x2);
    list.toggle_category(0x1);
    list.toggle_category(0x1000);

    let chips = list.filter().categories;
    assert_eq!(chips.iter().filter(|chip| !chip.selected).count(), 2);
    assert!(chips[..8].iter().all(|chip| chip.selected));
    assert_eq!(
        chips[8..]
            .iter()
            .map(|chip| chip.category)
            .collect::<Vec<_>>(),
        [0x2, 0x1]
    );
    assert_eq!(host.lists.search_options_now().category, 0x3ff & !0x3);
    list.toggle_category(0x2);
    assert_eq!(host.lists.search_options_now().category, 0x3ff & !0x1);
}

#[tokio::test(start_paused = true)]
async fn the_language_the_rating_and_the_switches_are_stored() {
    let host = Host::new();
    let mut list = loaded(&host, &Destination::HomePage, 0..2, None).await;
    list.set_language(3);
    list.set_language(14);
    list.set_language(-2);
    list.set_rating_index(2);
    list.toggle_advanced(AdvancedFlag::OnlyWithTorrents);
    list.toggle_advanced(AdvancedFlag::DisableTagFilter);
    list.toggle_advanced(AdvancedFlag::ShowExpunged);
    list.toggle_advanced(AdvancedFlag::ShowExpunged);

    let filter = list.filter();
    assert_eq!(filter.language, 3);
    assert_eq!(filter.rating_index, 2);
    assert_eq!(
        filter.flags,
        [
            AdvancedFlag::OnlyWithTorrents,
            AdvancedFlag::DisableTagFilter
        ]
    );
    let stored = host.lists.search_options_now();
    assert_eq!(
        (
            stored.language,
            stored.advanced.minimum_rating,
            stored.advanced.flags
        ),
        (3, 3, 0x12)
    );
    list.set_language(-1);
    list.set_rating_index(0);
    assert_eq!(list.filter().rating_index, 0);
    assert_eq!(host.lists.search_options_now().language, -1);
}

#[tokio::test(start_paused = true)]
async fn the_page_range_dialog_checks_the_range_before_it_stores_it() {
    let host = Host::new();
    let mut list = loaded(&host, &Destination::HomePage, 0..2, None).await;
    list.edit_page_range(1, 2);
    list.submit_page_range();
    assert_eq!(list.view().dialog, None);

    list.open_page_range();
    assert_eq!(
        list.view().dialog,
        Some(Dialog::PageRange {
            from: 0,
            to: 0,
            error: None
        })
    );
    list.edit_page_range(5, 6);
    assert_eq!(
        list.view().dialog,
        Some(Dialog::PageRange {
            from: 5,
            to: 6,
            error: Some(PageRangeError::MinimumTooLarge)
        })
    );
    list.submit_page_range();
    assert!(list.view().dialog.is_some());
    assert_eq!(host.lists.search_options_now().advanced.page_from, 0);

    list.edit_page_range(0, 5);
    assert_eq!(
        list.view().dialog,
        Some(Dialog::PageRange {
            from: 0,
            to: 5,
            error: Some(PageRangeError::MaximumTooSmall)
        })
    );
    list.edit_page_range(5000, 9000);
    assert_eq!(
        list.view().dialog,
        Some(Dialog::PageRange {
            from: 1000,
            to: 2000,
            error: None
        })
    );
    list.edit_page_range(20, 100);
    list.submit_page_range();
    assert_eq!(list.view().dialog, None);
    let stored = host.lists.search_options_now().advanced;
    assert_eq!((stored.page_from, stored.page_to), (20, 100));
    let filter = list.filter();
    assert_eq!((filter.page_from, filter.page_to), (20, 100));
}

#[tokio::test(start_paused = true)]
async fn a_search_starts_with_the_options_of_the_filter() {
    let host = Host::new();
    let mut list = loaded(&host, &Destination::HomePage, 0..2, None).await;
    list.toggle_category(0x2);
    list.set_language(1);
    list.toggle_advanced(AdvancedFlag::DisableLanguageFilter);
    host.lists.pages.expect();
    list.search_applied("cats");
    settle().await;
    let searched = host.lists.queries().pop().unwrap();
    assert_eq!(
        searched,
        query::search("cats", false, &host.lists.search_options_now())
    );
    assert_eq!(
        (
            searched.category,
            searched.language,
            searched.advanced_search
        ),
        (0x3ff & !0x2, 1, 4)
    );
}

#[tokio::test(start_paused = true)]
async fn the_bar_reads_the_options_again_when_it_expands() {
    let host = Host::new();
    let mut list = loaded(&host, &Destination::HomePage, 0..2, None).await;
    host.lists.options.lock().unwrap().language = 5;
    assert_eq!(list.filter().language, -1);
    list.set_search_expanded(true);
    assert_eq!(list.filter().language, 5);
}
