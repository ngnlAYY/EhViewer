//! The image search screen's state.
//!
//! The screen keeps the picked image's `Uri`. The select button opens the
//! photo picker and keeps what it returns, so closing the picker without a
//! choice clears the image. The search button shows a snackbar without an
//! image, and otherwise searches with the image's hash.
//!
//! The caller owns the [`State`] and saves it with the screen's instance
//! state; the image is the `Uri`'s text. A recreated screen renders its
//! saved state's [`View`] and keeps its image.

/// What happened on the screen, or to an effect the caller ran.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Action {
    /// The select image button.
    SelectImage,
    /// The photo picker closed: the `Uri` it returned, `None` when nothing
    /// was picked.
    ImagePicked(Option<String>),
    /// The search button.
    Search,
}

/// What the screen renders.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct View {
    /// The picked image's `Uri`, which the screen previews.
    pub image: Option<String>,
}

/// An effect the caller runs, in order.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Effect {
    /// Open the photo picker for an image; report [`Action::ImagePicked`]
    /// when it closes.
    PickImage,
    /// Show the "select an image first" snackbar.
    ShowSelectImageFirst,
    /// Search with the image's hash.
    SearchImage(String),
}

/// The screen's state: the picked image.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct State {
    image: Option<String>,
}

impl State {
    /// A new screen, with no image.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// What the screen renders.
    #[must_use]
    pub fn view(&self) -> View {
        View {
            image: self.image.clone(),
        }
    }

    /// Applies one action and returns the effects to run, in order.
    pub fn update(&mut self, action: Action) -> Vec<Effect> {
        match action {
            Action::SelectImage => vec![Effect::PickImage],
            Action::ImagePicked(image) => {
                self.image = image;
                Vec::new()
            }
            Action::Search => match &self.image {
                Some(image) => vec![Effect::SearchImage(image.clone())],
                None => vec![Effect::ShowSelectImageFirst],
            },
        }
    }
}

#[cfg(test)]
mod tests;
