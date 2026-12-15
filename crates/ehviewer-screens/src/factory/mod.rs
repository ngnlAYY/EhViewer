//! The factory of the screen models.

use crate::gallery_list::GalleryListModel;
use crate::image_search::ImageSearchModel;
use crate::navigator::{Blank, Context, Factory, Model, Saved, Target};
use crate::sign_in::SignInModel;
use crate::web_view_sign_in::WebViewSignInModel;

/// Builds the model of each destination that has one; the others get a
/// [`Blank`].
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
            _ => Box::new(Blank),
        }
    }
}

#[cfg(test)]
mod tests;
