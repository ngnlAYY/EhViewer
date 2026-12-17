//! Favorite changes across the local and cloud stores.

use ehviewer_domain::contracts::{GalleryFavoritesPage, GalleryItemSummary};
use ehviewer_domain::favorite_batch::{Action, Plan};
use ehviewer_domain::library::{LocalFavoriteAction, plan_local_favorite_mutation};
use ehviewer_net::gallery::favorite_mutation::{FavoriteMutation, build};

use super::FavoriteStatus;
use crate::data::Data;
use crate::error::Error;

/// The destination that removes a cloud favorite.
const REMOVE: i32 = -1;

impl Data {
    /// Moves `gallery` to the favorite slot `requested_slot` (`-2` none, `-1`
    /// local, `0..=9` a cloud category) or, for the local slot, toggles it, and
    /// returns whether the gallery counts as added afterwards.
    ///
    /// Exactly one effect runs: removing the cloud favorite, removing the
    /// local favorite, adding the local favorite (stored with the slot the
    /// gallery shows before the change) or setting the cloud category with
    /// `note`. The gallery then shows its new slot, category name and note, and
    /// the new status is published (see [`Self::publish_favorite`]).
    ///
    /// # Errors
    /// [`Error::InvalidInput`] for a slot outside `-2`, `-1` and `0..=9`, and
    /// the errors of the engine request, the database and the settings; the
    /// gallery is unchanged when the effect fails.
    pub async fn modify_favorite(
        &self,
        gallery: &mut GalleryItemSummary,
        requested_slot: i32,
        note: &str,
    ) -> Result<bool, Error> {
        let local = self.is_local_favorite(gallery.gallery_id)?;
        let plan = plan_local_favorite_mutation(requested_slot, gallery.favorite_slot, local)
            .map_err(|_| Error::InvalidInput)?;
        let site = self.site()?;
        match plan.action {
            LocalFavoriteAction::RemoveCloud => {
                self.engine
                    .modify_favorite(site, gallery.gallery_id, &gallery.token, REMOVE, "")
                    .await?;
                gallery.favorite_name = None;
                gallery.favorite_note = None;
            }
            LocalFavoriteAction::RemoveLocal => {
                self.remove_local_favorites(&[gallery.gallery_id])?;
            }
            LocalFavoriteAction::AddLocal => {
                self.add_local_favorites(std::slice::from_ref(gallery))?;
            }
            LocalFavoriteAction::SetCloud => {
                let slot = plan.cloud_slot.unwrap_or_default();
                self.engine
                    .modify_favorite(site, gallery.gallery_id, &gallery.token, slot, note)
                    .await?;
                gallery.favorite_name = Some(self.settings().favorite_category(slot)?);
                gallery.favorite_note = Some(note.to_owned());
            }
        }
        gallery.favorite_slot = plan.next_favorite_slot;
        self.publish_favorite(FavoriteStatus::of(gallery))?;
        Ok(plan.added)
    }

    /// Moves the cloud favorites `gallery_ids` from category `source` to
    /// `destination` (`-1` deletes them) and returns the favorites page the
    /// site answers with, prepared like [`Self::favorites`].
    ///
    /// # Errors
    /// The errors of the engine request, the metadata fill and the database
    /// and settings reads.
    pub async fn modify_favorites(
        &self,
        gallery_ids: &[i64],
        source: i32,
        destination: i32,
    ) -> Result<GalleryFavoritesPage, Error> {
        let site = self.site()?;
        let mutation = FavoriteMutation::Bulk {
            ids: gallery_ids.to_vec(),
            source,
            destination,
        };
        let url = build(site, &mutation)
            .map_err(ehviewer_engine::Error::from)?
            .url;
        let mut page = self
            .engine
            .modify_favorites(site, gallery_ids, source, destination)
            .await?;
        self.enrich(site, &mut page.page.items, &url, false).await?;
        Ok(page)
    }

    /// Runs the batch `plan` on the selected `galleries` of a favorites list
    /// whose category is `source`; `destination` is the category the galleries
    /// go to, absent for deletions.
    ///
    /// - Deleting local favorites removes the local rows.
    /// - Deleting cloud favorites sends one bulk deletion.
    /// - Uploading adds the galleries to the cloud category one by one, then
    ///   removes the local rows; an upload that fails leaves them.
    /// - Saving local copies stores them and keeps the cloud favorites.
    /// - Moving sends one bulk move.
    ///
    /// # Errors
    /// [`Error::InvalidInput`] when the plan needs a destination and has none,
    /// or has one for a deletion; and the errors of the engine requests and
    /// the database.
    pub async fn run_favorite_batch(
        &self,
        plan: &Plan,
        galleries: &[GalleryItemSummary],
        source: i32,
        destination: Option<i32>,
    ) -> Result<(), Error> {
        let ids: Vec<i64> = galleries.iter().map(|gallery| gallery.gallery_id).collect();
        match (plan.action, destination) {
            (Action::None, _) => Ok(()),
            (Action::DeleteLocal, _) => self.remove_local_favorites(&ids),
            (Action::DeleteCloud, None) => {
                self.modify_favorites(&ids, source, REMOVE).await.map(drop)
            }
            (Action::UploadThenRemoveLocal, Some(destination)) => {
                let pending: Vec<(i64, String)> = galleries
                    .iter()
                    .map(|gallery| (gallery.gallery_id, gallery.token.clone()))
                    .collect();
                self.engine
                    .add_favorites(self.site()?, &pending, destination)
                    .await?;
                self.remove_local_favorites(&ids)
            }
            (Action::SaveLocal, Some(_)) => self.add_local_favorites(galleries),
            (Action::MoveCloud, Some(destination)) => self
                .modify_favorites(&ids, source, destination)
                .await
                .map(drop),
            (Action::DeleteCloud, Some(_))
            | (Action::UploadThenRemoveLocal | Action::SaveLocal | Action::MoveCloud, None) => {
                Err(Error::InvalidInput)
            }
        }
    }
}
