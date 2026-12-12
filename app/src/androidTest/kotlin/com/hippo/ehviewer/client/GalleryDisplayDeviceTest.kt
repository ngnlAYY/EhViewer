package com.hippo.ehviewer.client

import androidx.test.ext.junit.runners.AndroidJUnit4
import com.ehviewer.core.model.GalleryComment
import com.hippo.ehviewer.bridge.gallery.CommentAction
import com.hippo.ehviewer.bridge.gallery.NOT_COMMENT_ANCHOR
import com.hippo.ehviewer.bridge.gallery.PreviewLoad
import com.hippo.ehviewer.bridge.gallery.commentActions
import com.hippo.ehviewer.bridge.gallery.commentAnchorIndex
import com.hippo.ehviewer.bridge.gallery.commentVoteStatusRows
import com.hippo.ehviewer.bridge.gallery.missingPreviewPages
import com.hippo.ehviewer.bridge.gallery.previewWindow
import com.hippo.ehviewer.bridge.ratingBucket
import com.hippo.ehviewer.download.SortMode
import kotlin.math.roundToInt
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith

/** Android libcore whitespace, digit and float semantics against the original Kotlin rules. */
@RunWith(AndroidJUnit4::class)
class GalleryDisplayDeviceTest {
  @Test
  fun voteStatusRowsUseAndroidWhitespace() {
    for (status in
      listOf(
        "alice +1, bob -1",
        "\u3000name\u3000+1\u3000",
        "a\u00a0+1",
        "\u2028a +1\u2029,",
        "",
      )) {
      val expected =
        status.split(',').map {
          val str = it.trim()
          val index = str.lastIndexOf(' ')
          if (index < 0) str to ""
          else str.substring(0, index).trim() to str.substring(index + 1).trim()
        }
      assertEquals(expected, commentVoteStatusRows(status))
    }
  }

  @Test
  fun anchorsUseAndroidDigits() {
    val ids = longArrayOf(7, 42, -5, 1)
    for (url in listOf("#c42", "#c+7", "#c-5", "#c\u0661", "#c\uff14\uff12", "#cx", "#c", "x")) {
      val expected =
        if (url.startsWith("#c")) {
          url.substring(2).toLongOrNull()?.let { id -> ids.indexOfFirst { it == id } } ?: -1
        } else {
          NOT_COMMENT_ANCHOR
        }
      assertEquals(url, expected, commentAnchorIndex(url, ids))
    }
  }

  @Test
  fun ratingSortPreviewAndMenuRulesRunThroughAndroidJni() {
    for (rating in listOf(0f, 0.25f, 0.49999997f, 2.5f, 4.75f, 5.25f, -1f)) {
      assertEquals((rating * 2).roundToInt().takeIf { it in 1..10 } ?: 0, ratingBucket(rating))
    }
    assertEquals(SortMode.DEFAULT_FLAG, SortMode.Default.flag)
    for (flag in -40..40) {
      val field = flag and 0xF shr 1
      val expected =
        SortMode(
          SortMode.Field.entries.find { it.value == field } ?: SortMode.Default.field,
          SortMode.Order.entries.first { it.value == flag and 0x1 },
          flag shr 4 == 1,
        )
      assertEquals(expected, SortMode.from(flag))
    }
    val window = previewWindow(PreviewLoad.REFRESH, 0, 20, 45)
    assertEquals(listOf(0), missingPreviewPages(20, window) { it % 2 == 0 })
    val comment =
      GalleryComment(
        id = 1,
        score = 0,
        editable = false,
        voteUpAble = true,
        voteUpEd = false,
        voteDownAble = true,
        voteDownEd = true,
        uploader = false,
        voteState = "a +1",
        time = 0,
        user = null,
        comment = "",
        lastEdited = 0,
      )
    assertEquals(
      listOf(
        CommentAction.COPY,
        CommentAction.BLOCK,
        CommentAction.VOTE_UP,
        CommentAction.CANCEL_VOTE_DOWN,
        CommentAction.VOTE_STATUS,
      ),
      commentActions(comment),
    )
  }
}
