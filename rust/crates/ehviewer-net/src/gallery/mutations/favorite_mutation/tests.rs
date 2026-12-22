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
    let plan = build(GallerySite::Public, &single(-7, "a b?", -1, "")).expect("single plan");
    assert_eq!(
        plan.url,
        "https://e-hentai.org/gallerypopups.php?gid=-7&t=a+b%3F&act=addfav"
    );
    assert_eq!(plan.referer.as_ref(), Some(&plan.url));
    assert_eq!(plan.origin.as_deref(), Some("https://e-hentai.org"));
    assert_eq!(plan.form[0], Field::text("favcat", "favdel"));
    assert_eq!(plan.form[1], Field::text("favnote", ""));
}

#[test]
fn bulk_preserves_signed_ids_and_source_omission() {
    let plan = build(GallerySite::ExHentai, &bulk(vec![-2, 0, 4], -3, 9)).expect("bulk plan");
    assert_eq!(plan.url, "https://exhentai.org/favorites.php");
    assert_eq!(
        plan.form,
        vec![
            Field::text("ddact", "fav9"),
            Field::text("modifygids[]", "-2"),
            Field::text("modifygids[]", "0"),
            Field::text("modifygids[]", "4"),
        ]
    );
}

#[test]
fn out_of_range_destinations_are_rejected_with_a_fixed_error() {
    let expected = Err(Error::Invalid(INVALID_DESTINATION.into()));
    assert_eq!(
        build(GallerySite::Public, &single(1, "x", 99, "")),
        expected
    );
    assert_eq!(build(GallerySite::Public, &bulk(vec![], 0, 99)), expected);
}

#[test]
fn empty_bulk_still_plans_the_delete_action() {
    let plan = build(GallerySite::Public, &bulk(vec![], 0, -1)).expect("empty bulk plan");
    assert_eq!(plan.form, vec![Field::text("ddact", "delete")]);
}

#[test]
fn single_decimal_destination_and_special_values_are_preserved() {
    let plan = build(GallerySite::Public, &single(8, " %?+日本", 4, "=&")).expect("single");
    assert!(plan.url.contains("t=+%25%3F%2B%E6%97%A5%E6%9C%AC"));
    assert_eq!(plan.form[0], Field::text("favcat", "4"));
    assert_eq!(plan.form[1], Field::text("favnote", "=&"));
}

#[test]
fn bulk_plan_matches_the_complete_expected_request() {
    let plan = build(GallerySite::Public, &bulk(vec![-1, 2], 3, -1)).expect("bulk plan");
    assert_eq!(plan.url, "https://e-hentai.org/favorites.php?favcat=3");
    assert_eq!(plan.referer.as_ref(), Some(&plan.url));
    assert_eq!(plan.origin.as_deref(), Some("https://e-hentai.org"));
    assert_eq!(
        plan.form,
        vec![
            Field::text("ddact", "delete"),
            Field::text("modifygids[]", "-1"),
            Field::text("modifygids[]", "2"),
        ]
    );
}
