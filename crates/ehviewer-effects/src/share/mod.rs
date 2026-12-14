//! What a share sends to the chooser.

use crate::mime;
use crate::request::Uri;

/// The title of the chooser.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ChooserTitle {
    /// "Share".
    Share,
    /// "Share image".
    ShareImage,
}

impl ChooserTitle {
    /// The name of the application string resource that holds the title.
    #[must_use]
    pub const fn resource(self) -> &'static str {
        match self {
            Self::Share => "share",
            Self::ShareImage => "share_image",
        }
    }
}

/// A `send` intent: what the chooser offers to other applications.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SendIntent {
    /// The MIME type of the content.
    pub mime_type: String,
    /// The text sent, if any.
    pub text: Option<String>,
    /// The image sent, if any; it is both the data and the stream, and the
    /// receiver may read it.
    pub image: Option<Uri>,
    /// The chooser's title.
    pub title: ChooserTitle,
}

impl SendIntent {
    /// A plain text.
    #[must_use]
    pub fn text(text: &str) -> Self {
        Self {
            mime_type: "text/plain".to_owned(),
            text: Some(text.to_owned()),
            image: None,
            title: ChooserTitle::Share,
        }
    }

    /// An image by its address, typed by the extension of its path, with the
    /// gallery's address as the text when there is one.
    #[must_use]
    pub fn image(image: &Uri, gallery_url: Option<&str>) -> Self {
        Self {
            mime_type: mime::image_type(image.as_str()).to_owned(),
            text: gallery_url.map(str::to_owned),
            image: Some(image.clone()),
            title: ChooserTitle::ShareImage,
        }
    }
}

#[cfg(test)]
mod tests;
