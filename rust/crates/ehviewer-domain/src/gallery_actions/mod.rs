//! Comment and tag action menus, vote feedback, vote-status rows and comment
//! anchors.
//!
//! A comment offers copy, block, edit and voting depending on what the
//! server allows the signed-in user. A tag offers search, copy, definition,
//! filter and, for a signed-in user, voting. Every vote is followed by a
//! server refresh, so the decisions here only say what to offer and what to
//! tell the user afterwards.

use crate::comment_display::parse_integer;

/// A vote direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    /// Vote up.
    Up,
    /// Vote down.
    Down,
}

/// One entry of a comment's action menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommentAction {
    /// Copy the comment text.
    Copy,
    /// Block the commenter.
    Block,
    /// Edit the comment.
    Edit,
    /// Vote the comment up.
    VoteUp,
    /// Cancel an up vote.
    CancelVoteUp,
    /// Vote the comment down.
    VoteDown,
    /// Cancel a down vote.
    CancelVoteDown,
    /// Show the vote status rows.
    VoteStatus,
}

/// What the parsed comment allows.
#[allow(
    clippy::struct_excessive_bools,
    reason = "each flag is one server-provided comment capability"
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CommentFacts {
    /// The comment is the uploader's.
    pub uploader: bool,
    /// The current user may edit it.
    pub editable: bool,
    /// Voting up is available.
    pub vote_up_able: bool,
    /// The user already voted up.
    pub vote_up_ed: bool,
    /// Voting down is available.
    pub vote_down_able: bool,
    /// The user already voted down.
    pub vote_down_ed: bool,
    /// The comment has a non-empty vote state text.
    pub has_vote_state: bool,
}

/// The ordered comment menu: copy always; block unless the comment is the
/// uploader's or editable; edit when editable; one entry per available vote
/// direction (cancel when already voted); the vote status when there is one.
#[must_use]
pub fn comment_menu(facts: CommentFacts) -> Vec<CommentAction> {
    let mut actions = vec![CommentAction::Copy];
    if !facts.uploader && !facts.editable {
        actions.push(CommentAction::Block);
    }
    if facts.editable {
        actions.push(CommentAction::Edit);
    }
    if facts.vote_up_able {
        actions.push(if facts.vote_up_ed {
            CommentAction::CancelVoteUp
        } else {
            CommentAction::VoteUp
        });
    }
    if facts.vote_down_able {
        actions.push(if facts.vote_down_ed {
            CommentAction::CancelVoteDown
        } else {
            CommentAction::VoteDown
        });
    }
    if facts.has_vote_state {
        actions.push(CommentAction::VoteStatus);
    }
    actions
}

impl Direction {
    /// The vote value sent for a comment: 1 up, -1 down.
    #[must_use]
    pub const fn comment_vote(self) -> i32 {
        match self {
            Self::Up => 1,
            Self::Down => -1,
        }
    }
}

/// What a comment vote did, told once the vote and the refresh both succeed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoteFeedback {
    /// Voted up.
    VotedUp,
    /// Cancelled the up vote.
    CancelledUp,
    /// Voted down.
    VotedDown,
    /// Cancelled the down vote.
    CancelledDown,
}

/// Feedback for a vote in `direction` whose answer carries `result_vote`:
/// a non-zero result means the vote stands, zero means it was cancelled.
#[must_use]
pub const fn vote_feedback(direction: Direction, result_vote: i32) -> VoteFeedback {
    match (direction, result_vote != 0) {
        (Direction::Up, true) => VoteFeedback::VotedUp,
        (Direction::Up, false) => VoteFeedback::CancelledUp,
        (Direction::Down, true) => VoteFeedback::VotedDown,
        (Direction::Down, false) => VoteFeedback::CancelledDown,
    }
}

/// One entry of a tag's action menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TagAction {
    /// Search the tag.
    Search,
    /// Copy the tag.
    Copy,
    /// Copy the translation.
    CopyTranslation,
    /// Open the definition of the raw value.
    Definition,
    /// Add a tag filter.
    Filter,
    /// Vote the tag in the direction.
    Vote(Direction),
    /// Withdraw the user's existing vote in the direction.
    Withdraw(Direction),
}

impl TagAction {
    /// The vote value the action sends: 1 or -1 for a vote; a withdrawal
    /// sends the opposite of the vote it removes. Other actions send none.
    #[must_use]
    pub const fn vote_value(self) -> Option<i32> {
        match self {
            Self::Vote(Direction::Up) | Self::Withdraw(Direction::Down) => Some(1),
            Self::Vote(Direction::Down) | Self::Withdraw(Direction::Up) => Some(-1),
            _ => None,
        }
    }
}

/// A tag's menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagMenu<'a> {
    /// The tag after its first colon, or the whole tag without one.
    pub raw: &'a str,
    /// The ordered entries.
    pub actions: Vec<TagAction>,
}

/// The tag menu: search, copy, copy translation (only when the translation
/// differs from the raw value), definition and filter; a signed-in user
/// also gets both votes when the tag has no vote of theirs, else a
/// withdrawal of the vote `vote` names.
#[must_use]
pub fn tag_menu<'a>(
    tag: &'a str,
    translation: &str,
    signed_in: bool,
    vote: Option<Direction>,
) -> TagMenu<'a> {
    let raw = tag.split_once(':').map_or(tag, |(_, raw)| raw);
    let mut actions = vec![TagAction::Search, TagAction::Copy];
    if raw != translation {
        actions.push(TagAction::CopyTranslation);
    }
    actions.extend([TagAction::Definition, TagAction::Filter]);
    if signed_in {
        match vote {
            None => actions.extend([
                TagAction::Vote(Direction::Up),
                TagAction::Vote(Direction::Down),
            ]),
            Some(direction) => actions.push(TagAction::Withdraw(direction)),
        }
    }
    TagMenu { raw, actions }
}

/// One vote-status row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VoteRow<'a> {
    /// The voter's name.
    pub name: &'a str,
    /// The vote text, empty when the segment has no space.
    pub vote: &'a str,
}

/// Whether `unit` is whitespace: the control separators U+0009 to U+000D and
/// U+001C to U+001F, and every space, line and paragraph separator
/// (including the no-break spaces).
const fn is_whitespace(unit: char) -> bool {
    matches!(
        unit,
        '\u{9}'..='\u{d}'
            | '\u{1c}'..='\u{20}'
            | '\u{a0}'
            | '\u{1680}'
            | '\u{2000}'..='\u{200a}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{202f}'
            | '\u{205f}'
            | '\u{3000}'
    )
}

fn trim(text: &str) -> &str {
    text.trim_matches(is_whitespace)
}

/// The vote-status rows of a vote state text: split on every comma (keeping
/// empty segments), trim each segment, then split it at its last ASCII
/// space into the name and the vote, both trimmed; a segment without a
/// space is a name with an empty vote.
#[must_use]
pub fn vote_status(text: &str) -> Vec<VoteRow<'_>> {
    text.split(',')
        .map(|segment| {
            let segment = trim(segment);
            match segment.rfind(' ') {
                None => VoteRow {
                    name: segment,
                    vote: "",
                },
                Some(space) => VoteRow {
                    name: trim(&segment[..space]),
                    vote: trim(&segment[space + 1..]),
                },
            }
        })
        .collect()
}

/// What a clicked comment URL means.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Anchor {
    /// Not a `#c` comment anchor; the URL continues to ordinary navigation.
    NotAnchor,
    /// A `#c` anchor whose id does not parse or is not in the list.
    Missing,
    /// The first list index holding the anchored comment id.
    Index(usize),
}

/// Resolves a clicked comment URL against the listed comment ids. The id
/// after `#c` is a signed 64-bit integer whose digits may be any decimal
/// digits.
#[must_use]
pub fn comment_anchor(url: &str, ids: &[i64]) -> Anchor {
    let Some(id) = url.strip_prefix("#c") else {
        return Anchor::NotAnchor;
    };
    parse_integer(id)
        .and_then(|id| ids.iter().position(|value| *value == id))
        .map_or(Anchor::Missing, Anchor::Index)
}

#[cfg(test)]
mod tests;
