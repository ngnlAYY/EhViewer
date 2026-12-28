use ehviewer_domain::contracts::{GalleryTag, GalleryTagPower, GalleryTagVote};
use ehviewer_domain::download::DownloadState;
use ehviewer_i18n::{Catalog, Locale};

use super::convert::{detail_tag, download_text, update_card};
use ehviewer_domain::gallery_versions::Reuse;
use ehviewer_screens::gallery_detail::{UpdateCard, UpdateKind};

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
    for (state, text) in [
        (DownloadState::Invalid, "Download"),
        (DownloadState::None, "Idle"),
        (DownloadState::Waiting, "Waiting"),
        (DownloadState::Downloading, "Downloading"),
        (DownloadState::Failed, "Failed"),
    ] {
        assert_eq!(
            download_text(catalog, Some(state), false),
            text,
            "{state:?}"
        );
    }
    assert_eq!(
        download_text(
            Catalog::new(Locale::ZhCn),
            Some(DownloadState::Finished),
            true
        ),
        "更新"
    );
}

#[test]
fn the_update_card_replaces_the_line_only_on_a_downloaded_gallery() {
    let catalog = Catalog::new(Locale::Base);
    let card = |kind, reuse, checking| {
        update_card(
            catalog,
            UpdateCard {
                kind,
                reuse,
                checking,
            },
        )
    };
    let downloaded = card(UpdateKind::Downloaded, None, true);
    assert!(downloaded.replaces_line);
    assert_eq!(
        downloaded.title,
        "There are newer versions of this gallery available."
    );
    assert_eq!(
        downloaded.verdict.as_deref(),
        Some("Checking which pages can be kept")
    );
    assert_eq!(downloaded.button, "Update");

    let reuse = Reuse::Incremental {
        shared: 1,
        pages: 10,
        exact: false,
    };
    let earlier = card(UpdateKind::Earlier, Some(reuse), false);
    assert!(!earlier.replaces_line);
    assert_eq!(
        earlier.title,
        "An earlier version of this gallery is downloaded."
    );
    assert_eq!(
        earlier.verdict.as_deref(),
        Some("Pages that are already downloaded will be kept.")
    );
    assert_eq!(card(UpdateKind::Earlier, None, false).verdict, None);
}
