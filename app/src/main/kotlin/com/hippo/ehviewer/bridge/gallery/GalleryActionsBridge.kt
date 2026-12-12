package com.hippo.ehviewer.bridge.gallery

import com.ehviewer.core.model.GalleryComment
import com.ehviewer.core.model.VoteStatus

private const val MAX_FACTS = 1024 * 1024
private const val MAX_TEXT = 128 * 1024
private const val MAX_IDS = 1024 * 1024

/** A clicked URL that is not a `#c` comment anchor; ordinary navigation continues. */
internal const val NOT_COMMENT_ANCHOR = -2

internal enum class CommentAction {
  COPY,
  BLOCK,
  EDIT,
  VOTE_UP,
  CANCEL_VOTE_UP,
  VOTE_DOWN,
  CANCEL_VOTE_DOWN,
  VOTE_STATUS,
}

internal enum class CommentVoteMessage {
  VOTED_UP,
  CANCELLED_UP,
  VOTED_DOWN,
  CANCELLED_DOWN,
}

internal enum class TagAction {
  SEARCH,
  COPY,
  COPY_TRANSLATION,
  DEFINITION,
  FILTER,
  VOTE_UP,
  VOTE_DOWN,
  WITHDRAW,
}

/** Tag raw value after the first colon and ordered actions with their vote values. */
internal data class TagMenu(val rawValue: String, val actions: List<Pair<TagAction, Int>>)

private fun Boolean.fact() = if (this) 1 else 0

private fun MutableList<Int>.addUnits(text: String) = text.forEach { add(it.code) }

/** Ordered comment menu; resources and effects remain with the caller. */
internal fun commentActions(
  comment: GalleryComment,
  nativeCall: (Int, IntArray) -> IntArray = ::nativeGalleryActionsV1,
): List<CommentAction> {
  val facts =
    with(comment) {
      intArrayOf(
        uploader.fact(),
        editable.fact(),
        voteUpAble.fact(),
        voteUpEd.fact(),
        voteDownAble.fact(),
        voteDownEd.fact(),
        (!voteState.isNullOrEmpty()).fact(),
      )
    }
  val result = nativeCall(0, facts)
  require(
    result.isNotEmpty() &&
      result.all { it in CommentAction.entries.indices } &&
      result.toSet().size == result.size
  ) {
    "Invalid comment actions"
  }
  return result.map { CommentAction.entries[it] }
}

/** Vote value sent for one comment direction. */
internal fun commentVote(
  isUp: Boolean,
  nativeCall: (Int, IntArray) -> IntArray = ::nativeGalleryActionsV1,
): Int {
  val result = nativeCall(1, intArrayOf(isUp.fact()))
  require(result.size == 1 && (result[0] == 1 || result[0] == -1)) { "Invalid comment vote" }
  return result[0]
}

/** Feedback after both the vote and the authoritative comment refresh succeed. */
internal fun commentVoteMessage(
  isUp: Boolean,
  resultVote: Int,
  nativeCall: (Int, IntArray) -> IntArray = ::nativeGalleryActionsV1,
): CommentVoteMessage {
  val result = nativeCall(2, intArrayOf(isUp.fact(), resultVote))
  require(result.size == 1 && result[0] in CommentVoteMessage.entries.indices) {
    "Invalid comment vote message"
  }
  return CommentVoteMessage.entries[result[0]]
}

/** Tag long-press menu; voting is offered only when signed in. */
internal fun tagMenu(
  tag: String,
  translation: String,
  signedIn: Boolean,
  vote: VoteStatus,
  nativeCall: (Int, IntArray) -> IntArray = ::nativeGalleryActionsV1,
): TagMenu {
  require(tag.length <= MAX_TEXT && translation.length <= MAX_TEXT) { "Tag text exceeds limit" }
  val status =
    when (vote) {
      VoteStatus.None -> 0
      VoteStatus.Up -> 1
      VoteStatus.Down -> 2
    }
  val facts = buildList {
    add(signedIn.fact())
    add(status)
    add(tag.length)
    addUnits(tag)
    addUnits(translation)
  }
    .toIntArray()
  val result = nativeCall(3, facts)
  require(result.size % 2 == 1 && result[0] in 0..tag.length) { "Invalid tag menu" }
  val actions =
    (1 until result.size step 2).map { index ->
      val action = TagAction.entries.getOrNull(result[index])
      val value = result[index + 1]
      require(action != null && value in -1..1) { "Invalid tag action" }
      action to value
    }
  require(actions.map { it.first }.toSet().size == actions.size) { "Duplicate tag action" }
  return TagMenu(tag.substring(result[0]), actions)
}

/** Vote-status rows (name to vote) using the platform's whitespace classification. */
internal fun commentVoteStatusRows(
  status: String,
  nativeCall: (Int, IntArray) -> IntArray = ::nativeGalleryActionsV1,
): List<Pair<String, String>> {
  require(status.length <= MAX_TEXT) { "Vote status exceeds limit" }
  val whitespace = status.filter(Char::isWhitespace).map(Char::code).distinct()
  require(status.length.toLong() + whitespace.size + 1 <= MAX_FACTS) { "Vote status exceeds limit" }
  val result = nativeCall(4, intArrayOf(status.length) + status.map(Char::code) + whitespace)
  require(result.isNotEmpty() && result.size % 4 == 0) { "Invalid vote status rows" }
  return result.asList().chunked(4).map { (nameStart, nameEnd, voteStart, voteEnd) ->
    require(
      nameStart in 0..nameEnd &&
        nameEnd <= status.length &&
        voteStart in 0..voteEnd &&
        voteEnd <= status.length
    ) {
      "Invalid vote status range"
    }
    status.substring(nameStart, nameEnd) to status.substring(voteStart, voteEnd)
  }
}

/** [NOT_COMMENT_ANCHOR], -1 for an unparsable or absent id, or the first matching list index. */
internal fun commentAnchorIndex(
  url: String,
  ids: LongArray,
  nativeCall: (CharArray, ByteArray, LongArray) -> Int = ::nativeCommentAnchorV1,
): Int {
  require(url.length <= MAX_TEXT && ids.size <= MAX_IDS) { "Comment anchor exceeds limit" }
  return nativeCall(url.toCharArray(), commentDigitFacts(url), ids).also {
    require(it == NOT_COMMENT_ANCHOR || it in -1 until ids.size) { "Invalid comment anchor" }
  }
}

private external fun nativeGalleryActionsV1(operation: Int, facts: IntArray): IntArray

private external fun nativeCommentAnchorV1(url: CharArray, digits: ByteArray, ids: LongArray): Int
