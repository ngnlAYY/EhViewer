//! The search filter: the categories, language and advanced options a new
//! search starts with. They are stored as they change.

use ehviewer_domain::catalog_state::{
    maximum_pages, minimum_pages, page_range_error, rating_index, rating_value, toggle,
};
use ehviewer_domain::gallery_enrichment::LANGUAGE_COUNT;
use ehviewer_domain::gallery_rules::{
    CATEGORY_ARTIST_CG, CATEGORY_ASIAN_PORN, CATEGORY_COSPLAY, CATEGORY_DOUJINSHI,
    CATEGORY_GAME_CG, CATEGORY_IMAGE_SET, CATEGORY_MANGA, CATEGORY_MISC, CATEGORY_NON_H,
    CATEGORY_WESTERN,
};

use super::GalleryListModel;
use super::view::{AdvancedFlag, CategoryChip, Dialog, SearchFilter};

/// The categories, in the order the site lists them.
const CATEGORIES: [i32; 10] = [
    CATEGORY_DOUJINSHI,
    CATEGORY_MANGA,
    CATEGORY_ARTIST_CG,
    CATEGORY_GAME_CG,
    CATEGORY_WESTERN,
    CATEGORY_NON_H,
    CATEGORY_IMAGE_SET,
    CATEGORY_COSPLAY,
    CATEGORY_ASIAN_PORN,
    CATEGORY_MISC,
];

impl GalleryListModel {
    /// What the search filter shows.
    #[must_use]
    pub fn filter(&self) -> SearchFilter {
        let options = &self.search.options;
        let mut categories: Vec<CategoryChip> = CATEGORIES
            .iter()
            .map(|&category| CategoryChip {
                category,
                selected: options.category & category != 0,
            })
            .collect();
        // The selected categories come first; the order within each group stays.
        categories.sort_by_key(|chip| !chip.selected);
        SearchFilter {
            categories,
            language: options.language,
            rating_index: rating_index(options.advanced.minimum_rating),
            page_from: options.advanced.page_from,
            page_to: options.advanced.page_to,
            flags: AdvancedFlag::ALL
                .into_iter()
                .filter(|flag| options.advanced.flags & flag.bit() != 0)
                .collect(),
        }
    }

    /// A category chip was tapped.
    pub fn toggle_category(&mut self, category: i32) {
        if CATEGORIES.contains(&category) {
            self.search.options.category = toggle(self.search.options.category, category);
            self.options_changed();
        }
    }

    /// A language was picked: an index of the language table, -1 for any.
    pub fn set_language(&mut self, language: i32) {
        let known =
            usize::try_from(language).map_or(language == -1, |index| index < LANGUAGE_COUNT);
        if known {
            self.search.options.language = language;
            self.options_changed();
        }
    }

    /// A minimum rating was picked, by its index in the rating picker.
    pub fn set_rating_index(&mut self, index: i32) {
        self.search.options.advanced.minimum_rating = rating_value(index);
        self.options_changed();
    }

    /// An advanced option switch was tapped.
    pub fn toggle_advanced(&mut self, flag: AdvancedFlag) {
        let advanced = &mut self.search.options.advanced;
        advanced.flags = toggle(advanced.flags, flag.bit());
        self.options_changed();
    }

    /// The page range chip was tapped: asks for the range.
    pub fn open_page_range(&mut self) {
        let advanced = self.search.options.advanced;
        self.dialog = Some(Dialog::PageRange {
            from: advanced.page_from,
            to: advanced.page_to,
            error: page_range_error(advanced.page_from, advanced.page_to),
        });
        self.changes.bump();
    }

    /// The page range dialog's numbers changed; they are held to the limits
    /// and checked.
    pub fn edit_page_range(&mut self, from: i32, to: i32) {
        if let Some(Dialog::PageRange {
            from: shown,
            to: shown_to,
            error,
        }) = &mut self.dialog
        {
            *shown = minimum_pages(from);
            *shown_to = maximum_pages(to);
            *error = page_range_error(*shown, *shown_to);
            self.changes.bump();
        }
    }

    /// The page range dialog was confirmed. A range that cannot be used keeps
    /// the dialog open with its reason.
    pub fn submit_page_range(&mut self) {
        if let Some(Dialog::PageRange {
            from,
            to,
            error: None,
        }) = self.dialog.clone()
        {
            self.dialog = None;
            let advanced = &mut self.search.options.advanced;
            advanced.page_from = from;
            advanced.page_to = to;
            self.options_changed();
        }
    }

    fn options_changed(&mut self) {
        self.lists.set_search_options(self.search.options);
        self.changes.bump();
    }
}
