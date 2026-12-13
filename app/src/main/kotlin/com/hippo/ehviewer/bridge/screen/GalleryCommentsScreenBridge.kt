@file:OptIn(kotlinx.serialization.ExperimentalSerializationApi::class)

package com.hippo.ehviewer.bridge.screen

import com.hippo.ehviewer.bridge.ApiEnvelope
import com.hippo.ehviewer.bridge.RustFailureException
import com.hippo.ehviewer.bridge.invokeRustCborBytes
import com.hippo.ehviewer.bridge.rustCbor
import java.nio.ByteBuffer
import kotlinx.serialization.EncodeDefault
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.encodeToByteArray

/** What happened on the gallery comments, or to an effect Android ran. */
@Serializable
internal enum class CommentsAction {
  /** The screen shows. */
  @SerialName("screenShown") SCREEN_SHOWN,

  /** The reply button. */
  @SerialName("replyTapped") REPLY_TAPPED,

  /** Back was pressed while the composer was open. */
  @SerialName("composerDismissed") COMPOSER_DISMISSED,

  /** The send button. */
  @SerialName("sendTapped") SEND_TAPPED,

  /** The post ran. */
  @SerialName("commentPosted") COMMENT_POSTED,

  /** A comment was tapped. */
  @SerialName("commentTapped") COMMENT_TAPPED,

  /** Copy was picked. */
  @SerialName("copyPicked") COPY_PICKED,

  /** Block was picked. */
  @SerialName("blockPicked") BLOCK_PICKED,

  /** Edit was picked. */
  @SerialName("editPicked") EDIT_PICKED,

  /** A vote, or withdrawing one, was picked. */
  @SerialName("votePicked") VOTE_PICKED,

  /** The vote ran. */
  @SerialName("voteCast") VOTE_CAST,

  /** The comments reloaded after a vote. */
  @SerialName("voteReloaded") VOTE_RELOADED,

  /** The vote details were picked. */
  @SerialName("voteStatusPicked") VOTE_STATUS_PICKED,

  /** The more button. */
  @SerialName("moreTapped") MORE_TAPPED,

  /** The list was pulled down. */
  @SerialName("pulled") PULLED,

  /** An author's name was tapped. */
  @SerialName("authorTapped") AUTHOR_TAPPED,

  /** A link was tapped. */
  @SerialName("linkTapped") LINK_TAPPED,

  /** The link is not one of this gallery's pages. */
  @SerialName("readerDeclined") READER_DECLINED,

  /** No screen of the app opens the link. */
  @SerialName("appDeclined") APP_DECLINED,
}

/** V1 request: each action carries only the facts its step reads. */
@Serializable
internal class CommentsRequest(
  @EncodeDefault val version: Int = 1,
  val action: CommentsAction,
  val signedIn: Boolean = false,
  val commenting: Boolean = false,
  val hasMore: Boolean = false,
  val editing: Boolean = false,
  val failed: Boolean = false,
  val named: Boolean = false,
  val anchor: Boolean = false,
  val found: Boolean = false,
)

/** What Android runs, in order. */
@Serializable
internal enum class CommentsEffect {
  /** Show the reply button. */
  @SerialName("offerReply") OFFER_REPLY,

  /** Leave room below the comments for the open composer. */
  @SerialName("padForComposer") PAD_FOR_COMPOSER,

  /** Leave the composer's smallest height free below the comments. */
  @SerialName("padMinimum") PAD_MINIMUM,

  /** Empty the draft; it edits no comment any more. */
  @SerialName("clearDraft") CLEAR_DRAFT,

  /** Open the composer. */
  @SerialName("openComposer") OPEN_COMPOSER,

  /** Close the composer. */
  @SerialName("closeComposer") CLOSE_COMPOSER,

  /** Clear the focus. */
  @SerialName("clearFocus") CLEAR_FOCUS,

  /** Post the draft; report [CommentsAction.COMMENT_POSTED]. */
  @SerialName("postComment") POST_COMMENT,

  /** Show the comments the post got back. */
  @SerialName("showComments") SHOW_COMMENTS,

  /** Say the comment was posted. */
  @SerialName("sayPosted") SAY_POSTED,

  /** Say the comment was edited. */
  @SerialName("sayEdited") SAY_EDITED,

  /** Say the comment could not be posted, and why. */
  @SerialName("sayPostFailed") SAY_POST_FAILED,

  /** Say the comment could not be edited, and why. */
  @SerialName("sayEditFailed") SAY_EDIT_FAILED,

  /** Offer the comment's actions; report the one picked. */
  @SerialName("pickAction") PICK_ACTION,

  /** Copy the comment's text. */
  @SerialName("copyText") COPY_TEXT,

  /** Ask to block the commenter; go on once confirmed. */
  @SerialName("confirmBlock") CONFIRM_BLOCK,

  /** Store a filter for the commenter. */
  @SerialName("rememberFilter") REMEMBER_FILTER,

  /** Hide the commenter's comments. */
  @SerialName("hideCommenter") HIDE_COMMENTER,

  /** Say the filter was added. */
  @SerialName("sayFilterAdded") SAY_FILTER_ADDED,

  /** Load the comment into the draft, which then edits it. */
  @SerialName("loadDraft") LOAD_DRAFT,

  /** Cast the picked vote; report [CommentsAction.VOTE_CAST]. */
  @SerialName("castVote") CAST_VOTE,

  /** Reload every comment; report [CommentsAction.VOTE_RELOADED]. */
  @SerialName("reloadAfterVote") RELOAD_AFTER_VOTE,

  /** Say what the vote did. */
  @SerialName("sayVoted") SAY_VOTED,

  /** Say the vote failed. */
  @SerialName("sayVoteFailed") SAY_VOTE_FAILED,

  /** Show who voted on the comment, and how. */
  @SerialName("showVoteStatus") SHOW_VOTE_STATUS,

  /** Show the more button's progress indicator. */
  @SerialName("showLoadingMore") SHOW_LOADING_MORE,

  /** Reload every comment; a failed load changes nothing. */
  @SerialName("reloadAll") RELOAD_ALL,

  /** Hide the more button's progress indicator. */
  @SerialName("hideLoadingMore") HIDE_LOADING_MORE,

  /** Show the pull's refresh indicator. */
  @SerialName("showRefreshing") SHOW_REFRESHING,

  /** Hide the pull's refresh indicator. */
  @SerialName("hideRefreshing") HIDE_REFRESHING,

  /** List the author's uploads. */
  @SerialName("listUploads") LIST_UPLOADS,

  /** Scroll to the anchored comment. */
  @SerialName("scrollToComment") SCROLL_TO_COMMENT,

  /** Open the reader at the link's page; report [CommentsAction.READER_DECLINED] otherwise. */
  @SerialName("openInReader") OPEN_IN_READER,

  /** Open the app's screen for the link; report [CommentsAction.APP_DECLINED] otherwise. */
  @SerialName("openInApp") OPEN_IN_APP,

  /** Open the link in the browser. */
  @SerialName("openInBrowser") OPEN_IN_BROWSER,
}

/** V1 answer: the effects to run in order. */
@Serializable internal class CommentsPlan(val effects: List<CommentsEffect>)

/** The V1 native call. */
internal typealias GalleryCommentsCall = (ByteBuffer, Int) -> ByteArray

/** The library's `eh_domain::screen::gallery_comments` operation. */
internal val nativeGalleryComments: GalleryCommentsCall = ::nativeGalleryCommentsScreenV1

/** Plans one step and validates the answer's envelope and effects. */
internal fun planGalleryComments(
  request: CommentsRequest,
  nativeCall: GalleryCommentsCall = nativeGalleryComments,
): List<CommentsEffect> {
  val envelope =
    invokeRustCborBytes<ApiEnvelope<CommentsPlan>>(
      rustCbor.encodeToByteArray(request),
      operation = "GalleryCommentsScreen",
      nativeCall = nativeCall,
    )
  require(envelope.version == 1 && envelope.module == "galleryCommentsScreen") {
    "Unexpected gallery comments contract"
  }
  envelope.error?.let { throw RustFailureException(it) }
  val effects = checkNotNull(envelope.payload) { "Missing gallery comments payload" }.effects
  require(effects.distinct().size == effects.size) { "Repeated gallery comments effect" }
  return effects
}

/** V1 `eh_domain::screen::gallery_comments` operation. */
private external fun nativeGalleryCommentsScreenV1(request: ByteBuffer, size: Int): ByteArray
