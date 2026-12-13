package com.hippo.ehviewer.bridge.screen

import com.hippo.ehviewer.bridge.ApiEnvelope
import com.hippo.ehviewer.bridge.RustFailureException
import com.hippo.ehviewer.bridge.WireTable.Companion.hex
import com.hippo.ehviewer.bridge.rustCbor
import com.hippo.ehviewer.bridge.screen.CommentsEffect.CAST_VOTE
import com.hippo.ehviewer.bridge.screen.CommentsEffect.CLEAR_DRAFT
import com.hippo.ehviewer.bridge.screen.CommentsEffect.CLEAR_FOCUS
import com.hippo.ehviewer.bridge.screen.CommentsEffect.CLOSE_COMPOSER
import com.hippo.ehviewer.bridge.screen.CommentsEffect.CONFIRM_BLOCK
import com.hippo.ehviewer.bridge.screen.CommentsEffect.HIDE_COMMENTER
import com.hippo.ehviewer.bridge.screen.CommentsEffect.OFFER_REPLY
import com.hippo.ehviewer.bridge.screen.CommentsEffect.OPEN_COMPOSER
import com.hippo.ehviewer.bridge.screen.CommentsEffect.OPEN_IN_APP
import com.hippo.ehviewer.bridge.screen.CommentsEffect.OPEN_IN_BROWSER
import com.hippo.ehviewer.bridge.screen.CommentsEffect.OPEN_IN_READER
import com.hippo.ehviewer.bridge.screen.CommentsEffect.PAD_FOR_COMPOSER
import com.hippo.ehviewer.bridge.screen.CommentsEffect.PAD_MINIMUM
import com.hippo.ehviewer.bridge.screen.CommentsEffect.POST_COMMENT
import com.hippo.ehviewer.bridge.screen.CommentsEffect.RELOAD_AFTER_VOTE
import com.hippo.ehviewer.bridge.screen.CommentsEffect.REMEMBER_FILTER
import com.hippo.ehviewer.bridge.screen.CommentsEffect.SAY_EDITED
import com.hippo.ehviewer.bridge.screen.CommentsEffect.SAY_EDIT_FAILED
import com.hippo.ehviewer.bridge.screen.CommentsEffect.SAY_FILTER_ADDED
import com.hippo.ehviewer.bridge.screen.CommentsEffect.SAY_POSTED
import com.hippo.ehviewer.bridge.screen.CommentsEffect.SAY_POST_FAILED
import com.hippo.ehviewer.bridge.screen.CommentsEffect.SAY_VOTED
import com.hippo.ehviewer.bridge.screen.CommentsEffect.SAY_VOTE_FAILED
import com.hippo.ehviewer.bridge.screen.CommentsEffect.SCROLL_TO_COMMENT
import com.hippo.ehviewer.bridge.screen.CommentsEffect.SHOW_COMMENTS
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlinx.serialization.decodeFromByteArray
import kotlinx.serialization.encodeToByteArray

class GalleryCommentsScreenBridgeTest {
  private val wire = GalleryCommentsScreenWire

  private fun decodeHex(hex: String) = hex.chunked(2).map { it.toInt(16).toByte() }.toByteArray()

  private fun decoded(name: String) =
    rustCbor.decodeFromByteArray<CommentsRequest>(decodeHex(wire.request(name)))

  private fun effects(name: String) = planGalleryComments(decoded(name), wire::nativeCall)

  @Test
  fun kotlinEncodesEveryTableRequestAsRustDoes() {
    assertEquals(35, wire.names.size)
    for (name in wire.names) {
      assertEquals(wire.request(name), rustCbor.encodeToByteArray(decoded(name)).hex(), name)
    }
    val shown =
      CommentsRequest(
        action = CommentsAction.SCREEN_SHOWN,
        signedIn = true,
        commenting = true,
        hasMore = true,
      )
    assertEquals(wire.request("shownCommenting"), rustCbor.encodeToByteArray(shown).hex())
    val anchor = CommentsRequest(action = CommentsAction.LINK_TAPPED, anchor = true, found = true)
    assertEquals(wire.request("anchorFound"), rustCbor.encodeToByteArray(anchor).hex())
  }

  @Test
  fun theReplyShowsWhileSignedInAndNotWriting() {
    assertEquals(listOf(OFFER_REPLY), effects("shownSignedIn"))
    assertEquals(listOf(OFFER_REPLY, PAD_MINIMUM), effects("shownSignedInAll"))
    assertEquals(emptyList(), effects("shownSignedOut"))
    assertEquals(listOf(PAD_MINIMUM), effects("shownSignedOutAll"))
    assertEquals(listOf(PAD_FOR_COMPOSER), effects("shownCommenting"))
  }

  @Test
  fun aReplyNeverEditsAndAPostShowsTheComments() {
    assertEquals(listOf(OPEN_COMPOSER), effects("replyTapped"))
    assertEquals(listOf(CLEAR_DRAFT, OPEN_COMPOSER), effects("replyTappedEditing"))
    assertEquals(listOf(CLOSE_COMPOSER, CLEAR_FOCUS, POST_COMMENT), effects("sendTapped"))
    assertEquals(listOf(CLEAR_DRAFT, SHOW_COMMENTS, SAY_POSTED), effects("posted"))
    assertEquals(listOf(CLEAR_DRAFT, SHOW_COMMENTS, SAY_EDITED), effects("postedEdit"))
    assertEquals(listOf(SAY_POST_FAILED), effects("postFailed"))
    assertEquals(listOf(SAY_EDIT_FAILED), effects("editFailed"))
  }

  @Test
  fun blockingNeedsAnAuthorAndAVoteReloadsFirst() {
    assertEquals(
      listOf(CONFIRM_BLOCK, REMEMBER_FILTER, HIDE_COMMENTER, SAY_FILTER_ADDED),
      effects("blockPicked"),
    )
    assertEquals(emptyList(), effects("blockPickedUnnamed"))
    assertEquals(listOf(CAST_VOTE), effects("votePicked"))
    assertEquals(listOf(RELOAD_AFTER_VOTE), effects("voteCast"))
    assertEquals(listOf(SAY_VOTED), effects("voteReloaded"))
    assertEquals(listOf(SAY_VOTE_FAILED), effects("voteCastFailed"))
    assertEquals(listOf(SAY_VOTE_FAILED), effects("voteReloadFailed"))
  }

  @Test
  fun aLinkScrollsOrOpensTheFirstScreenThatTakesIt() {
    assertEquals(listOf(SCROLL_TO_COMMENT), effects("anchorFound"))
    assertEquals(emptyList(), effects("anchorMissing"))
    assertEquals(listOf(OPEN_IN_READER), effects("linkTapped"))
    assertEquals(listOf(OPEN_IN_APP), effects("readerDeclined"))
    assertEquals(listOf(OPEN_IN_BROWSER), effects("appDeclined"))
  }

  @Test
  fun rustRejectionsBecomeFailures() {
    for (name in listOf("badVersion", "badFact", "badFound")) {
      assertFailsWith<RustFailureException>(name) { effects(name) }
    }
  }

  @Test
  fun answersWithAnotherContractOrARepeatedEffectAreRejected() {
    val request = CommentsRequest(action = CommentsAction.REPLY_TAPPED)
    fun answer(
      version: Int,
      module: String,
      effects: List<CommentsEffect> = listOf(OPEN_COMPOSER),
    ): GalleryCommentsCall = { _, _ ->
      rustCbor.encodeToByteArray(ApiEnvelope(version, module, CommentsPlan(effects)))
    }
    assertFailsWith<IllegalArgumentException> {
      planGalleryComments(request, answer(1, "galleryComments"))
    }
    assertFailsWith<IllegalArgumentException> {
      planGalleryComments(request, answer(2, "galleryCommentsScreen"))
    }
    assertFailsWith<IllegalArgumentException> {
      planGalleryComments(
        request,
        answer(1, "galleryCommentsScreen", listOf(OPEN_COMPOSER, OPEN_COMPOSER)),
      )
    }
    assertEquals(
      listOf(OPEN_COMPOSER),
      planGalleryComments(request, answer(1, "galleryCommentsScreen")),
    )
  }
}
