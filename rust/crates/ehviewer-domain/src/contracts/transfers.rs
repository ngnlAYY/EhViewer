//! Torrent and archive listings of a gallery.

/// One entry of the torrent list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TorrentEntry {
    /// Whether the source marks this torrent as outdated.
    pub outdated: bool,
    /// Source-provided posting date without the time component.
    pub posted: String,
    /// Source-provided IEC size text.
    pub size: String,
    /// Current seed count.
    pub seeds: i32,
    /// Current peer count.
    pub peers: i32,
    /// Source-provided completed-download count.
    pub downloads: i32,
    /// Source-provided uploader label.
    pub uploader: String,
    /// Canonical lowercase 40-hex `BitTorrent` info hash.
    pub info_hash: String,
    /// Entity-decoded torrent display name.
    pub name: String,
}

/// The torrents of one gallery.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TorrentListPage {
    /// Valid entries in source order; expunged or malformed entries are omitted.
    pub torrents: Vec<TorrentEntry>,
}

/// One archive-download choice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveOption {
    /// Remote resolution code, such as `org`, `1280`, or `1920`.
    pub resolution: String,
    /// Human-readable option label; direct downloads use an empty string.
    pub name: String,
    /// Source-provided estimated archive size.
    pub size: String,
    /// Source-provided cost with grouping commas removed for direct downloads.
    pub cost: String,
    /// Whether selecting this option submits an H@H download request.
    pub is_hath: bool,
}

/// The account balances shown with the archive choices.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArchiveFunds {
    /// Gallery Points, in thousands.
    pub gp: i32,
    /// Credits.
    pub credit: i32,
}

/// The archive-download choices of one gallery and the account balances.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveListPage {
    /// Available choices in source order, with direct options before H@H options.
    pub options: Vec<ArchiveOption>,
    /// Parsed balances, or `None` when balances are supplied separately.
    pub funds: Option<ArchiveFunds>,
}

/// A validated final archive URL, or a successful pending response.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveDownloadTarget {
    /// Absolute HTTPS download URL, or `None` while the server is preparing it.
    pub url: Option<String>,
}
