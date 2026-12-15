use super::{Action, Effect, magnet_link, suitable_title, update};

#[test]
fn torrents_need_a_positive_count_and_a_nonempty_list() {
    assert_eq!(
        update(Action::TorrentsPicked { count: 0 }),
        [Effect::SayNoTorrents]
    );
    assert_eq!(
        update(Action::TorrentsPicked { count: 2 }),
        [Effect::LoadTorrents]
    );
    assert_eq!(
        update(Action::TorrentsLoaded { empty: true }),
        [Effect::SayNoTorrents]
    );
    assert_eq!(
        update(Action::TorrentsLoaded { empty: false }),
        [Effect::ShowTorrents]
    );
    assert_eq!(update(Action::TorrentChosen), [Effect::OpenMagnet]);
    assert_eq!(update(Action::MagnetNotOpened), [Effect::CopyMagnet]);
}

#[test]
fn archives_need_an_account_and_a_nonempty_list() {
    assert_eq!(
        update(Action::ArchivesPicked { guest: true }),
        [Effect::SaySignInFirst]
    );
    assert_eq!(
        update(Action::ArchivesPicked { guest: false }),
        [Effect::LoadArchives]
    );
    assert_eq!(
        update(Action::ArchivesLoaded { empty: true }),
        [Effect::SayNoArchives]
    );
    assert_eq!(
        update(Action::ArchivesLoaded { empty: false }),
        [Effect::ShowArchives]
    );
    assert_eq!(update(Action::ArchiveChosen), [Effect::RequestArchive]);
}

#[test]
fn an_archive_address_opens_and_says_the_download_started() {
    assert_eq!(
        update(Action::ArchiveRequested { address: true }),
        [Effect::OpenArchive, Effect::SayArchiveStarted]
    );
    assert_eq!(
        update(Action::ArchiveRequested { address: false }),
        [Effect::SayArchiveStarted]
    );
    assert_eq!(
        update(Action::ArchiveOpened { taken: true }),
        [Effect::CopyArchiveName]
    );
    assert_eq!(
        update(Action::ArchiveOpened { taken: false }),
        [Effect::DownloadArchive]
    );
    assert_eq!(
        update(Action::ArchiveDelivered { metadata: true }),
        [Effect::WriteArchiveMetadata]
    );
    assert_eq!(update(Action::ArchiveDelivered { metadata: false }), []);
    assert_eq!(
        update(Action::ArchiveQueueFailed),
        [Effect::SayArchiveDownloadFailed]
    );
    assert_eq!(update(Action::Failed), [Effect::SayFailed]);
}

#[test]
fn the_magnet_link_encodes_the_name_and_the_tracker() {
    assert_eq!(
        magnet_link(
            "0123",
            "A b/c~\u{4e2d}-._",
            "https://ehtracker.org/1/k/announce"
        ),
        "magnet:?xt=urn:btih:0123&dn=A%20b%2Fc~%E4%B8%AD-._&tr=https%3A%2F%2Fehtracker.org%2F1%2Fk%2Fannounce"
    );
}

#[test]
fn the_suitable_title_prefers_the_setting_then_what_exists() {
    assert_eq!(suitable_title(true, "en", Some("jp")), "jp");
    assert_eq!(suitable_title(true, "en", Some("")), "en");
    assert_eq!(suitable_title(true, "", None), "");
    assert_eq!(suitable_title(false, "en", Some("jp")), "en");
    assert_eq!(suitable_title(false, "", Some("jp")), "jp");
}
