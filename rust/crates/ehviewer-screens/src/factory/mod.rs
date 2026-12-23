//! The factory of the screen models.

use crate::downloads::DownloadsModel;
use crate::favorites::FavoritesModel;
use crate::gallery_comments::GalleryCommentsModel;
use crate::gallery_detail::GalleryDetailModel;
use crate::gallery_list::GalleryListModel;
use crate::history::HistoryModel;
use crate::image_search::ImageSearchModel;
use crate::navigator::{Context, Factory, Model, Saved, Target};
use crate::progress::ProgressModel;
use crate::reader::ReaderModel;
use crate::settings::{
    AboutModel, AdvancedModel, DownloadModel, EhModel, FilterModel, LicensesModel, PrivacyModel,
    SettingsModel, SitePage, SitePageModel,
};
use crate::sign_in::SignInModel;
use crate::web_view_sign_in::WebViewSignInModel;

/// Builds the model of every destination.
#[derive(Clone, Copy, Debug, Default)]
pub struct Screens;

impl Factory for Screens {
    fn create(
        &self,
        context: Context,
        destination: &Target,
        saved: Option<&Saved>,
    ) -> Box<dyn Model> {
        match destination {
            Target::SignIn => Box::new(SignInModel::new(&context, saved)),
            Target::WebViewSignIn => Box::new(WebViewSignInModel::new(&context)),
            Target::HomePage
            | Target::Subscription
            | Target::Whatshot
            | Target::Toplist
            | Target::GalleryList(_) => {
                Box::new(GalleryListModel::new(&context, destination, saved))
            }
            Target::ImageSearch => Box::new(ImageSearchModel::new(&context, saved)),
            Target::GalleryDetail { gid, token, page } => {
                let model = GalleryDetailModel::new(&context, *gid, token, saved).at_page(*page);
                let listed = context.env.details().listed(*gid);
                Box::new(match listed.filter(|gallery| gallery.token == *token) {
                    Some(gallery) => model.listed(gallery),
                    None => model,
                })
            }
            Target::GalleryComments { gid } => {
                Box::new(GalleryCommentsModel::new(&context, *gid, saved))
            }
            Target::Progress {
                gid,
                page_token,
                page_index,
            } => Box::new(ProgressModel::new(
                &context,
                *gid,
                page_token,
                *page_index,
                saved,
            )),
            Target::Reader { .. } | Target::ReaderArchive { .. } => {
                Box::new(ReaderModel::new(&context, destination, saved))
            }
            Target::Downloads => Box::new(DownloadsModel::new(&context, saved)),
            Target::Favourites => Box::new(FavoritesModel::new(&context, saved)),
            Target::History => Box::new(HistoryModel::new(&context, saved)),
            Target::Settings => Box::new(SettingsModel::new(&context)),
            Target::EhSettings => Box::new(EhModel::new(&context)),
            Target::DownloadSettings => Box::new(DownloadModel::new(&context)),
            Target::PrivacySettings => Box::new(PrivacyModel::new(&context)),
            Target::AdvancedSettings => Box::new(AdvancedModel::new(&context)),
            Target::AboutSettings => Box::new(AboutModel::new(&context)),
            Target::Filter => Box::new(FilterModel::new(&context)),
            Target::MyTags => Box::new(SitePageModel::new(&context, SitePage::MyTags)),
            Target::UserConfig => Box::new(SitePageModel::new(&context, SitePage::UserConfig)),
            Target::Licenses => Box::new(LicensesModel::new(&context)),
        }
    }
}

#[cfg(test)]
mod tests;
