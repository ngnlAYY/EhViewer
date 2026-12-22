//! A gallery list's paging: the page source's decisions.
//!
//! A toplist is paged by number. A load with a key goes to the page the key
//! numbers; the first load, which has none, stays on the query's page; the
//! pages around a loaded page are its neighbours by number
//! (`ehviewer_domain::catalog_state`). Any other list is paged by the site's links:
//! a load before a page moves the query to the galleries before the key, a
//! load after it to the galleries after the key, a first load with a key
//! starts before it and one without loads the query as it is; the loaded
//! page brings the links to the pages around it.
//!
//! Nothing is kept between loads: the plan depends only on the kind of load
//! and on whether the list is paged by number. The key, the query and the
//! galleries stay with the caller.

/// The paging library's kinds of load. A load before or after a page always
/// has a key: a page number, or the gallery the page starts or ends with.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Load {
    /// The first load, or a reload; `keyed` says whether it has a key.
    Refresh {
        /// Whether the load has a key.
        keyed: bool,
    },
    /// A load before the first page loaded.
    Prepend,
    /// A load after the last page loaded.
    Append,
}

/// What the caller runs, in order.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Effect {
    /// Move the query to the page the key numbers.
    GoToPage,
    /// Move the query to the galleries before the key.
    IndexBefore,
    /// Move the query to the galleries after the key.
    IndexAfter,
    /// Load the query's page; the pages around it are its neighbours by
    /// number.
    LoadNumberedPage,
    /// Load the query's page; the pages around it are the ones it links to.
    LoadLinkedPage,
}

/// Plans one load; `numbered` says whether the list is paged by number, as a
/// toplist is.
#[must_use]
pub fn update(load: Load, numbered: bool) -> Vec<Effect> {
    use Effect::{GoToPage, IndexAfter, IndexBefore, LoadLinkedPage, LoadNumberedPage};
    match (numbered, load) {
        (true, Load::Refresh { keyed: false }) => vec![LoadNumberedPage],
        (true, _) => vec![GoToPage, LoadNumberedPage],
        (false, Load::Refresh { keyed: true } | Load::Prepend) => {
            vec![IndexBefore, LoadLinkedPage]
        }
        (false, Load::Append) => vec![IndexAfter, LoadLinkedPage],
        (false, Load::Refresh { keyed: false }) => vec![LoadLinkedPage],
    }
}

#[cfg(test)]
mod tests;
