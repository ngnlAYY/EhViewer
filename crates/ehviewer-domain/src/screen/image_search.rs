//! The image search screen's state: the original `ImageSearchScreen.kt`.
//!
//! The original saves the picked image's `Uri` with `rememberSaveable`. The
//! select button opens the photo picker and keeps what it returns, so closing
//! the picker without a choice clears the image. The search button shows a
//! snackbar without an image, and otherwise searches with the image's hash.
//!
//! Android keeps the state between calls as opaque bytes, saved with the
//! screen's instance state, and sends the image as the `Uri`'s text. A
//! recreated screen sends `restore` and keeps its image.

use serde::{Deserialize, Serialize};
use serde_bytes::ByteBuf;

use crate::contracts::{ApiEnvelope, RustError};

/// The V1 contract version.
pub const API_VERSION: u8 = 1;
/// The envelope's module name.
pub const MODULE: &str = "imageSearchScreen";
/// The largest request accepted, in CBOR bytes: the state and a picked
/// image's `Uri`.
pub const MAX_REQUEST_BYTES: usize = 64 * 1024;
const INVALID_REQUEST: &str = "Invalid image search screen request";
const INVALID_STATE: &str = "Invalid image search screen state";

/// What happened on the screen, or to an effect Android ran.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ImageSearchScreenAction {
    /// A new screen; the only action without a state.
    Start,
    /// Android recreated the screen from its saved state.
    Restore,
    /// The select image button.
    SelectImage,
    /// The photo picker closed: `image` is what it returned, absent when
    /// nothing was picked.
    ImagePicked,
    /// The search button.
    Search,
}

/// A V1 request.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageSearchScreenRequest {
    /// Protocol version.
    pub version: u8,
    /// The state the previous answer gave; absent only for `start`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<ByteBuf>,
    /// What happened.
    pub action: ImageSearchScreenAction,
    /// `imagePicked`: the picked image's `Uri`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
}

/// What Compose renders.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageSearchScreenView {
    /// The picked image's `Uri`, which the screen previews.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
}

/// An effect Android runs, in order.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ImageSearchScreenEffectKind {
    /// Open the photo picker for an image; report `imagePicked` when it
    /// closes.
    PickImage,
    /// Show the "select an image first" snackbar.
    ShowSelectImageFirst,
    /// Search with `image`'s hash.
    SearchImage,
}

/// One effect.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageSearchScreenEffect {
    /// What to run.
    pub kind: ImageSearchScreenEffectKind,
    /// `searchImage`: the image to search with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
}

/// A V1 answer.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageSearchScreenPlan {
    /// The next state, for the next request.
    pub state: ByteBuf,
    /// What Compose renders.
    pub view: ImageSearchScreenView,
    /// What Android runs, in order.
    pub effects: Vec<ImageSearchScreenEffect>,
}

/// The bytes Android keeps, in CBOR.
#[derive(Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct ImageSearchState {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    image: Option<String>,
}

/// Runs one V1 request.
#[must_use]
pub fn build_envelope(request: &ImageSearchScreenRequest) -> ApiEnvelope<ImageSearchScreenPlan> {
    match plan(request) {
        Ok(plan) => ApiEnvelope::ok(API_VERSION, MODULE, plan),
        Err(message) => ApiEnvelope::err(API_VERSION, MODULE, RustError::Error(message.to_owned())),
    }
}

fn plan(request: &ImageSearchScreenRequest) -> Result<ImageSearchScreenPlan, &'static str> {
    if request.version != API_VERSION
        || (request.image.is_some() && request.action != ImageSearchScreenAction::ImagePicked)
    {
        return Err(INVALID_REQUEST);
    }
    let mut state = match (request.action, request.state.as_deref()) {
        (ImageSearchScreenAction::Start, None) => ImageSearchState::default(),
        (ImageSearchScreenAction::Start, Some(_)) | (_, None) => return Err(INVALID_REQUEST),
        (_, Some(bytes)) => serde_cbor::from_slice(bytes).map_err(|_| INVALID_STATE)?,
    };
    let effect = |kind, image| vec![ImageSearchScreenEffect { kind, image }];
    let effects = match request.action {
        ImageSearchScreenAction::Start | ImageSearchScreenAction::Restore => Vec::new(),
        ImageSearchScreenAction::SelectImage => {
            effect(ImageSearchScreenEffectKind::PickImage, None)
        }
        ImageSearchScreenAction::ImagePicked => {
            state.image.clone_from(&request.image);
            Vec::new()
        }
        ImageSearchScreenAction::Search => match &state.image {
            Some(image) => effect(
                ImageSearchScreenEffectKind::SearchImage,
                Some(image.clone()),
            ),
            None => effect(ImageSearchScreenEffectKind::ShowSelectImageFirst, None),
        },
    };
    Ok(ImageSearchScreenPlan {
        state: ByteBuf::from(serde_cbor::to_vec(&state).map_err(|_| INVALID_STATE)?),
        view: ImageSearchScreenView { image: state.image },
        effects,
    })
}

#[cfg(test)]
mod tests;
