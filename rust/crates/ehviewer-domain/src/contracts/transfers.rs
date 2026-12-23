//! Torrent and archive listings of a gallery.

/// One torrent-list entry rendered by the gallery dialog.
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

/// Validated torrents parsed from one gallery torrent-list response.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TorrentListPage {
    /// Valid entries in source order; expunged or malformed entries are omitted.
    pub torrents: Vec<TorrentEntry>,
}

/// One archive-download choice rendered by the archive dialog.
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

/// Account balances displayed alongside archive-download choices.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArchiveFunds {
    /// Gallery Points expressed in thousands, matching the UI.
    pub gp: i32,
    /// Credit balance expressed in whole credits.
    pub credit: i32,
}

/// Parsed archive-download choices and optional balances from one response.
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
