use ehviewer_domain::contracts::{GalleryTag, GalleryTagPower, GalleryTagVote};

use super::convert::detail_tag;

fn tag(power: GalleryTagPower, vote: GalleryTagVote) -> GalleryTag {
    GalleryTag {
        text: "alice".to_owned(),
        power,
        vote,
    }
}

#[test]
fn the_vote_status_underlines_the_solid_tags_and_marks_the_votes() {
    let solid = tag(GalleryTagPower::Solid, GalleryTagVote::Up);
    let shown = detail_tag("artist", &solid, None, true);
    assert_eq!(shown.value, "artist:alice");
    assert_eq!(shown.text, "alice");
    assert!(shown.solid && !shown.weak);
    assert_eq!(shown.vote.as_deref(), Some("+1"));

    let hidden = detail_tag("artist", &solid, None, false);
    assert!(!hidden.solid);
    assert_eq!(hidden.vote, None);

    let translation = ("Artist".to_owned(), "Alice".to_owned());
    let weak = tag(GalleryTagPower::Weak, GalleryTagVote::Down);
    let marked = detail_tag("artist", &weak, Some(&translation), true);
    assert_eq!(marked.text, "Alice");
    assert!(marked.weak && !marked.solid);
    assert_eq!(marked.vote.as_deref(), Some("-1"));

    let active = tag(GalleryTagPower::Active, GalleryTagVote::None);
    let plain = detail_tag("artist", &active, None, true);
    assert!(!plain.solid && !plain.weak);
    assert_eq!(plain.vote, None);
}
