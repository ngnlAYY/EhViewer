use ehviewer_domain::contracts::{GalleryTag, GalleryTagPower, GalleryTagVote};
use ehviewer_domain::download::DownloadState;
use ehviewer_i18n::{Catalog, Locale};

use super::convert::{detail_tag, download_text};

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
    let chip = |tag: &GalleryTag, translation: Option<&str>, votes| {
        let translation = translation.map(str::to_owned);
        detail_tag("artist:alice".to_owned(), tag, translation, votes)
    };
    let shown = chip(&solid, None, true);
    assert_eq!(shown.value, "artist:alice");
    assert_eq!(shown.text, "alice");
    assert!(shown.solid && !shown.weak);
    assert_eq!(shown.vote.as_deref(), Some("+1"));

    let hidden = chip(&solid, None, false);
    assert!(!hidden.solid);
    assert_eq!(hidden.vote, None);

    let weak = tag(GalleryTagPower::Weak, GalleryTagVote::Down);
    let marked = chip(&weak, Some("Alice"), true);
    assert_eq!(marked.text, "Alice");
    assert!(marked.weak && !marked.solid);
    assert_eq!(marked.vote.as_deref(), Some("-1"));

    let active = tag(GalleryTagPower::Active, GalleryTagVote::None);
    let plain = chip(&active, None, true);
    assert!(!plain.solid && !plain.weak);
    assert_eq!(plain.vote, None);
}

#[test]
fn the_download_button_says_update_when_the_gallery_gained_pages() {
    let catalog = Catalog::new(Locale::Base);
    assert_eq!(
        download_text(catalog, Some(DownloadState::Finished), true),
        "Update"
    );
    assert_eq!(
        download_text(catalog, Some(DownloadState::Finished), false),
        "Downloaded"
    );
    assert_eq!(download_text(catalog, None, false), "Download");
    assert_eq!(
        download_text(
            Catalog::new(Locale::ZhCn),
            Some(DownloadState::Finished),
            true
        ),
        "更新"
    );
}
