use super::*;

fn request(site: GallerySite, kind: ArchiveRequestKind) -> GalleryArchiveRequest {
    GalleryArchiveRequest {
        site,
        kind,
        gid: -7,
        token: "a b?".into(),
    }
}

fn download(resolution: &str, is_hath: bool) -> ArchiveRequestKind {
    ArchiveRequestKind::Download {
        resolution: resolution.into(),
        is_hath,
    }
}

#[test]
fn list_plans_cover_both_sites_and_encode_opaque_values() {
    let cases = [
        (
            GallerySite::Public,
            "https://e-hentai.org/archiver.php?gid=-7&token=a+b%3F",
            "https://e-hentai.org/g/-7/a%20b%3F",
        ),
        (
            GallerySite::ExHentai,
            "https://exhentai.org/archiver.php?gid=-7&token=a+b%3F",
            "https://exhentai.org/g/-7/a%20b%3F",
        ),
    ];

    for (site, url, referer) in cases {
        assert_eq!(
            plan(&request(site, ArchiveRequestKind::List)),
            Plan::get(url, Some(referer))
        );
    }
}

#[test]
fn direct_and_hath_forms_preserve_order_and_values() {
    let cases = [
        (
            GallerySite::Public,
            "org",
            false,
            vec![
                Field::text("dltype", "org"),
                Field::text("dlcheck", "Download Original Archive"),
            ],
        ),
        (
            GallerySite::ExHentai,
            "1280 weird/?",
            false,
            vec![
                Field::text("dltype", "1280 weird/?"),
                Field::text("dlcheck", "Download Resample Archive"),
            ],
        ),
        (
            GallerySite::Public,
            "",
            false,
            vec![
                Field::text("dltype", ""),
                Field::text("dlcheck", "Download Resample Archive"),
            ],
        ),
        (
            GallerySite::ExHentai,
            "1600",
            true,
            vec![Field::text("hathdl_xres", "1600")],
        ),
        (
            GallerySite::Public,
            "",
            true,
            vec![Field::text("hathdl_xres", "")],
        ),
    ];

    for (site, resolution, is_hath, form) in cases {
        let host = site.host();
        let planned = plan(&request(site, download(resolution, is_hath)));
        assert_eq!(
            planned.url,
            format!("https://{host}/archiver.php?gid=-7&token=a+b%3F")
        );
        assert_eq!(
            planned.referer,
            Some(format!("https://{host}/g/-7/a%20b%3F"))
        );
        assert_eq!(planned.origin, Some(format!("https://{host}")));
        assert_eq!(planned.form, form);
    }
}
