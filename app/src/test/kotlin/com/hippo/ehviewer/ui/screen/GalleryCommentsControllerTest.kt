package com.hippo.ehviewer.ui.screen

import com.ehviewer.core.model.GalleryComment
import com.ehviewer.core.model.GalleryCommentList
import com.hippo.ehviewer.bridge.gallery.CommentAction
import com.hippo.ehviewer.bridge.gallery.CommentVoteMessage
import com.hippo.ehviewer.bridge.gallery.NOT_COMMENT_ANCHOR
import com.hippo.ehviewer.bridge.screen.GalleryCommentsScreenWire
import java.io.IOException
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.runBlocking

private fun comment(user: String?) =
  GalleryComment(
    id = 7,
    score = 5,
    editable = false,
    voteUpAble = true,
    voteUpEd = false,
    voteDownAble = true,
    voteDownEd = false,
    uploader = false,
    voteState = "Base +2",
    time = 1,
    user = user,
    comment = "Lovely",
    lastEdited = 0,
  )

/** [GalleryCommentsController] and the look against Rust's recorded answers. */
class GalleryCommentsControllerTest {
  private val steps = mutableListOf<String>()

  private val posted = GalleryCommentList(emptyList(), hasMore = false)

  private val tapped = comment("Reader one")

  /** Whether the draft edits a comment. */
  private var editing = false

  private var postFails = false
  private var voteFails = false
  private var reloadFails = false

  /** The action the menu picks; null dismisses it. */
  private var pick: CommentAction? = CommentAction.COPY

  /** Whether the block dialog is confirmed. */
  private var confirms = true

  private var readerTakes = false
  private var appTakes = false

  /** Where each link's anchor is in the list; any other link anchors no comment. */
  private val anchors = mapOf("#c9" to 2, "#c1" to -1)

  private val recorder =
    object : GalleryCommentsSteps {
      override fun editing() = editing

      override fun clearDraft() {
        steps += "clear draft"
        editing = false
      }

      override fun openComposer() {
        steps += "open composer"
      }

      override fun closeComposer() {
        steps += "close composer"
      }

      override suspend fun clearFocus() {
        steps += "clear focus"
      }

      override suspend fun postComment(): GalleryCommentList {
        steps += "post"
        if (postFails) throw IOException("Offline")
        return posted
      }

      override fun showComments(list: GalleryCommentList) {
        steps += if (list === posted) "show posted" else "show other"
      }

      override suspend fun say(message: CommentsMessage, error: Throwable?) {
        steps += listOfNotNull("say $message", error?.message).joinToString(" ")
      }

      override suspend fun sayVoted(message: CommentVoteMessage) {
        steps += "voted $message"
      }

      override suspend fun pickAction(actions: List<CommentAction>): CommentAction {
        steps += "pick $actions"
        return pick ?: throw CancellationException("Dismissed")
      }

      override fun copyText(comment: GalleryComment) {
        steps += "copy ${comment.id}"
      }

      override suspend fun confirmBlock(commenter: String) {
        steps += "confirm $commenter"
        if (!confirms) throw CancellationException("Dismissed")
      }

      override fun rememberFilter(commenter: String) {
        steps += "filter $commenter"
      }

      override fun hideCommenter(commenter: String) {
        steps += "hide $commenter"
      }

      override fun loadDraft(comment: GalleryComment) {
        steps += "draft ${comment.id}"
      }

      override suspend fun castVote(comment: GalleryComment, up: Boolean): Int {
        steps += "vote ${comment.id} $up"
        if (voteFails) throw IOException("Offline")
        return if (up) 1 else -1
      }

      override suspend fun reloadAll() {
        steps += "reload"
        if (reloadFails) throw IOException("Offline")
      }

      override suspend fun showVoteStatus(comment: GalleryComment) {
        steps += "status ${comment.id}"
      }

      override fun showLoadingMore() {
        steps += "loading more"
      }

      override fun hideLoadingMore() {
        steps += "loaded more"
      }

      override fun showRefreshing() {
        steps += "refreshing"
      }

      override fun hideRefreshing() {
        steps += "refreshed"
      }

      override fun listUploads(author: String?) {
        steps += "uploads $author"
      }

      override fun shownIds() = longArrayOf(5, 7, 9)

      override suspend fun scrollTo(index: Int) {
        steps += "scroll $index"
      }

      override fun openInReader(url: String): Boolean {
        steps += "reader $url"
        return readerTakes
      }

      override fun openInApp(url: String): Boolean {
        steps += "app $url"
        return appTakes
      }

      override fun openInBrowser(url: String) {
        steps += "browser $url"
      }
    }

  private val call = GalleryCommentsScreenWire::nativeCall

  private fun controller(scope: CoroutineScope) =
    GalleryCommentsController(
      recorder,
      scope,
      call,
      actionsOf = {
        steps += "actions ${it.id}"
        listOf(CommentAction.COPY, CommentAction.BLOCK, CommentAction.VOTE_UP)
      },
      voteMessage = { up, vote ->
        steps += "message $up $vote"
        if (up) CommentVoteMessage.VOTED_UP else CommentVoteMessage.VOTED_DOWN
      },
      anchorOf = { url, ids ->
        steps += "anchor $url ${ids.toList()}"
        anchors[url] ?: NOT_COMMENT_ANCHOR
      },
    )

  private fun run(block: GalleryCommentsController.() -> Unit) =
    runBlocking(Dispatchers.Unconfined) { controller(this).block() }

  /** The steps after the menu offered its actions and [pick] was picked. */
  private fun afterPick(): List<String> {
    run { commentTapped(tapped) }
    assertEquals(listOf("actions 7", "pick [COPY, BLOCK, VOTE_UP]"), steps.take(2))
    return steps.drop(2)
  }

  @Test
  fun theReplyShowsWhileSignedInAndNotWriting() {
    fun look(signedIn: Boolean, commenting: Boolean, hasMore: Boolean) =
      planCommentsLook(signedIn, commenting, hasMore, call).let { it.offerReply to it.padding }
    assertEquals(true to CommentsPadding.NONE, look(true, false, true))
    assertEquals(true to CommentsPadding.MINIMUM, look(true, false, false))
    assertEquals(false to CommentsPadding.NONE, look(false, false, true))
    assertEquals(false to CommentsPadding.MINIMUM, look(false, false, false))
    assertEquals(false to CommentsPadding.COMPOSER, look(true, true, true))
  }

  @Test
  fun aReplyEmptiesAnEditBeforeTheComposerOpens() {
    run { replyTapped() }
    assertEquals(listOf("open composer"), steps)
    steps.clear()
    editing = true
    run { replyTapped() }
    assertEquals(listOf("clear draft", "open composer"), steps)
  }

  @Test
  fun backClosesTheComposer() {
    run { composerDismissed() }
    assertEquals(listOf("close composer"), steps)
  }

  @Test
  fun aSentCommentShowsTheCommentsTheSiteSentBack() {
    run { sendTapped() }
    assertEquals(
      listOf("close composer", "clear focus", "post", "clear draft", "show posted", "say POSTED"),
      steps,
    )
    steps.clear()
    editing = true
    run { sendTapped() }
    assertEquals(
      listOf("close composer", "clear focus", "post", "clear draft", "show posted", "say EDITED"),
      steps,
    )
  }

  @Test
  fun aFailedPostKeepsTheDraftAndSaysWhy() {
    postFails = true
    run { sendTapped() }
    assertEquals(
      listOf("close composer", "clear focus", "post", "say POST_FAILED Offline"),
      steps,
    )
    steps.clear()
    editing = true
    run { sendTapped() }
    assertEquals(
      listOf("close composer", "clear focus", "post", "say EDIT_FAILED Offline"),
      steps,
    )
  }

  @Test
  fun aDismissedMenuRunsNothing() {
    pick = null
    assertEquals(emptyList(), afterPick())
  }

  @Test
  fun copyCopiesTheText() {
    assertEquals(listOf("copy 7"), afterPick())
  }

  @Test
  fun blockingAsksThenStoresTheFilterAndHidesTheCommenter() {
    pick = CommentAction.BLOCK
    assertEquals(
      listOf("confirm Reader one", "filter Reader one", "hide Reader one", "say FILTER_ADDED"),
      afterPick(),
    )
  }

  @Test
  fun aCancelledBlockOrAnUnnamedCommentBlocksNoOne() {
    pick = CommentAction.BLOCK
    confirms = false
    assertEquals(listOf("confirm Reader one"), afterPick())
    steps.clear()
    run { commentTapped(comment(null)) }
    assertEquals(listOf("actions 7", "pick [COPY, BLOCK, VOTE_UP]"), steps)
  }

  @Test
  fun anEditLoadsTheCommentIntoTheDraft() {
    pick = CommentAction.EDIT
    assertEquals(listOf("draft 7", "open composer"), afterPick())
  }

  @Test
  fun aVoteReloadsEveryCommentBeforeItSaysWhatItDid() {
    pick = CommentAction.VOTE_UP
    assertEquals(
      listOf("vote 7 true", "reload", "message true 1", "voted VOTED_UP"),
      afterPick(),
    )
    steps.clear()
    pick = CommentAction.CANCEL_VOTE_DOWN
    assertEquals(
      listOf("vote 7 false", "reload", "message false -1", "voted VOTED_DOWN"),
      afterPick(),
    )
    steps.clear()
    pick = CommentAction.CANCEL_VOTE_UP
    assertEquals("vote 7 true", afterPick().first())
    steps.clear()
    pick = CommentAction.VOTE_DOWN
    assertEquals("vote 7 false", afterPick().first())
  }

  @Test
  fun aFailedVoteOrReloadSaysTheVoteFailed() {
    pick = CommentAction.VOTE_UP
    voteFails = true
    assertEquals(listOf("vote 7 true", "say VOTE_FAILED"), afterPick())
    steps.clear()
    voteFails = false
    reloadFails = true
    assertEquals(listOf("vote 7 true", "reload", "say VOTE_FAILED"), afterPick())
  }

  @Test
  fun theVoteDetailsShow() {
    pick = CommentAction.VOTE_STATUS
    assertEquals(listOf("status 7"), afterPick())
  }

  @Test
  fun moreAndAPullReloadEveryCommentAndAFailureChangesNothing() {
    run { moreTapped() }
    assertEquals(listOf("loading more", "reload", "loaded more"), steps)
    steps.clear()
    reloadFails = true
    run { pulled() }
    assertEquals(listOf("refreshing", "reload", "refreshed"), steps)
  }

  @Test
  fun anAuthorListsTheirUploads() {
    run { authorTapped(tapped) }
    assertEquals(listOf("uploads Reader one"), steps)
  }

  @Test
  fun anAnchorScrollsToItsCommentWhenItIsListed() {
    run { linkTapped("#c9") }
    assertEquals(listOf("anchor #c9 [5, 7, 9]", "scroll 2"), steps)
    steps.clear()
    run { linkTapped("#c1") }
    assertEquals(listOf("anchor #c1 [5, 7, 9]"), steps)
  }

  @Test
  fun anyOtherLinkOpensTheFirstScreenThatTakesIt() {
    val url = "https://example.org/"
    readerTakes = true
    run { linkTapped(url) }
    assertEquals(listOf("anchor $url [5, 7, 9]", "reader $url"), steps)
    steps.clear()
    readerTakes = false
    appTakes = true
    run { linkTapped(url) }
    assertEquals(listOf("anchor $url [5, 7, 9]", "reader $url", "app $url"), steps)
    steps.clear()
    appTakes = false
    run { linkTapped(url) }
    assertEquals(
      listOf("anchor $url [5, 7, 9]", "reader $url", "app $url", "browser $url"),
      steps,
    )
  }
}
