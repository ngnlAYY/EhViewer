use super::{ChooserTitle, SendIntent};
use crate::request::Uri;

#[test]
fn titles_name_their_string_resources() {
    assert_eq!(ChooserTitle::Share.resource(), "share");
    assert_eq!(ChooserTitle::ShareImage.resource(), "share_image");
}

#[test]
fn a_text_is_plain_text() {
    let intent = SendIntent::text("https://e-hentai.org/g/1/2/");
    assert_eq!(intent.mime_type, "text/plain");
    assert_eq!(intent.text.as_deref(), Some("https://e-hentai.org/g/1/2/"));
    assert_eq!(intent.image, None);
    assert_eq!(intent.title, ChooserTitle::Share);
}

#[test]
fn an_image_is_typed_by_its_path() {
    let image = Uri::new("content://a.fileprovider/cache/1-2.png");
    let intent = SendIntent::image(&image, None);
    assert_eq!(intent.mime_type, "image/png");
    assert_eq!(intent.text, None);
    assert_eq!(intent.image, Some(image));
    assert_eq!(intent.title, ChooserTitle::ShareImage);
}

#[test]
fn an_image_carries_its_gallery_address() {
    let image = Uri::new("content://a.fileprovider/cache/1-2");
    let intent = SendIntent::image(&image, Some("https://e-hentai.org/g/1/2/"));
    assert_eq!(intent.mime_type, "image/jpeg");
    assert_eq!(intent.text.as_deref(), Some("https://e-hentai.org/g/1/2/"));
}
