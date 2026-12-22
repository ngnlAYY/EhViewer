//! The records of the comments screen's surface.

use super::super::rows::RowPatch;

/// A run of a comment's text, or an image in it.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Enum)]
pub enum BodyRun {
    /// Text in one style.
    Text {
        /// The text, line breaks included.
        text: String,
        /// Whether it is bold.
        bold: bool,
        /// Whether it is italic.
        italic: bool,
        /// Whether it is underlined.
        underline: bool,
        /// Whether it is struck through.
        strike: bool,
        /// The address a tap opens.
        link: Option<String>,
    },
    /// An image, loaded from its address.
    Image {
        /// The image's address.
        url: String,
        /// The address a tap opens.
        link: Option<String>,
        /// The width it shows at, in pixels.
        width: u32,
        /// The height it shows at, in pixels.
        height: u32,
    },
}

/// A comment as the cards show it.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct CommentCard {
    /// The comment's identifier, the key of the row.
    pub id: i64,
    /// The commenter, with the uploader's mark.
    pub user: String,
    /// How long ago the comment was posted.
    pub time: String,
    /// The comment's body.
    pub body: Vec<BodyRun>,
    /// The vote score, signed; empty for the uploader's comment and a zero score.
    pub score: String,
    /// The time of the last edit in the catalog's texts; empty when never edited.
    pub edited: String,
}

/// The room the list leaves below the last comment.
#[derive(Clone, Copy, Debug, Eq, PartialEq, uniffi::Enum)]
pub enum CommentsPadding {
    /// The open composer's height.
    Composer,
    /// The composer's smallest height.
    Minimum,
    /// None.
    None,
}

/// What a comment offers.
#[derive(Clone, Copy, Debug, Eq, PartialEq, uniffi::Enum)]
pub enum CommentAction {
    /// Copy the text.
    Copy,
    /// Block the commenter.
    Block,
    /// Edit the comment.
    Edit,
    /// Vote up.
    VoteUp,
    /// Cancel the up vote.
    CancelVoteUp,
    /// Vote down.
    VoteDown,
    /// Cancel the down vote.
    CancelVoteDown,
    /// Show who voted.
    VoteStatus,
}

/// A row of the comment's action menu.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct CommentActionRow {
    /// The action.
    pub action: CommentAction,
    /// The row's text.
    pub label: String,
}

/// A voter of a comment.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct VoterRow {
    /// The voter's name.
    pub name: String,
    /// The vote's text.
    pub vote: String,
}

/// A dialog of the comments screen.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Enum)]
pub enum CommentsDialog {
    /// The actions of the tapped comment; answered with `pick_action`.
    Actions {
        /// The rows.
        rows: Vec<CommentActionRow>,
    },
    /// Blocking the commenter; answered with `confirm`.
    ConfirmBlock {
        /// The question.
        message: String,
    },
    /// Who voted on the comment.
    VoteStatus {
        /// The voters.
        rows: Vec<VoterRow>,
    },
}

/// What the comments screen shows.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "each flag is an independent state of the screen"
)]
pub struct CommentsSnapshot {
    /// The comments `patch` places, in order.
    pub comments: Vec<CommentCard>,
    /// Where the comments go in the list the caller holds.
    pub patch: RowPatch,
    /// Whether the more button shows.
    pub has_more: bool,
    /// The more button's text.
    pub more_text: String,
    /// Whether the reply button shows.
    pub offer_reply: bool,
    /// The room below the comments.
    pub padding: CommentsPadding,
    /// Whether the composer is open.
    pub commenting: bool,
    /// The draft's text.
    pub draft: String,
    /// The draft's styles.
    pub draft_spans: Vec<DraftSpan>,
    /// The entries the composer's text menu adds for a selection.
    pub formats: Vec<FormatEntry>,
    /// Whether the more button's progress indicator shows.
    pub loading_more: bool,
    /// Whether the pull's refresh indicator shows.
    pub refreshing: bool,
    /// The dialog.
    pub dialog: Option<CommentsDialog>,
    /// The message being shown.
    pub notice: Option<String>,
}

/// A style of the draft.
#[derive(Clone, Copy, Debug, Eq, PartialEq, uniffi::Enum)]
pub enum DraftStyle {
    /// Bold.
    Bold,
    /// Italic.
    Italic,
    /// Underlined.
    Underline,
    /// Struck through.
    Strikethrough,
}

/// A styled range of the draft, in UTF-16 units.
#[derive(Clone, Copy, Debug, Eq, PartialEq, uniffi::Record)]
pub struct DraftSpan {
    /// The style.
    pub style: DraftStyle,
    /// The first unit.
    pub start: u32,
    /// The unit after the last.
    pub end: u32,
}

/// A format the composer's text menu applies to the selection.
#[derive(Clone, Copy, Debug, Eq, PartialEq, uniffi::Enum)]
pub enum DraftFormat {
    /// Bold.
    Bold,
    /// Italic.
    Italic,
    /// Underlined, in place of a strikethrough.
    Underline,
    /// Struck through, in place of an underline.
    Strikethrough,
    /// No style.
    Plain,
}

/// An entry of the composer's text menu.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct FormatEntry {
    /// The format it applies.
    pub format: DraftFormat,
    /// Its text.
    pub label: String,
}
