//! The intents the shell receives and how it opens them.

use super::{Effect, State};
use ehviewer_domain::destination::{Destination, Links, url_destination};

/// How many characters of a shared text become the search keyword. The screen
/// saves its keyword several times over in the activity's instance state, and
/// an unbounded one overflows the binder transaction that carries it, which
/// ends the process. The site refuses far shorter searches.
const MAX_SHARED_KEYWORD: usize = 1_000;

/// The data of a view intent, classified by its scheme.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Uri {
    /// A `file` URI: the reader opens its path.
    File {
        /// The file path.
        path: String,
    },
    /// A `content` URI: the reader opens its text.
    Content {
        /// The URI text.
        text: String,
    },
    /// Any other URI: the shell reads it as a site URL.
    Other {
        /// The URI text.
        text: String,
    },
}

/// What a send intent carries.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Shared {
    /// Plain text, a keyword or a URL; `None` when the extra is missing.
    Text(Option<String>),
    /// An image stream by its URI text; `None` when the extra is missing.
    Image(Option<String>),
    /// Any other type, or none.
    Other,
}

/// An intent the activity receives.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Intent {
    /// The launcher's start intent.
    Main,
    /// A view intent.
    View(Option<Uri>),
    /// A send intent.
    Send(Shared),
    /// The download notification's intent.
    StartDownloadScene {
        /// The download service is cleared before the downloads open.
        clear_download_service: bool,
    },
    /// An intent with any other action.
    Other,
}

/// What an intent waits for before the next one is handled.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Wait {
    /// The URL text dialog.
    UrlText,
    /// The image hash.
    ImageHash,
}

impl State {
    /// Handles queued intents one at a time while the collector runs, until
    /// one waits for the caller.
    pub(super) fn drain_intents<K: Links>(
        &mut self,
        links: &K,
        effects: &mut Vec<Effect<K::List>>,
    ) {
        while self.collecting && self.intent_wait.is_none() {
            let Some(intent) = self.intents.pop_front() else {
                break;
            };
            self.handle_intent(links, intent, effects);
        }
    }

    fn handle_intent<K: Links>(
        &mut self,
        links: &K,
        intent: Intent,
        effects: &mut Vec<Effect<K::List>>,
    ) {
        match intent {
            Intent::View(Some(Uri::File { path: source } | Uri::Content { text: source })) => {
                effects.push(Effect::Navigate {
                    destination: Destination::ReaderArchive { source },
                    single_top: true,
                });
            }
            Intent::View(Some(Uri::Other { text })) => {
                if let Some(destination) = url_destination(links, &text) {
                    effects.push(navigate(destination));
                } else {
                    self.intent_wait = Some(Wait::UrlText);
                    self.open_dialog(super::Dialog::UrlText, effects);
                    effects.push(Effect::PromptUrlText { initial: text });
                }
            }
            Intent::Send(Shared::Text(Some(keyword))) => {
                let destination = url_destination(links, &keyword).unwrap_or_else(|| {
                    let end = keyword
                        .char_indices()
                        .nth(MAX_SHARED_KEYWORD)
                        .map_or(keyword.len(), |(end, _)| end);
                    Destination::GalleryList(links.keyword_list(&keyword[..end]))
                });
                effects.push(navigate(destination));
            }
            Intent::Send(Shared::Image(Some(stream))) => {
                self.intent_wait = Some(Wait::ImageHash);
                effects.push(Effect::HashImage { stream });
            }
            Intent::Main | Intent::Other | Intent::View(None) | Intent::Send(_) => {}
            Intent::StartDownloadScene {
                clear_download_service,
            } => {
                if clear_download_service {
                    effects.push(Effect::ClearDownloadService);
                }
                effects.push(navigate(Destination::Downloads));
            }
        }
    }
}

const fn navigate<L>(destination: Destination<L>) -> Effect<L> {
    Effect::Navigate {
        destination,
        single_top: false,
    }
}

#[cfg(test)]
mod tests;
