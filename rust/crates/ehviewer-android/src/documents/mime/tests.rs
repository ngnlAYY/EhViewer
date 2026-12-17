use super::mime_type;

#[test]
fn the_extension_picks_the_type() {
    assert_eq!(mime_type("00000001.JPG"), "image/jpeg");
    assert_eq!(mime_type("a.jpeg"), "image/jpeg");
    assert_eq!(mime_type("a.png"), "image/png");
    assert_eq!(mime_type("a.gif"), "image/gif");
    assert_eq!(mime_type("a.webp"), "image/webp");
    assert_eq!(mime_type("a.avif"), "image/avif");
    assert_eq!(mime_type("a.jxl"), "image/jxl");
    assert_eq!(mime_type("ComicInfo.xml"), "text/xml");
    assert_eq!(mime_type("1.cbz"), "application/zip");
    assert_eq!(mime_type("1.zip"), "application/zip");
}

#[test]
fn other_names_are_octet_streams() {
    assert_eq!(mime_type("a.jpg.tmp"), "application/octet-stream");
    assert_eq!(mime_type("noextension"), "application/octet-stream");
    assert_eq!(mime_type("trailing."), "application/octet-stream");
}
