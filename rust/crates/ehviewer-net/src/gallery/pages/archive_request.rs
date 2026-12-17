//! Pure Gallery Archive request planning.

use url::Url;

use crate::gallery::{FormField, GallerySite};

/// Archive operation and the data it needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArchiveRequestKind {
    /// Request archive list HTML.
    List,
    /// Request one archive download.
    Download {
        /// Resolution identifier; `org` selects the original archive.
        resolution: String,
        /// Whether the download is delivered through H@H.
        is_hath: bool,
    },
}

/// Request input. Opaque values are preserved exactly.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GalleryArchiveRequest {
    /// Gallery site.
    pub site: GallerySite,
    /// List or download.
    pub kind: ArchiveRequestKind,
    /// Signed gallery identifier.
    pub gid: i64,
    /// Opaque gallery token.
    pub token: String,
}

/// Deterministic request plan produced before HTTP starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GalleryArchiveRequestPlan {
    /// Exact request URL.
    pub url: String,
    /// Exact gallery-detail referer URL.
    pub referer: String,
    /// Origin header, present for downloads.
    pub origin: Option<String>,
    /// Ordered form fields.
    pub form: Vec<FormField>,
}

/// Plans a Gallery Archive request without network side effects.
///
/// # Panics
///
/// Panics only if a source-controlled gallery host stops forming a valid HTTPS URL.
#[must_use]
pub fn plan(request: &GalleryArchiveRequest) -> GalleryArchiveRequestPlan {
    let host = request.site.host();
    let mut url = Url::parse(&format!("https://{host}/archiver.php"))
        .expect("source-controlled gallery hosts must form valid HTTPS URLs");
    url.query_pairs_mut()
        .append_pair("gid", &request.gid.to_string())
        .append_pair("token", &request.token);
    let mut referer_url = Url::parse(&format!("https://{host}/"))
        .expect("source-controlled gallery hosts must form valid HTTPS URLs");
    referer_url
        .path_segments_mut()
        .expect("an HTTPS gallery URL must support path segments")
        .push("g")
        .push(&request.gid.to_string())
        .push(&request.token);
    let url = url.to_string();
    let referer = referer_url.to_string();
    match &request.kind {
        ArchiveRequestKind::List => GalleryArchiveRequestPlan {
            url,
            referer,
            origin: None,
            form: Vec::new(),
        },
        ArchiveRequestKind::Download {
            resolution,
            is_hath,
        } => {
            let form = if *is_hath {
                vec![field("hathdl_xres", resolution)]
            } else {
                vec![
                    field("dltype", resolution),
                    field(
                        "dlcheck",
                        if resolution == "org" {
                            "Download Original Archive"
                        } else {
                            "Download Resample Archive"
                        },
                    ),
                ]
            };
            GalleryArchiveRequestPlan {
                url,
                referer,
                origin: Some(format!("https://{host}")),
                form,
            }
        }
    }
}

fn field(name: &str, value: &str) -> FormField {
    FormField {
        name: name.into(),
        value: value.into(),
    }
}

#[cfg(test)]
mod tests {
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
                GalleryArchiveRequestPlan {
                    url: url.into(),
                    referer: referer.into(),
                    origin: None,
                    form: Vec::new(),
                }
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
                    field("dltype", "org"),
                    field("dlcheck", "Download Original Archive"),
                ],
            ),
            (
                GallerySite::ExHentai,
                "1280 weird/?",
                false,
                vec![
                    field("dltype", "1280 weird/?"),
                    field("dlcheck", "Download Resample Archive"),
                ],
            ),
            (
                GallerySite::Public,
                "",
                false,
                vec![
                    field("dltype", ""),
                    field("dlcheck", "Download Resample Archive"),
                ],
            ),
            (
                GallerySite::ExHentai,
                "1600",
                true,
                vec![field("hathdl_xres", "1600")],
            ),
            (
                GallerySite::Public,
                "",
                true,
                vec![field("hathdl_xres", "")],
            ),
        ];

        for (site, resolution, is_hath, form) in cases {
            let host = site.host();
            let planned = plan(&request(site, download(resolution, is_hath)));
            assert_eq!(
                planned.url,
                format!("https://{host}/archiver.php?gid=-7&token=a+b%3F")
            );
            assert_eq!(planned.referer, format!("https://{host}/g/-7/a%20b%3F"));
            assert_eq!(planned.origin, Some(format!("https://{host}")));
            assert_eq!(planned.form, form);
        }
    }
}
