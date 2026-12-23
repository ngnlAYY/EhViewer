//! The detail page as the screens read it from the site.

use std::sync::Arc;

use ehviewer_data::{Data, Error};
use ehviewer_domain::contracts::GalleryDetailPage;

use crate::services::EventNotices;

/// Reads the detail page at `url` and posts the notification of the event pane
/// that comes with it. The screens read every detail page through this:
/// [`Data::gallery_detail`] counts the event as seen, so the notification is
/// the only report of it.
pub(super) async fn read(
    data: &Data,
    notices: Option<Arc<dyn EventNotices>>,
    url: &str,
) -> Result<GalleryDetailPage, Error> {
    data.gallery_detail(url, move |pane| {
        if let Some(notices) = notices {
            notices.post(pane);
        }
    })
    .await
}
