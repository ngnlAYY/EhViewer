//! The search bar inside a list screen: its field, its work and the inputs
//! every such screen takes.

use super::{Bar, Loaded, Offer, Step};
use crate::base::Base;
use crate::scope::Slot;

/// The answer of work a bar started.
pub(crate) enum Answered<P> {
    /// The suggestions loaded.
    Suggestions(Loaded<P>),
    /// A write of the recorded searches ended.
    Written,
}

/// What the user does with a search bar.
pub enum Input<'a> {
    /// The bar expands or collapses.
    Expanded(bool),
    /// The field's text changed.
    TextChanged(&'a str),
    /// The keyboard's search action with the field's text.
    Submitted(&'a str),
    /// The suggestion at the row was tapped.
    Tapped(usize),
    /// The delete button of the recorded search at the row.
    DeleteTapped(usize),
    /// The question whether to delete a recorded search was answered; the
    /// search to delete, when it was confirmed.
    DeleteAnswered(Option<String>),
}

/// The search bar of a list screen.
///
/// A screen provides [`search_input`](Self::search_input),
/// [`take_search_question`](Self::take_search_question) and
/// [`open_image_search`](Self::open_image_search); the rest names each input.
pub trait Searching {
    /// Gives `input` to the bar and runs what it asks of the screen.
    fn search_input(&mut self, input: Input<'_>);

    /// Takes the recorded search the screen asks whether to delete, closing
    /// the dialog.
    fn take_search_question(&mut self) -> Option<String>;

    /// The image search button: opens the image search screen.
    fn open_image_search(&mut self);

    /// The bar expands or collapses. Expanding loads the suggestions of the
    /// field's text.
    fn set_search_expanded(&mut self, expanded: bool) {
        self.search_input(Input::Expanded(expanded));
    }

    /// The field's text changed. While the bar is expanded the suggestions
    /// follow it.
    fn search_text_changed(&mut self, text: &str) {
        self.search_input(Input::TextChanged(text));
    }

    /// The keyboard's search action with the field's `text`: the bar
    /// collapses, the search is recorded and applies.
    fn search_submitted(&mut self, text: &str) {
        self.search_input(Input::Submitted(text));
    }

    /// The suggestion at `row` was tapped.
    fn suggestion_tapped(&mut self, row: usize) {
        self.search_input(Input::Tapped(row));
    }

    /// The delete button of the recorded search at `row`; the screen asks
    /// before it deletes.
    fn suggestion_delete_tapped(&mut self, row: usize) {
        self.search_input(Input::DeleteTapped(row));
    }

    /// The answer to the question whether to delete a recorded search.
    fn answer_search_delete(&mut self, confirmed: bool) {
        if let Some(keyword) = self.take_search_question() {
            self.search_input(Input::DeleteAnswered(confirmed.then_some(keyword)));
        }
    }
}

/// A screen's search bar with the text of its field and the slots of its work.
pub(crate) struct BarHost<P> {
    pub(crate) bar: Bar<P>,
    /// The search field's text.
    pub(crate) text: String,
    suggestions: Slot,
    writes: Slot,
}

impl<P: Offer> BarHost<P> {
    pub(crate) fn new(bar: Bar<P>, text: String) -> Self {
        Self {
            bar,
            text,
            suggestions: Slot::default(),
            writes: Slot::default(),
        }
    }

    /// Takes `input`; returns what the screen runs for it, in order.
    pub(crate) fn apply(&mut self, input: Input<'_>) -> Vec<Step<P>> {
        match input {
            Input::Expanded(expanded) => self.bar.set_expanded(expanded, &self.text),
            Input::TextChanged(text) => {
                text.clone_into(&mut self.text);
                self.bar.text_changed(text)
            }
            Input::Submitted(text) => {
                text.clone_into(&mut self.text);
                self.bar.submitted(text)
            }
            Input::Tapped(row) => self.bar.tapped(row, &self.text),
            Input::DeleteTapped(row) => self.bar.delete_tapped(row),
            Input::DeleteAnswered(keyword) => {
                keyword.map_or_else(Vec::new, |keyword| self.bar.delete_confirmed(keyword))
            }
        }
    }

    /// Runs `step` on `base` when it is work of the bar, whose answer comes as
    /// the message `message` makes; any other step is the screen's to run.
    pub(crate) fn perform<M: Send + 'static>(
        &self,
        step: Step<P>,
        base: &mut Base<M>,
        message: fn(Answered<P>) -> M,
    ) -> Option<Step<P>> {
        match step {
            Step::Load(load) => {
                base.spawn(&self.suggestions, async move {
                    message(Answered::Suggestions(load.await))
                });
                None
            }
            Step::Write(write) => {
                base.spawn(&self.writes, async move {
                    write.await;
                    message(Answered::Written)
                });
                None
            }
            step => Some(step),
        }
    }
}
