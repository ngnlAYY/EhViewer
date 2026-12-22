//! The list's title.

use ehviewer_domain::search::wrap_tag_keyword;
use ehviewer_screen_rules::gallery_list::{self as steps, Effect};

use super::GalleryListModel;
use super::query;
use super::view::{Mode, Title};

impl GalleryListModel {
    /// The title of a list in `mode` with `keyword`, `category` and
    /// `advanced_search`, as the domain picks it. With `app_name` the plain
    /// home list is titled with the application's name.
    pub(super) fn title_of(
        &self,
        mode: Mode,
        keyword: Option<&str>,
        category: i32,
        advanced_search: i32,
        app_name: bool,
    ) -> Title {
        let text = keyword.unwrap_or_default().to_owned();
        let title = steps::Title {
            mode,
            keyword: query::shape(keyword),
            category,
            advanced_search,
            app_name,
        };
        let effect = steps::update(&steps::Action::TitleShown(title))
            .unwrap_or_default()
            .pop();
        match effect {
            Some(Effect::TitleWhatsHot) => Title::WhatsHot,
            Some(Effect::TitleAllTime) => Title::AllTime,
            Some(Effect::TitlePastYear) => Title::PastYear,
            Some(Effect::TitlePastMonth) => Title::PastMonth,
            Some(Effect::TitleYesterday) => Title::Yesterday,
            Some(Effect::TitleTag) => {
                let translation = self.lists.translate_tag(&text);
                Title::Tag(wrap_tag_keyword(
                    &text,
                    translation
                        .as_ref()
                        .map(|(prefix, tag)| (prefix.as_str(), tag.as_str())),
                ))
            }
            Some(Effect::TitleUploader) => Title::Uploader(format!("uploader:\"{text}\"")),
            Some(Effect::TitleKeyword) => Title::Keyword(text),
            Some(Effect::TitleAppName) => Title::AppName,
            Some(Effect::TitleHomepage) => Title::Homepage,
            Some(Effect::TitleSubscription) => Title::Subscription,
            Some(Effect::TitleCategory) => Title::Category(category),
            _ => Title::None,
        }
    }
}
