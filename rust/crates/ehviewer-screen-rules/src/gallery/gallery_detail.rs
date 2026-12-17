//! The gallery detail screen's load and toolbar.
//!
//! The screen loads the gallery's page while it shows no detail and no
//! error: a cached page is recorded in the history and shown at once;
//! otherwise the page is fetched, cached, recorded and shown. A failed load
//! records the gallery the list gave, when there is one, and shows the
//! error; the error retries by clearing itself, which loads again. Each
//! detail shown preloads its previews when the setting asks for it
//! ([`ehviewer_domain::preview_paging`] plans which preview pages to load).
//!
//! The toolbar shares the gallery's link and remembers it, so the clipboard
//! check does not offer it back. Adding a tag asks a guest to sign in
//! first, else asks for tags and votes them up together; no tag votes
//! nothing. A vote that worked caches and shows the tags the site answered
//! and says so; one that failed says why. Refresh forgets the cached page
//! and shows the gallery the list gave without an error, which loads the
//! page again. Clearing the image cache asks to confirm, clears it and says
//! so. "Open with other app" opens the link. Exporting needs a finished
//! download, else it says to download first; it asks for a document and,
//! with one picked and the download's directory known, writes the archive
//! and says so, or removes the document and says the export failed.
//!
//! A link to a page of the gallery offers, once the gallery shows, to read
//! from that page; reading opens the reader there.
//!
//! Every toolbar action but share and the browser needs the loaded page.
//! Nothing is kept between steps: each action carries the facts its step
//! reads. The gallery, the cache, the history, the dialogs and the site's
//! requests stay with the caller.

/// What the page's load gave.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Fetch {
    /// The page was fetched.
    Page,
    /// The load failed.
    Failed {
        /// Whether the list gave the gallery.
        listed: bool,
    },
}

/// Whether the page is loaded, and who is looking at it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Viewer {
    /// The page has not loaded.
    Pending,
    /// The page has loaded.
    Loaded {
        /// Whether the user is a guest.
        guest: bool,
    },
}

/// What happened, or what an effect the caller ran found.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Action {
    /// The screen may need its page.
    LoadAsked {
        /// Whether a detail is shown.
        shown: bool,
        /// Whether an error is shown.
        failed: bool,
        /// Whether the cache holds the page.
        cached: bool,
    },
    /// The page was fetched.
    DetailFetched(Fetch),
    /// A detail is shown.
    DetailShown {
        /// Whether the setting preloads previews.
        preload: bool,
    },
    /// The error was tapped.
    RetryTapped,
    /// Share was picked.
    SharePicked,
    /// Add tag was picked.
    AddTagPicked(Viewer),
    /// The tags dialog was confirmed.
    TagsChosen {
        /// Whether no tag was added.
        empty: bool,
    },
    /// The tag vote ran.
    TagsVoted {
        /// Whether it failed.
        failed: bool,
    },
    /// Refresh was picked.
    RefreshPicked,
    /// Clear image cache was picked.
    ClearCachePicked {
        /// Whether the page is loaded.
        loaded: bool,
    },
    /// Clearing the cache was confirmed.
    ClearConfirmed,
    /// Open with other app was picked.
    BrowserPicked,
    /// Export as archive was picked.
    ExportPicked {
        /// Whether the gallery's download is finished.
        finished: bool,
    },
    /// The document picker closed.
    DocumentPicked {
        /// Whether a document was chosen.
        chosen: bool,
        /// Whether the download's directory is known.
        dirname: bool,
    },
    /// The export ran.
    ExportFinished {
        /// Whether it failed.
        failed: bool,
    },
    /// The gallery shows.
    ContentShown {
        /// Whether a link to one of its pages opened the screen.
        linked: bool,
    },
    /// The offer to read from the linked page closed.
    ReadFromAnswered {
        /// Whether it was taken.
        read: bool,
    },
}

/// What the caller runs, in order.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Effect {
    /// Fetch the gallery's page; report [`Action::DetailFetched`].
    FetchDetail,
    /// Cache the page fetched or voted.
    CacheDetail,
    /// Record the page in the history.
    RecordHistory,
    /// Record the gallery the list gave in the history.
    RecordListed,
    /// Show the page.
    ShowDetail,
    /// Show the error the load gave.
    ShowError,
    /// Preload the page's previews.
    PreloadPreviews,
    /// Clear the error.
    ClearError,
    /// Share the gallery's link.
    ShareLink,
    /// Remember the link, so the clipboard check does not offer it.
    RememberLink,
    /// Say to sign in first.
    SaySignInFirst,
    /// Ask for tags; report [`Action::TagsChosen`].
    AskTags,
    /// Vote the tags up; report [`Action::TagsVoted`].
    VoteTags,
    /// Say the vote worked.
    SayVoted,
    /// Say why the vote failed.
    SayVoteFailed,
    /// Forget the cached page.
    ForgetCached,
    /// Show the gallery the list gave.
    ShowListed,
    /// Ask to confirm clearing the image cache; report [`Action::ClearConfirmed`].
    ConfirmClear,
    /// Clear the gallery's image cache.
    ClearCache,
    /// Say the cache was cleared.
    SayCleared,
    /// Open the link in another app.
    OpenBrowser,
    /// Say to download the gallery first.
    SayDownloadFirst,
    /// Ask for a document to export to; report [`Action::DocumentPicked`].
    AskDocument,
    /// Write the archive to the document; report [`Action::ExportFinished`].
    ExportArchive,
    /// Say the archive was exported.
    SayExported,
    /// Remove the document.
    DeleteDocument,
    /// Say the export failed.
    SayExportFailed,
    /// Offer to read from the linked page; report [`Action::ReadFromAnswered`].
    OfferReadFrom,
    /// Open the reader at the linked page.
    OpenReader,
}

/// The effects to run for one action, in order.
#[must_use]
pub fn update(action: Action) -> Vec<Effect> {
    use Effect::{
        AskDocument, AskTags, CacheDetail, ClearCache, ClearError, ConfirmClear, DeleteDocument,
        ExportArchive, ForgetCached, OfferReadFrom, OpenBrowser, OpenReader, PreloadPreviews,
        RecordHistory, RecordListed, RememberLink, SayCleared, SayDownloadFirst, SayExportFailed,
        SayExported, SaySignInFirst, SayVoteFailed, SayVoted, ShareLink, ShowDetail, ShowError,
        ShowListed, VoteTags,
    };
    match action {
        Action::LoadAsked {
            shown,
            failed,
            cached,
        } => load(shown, failed, cached),
        Action::DetailFetched(Fetch::Failed { listed: true }) => vec![RecordListed, ShowError],
        Action::DetailFetched(Fetch::Failed { listed: false }) => vec![ShowError],
        Action::DetailFetched(Fetch::Page) => vec![CacheDetail, RecordHistory, ShowDetail],
        Action::DetailShown { preload: true } => vec![PreloadPreviews],
        Action::RetryTapped => vec![ClearError],
        Action::SharePicked => vec![ShareLink, RememberLink],
        Action::AddTagPicked(Viewer::Loaded { guest: true }) => vec![SaySignInFirst],
        Action::AddTagPicked(Viewer::Loaded { guest: false }) => vec![AskTags],
        Action::TagsChosen { empty: false } => vec![VoteTags],
        Action::TagsVoted { failed: true } => vec![SayVoteFailed],
        Action::TagsVoted { failed: false } => vec![CacheDetail, ShowDetail, SayVoted],
        Action::RefreshPicked => vec![ForgetCached, ShowListed, ClearError],
        Action::ClearCachePicked { loaded: true } => vec![ConfirmClear],
        Action::ClearConfirmed => vec![ClearCache, SayCleared],
        Action::BrowserPicked => vec![OpenBrowser],
        Action::ExportPicked { finished: true } => vec![AskDocument],
        Action::ExportPicked { finished: false } => vec![SayDownloadFirst],
        Action::DocumentPicked {
            chosen: true,
            dirname: true,
        } => vec![ExportArchive],
        Action::ExportFinished { failed: true } => vec![DeleteDocument, SayExportFailed],
        Action::ExportFinished { failed: false } => vec![SayExported],
        Action::ContentShown { linked: true } => vec![OfferReadFrom],
        Action::ReadFromAnswered { read: true } => vec![OpenReader],
        Action::DetailShown { preload: false }
        | Action::AddTagPicked(Viewer::Pending)
        | Action::TagsChosen { empty: true }
        | Action::ClearCachePicked { loaded: false }
        | Action::DocumentPicked { .. }
        | Action::ContentShown { linked: false }
        | Action::ReadFromAnswered { read: false } => Vec::new(),
    }
}

/// `LoadAsked`: nothing while a detail or an error shows; else the cached
/// page, or a fetch.
fn load(shown: bool, failed: bool, cached: bool) -> Vec<Effect> {
    use Effect::{FetchDetail, RecordHistory, ShowDetail};
    if shown || failed {
        Vec::new()
    } else if cached {
        vec![RecordHistory, ShowDetail]
    } else {
        vec![FetchDetail]
    }
}

#[cfg(test)]
mod tests;
