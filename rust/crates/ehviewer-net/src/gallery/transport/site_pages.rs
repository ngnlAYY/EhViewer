//! The pages of the site that the application shows in a `WebView`.

use crate::gallery::GallerySite;

impl GallerySite {
    /// The site's own configuration page.
    #[must_use]
    pub fn user_config_url(self) -> String {
        format!("https://{}/uconfig.php", self.host())
    }

    /// The page of the account's tag subscriptions.
    #[must_use]
    pub fn my_tags_url(self) -> String {
        format!("https://{}/mytags", self.host())
    }
}

#[cfg(test)]
mod tests {
    use crate::gallery::GallerySite;

    #[test]
    fn each_site_has_its_own_pages() {
        assert_eq!(
            GallerySite::Public.user_config_url(),
            "https://e-hentai.org/uconfig.php"
        );
        assert_eq!(
            GallerySite::ExHentai.user_config_url(),
            "https://exhentai.org/uconfig.php"
        );
        assert_eq!(
            GallerySite::Public.my_tags_url(),
            "https://e-hentai.org/mytags"
        );
        assert_eq!(
            GallerySite::ExHentai.my_tags_url(),
            "https://exhentai.org/mytags"
        );
    }
}
