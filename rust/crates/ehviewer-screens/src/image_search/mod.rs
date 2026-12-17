//! The image search screen's model: the picked image and the search with
//! its fingerprint.
//!
//! The picker opens through the platform's [`Effects`](ehviewer_effects::port::Effects)
//! and answers by ticket. The search reads the picked image's fingerprint
//! through the host and opens the list of the galleries the site finds for it.
//! The decisions are `ehviewer_domain::screen::image_search`'s.

use std::sync::Arc;

use ehviewer_domain::screen::image_search::{Action, Effect, State};
use ehviewer_domain::screen::shell::destination::{Destination, Links};
use ehviewer_effects::event::Event;
use ehviewer_effects::request::Request;
use ehviewer_net::gallery::site_links::SiteLinks;

use crate::env::{Failure, Searches};
use crate::navigator::{Answer, Command, Context, Model, Saved, Tag};
use crate::scope::{Scope, Slot};
use crate::view::Changes;

/// A message the screen shows and forgets.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Notice {
    /// The search button was tapped without an image.
    SelectImageFirst,
    /// The picked image could not be read.
    Unreadable(Failure),
}

/// What the screen shows.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct View {
    /// The picked image's address, which the screen previews.
    pub image: Option<String>,
    /// Whether a search is reading the image.
    pub searching: bool,
    /// The message being shown.
    pub notice: Option<Notice>,
}

enum Message {
    Hashed(Result<String, Failure>),
}

/// The model of the image search screen.
pub struct ImageSearchModel {
    searches: Arc<dyn Searches>,
    state: State,
    scope: Scope<Message>,
    hashes: Slot,
    picking: Option<Tag>,
    next_tag: Tag,
    searching: bool,
    notice: Option<Notice>,
    commands: Vec<Command>,
    changes: Changes,
}

impl ImageSearchModel {
    /// The screen, with the image it kept across a restart.
    #[must_use]
    pub fn new(context: &Context, saved: Option<&Saved>) -> Self {
        let mut state = State::new();
        if let Some(Saved::ImageSearch(Some(image))) = saved {
            state.update(Action::ImagePicked(Some(image.clone())));
        }
        Self {
            searches: context.env.searches(),
            state,
            scope: Scope::new(context.env.handle()),
            hashes: Slot::default(),
            picking: None,
            next_tag: 0,
            searching: false,
            notice: None,
            commands: Vec::new(),
            changes: context.changes.clone(),
        }
    }

    /// What the screen shows.
    #[must_use]
    pub fn view(&self) -> View {
        View {
            image: self.state.view().image,
            searching: self.searching,
            notice: self.notice.clone(),
        }
    }

    /// The select image button: opens the picker.
    pub fn select_image(&mut self) {
        self.act(Action::SelectImage);
    }

    /// The search button: searches with the picked image.
    pub fn search(&mut self) {
        if !self.searching {
            self.act(Action::Search);
        }
    }

    /// The message was read.
    pub fn dismiss_notice(&mut self) {
        self.notice = None;
        self.changes.bump();
    }

    fn act(&mut self, action: Action) {
        for effect in self.state.update(action) {
            match effect {
                Effect::PickImage => {
                    let tag = self.next_tag;
                    self.next_tag += 1;
                    self.picking = Some(tag);
                    self.commands.push(Command::Platform {
                        request: Request::PickImage,
                        tag,
                    });
                }
                Effect::ShowSelectImageFirst => self.notice = Some(Notice::SelectImageFirst),
                Effect::SearchImage(image) => {
                    self.searching = true;
                    let searches = Arc::clone(&self.searches);
                    self.scope.spawn(&self.hashes, async move {
                        Message::Hashed(searches.image_hash(image).await)
                    });
                }
            }
        }
        self.changes.bump();
    }
}

impl Model for ImageSearchModel {
    fn saved(&self) -> Saved {
        Saved::ImageSearch(self.state.view().image)
    }

    fn pump(&mut self) -> Vec<Command> {
        while let Some(Message::Hashed(result)) = self.scope.try_next() {
            self.searching = false;
            match result {
                Ok(hash) => self.commands.push(Command::Navigate {
                    destination: Destination::GalleryList(SiteLinks.image_search_list(&hash)),
                    single_top: false,
                }),
                Err(failure) => self.notice = Some(Notice::Unreadable(failure)),
            }
            self.changes.bump();
        }
        std::mem::take(&mut self.commands)
    }

    fn answered(&mut self, tag: Tag, answer: Answer) {
        if self.picking != Some(tag) {
            return;
        }
        self.picking = None;
        match answer {
            Answer::Event(Event::Picked { uri, .. }) => {
                let image = uri.map(|uri| uri.as_str().to_owned());
                self.act(Action::ImagePicked(image));
            }
            Answer::Done | Answer::Failed(_) | Answer::Event(_) => {}
        }
    }
}

#[cfg(test)]
mod tests;
