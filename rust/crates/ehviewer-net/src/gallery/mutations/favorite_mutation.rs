//! Pure request planning for Gallery Favorites mutations.
//!
//! This module owns the URL, headers and ordered form-field shape of a single or
//! bulk favorites mutation. HTTP, cookies, response parsing and refresh stay with
//! the caller.

use crate::Error;
use crate::exchange::{Field, Plan};
use crate::gallery::GallerySite;
use crate::gallery::request::add_favorites_url;

const INVALID_DESTINATION: &str = "invalid favorite mutation destination";

/// The mutation to plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FavoriteMutation {
    /// One gallery favorite add/delete/note operation.
    Single {
        /// Signed gallery identifier.
        gid: i64,
        /// Opaque gallery token.
        token: String,
        /// Destination slot, or `-1` to remove.
        destination: i32,
        /// Opaque note value.
        note: String,
    },
    /// One bulk move/delete operation.
    Bulk {
        /// Source-ordered signed IDs.
        ids: Vec<i64>,
        /// Source category; values outside `0..=9` omit the `favcat` parameter.
        source: i32,
        /// Destination slot, or `-1` to delete.
        destination: i32,
    },
}

/// Plans the form `POST` for `mutation` against `site`; the target is also the
/// referer.
///
/// # Errors
///
/// Returns [`Error::Invalid`] when the destination slot is neither `-1` nor in
/// `0..=9`.
pub fn build(site: GallerySite, mutation: &FavoriteMutation) -> Result<Plan, Error> {
    let origin = format!("https://{}", site.host());
    let (url, form) = match mutation {
        FavoriteMutation::Single {
            gid,
            token,
            destination,
            note,
        } => {
            let favcat = match destination {
                -1 => "favdel".to_owned(),
                0..=9 => destination.to_string(),
                _ => return Err(invalid_destination()),
            };
            let form = vec![
                Field::text("favcat", favcat),
                Field::text("favnote", note.as_str()),
                Field::text("apply", "Apply Changes"),
                Field::text("update", "1"),
            ];
            (add_favorites_url(&origin, *gid, token), form)
        }
        FavoriteMutation::Bulk {
            ids,
            source,
            destination,
        } => {
            let mut url = format!("{origin}/favorites.php");
            if (0..=9).contains(source) {
                url.push_str("?favcat=");
                url.push_str(&source.to_string());
            }
            let ddact = match destination {
                -1 => "delete".to_owned(),
                0..=9 => format!("fav{destination}"),
                _ => return Err(invalid_destination()),
            };
            let mut form = vec![Field::text("ddact", ddact)];
            form.extend(
                ids.iter()
                    .map(|id| Field::text("modifygids[]", id.to_string())),
            );
            (url, form)
        }
    };
    Ok(Plan::post(url.as_str(), Some(&url), Some(&origin), form))
}

fn invalid_destination() -> Error {
    Error::Invalid(INVALID_DESTINATION.to_owned())
}

#[cfg(test)]
mod tests;
