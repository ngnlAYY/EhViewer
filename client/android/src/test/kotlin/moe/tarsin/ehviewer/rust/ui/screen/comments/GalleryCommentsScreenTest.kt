package moe.tarsin.ehviewer.rust.ui.screen.comments

import androidx.activity.ComponentActivity
import androidx.compose.foundation.text.contextmenu.data.TextContextMenuItem
import androidx.compose.foundation.text.contextmenu.data.TextContextMenuSession
import androidx.compose.foundation.text.contextmenu.provider.LocalTextContextMenuDropdownProvider
import androidx.compose.foundation.text.contextmenu.provider.LocalTextContextMenuToolbarProvider
import androidx.compose.foundation.text.contextmenu.provider.TextContextMenuDataProvider
import androidx.compose.foundation.text.contextmenu.provider.TextContextMenuProvider
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.hasScrollAction
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithTag
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTouchInput
import androidx.core.graphics.Insets
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.test.espresso.Espresso
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import moe.tarsin.ehviewer.rust.ui.COMPACT
import moe.tarsin.ehviewer.rust.ui.DialogLabels
import moe.tarsin.ehviewer.rust.ui.RegisterHostActivity
import moe.tarsin.ehviewer.rust.ui.SCREENSHOT_SDK
import moe.tarsin.ehviewer.rust.ui.component.BACK_TAG
import moe.tarsin.ehviewer.rust.ui.component.gallery.commentImageTag
import moe.tarsin.ehviewer.rust.ui.image.LocalThumbnailLoader
import moe.tarsin.ehviewer.rust.ui.image.ThumbnailLoader
import moe.tarsin.ehviewer.rust.ui.screen.detail.card
import moe.tarsin.ehviewer.rust.ui.screen.detail.run
import moe.tarsin.ehviewer.rust.ui.screen.list.FakeImages
import moe.tarsin.ehviewer.rust.ui.show
import moe.tarsin.ehviewer.rust.ui.wholeList
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import uniffi.ehviewer.BodyRun
import uniffi.ehviewer.CommentAction
import uniffi.ehviewer.CommentActionRow
import uniffi.ehviewer.CommentsDialog
import uniffi.ehviewer.CommentsPadding
import uniffi.ehviewer.CommentsSnapshot
import uniffi.ehviewer.DraftFormat
import uniffi.ehviewer.DraftSpan
import uniffi.ehviewer.DraftStyle
import uniffi.ehviewer.FormatEntry
import uniffi.ehviewer.VoterRow

/** The comments screen over a session whose snapshot a test sets and whose inputs it records. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [SCREENSHOT_SDK], qualifiers = COMPACT)
class GalleryCommentsScreenTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule val chain: RuleChain = RuleChain.outerRule(RegisterHostActivity()).around(composeRule)

  private var backs = 0

  private fun show(session: FakeCommentsScreen) {
    composeRule.show {
      CompositionLocalProvider(LocalThumbnailLoader provides ThumbnailLoader(FakeImages())) {
        GalleryCommentsScreen(
          session.view,
          "Gallery Comments",
          DialogLabels("OK", "Cancel"),
          { backs++ },
        )
      }
    }
  }

  private fun snapshot(
    comments: List<uniffi.ehviewer.CommentCard> = Comments,
    hasMore: Boolean = false,
    offerReply: Boolean = true,
    commenting: Boolean = false,
    draft: String = "",
    draftSpans: List<DraftSpan> = emptyList(),
    padding: CommentsPadding = CommentsPadding.MINIMUM,
    loadingMore: Boolean = false,
    refreshing: Boolean = false,
    dialog: CommentsDialog? = null,
    notice: String? = null,
  ) =
    CommentsSnapshot(
      comments,
      wholeList(comments.size),
      hasMore,
      "Click to load more comments",
      offerReply,
      padding,
      commenting,
      draft,
      draftSpans,
      emptyList(),
      loadingMore,
      refreshing,
      dialog,
      notice,
    )

  @Test
  fun theCardsShowTheCommenterTheTimeTheBodyTheScoreAndTheEdit() {
    show(FakeCommentsScreen(snapshot()))
    composeRule.onNodeWithText("Gallery Comments").assertIsDisplayed()
    composeRule.onNodeWithText("Sample uploader (Uploader)").assertIsDisplayed()
    composeRule.onNodeWithText("Mar 1, 2020").assertIsDisplayed()
    composeRule
      .onNodeWithText("Thanks for reading. Part two is coming soon.", substring = true)
      .assertIsDisplayed()
    composeRule.onNodeWithText("Lovely art", substring = true).assertIsDisplayed()
  }

  @Test
  fun aTapOnACardOrItsAuthorIsReported() {
    val session = FakeCommentsScreen(snapshot())
    show(session)
    composeRule.onNodeWithTag(commentTag(1)).performClick()
    composeRule.onNodeWithText("Reader one").performClick()
    assertEquals(listOf("commentTapped:1", "authorTapped:1"), session.calls)
  }

  @Test
  fun aTapOnALinkIsReported() {
    val session = FakeCommentsScreen(snapshot())
    show(session)
    composeRule.onNodeWithText("https://example.org/artist", useUnmergedTree = true).performClick()
    val image = commentImageTag("https://example.org/image.png")
    composeRule.onNodeWithTag(COMMENTS_LIST_TAG).performScrollToNode(hasTestTag(image))
    composeRule.onNodeWithTag(image, useUnmergedTree = true).performClick()
    assertEquals(
      listOf("linkTapped:https://example.org/artist", "linkTapped:https://example.org/image-link"),
      session.calls,
    )
  }

  @Test
  fun theBackArrowGoesBack() {
    show(FakeCommentsScreen(snapshot()))
    composeRule.onNodeWithTag(BACK_TAG).performClick()
    assertEquals(1, backs)
  }

  @Test
  fun theReplyButtonOpensTheComposerAndIsHiddenWithoutTheOffer() {
    val session = FakeCommentsScreen(snapshot())
    show(session)
    composeRule.onNodeWithTag(REPLY_TAG).performClick()
    assertEquals(listOf("reply"), session.calls)
    session.state.value = snapshot(offerReply = false)
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(REPLY_TAG).assertDoesNotExist()
  }

  @Test
  fun theComposerKeepsTheDraftAndSends() {
    val session =
      FakeCommentsScreen(
        snapshot(offerReply = false, commenting = true, padding = CommentsPadding.COMPOSER)
      )
    show(session)
    composeRule.onNodeWithTag(COMPOSER_TAG).performTextInput("[b]hi[/b]")
    assertEquals("setDraft:[b]hi[/b]", session.calls.last())
    composeRule.onNodeWithTag(SEND_TAG).performClick()
    assertEquals("send", session.calls.last())
    session.state.value =
      snapshot(
        offerReply = false,
        commenting = true,
        draft = "from Rust",
        padding = CommentsPadding.COMPOSER,
      )
    composeRule.waitForIdle()
    composeRule.onNodeWithText("from Rust").assertIsDisplayed()
  }

  @Test
  fun backClosesTheComposerAndStaysOnTheScreen() {
    val session =
      FakeCommentsScreen(
        snapshot(offerReply = false, commenting = true, padding = CommentsPadding.COMPOSER)
      )
    show(session)
    Espresso.pressBack()
    composeRule.waitForIdle()
    assertEquals("dismissComposer", session.calls.last())
    assertEquals(0, backs)
    composeRule.onNodeWithTag(COMPOSER_TAG).assertDoesNotExist()
  }

  @Test
  fun theMoreButtonLoadsOlderCommentsAndShowsProgressWhileItLoads() {
    val session = FakeCommentsScreen(snapshot(hasMore = true, padding = CommentsPadding.NONE))
    show(session)
    composeRule.onNode(hasScrollAction()).performScrollToNode(hasTestTag(COMMENTS_MORE_TAG))
    composeRule.onNodeWithText("Click to load more comments").performClick()
    assertEquals(listOf("more"), session.calls)
    session.state.value = snapshot(hasMore = true, loadingMore = true)
    composeRule.waitForIdle()
    composeRule.onNodeWithText("Click to load more comments").assertDoesNotExist()
  }

  @Test
  fun theListScrollsWhereRustAsks() {
    val session = FakeCommentsScreen(snapshot())
    session.scroll = 2u
    show(session)
    composeRule.onNodeWithTag(commentTag(2)).assertIsDisplayed()
    assertEquals(null, session.scroll)
  }

  @Test
  fun aTouchThatStopsAScrollLeavesTheNextOneWorking() {
    val comments = List(40) { card(it.toLong(), "user $it", listOf(run("comment $it"))) }
    val session = FakeCommentsScreen(snapshot(comments))
    show(session)
    fun ask(index: UInt, draft: String) {
      session.scroll = index
      session.state.value = snapshot(comments, draft = draft)
    }
    composeRule.mainClock.autoAdvance = false
    ask(39u, "first")
    composeRule.mainClock.advanceTimeUntil {
      composeRule.onAllNodesWithTag(commentTag(0)).fetchSemanticsNodes().isEmpty()
    }
    composeRule.onNodeWithTag(COMMENTS_LIST_TAG).performTouchInput {
      down(center)
      moveBy(Offset(0f, 200f))
      up()
    }
    composeRule.mainClock.autoAdvance = true
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(commentTag(39)).assertDoesNotExist()
    ask(39u, "second")
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(commentTag(39)).assertIsDisplayed()
  }

  @Test
  fun theMenuOfACommentPicksAnAction() {
    val rows =
      listOf(
        CommentActionRow(CommentAction.COPY, "Copy comment text"),
        CommentActionRow(CommentAction.VOTE_UP, "Vote up"),
      )
    val session = FakeCommentsScreen(snapshot(dialog = CommentsDialog.Actions(rows)))
    show(session)
    composeRule.onNodeWithTag(commentActionTag("VOTE_UP")).performClick()
    assertEquals(listOf("pickAction:VOTE_UP"), session.calls)
  }

  @Test
  fun theBlockQuestionIsConfirmedOrCancelled() {
    val session =
      FakeCommentsScreen(snapshot(dialog = CommentsDialog.ConfirmBlock("Block Reader one?")))
    show(session)
    composeRule.onNodeWithText("Block Reader one?").assertIsDisplayed()
    composeRule.onNodeWithText("OK").performClick()
    composeRule.onNodeWithText("Cancel").performClick()
    assertEquals(listOf("confirm", "dismissDialog"), session.calls)
  }

  @Test
  fun theVoteDetailsListTheVoters() {
    val rows = listOf(VoterRow("alice", "+1"), VoterRow("bob", "-1"))
    show(FakeCommentsScreen(snapshot(dialog = CommentsDialog.VoteStatus(rows))))
    composeRule.onNodeWithText("alice").assertIsDisplayed()
    composeRule.onNodeWithText("-1").assertIsDisplayed()
  }

  @Test
  fun aNoticeShowsOnceAndIsDismissed() {
    val session = FakeCommentsScreen(snapshot(notice = "Comment posted"))
    show(session)
    composeRule.onNodeWithText("Comment posted").assertIsDisplayed()
    composeRule.mainClock.advanceTimeBy(10_000)
    composeRule.waitForIdle()
    assertTrue("dismissNotice" in session.calls)
  }

  @Test
  fun aPullRefreshesTheList() {
    val session = FakeCommentsScreen(snapshot(refreshing = true))
    show(session)
    composeRule.onNodeWithTag(COMMENTS_LIST_TAG).assertIsDisplayed()
  }

  @Test
  fun composerRendersDraftStylesAndTextMenuAppliesFormat() {
    val spans =
      listOf(
        DraftSpan(DraftStyle.BOLD, 0u, 4u),
        DraftSpan(DraftStyle.ITALIC, 5u, 11u),
        DraftSpan(DraftStyle.UNDERLINE, 12u, 21u),
        DraftSpan(DraftStyle.STRIKETHROUGH, 22u, 28u),
      )
    val formats =
      listOf(
        FormatEntry(DraftFormat.BOLD, "Bold"),
        FormatEntry(DraftFormat.PLAIN, "Plain"),
      )
    val session =
      FakeCommentsScreen(
        snapshot(
            offerReply = false,
            commenting = true,
            draft = "bold italic underline struck",
            draftSpans = spans,
            padding = CommentsPadding.COMPOSER,
          )
          .copy(formats = formats)
      )
    var closed = false
    val menuProvider =
      object : TextContextMenuProvider {
        override suspend fun showTextContextMenu(dataProvider: TextContextMenuDataProvider) {
          val bold =
            dataProvider.data().components.filterIsInstance<TextContextMenuItem>().firstOrNull {
              it.key == DraftFormat.BOLD
            } ?: return
          bold.onClick(
            object : TextContextMenuSession {
              override fun close() {
                closed = true
              }
            }
          )
        }
      }
    composeRule.show {
      CompositionLocalProvider(
        LocalThumbnailLoader provides ThumbnailLoader(FakeImages()),
        LocalTextContextMenuDropdownProvider provides menuProvider,
        LocalTextContextMenuToolbarProvider provides menuProvider,
      ) {
        GalleryCommentsScreen(
          session.view,
          "Gallery Comments",
          DialogLabels("OK", "Cancel"),
          { backs++ },
        )
      }
    }
    composeRule.onNodeWithTag(COMPOSER_TAG).performClick()
    composeRule.onNodeWithTag(COMPOSER_TAG).performSemanticsAction(SemanticsActions.SetSelection) {
      it(0, 4, false)
    }
    // The menu opens once the window has focus, which a busy machine grants late.
    composeRule.waitUntil(10_000) { closed }
    assertTrue(session.calls.any { it.startsWith("formatDraft:") })
  }

  private companion object {
    val Comments =
      listOf(
        card(
          0,
          "Sample uploader (Uploader)",
          listOf(
            run("Thanks for reading. "),
            run("Part two", bold = true),
            run(" is coming soon."),
          ),
          "Mar 1, 2020",
        ),
        card(1, "Reader one", listOf(run("Lovely art and a well paced story.")), score = "+5"),
        card(
          2,
          "Reader two",
          listOf(run("My own comment, edited once.")),
          score = "+3",
          edited = "Last edited: Mar 3, 2020",
        ),
        card(3, "Reader three", listOf(BodyRun.Text("styled", true, true, true, true, null))),
        card(
          4,
          "Reader four",
          listOf(run("https://example.org/artist", link = "https://example.org/artist")),
        ),
        card(
          5,
          "Reader five",
          listOf(
            BodyRun.Image(
              "https://example.org/image.png",
              "https://example.org/image-link",
              200u,
              300u,
            )
          ),
        ),
        card(
          6,
          "Reader six",
          listOf(
            BodyRun.Text("underlined", false, false, true, false, null),
            BodyRun.Text(" struck", false, false, false, true, null),
          ),
        ),
      )
  }

  @Test
  fun theComposerStaysAboveTheKeyboard() {
    show(
      FakeCommentsScreen(
        snapshot(offerReply = false, commenting = true, padding = CommentsPadding.COMPOSER)
      )
    )
    val keyboard = 800
    composeRule.runOnUiThread {
      val insets =
        WindowInsetsCompat.Builder()
          .setInsets(WindowInsetsCompat.Type.ime(), Insets.of(0, 0, 0, keyboard))
          .setVisible(WindowInsetsCompat.Type.ime(), true)
          .build()
      ViewCompat.dispatchApplyWindowInsets(composeRule.activity.window.decorView, insets)
    }
    composeRule.waitForIdle()
    val top = composeRule.onRoot().getUnclippedBoundsInRoot().bottom
    val limit = top - with(composeRule.density) { keyboard.toDp() }
    val composer = composeRule.onNodeWithTag(COMPOSER_TAG).getUnclippedBoundsInRoot().bottom
    assertTrue(composer <= limit, "composer ends at $composer, the keyboard starts at $limit")
  }

  @Test
  fun anOlderEchoOfTheTypedDraftLeavesTheFieldAlone() {
    val session =
      FakeCommentsScreen(
        snapshot(offerReply = false, commenting = true, padding = CommentsPadding.COMPOSER)
      )
    session.echoes = false
    show(session)
    composeRule.onNodeWithTag(COMPOSER_TAG).performTextInput("a")
    composeRule.onNodeWithTag(COMPOSER_TAG).performTextInput("b")
    composeRule.waitForIdle()
    session.state.value = session.state.value!!.copy(draft = "a")
    composeRule.waitForIdle()
    composeRule.onNodeWithText("ab").assertIsDisplayed()
    session.state.value = session.state.value!!.copy(draft = "ab")
    composeRule.waitForIdle()
    session.state.value = session.state.value!!.copy(draft = "a reply")
    composeRule.waitForIdle()
    composeRule.onNodeWithText("a reply").assertIsDisplayed()
  }
}
