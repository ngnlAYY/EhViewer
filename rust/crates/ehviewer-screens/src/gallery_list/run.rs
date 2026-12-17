//! The steps of the list's query: the domain's effects, run in order.

use ehviewer_domain::catalog_state::{Action as Cursor, TOPLIST_PAGES};
use ehviewer_domain::screen::gallery_list::{self as steps, Effect};
use ehviewer_domain::screen::shell::destination::Destination;
use ehviewer_domain::search::wrap_tag_keyword;

use super::view::{Dialog, PageRejection};
use super::{Facts, GalleryListModel, Message, SEARCH_BAR_CLOSE, query};
use crate::navigator::{Command, Query};

impl GalleryListModel {
    /// The list shows a new query: the search field and the remembered
    /// category follow it.
    pub(super) fn query_shown(&mut self) {
        let action = steps::Action::QueryShown {
            mode: self.mode(),
            keyword: query::shape(self.query.keyword.as_deref()),
            category: self.query.category,
        };
        self.act(&action, &mut Facts::default());
    }

    pub(super) fn set_query(&mut self, query: Query) {
        self.query = query;
        self.query_shown();
    }

    pub(super) fn act(&mut self, action: &steps::Action, facts: &mut Facts) {
        let effects = steps::update(action).unwrap_or_default();
        self.run(effects, facts);
    }

    pub(super) fn run(&mut self, effects: Vec<Effect>, facts: &mut Facts) {
        let mut effects = effects.into_iter();
        while let Some(effect) = effects.next() {
            let keyword = self.query.keyword.clone().unwrap_or_default();
            match effect {
                Effect::RememberCategory => {
                    let mut options = self.lists.search_options();
                    options.category = self.query.category;
                    self.lists.set_search_options(options);
                    self.search.options = options;
                }
                Effect::ShowKeyword => self.search_text = keyword,
                Effect::ShowUploaderKeyword => {
                    self.search_text = format!("uploader:\"{keyword}\"");
                }
                Effect::ShowTagKeyword => self.search_text = wrap_tag_keyword(&keyword, None),
                Effect::ClearSearchField => self.search_text.clear(),
                Effect::RememberToplist => {
                    self.lists
                        .set_recent_toplist(facts.toplist.as_deref().unwrap_or_default());
                }
                Effect::LoadToplist => {
                    let toplist = query::toplist(facts.toplist.as_deref().unwrap_or_default());
                    self.set_query(toplist);
                }
                Effect::RefreshList => self.refresh(),
                Effect::ShowFab => self.fab_hidden = false,
                Effect::CloseSheet => self.commands.push(Command::CloseSideSheet),
                Effect::NewQuery | Effect::NewSubscriptionQuery => {
                    let subscription = effect == Effect::NewSubscriptionQuery;
                    let options = self.lists.search_options();
                    facts.query = Some(query::search(&facts.text, subscription, &options));
                }
                Effect::ReplaceQuery => {
                    if let Some(query) = facts.query.take() {
                        self.set_query(query);
                    }
                }
                Effect::AwaitSearchBarClosed => {
                    let rest: Vec<Effect> = effects.by_ref().collect();
                    self.await_search_bar(rest, facts.query.take());
                }
                Effect::OpenList => {
                    if let Some(query) = facts.query.take() {
                        self.commands.push(Command::Navigate {
                            destination: Destination::GalleryList(query),
                            single_top: false,
                        });
                    }
                }
                Effect::ShuffleRange => {
                    let range = self.lists.random_range();
                    query::navigate(&mut self.query, &Cursor::Range(range));
                }
                Effect::ResetRange => query::navigate(&mut self.query, &Cursor::Range(0)),
                Effect::AskToplistPage => {
                    self.dialog = Some(Dialog::Page {
                        current: query::page(&self.query),
                        pages: TOPLIST_PAGES,
                        rejection: None,
                    });
                }
                Effect::PickDate => self.dialog = Some(Dialog::Date),
                Effect::RejectInvalidNumber => self.reject(PageRejection::InvalidNumber),
                Effect::RejectOutOfRange => self.reject(PageRejection::OutOfRange),
                Effect::AcceptPage => facts.page = facts.entered,
                Effect::GoToToplistPage => {
                    let page = facts.page.unwrap_or_default();
                    query::navigate(&mut self.query, &Cursor::Page(page));
                }
                Effect::SeekDate => {
                    let date = facts.date.clone().unwrap_or_default();
                    query::navigate(&mut self.query, &Cursor::Seek(date));
                }
                Effect::JumpToLastToplistPage => {
                    query::navigate(&mut self.query, &Cursor::Page(TOPLIST_PAGES));
                }
                Effect::JumpToOldest => {
                    let index = Cursor::Index {
                        cursor: Some("1".to_owned()),
                        forward: false,
                    };
                    query::navigate(&mut self.query, &index);
                }
                // The title and the action buttons are read by the view.
                _ => {}
            }
        }
    }

    pub(super) fn reject(&mut self, reason: PageRejection) {
        if let Some(Dialog::Page { rejection, .. }) = &mut self.dialog {
            *rejection = Some(reason);
        }
    }

    /// Runs `rest` once the search bar has closed.
    pub(super) fn await_search_bar(&mut self, rest: Vec<Effect>, query: Option<Query>) {
        let Some(query) = query else { return };
        self.scope.spawn(&self.searches, async move {
            tokio::time::sleep(SEARCH_BAR_CLOSE).await;
            Message::SearchBarClosed {
                effects: rest,
                query,
            }
        });
    }
}
