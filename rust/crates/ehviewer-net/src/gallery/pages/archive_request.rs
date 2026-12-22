//! Pure Gallery Archive request planning.

use url::Url;

use crate::exchange::{Field, Plan};
use crate::gallery::GallerySite;
use crate::gallery::request::detail_url;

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

/// Plans a Gallery Archive request without network side effects: a `GET` of
/// the list, or the form `POST` of a download. The referer is the gallery's
/// detail page.
///
/// # Panics
///
/// Panics only if a source-controlled gallery host stops forming a valid HTTPS URL.
#[must_use]
pub fn plan(request: &GalleryArchiveRequest) -> Plan {
    let origin = format!("https://{}", request.site.host());
    let mut url = Url::parse(&format!("{origin}/archiver.php"))
        .expect("source-controlled gallery hosts must form valid HTTPS URLs");
    url.query_pairs_mut()
        .append_pair("gid", &request.gid.to_string())
        .append_pair("token", &request.token);
    let referer = detail_url(&origin, request.gid, &request.token, 0, false);
    match &request.kind {
        ArchiveRequestKind::List => Plan::get(url.as_str(), Some(&referer)),
        ArchiveRequestKind::Download {
            resolution,
            is_hath,
        } => {
            let form = if *is_hath {
                vec![Field::text("hathdl_xres", resolution.as_str())]
            } else {
                vec![
                    Field::text("dltype", resolution.as_str()),
                    Field::text(
                        "dlcheck",
                        if resolution == "org" {
                            "Download Original Archive"
                        } else {
                            "Download Resample Archive"
                        },
                    ),
                ]
            };
            Plan::post(url.as_str(), Some(&referer), Some(&origin), form)
        }
    }
}

#[cfg(test)]
mod tests;
