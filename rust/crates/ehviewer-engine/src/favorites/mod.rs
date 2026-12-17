//! Favorite changes: one gallery, a batch of galleries, and galleries added
//! one by one.

use std::time::{Duration, Instant};

use ehviewer_domain::contracts::GalleryFavoritesPage;
use ehviewer_domain::session::Failure;
use ehviewer_net::engine_decision::{FAVORITE_ADD_INTERVAL_MILLIS, check_favorite_category};
use ehviewer_net::gallery::GallerySite;
use ehviewer_net::gallery::favorite_mutation::{FavoriteMutation, FavoriteMutationPlan, build};
use ehviewer_net::gallery::favorites;

use crate::engine::Engine;
use crate::error::Error;
use crate::requests;

impl Engine {
    /// Moves a gallery to the favorites category `destination` (`0..=9`)
    /// with `note`, or removes it with `-1`.
    ///
    /// Only the response head is read: the site answers with a page whatever
    /// it did.
    ///
    /// # Errors
    /// `Failure::Other` for a category outside `-1` and `0..=9`, and the
    /// errors of the request.
    pub async fn modify_favorite(
        &self,
        site: GallerySite,
        gid: i64,
        token: &str,
        destination: i32,
        note: &str,
    ) -> Result<(), Error> {
        let plan = plan(
            site,
            destination,
            &FavoriteMutation::Single {
                gid,
                token: token.to_owned(),
                destination,
                note: note.to_owned(),
            },
        )?;
        self.transport().send_head(&post(plan), None).await?;
        Ok(())
    }

    /// Moves the galleries `gids` from the category `source` to `destination`
    /// (`-1` removes them) and returns the favorites page the site answers
    /// with.
    ///
    /// # Errors
    /// `Failure::Other` for a destination outside `-1` and `0..=9`, and the
    /// errors of page reads.
    pub async fn modify_favorites(
        &self,
        site: GallerySite,
        gids: &[i64],
        source: i32,
        destination: i32,
    ) -> Result<GalleryFavoritesPage, Error> {
        let plan = plan(
            site,
            destination,
            &FavoriteMutation::Bulk {
                ids: gids.to_vec(),
                source,
                destination,
            },
        )?;
        self.page(&post(plan), None, |text| Ok(favorites::parse(text)?))
            .await
    }

    /// Adds each gallery to the category `destination`, one after another,
    /// starting a gallery every second at most: faster additions duplicate
    /// when the list is sorted by favorited time.
    ///
    /// # Errors
    /// The first error of an addition; the galleries after it are not added.
    pub async fn add_favorites(
        &self,
        site: GallerySite,
        galleries: &[(i64, String)],
        destination: i32,
    ) -> Result<(), Error> {
        let interval = Duration::from_millis(FAVORITE_ADD_INTERVAL_MILLIS.unsigned_abs());
        for (gid, token) in galleries {
            let started = Instant::now();
            self.modify_favorite(site, *gid, token, destination, "")
                .await?;
            tokio::time::sleep(interval.saturating_sub(started.elapsed())).await;
        }
        Ok(())
    }
}

/// Checks the destination, then plans `mutation`.
fn plan(
    site: GallerySite,
    destination: i32,
    mutation: &FavoriteMutation,
) -> Result<FavoriteMutationPlan, Error> {
    check_favorite_category(destination).map_err(|invalid| Failure::Other(invalid.to_string()))?;
    Ok(build(site, mutation)?)
}

fn post(plan: FavoriteMutationPlan) -> ehviewer_net::exchange::Plan {
    requests::form_post(
        &plan.url,
        Some(&plan.referer),
        Some(&plan.origin),
        plan.form,
    )
}
