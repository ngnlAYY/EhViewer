//! The torrent and archive buttons of the gallery detail screen.
//!
//! The torrent button says the gallery has no torrents when its count is not
//! positive, else lists them; an empty list says so, otherwise the list is
//! shown and the torrent picked opens as a magnet link, which is copied to the
//! clipboard when no application takes it. The archive button asks a guest to
//! sign in first, else lists the archive options with the account's funds; an
//! empty list says so. The option picked is requested: a download address the
//! site hands out opens as a zip, and the archive's name is copied when an
//! application took it, else the address is queued with the platform's download
//! manager; a request without an address (a download through the site's own
//! clients) just says the download started. When the setting asks for it, the
//! gallery's metadata is written to its download directory once an application
//! took the address or the download manager queued it. A list or a request
//! that failed says why; a queue the download manager refused says the
//! archive download failed.
//!
//! Nothing is kept between steps: each action carries the facts its step
//! reads. The lists, the dialogs and the site's requests stay with the caller.

use std::fmt::Write as _;

/// What happened, or what an effect the caller ran found.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Action {
    /// The torrent button; `count` torrents are known of the gallery.
    TorrentsPicked {
        /// How many torrents the page counts.
        count: i32,
    },
    /// The torrent list arrived.
    TorrentsLoaded {
        /// Whether the list is empty.
        empty: bool,
    },
    /// A torrent of the list was picked.
    TorrentChosen,
    /// No application took the magnet link.
    MagnetNotOpened,
    /// The archive button.
    ArchivesPicked {
        /// Whether the user is a guest.
        guest: bool,
    },
    /// The archive options arrived.
    ArchivesLoaded {
        /// Whether there is no option.
        empty: bool,
    },
    /// An archive option was picked.
    ArchiveChosen,
    /// The site answered the archive request.
    ArchiveRequested {
        /// Whether the site gave a download address.
        address: bool,
    },
    /// The archive's address was opened or refused.
    ArchiveOpened {
        /// Whether an application took it.
        taken: bool,
    },
    /// An application took the archive's address, or the download manager
    /// queued it.
    ArchiveDelivered {
        /// Whether the setting writes the gallery's metadata.
        metadata: bool,
    },
    /// The download manager refused to queue the archive's address.
    ArchiveQueueFailed,
    /// A list or the request failed.
    Failed,
}

/// What the caller does next.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Effect {
    /// Say the gallery has no torrents.
    SayNoTorrents,
    /// Read the torrents and the tracker key.
    LoadTorrents,
    /// Show the torrent list.
    ShowTorrents,
    /// Open the picked torrent's magnet link.
    OpenMagnet,
    /// Copy the magnet link to the clipboard.
    CopyMagnet,
    /// Say the action needs a signed-in account.
    SaySignInFirst,
    /// Read the archive options and the funds.
    LoadArchives,
    /// Say there is no archive.
    SayNoArchives,
    /// Show the archive options.
    ShowArchives,
    /// Ask the site for the picked archive.
    RequestArchive,
    /// Open the archive's address as a zip.
    OpenArchive,
    /// Say the archive download started.
    SayArchiveStarted,
    /// Copy the archive's name to the clipboard.
    CopyArchiveName,
    /// Queue the archive's address with the download manager.
    DownloadArchive,
    /// Write the gallery's metadata to its download directory.
    WriteArchiveMetadata,
    /// Say the archive download failed.
    SayArchiveDownloadFailed,
    /// Say why the list or the request failed.
    SayFailed,
}

/// The effects of `action`.
#[must_use]
pub fn update(action: Action) -> Vec<Effect> {
    match action {
        Action::TorrentsPicked { count } if count <= 0 => vec![Effect::SayNoTorrents],
        Action::TorrentsPicked { .. } => vec![Effect::LoadTorrents],
        Action::TorrentsLoaded { empty: true } => vec![Effect::SayNoTorrents],
        Action::TorrentsLoaded { empty: false } => vec![Effect::ShowTorrents],
        Action::TorrentChosen => vec![Effect::OpenMagnet],
        Action::MagnetNotOpened => vec![Effect::CopyMagnet],
        Action::ArchivesPicked { guest: true } => vec![Effect::SaySignInFirst],
        Action::ArchivesPicked { guest: false } => vec![Effect::LoadArchives],
        Action::ArchivesLoaded { empty: true } => vec![Effect::SayNoArchives],
        Action::ArchivesLoaded { empty: false } => vec![Effect::ShowArchives],
        Action::ArchiveChosen => vec![Effect::RequestArchive],
        Action::ArchiveRequested { address: true } => {
            vec![Effect::OpenArchive, Effect::SayArchiveStarted]
        }
        Action::ArchiveRequested { address: false } => vec![Effect::SayArchiveStarted],
        Action::ArchiveOpened { taken: true } => vec![Effect::CopyArchiveName],
        Action::ArchiveOpened { taken: false } => vec![Effect::DownloadArchive],
        Action::ArchiveDelivered { metadata: true } => vec![Effect::WriteArchiveMetadata],
        Action::ArchiveDelivered { metadata: false } => Vec::new(),
        Action::ArchiveQueueFailed => vec![Effect::SayArchiveDownloadFailed],
        Action::Failed => vec![Effect::SayFailed],
    }
}

/// The magnet link of a torrent: its info hash, its name and the gallery's
/// tracker, the name and the tracker percent-encoded.
#[must_use]
pub fn magnet_link(info_hash: &str, name: &str, tracker: &str) -> String {
    format!(
        "magnet:?xt=urn:btih:{info_hash}&dn={}&tr={}",
        percent_encode(name),
        percent_encode(tracker)
    )
}

/// The title an archive's name uses: the Japanese title when the setting
/// prefers it and there is one, else the title, else the other one.
#[must_use]
pub fn suitable_title(prefer_japanese: bool, title: &str, japanese: Option<&str>) -> String {
    let japanese = japanese.filter(|text| !text.is_empty());
    let title = Some(title).filter(|text| !text.is_empty());
    let (first, second) = if prefer_japanese {
        (japanese, title)
    } else {
        (title, japanese)
    };
    first.or(second).unwrap_or_default().to_owned()
}

/// Percent-encodes every byte but the unreserved characters.
fn percent_encode(text: &str) -> String {
    let mut encoded = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            encoded.push(char::from(byte));
        } else {
            write!(encoded, "%{byte:02X}").expect("a string takes writes");
        }
    }
    encoded
}

#[cfg(test)]
mod tests;
