//! The detail page as the screens read it from the site.

use std::sync::Arc;

use ehviewer_data::{Data, Error};
use ehviewer_domain::contracts::GalleryDetailPage;

use crate::services::EventNotices;

/// Reads the detail page at `url` and posts the notification of the event
/// pane that comes with it. Every read goes through here: the read stores today
/// as the day an event was seen, so the daily check does not report it again.
/// The notification is posted even when the rest of the read fails or the
/// returned future is dropped.
///
/// # Errors
/// The errors of [`Data::gallery_detail`].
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
