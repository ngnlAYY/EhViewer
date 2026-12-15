//! The site's settings page.

use ehviewer_net::gallery::GallerySite;

use crate::data::Data;
use crate::error::Error;

impl Data {
    /// Reads the settings page of `site` and stores the ten favorite category
    /// names it names.
    ///
    /// # Errors
    /// The engine's errors, and [`Error::FavoriteCategories`] when the page
    /// does not name ten categories; the stored names are kept then.
    pub async fn user_config(&self, site: GallerySite) -> Result<(), Error> {
        let categories = self.engine.user_config(site).await?;
        self.settings().remember_category_names(&categories.names)
    }
}
