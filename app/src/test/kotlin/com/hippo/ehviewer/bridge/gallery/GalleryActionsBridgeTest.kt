package com.hippo.ehviewer.bridge.gallery

import com.ehviewer.core.model.GalleryComment
import com.ehviewer.core.model.VoteStatus
import com.hippo.ehviewer.bridge.updater.UpdaterHostLibrary
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith

class GalleryActionsBridgeTest {
  init {
    UpdaterHostLibrary.load()
  }

  private fun comment(mask: Int, voteState: String? = null) =
    GalleryComment(
      id = 1,
      score = 0,
      editable = mask shr 1 and 1 == 1,
      voteUpAble = mask shr 2 and 1 == 1,
      voteUpEd = mask shr 3 and 1 == 1,
      voteDownAble = mask shr 4 and 1 == 1,
      voteDownEd = mask shr 5 and 1 == 1,
      uploader = mask and 1 == 1,
      voteState = voteState,
      time = 0,
      user = null,
      comment = "",
      lastEdited = 0,
    )

  /** The removed menu builder, recording labels in their original order. */
  private fun oracleMenu(comment: GalleryComment) = buildList {
    add("copy")
    if (!comment.uploader && !comment.editable) add("block")
    if (comment.editable) add("edit")
    if (comment.voteUpAble) add(if (comment.voteUpEd) "cancelVoteUp" else "voteUp")
    if (comment.voteDownAble) add(if (comment.voteDownEd) "cancelVoteDown" else "voteDown")
    if (!comment.voteState.isNullOrEmpty()) add("status")
  }

  private val labels =
    mapOf(
      CommentAction.COPY to "copy",
      CommentAction.BLOCK to "block",
      CommentAction.EDIT to "edit",
      CommentAction.VOTE_UP to "voteUp",
      CommentAction.CANCEL_VOTE_UP to "cancelVoteUp",
      CommentAction.VOTE_DOWN to "voteDown",
      CommentAction.CANCEL_VOTE_DOWN to "cancelVoteDown",
      CommentAction.VOTE_STATUS to "status",
    )

  @Test
  fun commentMenusMatchOriginalBuilderForEveryFlag() {
    for (mask in 0 until 64) for (state in listOf(null, "", "a +1")) {
      val comment = comment(mask, state)
      assertEquals(oracleMenu(comment), commentActions(comment).map { labels.getValue(it) })
    }
  }

  @Test
  fun voteValuesAndFeedbackFollowDirection() {
    assertEquals(1, commentVote(true))
    assertEquals(-1, commentVote(false))
    for (isUp in listOf(true, false)) for (vote in listOf(-1, 0, 1, Int.MIN_VALUE)) {
      val expected =
        if (isUp) {
          if (0 != vote) CommentVoteMessage.VOTED_UP else CommentVoteMessage.CANCELLED_UP
        } else {
          if (0 != vote) CommentVoteMessage.VOTED_DOWN else CommentVoteMessage.CANCELLED_DOWN
        }
      assertEquals(expected, commentVoteMessage(isUp, vote))
    }
  }

  /** The removed vote-status split, verbatim. */
  private fun oracleRows(status: String) =
    status.split(',').map {
      val str = it.trim()
      val index = str.lastIndexOf(' ')
      if (index < 0) {
        str to ""
      } else {
        str.substring(0, index).trim() to str.substring(index + 1).trim()
      }
    }

  @Test
  fun voteStatusRowsMatchKotlinSplitAndTrim() {
    for (status in
      listOf(
        "",
        ",",
        "alice +1, bob -1",
        "alice +1,bob,",
        "  spaced   name   +2  ,\tx\t",
        "\u3000name\u3000+1\u3000",
        "a\u00a0+1",
        "\u2028a +1\u2029",
        "one two three",
        "\ud800 \udc00,\udbff",
      )) {
      assertEquals(oracleRows(status), commentVoteStatusRows(status), status)
    }
  }

  /** The removed anchor branch: -2 for ordinary URLs, -1 when nothing scrolls. */
  private fun oracleAnchor(url: String, ids: LongArray) =
    if (url.startsWith("#c")) {
      url.substring(2).toLongOrNull()?.let { id -> ids.indexOfFirst { it == id } } ?: -1
    } else {
      NOT_COMMENT_ANCHOR
    }

  @Test
  fun anchorsMatchToLongOrNullAndFirstIndex() {
    val ids = longArrayOf(7, 42, -5, 5, 42, Long.MAX_VALUE, Long.MIN_VALUE, 1)
    for (url in
      listOf(
        "#c42",
        "#c+5",
        "#c-5",
        "#c0042",
        "#c9223372036854775807",
        "#c-9223372036854775808",
        "#c9223372036854775808",
        "#c\u0661",
        "#c\uff15",
        "#c\ud835\udfcf",
        "#c",
        "#c+",
        "#c-",
        "#c 1",
        "#cx",
        "#c8",
        "#C42",
        " #c42",
        "https://e-hentai.org/g/1/a/",
      )) {
      assertEquals(oracleAnchor(url, ids), commentAnchorIndex(url, ids), url)
    }
  }

  /** The removed tag menu builder, recording labels and vote values. */
  private fun oracleTagMenu(tag: String, translation: String, signedIn: Boolean, vote: VoteStatus) =
    buildList {
      val rawValue = tag.substringAfter(':')
      add("search" to 0)
      add("copy" to 0)
      if (rawValue != translation) add("copyTrans" to 0)
      add("define:$rawValue" to 0)
      add("filter" to 0)
      if (signedIn) {
        when (vote) {
          VoteStatus.None -> {
            add("up" to 1)
            add("down" to -1)
          }
          VoteStatus.Up -> add("withdraw" to -1)
          VoteStatus.Down -> add("withdraw" to 1)
        }
      }
    }

  @Test
  fun tagMenusMatchOriginalBuilder() {
    for ((tag, translation) in
      listOf(
        "female:big breasts" to "big breasts",
        "female:big breasts" to "巨乳",
        "plain" to "plain",
        "a:b:c" to "b:c",
        ":" to "",
        "x:\ud800" to "\ud800",
      )) for (signedIn in listOf(false, true)) for (vote in VoteStatus.entries) {
      val menu = tagMenu(tag, translation, signedIn, vote)
      val actual =
        menu.actions.map { (action, value) ->
          when (action) {
            TagAction.SEARCH -> "search"
            TagAction.COPY -> "copy"
            TagAction.COPY_TRANSLATION -> "copyTrans"
            TagAction.DEFINITION -> "define:${menu.rawValue}"
            TagAction.FILTER -> "filter"
            TagAction.VOTE_UP -> "up"
            TagAction.VOTE_DOWN -> "down"
            TagAction.WITHDRAW -> "withdraw"
          } to value
        }
      assertEquals(oracleTagMenu(tag, translation, signedIn, vote), actual, "$tag $vote")
    }
  }

  @Test
  fun invalidNativePlansNeverReachDialogs() {
    for (result in listOf(intArrayOf(), intArrayOf(8), intArrayOf(0, 0))) {
      assertFailsWith<IllegalArgumentException> { commentActions(comment(0)) { _, _ -> result } }
    }
    assertFailsWith<IllegalArgumentException> { commentVote(true) { _, _ -> intArrayOf(0) } }
    assertFailsWith<IllegalArgumentException> {
      commentVoteMessage(true, 1) { _, _ -> intArrayOf(4) }
    }
    for (result in
      listOf(intArrayOf(9), intArrayOf(0, 1), intArrayOf(0, 8, 0), intArrayOf(0, 0, 2))) {
      assertFailsWith<IllegalArgumentException> {
        tagMenu("a:b", "b", true, VoteStatus.None) { _, _ -> result }
      }
    }
    for (result in
      listOf(intArrayOf(), intArrayOf(0, 1, 0), intArrayOf(1, 0, 0, 0), intArrayOf(0, 9, 0, 0))) {
      assertFailsWith<IllegalArgumentException> { commentVoteStatusRows("a b") { _, _ -> result } }
    }
    assertFailsWith<IllegalArgumentException> {
      commentAnchorIndex("#c1", longArrayOf()) { _, _, _ -> 0 }
    }
    assertFailsWith<IllegalArgumentException> {
      commentAnchorIndex("#c1", longArrayOf()) { _, _, _ -> -3 }
    }
  }
}
