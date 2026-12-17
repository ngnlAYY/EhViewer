//! Pure request planning for Gallery Favorites mutations.
//!
//! This module owns the URL, headers and ordered form-field shape of a single or
//! bulk favorites mutation. HTTP, cookies, response parsing and refresh stay with
//! the caller.

use crate::gallery::Error;

pub use crate::gallery::FormField;
pub use crate::gallery::GallerySite as FavoritesSite;

const INVALID_DESTINATION: &str = "invalid favorite mutation destination";

/// Complete request plan for one favorites mutation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FavoriteMutationPlan {
    /// Exact HTTPS request target.
    pub url: String,
    /// Referer header value.
    pub referer: String,
    /// Origin header value.
    pub origin: String,
    /// Ordered form fields, including repeated names.
    pub form: Vec<FormField>,
}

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

/// Plans the request for `mutation` against `site`.
///
/// # Errors
///
/// Returns [`Error::Invalid`] when the destination slot is neither `-1` nor in
/// `0..=9`.
pub fn build(
    site: FavoritesSite,
    mutation: &FavoriteMutation,
) -> Result<FavoriteMutationPlan, Error> {
    let host = site.host();
    let origin = format!("https://{host}");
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
            let url = format!(
                "https://{host}/gallerypopups.php?gid={gid}&t={}&act=addfav",
                encode(token)
            );
            let form = vec![
                field("favcat", favcat),
                field("favnote", note.clone()),
                field("apply", "Apply Changes"),
                field("update", "1"),
            ];
            (url, form)
        }
        FavoriteMutation::Bulk {
            ids,
            source,
            destination,
        } => {
            let mut url = format!("https://{host}/favorites.php");
            if (0..=9).contains(source) {
                url.push_str("?favcat=");
                url.push_str(&source.to_string());
            }
            let ddact = match destination {
                -1 => "delete".to_owned(),
                0..=9 => format!("fav{destination}"),
                _ => return Err(invalid_destination()),
            };
            let mut form = vec![field("ddact", ddact)];
            form.extend(ids.iter().map(|id| field("modifygids[]", id.to_string())));
            (url, form)
        }
    };
    Ok(FavoriteMutationPlan {
        referer: url.clone(),
        url,
        origin,
        form,
    })
}

fn invalid_destination() -> Error {
    Error::Invalid(INVALID_DESTINATION.to_owned())
}

fn field(name: &str, value: impl Into<String>) -> FormField {
    FormField {
        name: name.to_owned(),
        value: value.into(),
    }
}

fn encode(value: &str) -> String {
    url::form_urlencoded::byte_serialize(value.as_bytes()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn single(gid: i64, token: &str, destination: i32, note: &str) -> FavoriteMutation {
        FavoriteMutation::Single {
            gid,
            token: token.into(),
            destination,
            note: note.into(),
        }
    }

    fn bulk(ids: Vec<i64>, source: i32, destination: i32) -> FavoriteMutation {
        FavoriteMutation::Bulk {
            ids,
            source,
            destination,
        }
    }

    #[test]
    fn single_preserves_order_and_opaque_values() {
        let plan = build(FavoritesSite::Public, &single(-7, "a b?", -1, "")).expect("single plan");
        assert_eq!(
            plan.url,
            "https://e-hentai.org/gallerypopups.php?gid=-7&t=a+b%3F&act=addfav"
        );
        assert_eq!(plan.referer, plan.url);
        assert_eq!(plan.origin, "https://e-hentai.org");
        assert_eq!(plan.form[0].value, "favdel");
        assert_eq!(plan.form[1].value, "");
    }

    #[test]
    fn bulk_preserves_signed_ids_and_source_omission() {
        let plan = build(FavoritesSite::ExHentai, &bulk(vec![-2, 0, 4], -3, 9)).expect("bulk plan");
        assert_eq!(plan.url, "https://exhentai.org/favorites.php");
        assert_eq!(
            plan.form
                .iter()
                .map(|f| f.value.as_str())
                .collect::<Vec<_>>(),
            vec!["fav9", "-2", "0", "4"]
        );
    }

    #[test]
    fn out_of_range_destinations_are_rejected_with_a_fixed_error() {
        let expected = Err(Error::Invalid(INVALID_DESTINATION.into()));
        assert_eq!(
            build(FavoritesSite::Public, &single(1, "x", 99, "")),
            expected
        );
        assert_eq!(build(FavoritesSite::Public, &bulk(vec![], 0, 99)), expected);
    }

    #[test]
    fn empty_bulk_still_plans_the_delete_action() {
        let plan = build(FavoritesSite::Public, &bulk(vec![], 0, -1)).expect("empty bulk plan");
        assert_eq!(
            plan.form,
            vec![FormField {
                name: "ddact".into(),
                value: "delete".into()
            }]
        );
    }

    #[test]
    fn single_decimal_destination_and_special_values_are_preserved() {
        let plan = build(FavoritesSite::Public, &single(8, " %?+日本", 4, "=&")).expect("single");
        assert!(plan.url.contains("t=+%25%3F%2B%E6%97%A5%E6%9C%AC"));
        assert_eq!(plan.form[0].value, "4");
        assert_eq!(plan.form[1].value, "=&");
    }

    #[test]
    fn bulk_plan_matches_the_complete_expected_request() {
        let plan = build(FavoritesSite::Public, &bulk(vec![-1, 2], 3, -1)).expect("bulk plan");
        assert_eq!(plan.url, "https://e-hentai.org/favorites.php?favcat=3");
        assert_eq!(plan.referer, plan.url);
        assert_eq!(plan.origin, "https://e-hentai.org");
        assert_eq!(
            plan.form,
            vec![
                field("ddact", "delete"),
                field("modifygids[]", "-1"),
                field("modifygids[]", "2"),
            ]
        );
    }
}
